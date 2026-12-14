//! The window before the game on Windows: a plain window of this process,
//! on this thread, painted with `larp_gpu::overlay::prelaunch` and copied
//! to the screen with GDI (`StretchDIBits`). It is per-monitor DPI aware
//! for this thread only, while it shows (the thread's own awareness is put
//! back after). When it returns, the window is destroyed, its class
//! unregistered and its messages gone: nothing of it remains.

use std::cell::RefCell;

use larp_gpu::overlay::prelaunch::{self as look, Layout, Window};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint, HDC,
    InvalidateRect, PAINTSTRUCT, SRCCOPY, StretchDIBits,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::StationsAndDesktops::{
    GetProcessWindowStation, GetUserObjectInformationW, UOI_FLAGS, USEROBJECTFLAGS,
};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
    SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, IDC_ARROW, IDI_APPLICATION, IsIconic, IsWindowVisible, LoadCursorW,
    LoadIconW, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SPI_GETWORKAREA, SW_SHOW,
    SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, UnregisterClassW, WM_APP, WM_CLOSE, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT,
    WM_PRINTCLIENT, WM_RBUTTONDOWN, WM_SIZE, WNDCLASSEXW, WS_CAPTION, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU,
};

use super::{Key, Next, Prelaunch};

/// What the window's procedure works on, for the window's life.
struct Shown {
    /// The state, lent by [`show`] for as long as the window is there.
    state: *mut Prelaunch,
    /// The picture last painted: its model and size, and its pixels as GDI
    /// takes them (BGRA).
    painted: Option<(Window, u32, u32, Vec<u8>)>,
    layout: Option<Layout>,
    /// How it was left.
    next: Option<Next>,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

/// Whether this process can show a window: its window station is the
/// interactive one (not a service's).
pub fn desktop() -> bool {
    // SAFETY: plain queries of this process's window station, into a
    // structure of the size given.
    unsafe {
        let station = GetProcessWindowStation();
        if station.is_null() {
            return false;
        }
        let mut flags: USEROBJECTFLAGS = std::mem::zeroed();
        let mut needed = 0u32;
        let ok = GetUserObjectInformationW(
            station,
            UOI_FLAGS,
            (&raw mut flags).cast(),
            size_of::<USEROBJECTFLAGS>() as u32,
            &mut needed,
        );
        // WSF_VISIBLE: the station has visible surfaces.
        ok != 0 && flags.dwFlags & 1 != 0
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;

/// Shows the window over `state` until it is left: how (`None` if it went
/// without a word, as when closed by the system).
pub fn show(state: &mut Prelaunch) -> Result<Option<Next>, String> {
    let class = wide("ChocolatePrelaunch");
    let title = wide("Chocolate \u{2014} before the game");
    // SAFETY: the window's class, window and messages are this thread's; the
    // state lent to the procedure outlives the window, which is destroyed
    // before this returns; the thread's DPI awareness is put back.
    unsafe {
        let was = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(procedure),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: LoadIconW(std::ptr::null_mut(), IDI_APPLICATION),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            if !was.is_null() {
                SetThreadDpiAwarenessContext(was);
            }
            return Err(format!(
                "its window class was not registered ({})",
                std::io::Error::last_os_error()
            ));
        }
        SHOWN.with(|s| {
            *s.borrow_mut() = Some(Shown {
                state,
                painted: None,
                layout: None,
                next: None,
            })
        });
        // 1280 x 800 at this DPI, in the primary display's work area.
        let dpi = GetDpiForSystem().max(96);
        let mut work: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0);
        let (room_w, room_h) = (
            (work.right - work.left).max(640),
            (work.bottom - work.top).max(400),
        );
        let scale = (dpi as f32 / 96.0)
            .min(room_w as f32 * 0.92 / look::WIDTH as f32)
            .min(room_h as f32 * 0.92 / look::HEIGHT as f32);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: (look::WIDTH as f32 * scale) as i32,
            bottom: (look::HEIGHT as f32 * scale) as i32,
        };
        AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, dpi);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = (
            work.left + (room_w - w).max(0) / 2,
            work.top + (room_h - h).max(0) / 2,
        );
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            STYLE,
            x,
            y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        let result = if hwnd.is_null() {
            Err(format!(
                "the window was not made ({})",
                std::io::Error::last_os_error()
            ))
        } else {
            ShowWindow(hwnd, SW_SHOW);
            // The process's first ShowWindow takes the starter's show state
            // instead (a console started hidden or minimized): a second
            // call shows the window whatever that was.
            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_SHOWNORMAL);
            }
            SetForegroundWindow(hwnd);
            let pads = Pads::start(hwnd);
            let mut msg: MSG = std::mem::zeroed();
            // Until WM_QUIT, which the window's end posts.
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            pads.stop();
            Ok(SHOWN.with(|s| s.borrow().as_ref().and_then(|s| s.next)))
        };
        SHOWN.with(|s| *s.borrow_mut() = None);
        UnregisterClassW(class.as_ptr(), instance);
        if !was.is_null() {
            SetThreadDpiAwarenessContext(was);
        }
        result
    }
}

