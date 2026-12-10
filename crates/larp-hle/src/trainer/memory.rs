//! The title's memory, for the menu: reads and writes that fail instead of
//! faulting (through `ReadProcessMemory` / `WriteProcessMemory` on our own
//! process, so a page freed or protected meanwhile is an error, not a
//! crash), the search for a value over the writable memory (first scan,
//! then narrowing scans), frozen addresses written again on a timer, byte
//! patterns in an image, and the addresses of the cheat file
//! (`super::cheats::Place`) worked out.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD,
    PAGE_NOACCESS, PAGE_READWRITE, PAGE_WRITECOPY, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::cheats::{Module, Num, Place, Start, Type};

/// Reads `out.len()` bytes at `at`; false if any of them cannot be read.
pub fn read(at: u64, out: &mut [u8]) -> bool {
    if out.is_empty() {
        return true;
    }
    let mut done = 0usize;
    // SAFETY: the system checks the source; `out` is ours.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, out.as_mut_ptr().cast(), out.len(), &mut done) };
    ok != 0 && done == out.len()
}

/// Writes `bytes` at `at`; false if they could not all be written.
pub fn write(at: u64, bytes: &[u8]) -> bool {
    let mut done = 0usize;
    // SAFETY: the system checks the destination (and makes a read-only
    // page of an image writable for the write, as for a debugger).
    let ok = unsafe { WriteProcessMemory(GetCurrentProcess(), at as *const _, bytes.as_ptr().cast(), bytes.len(), &mut done) };
    ok != 0 && done == bytes.len()
}

pub fn read_u64(at: u64) -> Option<u64> {
    let mut b = [0u8; 8];
    read(at, &mut b).then(|| u64::from_le_bytes(b))
}

/// A range of memory: its start and length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: u64,
    pub len: u64,
}

/// The size of the image at `base`, from its PE headers.
pub fn image_size(base: u64) -> Option<u64> {
    let mut dos = [0u8; 0x40];
    if !read(base, &mut dos) || &dos[..2] != b"MZ" {
        return None;
    }
    let nt = base + u64::from(u32::from_le_bytes(dos[0x3C..0x40].try_into().ok()?));
    let mut head = [0u8; 0x58];
    if !read(nt, &mut head) || &head[..4] != b"PE\0\0" {
        return None;
    }
    // SizeOfImage: the optional header (at +0x18) + 0x38, in both formats.
    Some(u64::from(u32::from_le_bytes(head[0x50..0x54].try_into().ok()?)))
}

/// The writable, committed memory of the process, from `VirtualQuery`:
/// every region that may be written, without guard pages, leaving out the
/// images of the host's programs (ours, Windows'); the title's images are
/// kept (`keep`: ranges kept whatever their type).
pub fn writable(keep: &[Range]) -> Vec<Range> {
    let mut out = Vec::new();
    let mut at = 0u64;
    loop {
        // SAFETY: a zeroed out-structure, sized for the call.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a query of our own address space.
        let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
        if n == 0 {
            break;
        }
        let (start, len) = (info.BaseAddress as u64, info.RegionSize as u64);
        let writable = matches!(info.Protect & 0xFF, PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY);
        let ours = keep.iter().any(|k| start < k.start + k.len && k.start < start + len);
        if info.State == MEM_COMMIT
            && writable
            && info.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0
            && (info.Type != MEM_IMAGE || ours)
        {
            out.push(Range { start, len });
        }
        match start.checked_add(len) {
            Some(next) if next > at => at = next,
            _ => break,
        }
    }
    out
}

/// The title's images: the executable and its DLLs (base, size).
pub fn title_images() -> Vec<Range> {
    let mut out = Vec::new();
    if let Some(base) = crate::runtime::main_image() {
        if let Some(len) = image_size(base as u64) {
            out.push(Range { start: base as u64, len });
        }
    }
    out
}

