//! The Windows calls the benchmark makes. Everything here is process- or
//! thread-local: no system setting is changed.

use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GlobalMemoryStatusEx, MEMORYSTATUSEX, RelationProcessorCore,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows_sys::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, GetCurrentProcess, GetCurrentThread,
    GetProcessAffinityMask, GetThreadTimes, INFINITE, SetProcessAffinityMask, SetThreadPriority,
    SetWaitableTimer, THREAD_PRIORITY, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_BELOW_NORMAL,
    THREAD_PRIORITY_NORMAL, TIMER_ALL_ACCESS, WaitForSingleObject,
};
use windows_sys::Win32::System::WindowsProgramming::QueryThreadCycleTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    BelowNormal,
    Normal,
    AboveNormal,
}

impl Priority {
    fn raw(self) -> THREAD_PRIORITY {
        match self {
            Priority::BelowNormal => THREAD_PRIORITY_BELOW_NORMAL,
            Priority::Normal => THREAD_PRIORITY_NORMAL,
            Priority::AboveNormal => THREAD_PRIORITY_ABOVE_NORMAL,
        }
    }
}

/// Sets the calling thread's own priority.
pub fn set_own_priority(p: Priority) {
    // SAFETY: the pseudo-handle of the calling thread.
    unsafe { SetThreadPriority(GetCurrentThread(), p.raw()) };
}

/// The calling thread's CPU time (kernel + user) and its cycle count.
pub fn thread_cpu() -> (Duration, u64) {
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut c, mut e, mut k, mut u) = (zero, zero, zero, zero);
    let mut cycles = 0u64;
    // SAFETY: the pseudo-handle of the calling thread; out-pointers to locals.
    unsafe {
        GetThreadTimes(GetCurrentThread(), &mut c, &mut e, &mut k, &mut u);
        QueryThreadCycleTime(GetCurrentThread(), &mut cycles);
    }
    let ft = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    (Duration::from_nanos((ft(k) + ft(u)) * 100), cycles)
}

/// The TSC rate, cycles a second, measured over `over` (QueryThreadCycleTime
/// counts at it on current x86 CPUs).
pub fn tsc_hz(over: Duration) -> f64 {
    // SAFETY: rdtsc has no preconditions on x86-64.
    let tsc = || unsafe { core::arch::x86_64::_rdtsc() };
    let (t0, c0) = (Instant::now(), tsc());
    std::thread::sleep(over);
    let (t1, c1) = (Instant::now(), tsc());
    (c1 - c0) as f64 / (t1 - t0).as_secs_f64()
}

/// Physical RAM: (total, available) bytes.
pub fn memory() -> (u64, u64) {
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: dwLength is set to the struct's size.
    if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 { (m.ullTotalPhys, m.ullAvailPhys) } else { (0, 0) }
}

/// Each physical core's logical-processor mask (processor group 0), in the
/// order Windows lists them.
pub fn core_masks() -> Vec<usize> {
    let mut len = 0u32;
    // SAFETY: a size query with no buffer.
    unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut len) };
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    let p = buf.as_mut_ptr().cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
    // SAFETY: `buf` holds `len` bytes, 8-aligned.
    if unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, p, &mut len) } == 0 {
        return Vec::new();
    }
    let base = buf.as_ptr().cast::<u8>();
    let mut out = Vec::new();
    let mut off = 0usize;
    while off < len as usize {
        // SAFETY: Windows wrote `len` bytes of variable-size records; each
        // record's `Size` is the step to the next.
        let rec = unsafe { &*base.add(off).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>() };
        // SAFETY: the record is a RelationProcessorCore one (asked for).
        let proc_ = unsafe { &rec.Anonymous.Processor };
        if proc_.GroupCount >= 1 && proc_.GroupMask[0].Group == 0 {
            out.push(proc_.GroupMask[0].Mask);
        }
        if rec.Size == 0 {
            break;
        }
        off += rec.Size as usize;
    }
    out
}

/// This process's affinity mask.
pub fn process_affinity() -> usize {
    let (mut p, mut s) = (0usize, 0usize);
    // SAFETY: the pseudo-handle of this process; out-pointers to locals.
    unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut p, &mut s) };
    p
}

/// Restricts this process (only) to `mask`.
pub fn set_process_affinity(mask: usize) -> bool {
    // SAFETY: the pseudo-handle of this process.
    unsafe { SetProcessAffinityMask(GetCurrentProcess(), mask) != 0 }
}

/// A high-resolution waitable timer (`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`),
/// made once and reused for every wait.
pub struct HighResTimer(HANDLE);

impl HighResTimer {
    pub fn new() -> Option<Self> {
        // SAFETY: an unnamed timer with default security.
        let h = unsafe {
            CreateWaitableTimerExW(
                std::ptr::null(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        (!h.is_null()).then_some(Self(h))
    }

    pub fn sleep(&self, d: Duration) {
        if d.is_zero() {
            return;
        }
        // Relative due time, in 100 ns units (negative).
        let due = -((d.as_nanos() / 100).max(1) as i64);
        // SAFETY: a timer handle this owns.
        unsafe {
            if SetWaitableTimer(self.0, &due, 0, None, std::ptr::null(), 0) != 0 {
                WaitForSingleObject(self.0, INFINITE);
            }
        }
    }
}

impl Drop for HighResTimer {
    fn drop(&mut self) {
        // SAFETY: a handle this owns.
        unsafe { CloseHandle(self.0) };
    }
}
