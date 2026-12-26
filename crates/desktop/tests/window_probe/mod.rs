//! Asks a running window what Windows would hit at a point, without moving the system pointer.

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        Graphics::Gdi::ClientToScreen,
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetThreadDpiAwarenessContext},
            WindowsAndMessaging::{
                EnumWindows, GetWindowThreadProcessId, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, IsWindowVisible,
                SendMessageW, WM_NCHITTEST, WM_NCMOUSEMOVE,
            },
        },
    },
    core::BOOL,
};

pub const MINIMIZE: isize = HTMINBUTTON as isize;
pub const MAXIMIZE: isize = HTMAXBUTTON as isize;
pub const CLOSE: isize = HTCLOSE as isize;

struct Search {
    process: u32,
    found: Option<HWND>,
}

unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
    let search = unsafe { &mut *(search.0 as *mut Search) };
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    if process == search.process && unsafe { IsWindowVisible(window) }.as_bool() {
        search.found = Some(window);
        return false.into();
    }
    true.into()
}

/// The hit-test code at `x`, `y`, given in the window's logical pixels.
pub fn hit_code(process: u32, x: f32, y: f32) -> isize {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut search = Search { process, found: None };
    // Stopping the enumeration early is reported as an error.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize)) };
    let window = search.found.expect("the app has a window");
    let scale = unsafe { GetDpiForWindow(window) } as f32 / 96.0;
    let mut point = POINT { x: (x * scale) as i32, y: (y * scale) as i32 };
    assert!(unsafe { ClientToScreen(window, &mut point) }.as_bool());
    let position = LPARAM(((point.y as u16 as isize) << 16) | point.x as u16 as isize);
    // The app hit-tests where it last saw the pointer, so tell it first.
    unsafe {
        SendMessageW(window, WM_NCMOUSEMOVE, Some(WPARAM(0)), Some(position));
        SendMessageW(window, WM_NCHITTEST, Some(WPARAM(0)), Some(position)).0
    }
}