/// The base and size of `module`'s image.
pub fn module(module: &Module) -> Option<Range> {
    let base = match module {
        Module::Main => crate::runtime::main_image()?,
        Module::Named(name) => crate::runtime::image_named(name)?,
    } as u64;
    Some(Range { start: base, len: image_size(base)? })
}

/// Where `pattern` matches in `hay`: every offset, up to `most`.
pub fn matches(hay: &[u8], pattern: &[Option<u8>], most: usize) -> Vec<usize> {
    let mut out = Vec::new();
    if pattern.is_empty() || hay.len() < pattern.len() {
        return out;
    }
    // Scan for the first fixed byte, then check the rest.
    let (lead_at, lead) = pattern.iter().enumerate().find_map(|(i, b)| b.map(|b| (i, b))).unwrap_or((0, 0));
    let last = hay.len() - pattern.len();
    let mut from = 0;
    while from <= last {
        let Some(found) = hay[from + lead_at..=last + lead_at].iter().position(|&b| b == lead) else { break };
        let at = from + found;
        if pattern.iter().zip(&hay[at..]).all(|(p, h)| p.is_none_or(|p| p == *h)) {
            out.push(at);
            if out.len() >= most {
                break;
            }
        }
        from = at + 1;
    }
    out
}

/// The one place in `range` where `pattern` matches. Read in pieces that
/// overlap by the pattern's length; a piece that cannot be read is
/// skipped.
pub fn find(range: Range, pattern: &[Option<u8>]) -> Result<u64, String> {
    const PIECE: u64 = 4 << 20;
    let overlap = pattern.len() as u64;
    let mut found = Vec::new();
    let mut buf = vec![0u8; (PIECE + overlap) as usize];
    let mut at = range.start;
    let end = range.start + range.len;
    while at < end && found.len() < 2 {
        let len = (end - at).min(PIECE + overlap) as usize;
        if read(at, &mut buf[..len]) {
            for m in matches(&buf[..len], pattern, 2) {
                let a = at + m as u64;
                if !found.contains(&a) {
                    found.push(a);
                }
            }
        } else {
            // Page by page, where a piece has pages that cannot be read.
            let mut page = at;
            while page < at + len as u64 {
                let n = (at + len as u64 - page).min(0x1000 + overlap) as usize;
                if read(page, &mut buf[..n]) {
                    for m in matches(&buf[..n], pattern, 2) {
                        let a = page + m as u64;
                        if !found.contains(&a) {
                            found.push(a);
                        }
                    }
                }
                page += 0x1000;
            }
        }
        at += PIECE;
    }
    match found.as_slice() {
        [one] => Ok(*one),
        [] => Err("the pattern is not in the image (another build of the game?)".into()),
        _ => Err("the pattern matches more than one place: make it longer".into()),
    }
}

/// The natives table's function for `hash`.
pub fn native(table: &super::cheats::Natives, hash: u64) -> Result<u64, String> {
    if matches!(table.at.start, Start::Native { .. }) {
        return Err("the natives table cannot be found through itself".into());
    }
    lookup(resolve(&table.at, None)?, table, hash)
}

/// The function for `hash` in the natives table at `base`.
fn lookup(base: u64, table: &super::cheats::Natives, hash: u64) -> Result<u64, String> {
    let mut entry = vec![0u8; table.stride as usize];
    for i in 0..table.count {
        if !read(base + i * table.stride, &mut entry) {
            return Err(format!("the natives table cannot be read at entry {i}"));
        }
        let h = u64::from_le_bytes(entry[table.hash_at as usize..][..8].try_into().expect("8 bytes"));
        if h == hash {
            let f = u64::from_le_bytes(entry[table.function_at as usize..][..8].try_into().expect("8 bytes"));
            return if f == 0 { Err(format!("native {hash:#x} has no function")) } else { Ok(f) };
        }
    }
    Err(format!("native {hash:#x} is not in the table"))
}

/// The address `place` names now.
pub fn resolve(place: &Place, natives: Option<&super::cheats::Natives>) -> Result<u64, String> {
    follow(start(&place.start, natives)?, &place.pointers)
}