/// A pad's press, posted to the window: `wparam` is its button's place in
/// [`super::PAD`].
const PAD_KEY: u32 = WM_APP + 1;

/// The thread that reads the XInput pads while the window shows and posts
/// their new presses to it: off the window's thread, as a slot with no pad
/// can take ~67 ms to answer. A slot with a pad is read every 30 ms, an
/// empty one about once a second (a pad plugged in while the window shows).
struct Pads {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Pads {
    fn start(hwnd: HWND) -> Pads {
        use std::sync::atomic::{AtomicBool, Ordering};
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        // The window's handle, as a number to cross to the thread; posting to
        // it after the window is gone fails and does nothing.
        let window = hwnd as usize;
        let thread = std::thread::Builder::new()
            .name("prelaunch pads".into())
            .spawn(move || {
                // Each slot's buttons last read; none: no pad there (yet).
                let mut held: [Option<u16>; 4] = [None; 4];
                let mut tick = 0u32;
                while !stopped.load(Ordering::Relaxed) {
                    for (slot, was) in held.iter_mut().enumerate() {
                        if was.is_none() && tick % 32 != slot as u32 * 8 {
                            continue;
                        }
                        let now = larp_hle::modules::gameinput::xinput_buttons(slot as u32);
                        // A pad's first reading only says what is held.
                        if let (Some(before), Some(now)) = (*was, now) {
                            for key in super::pad_keys(before, now) {
                                let at = super::PAD.iter().position(|(_, k)| *k == key);
                                if let Some(at) = at {
                                    // SAFETY: posts a message with plain numbers.
                                    unsafe { PostMessageW(window as HWND, PAD_KEY, at, 0) };
                                }
                            }
                        }
                        *was = now;
                    }
                    tick = tick.wrapping_add(1);
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
            })
            .ok();
        Pads { stop, thread }
    }

    fn stop(self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread {
            let _ = t.join();
        }
    }
}

/// The client area's size.
fn client(hwnd: HWND) -> (u32, u32) {
    // SAFETY: the window is this thread's and alive while it gets messages.
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut r) };
    (
        (r.right - r.left).max(1) as u32,
        (r.bottom - r.top).max(1) as u32,
    )
}

/// Runs `f` on the state; whether the window is still wanted.
fn with_state(f: impl FnOnce(&mut Prelaunch, Option<&Layout>) -> Option<Next>) -> Option<Next> {
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        let shown = s.as_mut()?;
        // SAFETY: `show` lends the state for the window's life, and nothing
        // else touches it while the window's messages run.
        let state = unsafe { &mut *shown.state };
        let next = f(state, shown.layout.as_ref());
        if next.is_some() {
            shown.next = next;
        }
        next
    })
}