/// Where `start` is: the part of an address that stays while the title
/// runs (its image does not move), which the menu keeps.
pub fn start(start: &Start, natives: Option<&super::cheats::Natives>) -> Result<u64, String> {
    Ok(match start {
        Start::Pattern { module: m, pattern, offset, rip_relative } => {
            let range = module(m).ok_or_else(|| format!("no image {}", name(m)))?;
            let hit = find(range, pattern)?;
            let at = hit.wrapping_add_signed(*offset);
            if *rip_relative {
                let mut d = [0u8; 4];
                if !read(at, &mut d) {
                    return Err("the displacement cannot be read".into());
                }
                (at + 4).wrapping_add_signed(i64::from(i32::from_le_bytes(d)))
            } else {
                at
            }
        }
        Start::Rva { module: m, rva } => {
            let range = module(m).ok_or_else(|| format!("no image {}", name(m)))?;
            if *rva >= range.len {
                return Err(format!("rva {rva:#x} is past the image's end ({:#x})", range.len));
            }
            range.start + rva
        }
        Start::Native { hash } => native(natives.ok_or("no [natives] table")?, *hash)?,
    })
}

/// From `at`, for each offset: the pointer read there plus the offset.
pub fn follow(mut at: u64, pointers: &[i64]) -> Result<u64, String> {
    for (n, &offset) in pointers.iter().enumerate() {
        let p = read_u64(at).ok_or_else(|| format!("pointer {} at {at:#x} cannot be read", n + 1))?;
        if p == 0 {
            return Err(format!("pointer {} at {at:#x} is null (not loaded yet?)", n + 1));
        }
        at = p.wrapping_add_signed(offset);
    }
    Ok(at)
}

fn name(m: &Module) -> String {
    match m {
        Module::Main => "of the title (not started?)".into(),
        Module::Named(n) => format!("`{n}`"),
    }
}

// ---- Search -----------------------------------------------------------

/// How a narrowing scan compares a value with what it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compare {
    Exact,
    Changed,
    Unchanged,
    Increased,
    Decreased,
}

impl Compare {
    pub const ALL: [Compare; 5] = [Compare::Exact, Compare::Changed, Compare::Unchanged, Compare::Increased, Compare::Decreased];

    pub fn text(self) -> &'static str {
        match self {
            Compare::Exact => "exact value",
            Compare::Changed => "changed",
            Compare::Unchanged => "unchanged",
            Compare::Increased => "increased",
            Compare::Decreased => "decreased",
        }
    }
}

/// Two values of `ty` are equal: floats within a little of each other
/// (a float shown as 100 may be 100.00001).
pub fn same(ty: Type, a: Num, b: Num) -> bool {
    if ty.float() {
        let (a, b) = (a.float(), b.float());
        (a - b).abs() <= (b.abs() * 1e-6).max(if ty == Type::F32 { 1e-3 } else { 1e-6 })
    } else {
        a == b
    }
}

/// Whether `now` passes `compare` against `was` (and `target`, for exact).
pub fn passes(ty: Type, compare: Compare, now: Num, was: Num, target: Num) -> bool {
    match compare {
        Compare::Exact => same(ty, now, target),
        Compare::Changed => !same(ty, now, was),
        Compare::Unchanged => same(ty, now, was),
        Compare::Increased => now.float() > was.float() && !same(ty, now, was),
        Compare::Decreased => now.float() < was.float() && !same(ty, now, was),
    }
}

/// The most addresses a search keeps.
pub const MOST_FOUND: usize = 2_000_000;

/// A search: its type, and what it found with each value as last read.
#[derive(Debug, Default)]
pub struct Found {
    pub ty: Option<Type>,
    pub hits: Vec<(u64, Num)>,
    /// The first scan found more than [`MOST_FOUND`]: only the first kept.
    pub capped: bool,
    pub scans: u32,
}

/// Progress of the running scan, shown by the menu: bytes done and of how
/// many.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub running: AtomicBool,
}

/// First scan: every aligned value of `ty` in `ranges` equal to `target`.
pub fn first_scan(ranges: &[Range], ty: Type, target: Num, progress: &Progress) -> Found {
    let size = ty.size();
    let mut found = Found { ty: Some(ty), scans: 1, ..Found::default() };
    progress.total.store(ranges.iter().map(|r| r.len).sum(), Ordering::Relaxed);
    progress.done.store(0, Ordering::Relaxed);
    const PIECE: u64 = 1 << 20;
    let mut buf = vec![0u8; PIECE as usize];
    // The bytes of the target, for the exact types: a byte compare.
    let exact = (!ty.float()).then(|| ty.encode(target)).flatten();
    'ranges: for r in ranges {
        let mut at = r.start;
        while at < r.start + r.len {
            let len = (r.start + r.len - at).min(PIECE) as usize;
            if read(at, &mut buf[..len]) {
                let mut i = 0;
                while i + size <= len {
                    let hit = match &exact {
                        Some(bytes) => buf[i..i + size] == bytes[..],
                        None => ty.decode(&buf[i..]).is_some_and(|v| same(ty, v, target)),
                    };
                    if hit {
                        if found.hits.len() >= MOST_FOUND {
                            found.capped = true;
                            break 'ranges;
                        }
                        found.hits.push((at + i as u64, ty.decode(&buf[i..]).expect("in the piece")));
                    }
                    i += size;
                }
            }
            at += len as u64;
            progress.done.fetch_add(len as u64, Ordering::Relaxed);
        }
    }
    found
}

/// A narrowing scan: keeps the hits whose value now passes `compare`, each
/// with its new value. A hit that cannot be read any more goes.
pub fn next_scan(found: &mut Found, compare: Compare, target: Num, progress: &Progress) {
    let Some(ty) = found.ty else { return };
    progress.total.store(found.hits.len() as u64, Ordering::Relaxed);
    progress.done.store(0, Ordering::Relaxed);
    let mut b = [0u8; 8];
    found.hits.retain_mut(|(at, was)| {
        progress.done.fetch_add(1, Ordering::Relaxed);
        if !read(*at, &mut b[..ty.size()]) {
            return false;
        }
        let now = ty.decode(&b).expect("sized");
        let keep = passes(ty, compare, now, *was, target);
        *was = now;
        keep
    });
    found.scans += 1;
}

// ---- Frozen addresses ---------------------------------------------------

/// What is written again and again, by its owner (a cheat's id, or the
/// memory page's `mem:<address>`).
#[derive(Debug, Clone, PartialEq)]
pub struct Frozen {
    pub owner: String,
    pub at: u64,
    pub bytes: Vec<u8>,
}

static FROZEN: Mutex<Vec<Frozen>> = Mutex::new(Vec::new());
static FREEZER: AtomicBool = AtomicBool::new(false);
/// Writes that failed since the start (a frozen address freed meanwhile).
pub static FREEZE_FAILS: AtomicU64 = AtomicU64::new(0);

fn frozen() -> std::sync::MutexGuard<'static, Vec<Frozen>> {
    FROZEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// How often frozen addresses are written.
const FREEZE_EVERY: Duration = Duration::from_millis(10);

/// Writes `bytes` at `at` now and every [`FREEZE_EVERY`] until
/// [`unfreeze`]; one owner holds one address (a new one replaces it).
pub fn freeze(owner: &str, at: u64, bytes: Vec<u8>) -> bool {
    let ok = write(at, &bytes);
    {
        let mut list = frozen();
        list.retain(|f| f.owner != owner);
        list.push(Frozen { owner: owner.to_owned(), at, bytes });
    }
    if !FREEZER.swap(true, Ordering::AcqRel) {
        std::thread::Builder::new()
            .name("chocolate menu: freeze".into())
            .spawn(|| {
                loop {
                    std::thread::sleep(FREEZE_EVERY);
                    write_frozen();
                }
            })
            .ok();
    }
    ok
}