/// The window's messages.
unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let point = || {
        (
            (lparam & 0xFFFF) as i16 as f32,
            ((lparam >> 16) & 0xFFFF) as i16 as f32,
        )
    };
    let redraw = || {
        // SAFETY: the window is alive while it gets messages.
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
    };
    // SAFETY (each call below): the window is this thread's and alive while
    // it gets messages.
    let close = || unsafe {
        DestroyWindow(hwnd);
    };
    match msg {
        WM_PAINT => {
            paint(hwnd, None);
            0
        }
        // Into another's device context (PrintWindow, a capture).
        WM_PRINTCLIENT => {
            paint(hwnd, Some(wparam as HDC));
            0
        }
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            redraw();
            0
        }
        WM_KEYDOWN => {
            // A key already down when the window came (the Enter or Esc that
            // started the game, held) repeats: only a new press selects.
            let repeat = lparam & (1 << 30) != 0;
            let key = match wparam as u16 {
                VK_RETURN | VK_SPACE | VK_ESCAPE if repeat => None,
                VK_UP => Some(Key::Up),
                VK_DOWN => Some(Key::Down),
                VK_LEFT => Some(Key::Left),
                VK_RIGHT => Some(Key::Right),
                VK_RETURN | VK_SPACE => Some(Key::Enter),
                VK_ESCAPE => Some(Key::Escape),
                VK_TAB => Some(Key::Tab),
                _ => None,
            };
            if let Some(key) = key {
                let next = with_state(|p, _| p.key(key));
                redraw();
                if next.is_some() {
                    close();
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = point();
            let before = with_state_focus();
            with_state(|p, layout| {
                p.hover(layout.and_then(|l| l.hit(x, y)), (x as i32, y as i32));
                None
            });
            if with_state_focus() != before {
                redraw();
            }
            0
        }
        // A pad's press, from the thread that reads the pads.
        PAD_KEY => {
            if let Some(&(_, key)) = super::PAD.get(wparam) {
                let next = with_state(|p, _| p.key(key));
                redraw();
                if next.is_some() {
                    close();
                }
            }
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            let (x, y) = point();
            let next = with_state(|p, layout| {
                p.click(layout.and_then(|l| l.hit(x, y)), msg == WM_RBUTTONDOWN)
            });
            redraw();
            if next.is_some() {
                close();
            }
            0
        }
        WM_DPICHANGED => {
            // The suggested place and size on the other display.
            let r = lparam as *const RECT;
            if !r.is_null() {
                // SAFETY: the system gives a rectangle with this message.
                unsafe {
                    let r = &*r;
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            0
        }
        WM_CLOSE => {
            with_state(|_, _| Some(Next::Quit));
            close();
            0
        }
        WM_DESTROY => {
            // SAFETY: posts to this thread's queue.
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: the system's default for every other message.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// The focus, to know whether a move of the mouse changed it.
fn with_state_focus() -> Option<look::Target> {
    SHOWN.with(|s| {
        let s = s.borrow();
        // SAFETY: as in `with_state`.
        s.as_ref().map(|shown| unsafe { (*shown.state).focus })
    })
}

/// Paints the window: the model drawn at the client's size (again only
/// when it changed) and copied with GDI, to the window's own device
/// context or to `into`.
fn paint(hwnd: HWND, into: Option<HDC>) {
    let (width, height) = client(hwnd);
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        let Some(shown) = s.as_mut() else { return };
        // SAFETY: as in `with_state`.
        let model = unsafe { (*shown.state).model() };
        let fresh = !matches!(&shown.painted, Some((m, w, h, _)) if *m == model && *w == width && *h == height);
        if fresh {
            let rgba = look::paint(&model, width, height);
            let bgra: Vec<u8> = rgba.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            shown.layout = Some(look::layout(&model, width, height));
            shown.painted = Some((model, width, height, bgra));
        }
        let Some((_, w, h, bgra)) = &shown.painted else { return };
        // SAFETY: a paint of this window between BeginPaint and EndPaint (or
        // into the device context the message gives), from a top-down
        // 32-bit picture of `w` by `h` that lives through it.
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = match into {
                Some(dc) => dc,
                None => BeginPaint(hwnd, &mut ps),
            };
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: *w as i32,
                biHeight: -(*h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            StretchDIBits(dc, 0, 0, *w as i32, *h as i32, 0, 0, *w as i32, *h as i32, bgra.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY);
            if into.is_none() {
                EndPaint(hwnd, &ps);
            }
        }
    });
}