/// Writes every frozen address once.
pub fn write_frozen() {
    let list = frozen().clone();
    for f in &list {
        if !write(f.at, &f.bytes) {
            FREEZE_FAILS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub fn unfreeze(owner: &str) {
    frozen().retain(|f| f.owner != owner);
}

pub fn unfreeze_all() {
    frozen().clear();
}

pub fn frozen_list() -> Vec<Frozen> {
    frozen().clone()
}

/// A search running on a thread of its own: the menu starts it and reads
/// its progress and, once it is done, its result.
pub struct Search {
    pub progress: Arc<Progress>,
    pub result: Arc<Mutex<Option<Found>>>,
}

impl Search {
    pub fn start(found: Option<Found>, ty: Type, compare: Option<Compare>, target: Num) -> Search {
        let progress = Arc::new(Progress::default());
        progress.running.store(true, Ordering::Release);
        let result = Arc::new(Mutex::new(None));
        let (p, r) = (progress.clone(), result.clone());
        let run = move || {
            let out = match (found, compare) {
                (Some(mut f), Some(c)) => {
                    next_scan(&mut f, c, target, &p);
                    f
                }
                _ => first_scan(&writable(&title_images()), ty, target, &p),
            };
            *r.lock().unwrap_or_else(|e| e.into_inner()) = Some(out);
            p.running.store(false, Ordering::Release);
        };
        if std::thread::Builder::new().name("chocolate menu: search".into()).spawn(run).is_err() {
            progress.running.store(false, Ordering::Release);
        }
        Search { progress, result }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_matches() {
        let hay = [0x10, 0x48, 0x8B, 0x05, 0x01, 0x02, 0x48, 0x8B, 0x0D];
        let p = [Some(0x48), Some(0x8B), None];
        assert_eq!(matches(&hay, &p, 10), vec![1, 6]);
        assert_eq!(matches(&hay, &p, 1), vec![1]);
        assert_eq!(matches(&hay, &[None, Some(0x05)], 10), vec![2]);
        assert!(matches(&hay[..2], &p, 10).is_empty());
    }

    #[test]
    fn find_in_our_memory() {
        let mut buf = vec![0u8; 3 * 4096 + 7];
        buf[5000..5006].copy_from_slice(&[0xC0, 0xC1, 0xC2, 0xC3, 0x77, 0xC5]);
        let r = Range { start: buf.as_ptr() as u64, len: buf.len() as u64 };
        let p = [Some(0xC0), Some(0xC1), None, Some(0xC3), Some(0x77)];
        assert_eq!(find(r, &p), Ok(r.start + 5000));
        buf[9000..9005].copy_from_slice(&[0xC0, 0xC1, 0x00, 0xC3, 0x77]);
        assert!(find(r, &p).unwrap_err().contains("more than one"));
        assert!(find(r, &[Some(0xEE), Some(0xEF), Some(0xEE)]).unwrap_err().contains("not in"));
    }

    #[test]
    fn reads_fail_safely() {
        let mut b = [0u8; 8];
        assert!(!read(0, &mut b));
        assert!(!read(8, &mut b));
        assert!(!write(0x10, &[1]));
        let x = 0x1122_3344_5566_7788u64;
        assert_eq!(read_u64(&x as *const u64 as u64), Some(x));
    }

    #[test]
    fn search_then_narrow() {
        let mut values = vec![0i32; 4096];
        for (i, v) in values.iter_mut().enumerate() {
            *v = if i % 512 == 3 { 1234567 } else { i as i32 };
        }
        let r = Range { start: values.as_ptr() as u64, len: (values.len() * 4) as u64 };
        let p = Progress::default();
        let mut f = first_scan(&[r], Type::I32, Num::Int(1234567), &p);
        assert_eq!(f.hits.len(), 8);
        assert_eq!(p.done.load(Ordering::Relaxed), r.len);
        // One changes: "changed" finds it, then "exact" its new value.
        let ptr = values.as_mut_ptr();
        // SAFETY: inside the vector; written as the game would.
        unsafe { std::ptr::write_volatile(ptr.add(3 + 512), 1234600) };
        let mut g = Found { ty: f.ty, hits: f.hits.clone(), ..Found::default() };
        next_scan(&mut g, Compare::Changed, Num::Int(0), &p);
        assert_eq!(g.hits, vec![(r.start + (3 + 512) * 4, Num::Int(1234600))]);
        next_scan(&mut f, Compare::Increased, Num::Int(0), &p);
        assert_eq!(f.hits.len(), 1);
        next_scan(&mut f, Compare::Exact, Num::Int(1234600), &p);
        assert_eq!(f.hits.len(), 1);
        assert_eq!(f.scans, 3);
    }

    #[test]
    fn floats_compare_loosely() {
        let values = [100.00001f32, 99.0, 100.0, -3.5];
        let r = Range { start: values.as_ptr() as u64, len: 16 };
        let f = first_scan(&[r], Type::F32, Num::Float(100.0), &Progress::default());
        assert_eq!(f.hits.len(), 2);
        assert!(passes(Type::F32, Compare::Decreased, Num::Float(1.0), Num::Float(2.0), Num::Int(0)));
        assert!(!passes(Type::F32, Compare::Increased, Num::Float(1.00001), Num::Float(1.0), Num::Int(0)));
    }

    #[test]
    fn freeze_writes_again() {
        let cell = Box::new(std::sync::atomic::AtomicU32::new(5));
        let at = cell.as_ref() as *const _ as u64;
        assert!(freeze("test:freeze", at, 77u32.to_le_bytes().to_vec()));
        assert_eq!(cell.load(Ordering::Relaxed), 77);
        cell.store(1, Ordering::Relaxed);
        let mut back = false;
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(5));
            if cell.load(Ordering::Relaxed) == 77 {
                back = true;
                break;
            }
        }
        assert!(back, "the freezer wrote it again");
        unfreeze("test:freeze");
        assert!(frozen_list().iter().all(|f| f.owner != "test:freeze"));
        cell.store(2, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(cell.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn writable_finds_the_heap_and_resolve_needs_an_image() {
        let data = vec![0u8; 64 << 10];
        let at = data.as_ptr() as u64;
        let w = writable(&[]);
        assert!(w.iter().any(|r| r.start <= at && at < r.start + r.len));
        let place = Place { start: Start::Native { hash: 1 }, pointers: vec![] };
        assert!(resolve(&place, None).is_err());
        // A chain from a pointer read: [p1] + 0x10.
        let chain = Place { start: Start::Rva { module: Module::Main, rva: 0 }, pointers: vec![0x10] };
        assert!(resolve(&chain, None).unwrap_err().contains("no image"));
    }

    #[test]
    fn natives_table() {
        // A table of three 16-byte entries: hash, function.
        let mut table = Vec::new();
        for (h, f) in [(0xAAu64, 0x1000u64), (0xBB, 0x2000), (0xCC, 0)] {
            table.extend_from_slice(&h.to_le_bytes());
            table.extend_from_slice(&f.to_le_bytes());
        }
        // Finding the table needs the title's image: the lookup is
        // checked over a table at a known place.
        let n = super::super::cheats::Natives {
            at: Place { start: Start::Native { hash: 0 }, pointers: vec![] },
            stride: 16,
            hash_at: 0,
            function_at: 8,
            count: 3,
        };
        assert!(native(&n, 0xBB).is_err(), "the table's own place cannot be a native");
        assert_eq!(lookup(table.as_ptr() as u64, &n, 0xBB), Ok(0x2000));
        assert!(lookup(table.as_ptr() as u64, &n, 0xCC).unwrap_err().contains("no function"));
        assert!(lookup(table.as_ptr() as u64, &n, 0xDD).unwrap_err().contains("not in"));
    }
}
