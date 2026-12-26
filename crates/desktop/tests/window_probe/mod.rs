//! Asks a running window what Windows would hit at a point, without moving the system pointer.

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        Graphics::Gdi::ClientToScreen,
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetThreadDpiAwarenessContext},
            WindowsAndMessaging::{
                EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId, HTCLOSE,
                HTMAXBUTTON, HTMINBUTTON, IsWindowVisible, SendMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_NCHITTEST, WM_NCMOUSEMOVE, WS_EX_NOACTIVATE, WS_EX_TOPMOST,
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
    found: Vec<HWND>,
}

unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
    let search = unsafe { &mut *(search.0 as *mut Search) };
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    if process == search.process && unsafe { IsWindowVisible(window) }.as_bool() {
        search.found.push(window);
    }
    true.into()
}

fn visible_windows(process: u32) -> Vec<HWND> {
    let mut search = Search { process, found: Vec::new() };
    unsafe { EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize)) }.expect("windows listed");
    search.found
}

/// A visible window owned by another window of the app.
pub struct Popup {
    window: HWND,
    pub takes_focus: bool,
    pub always_on_top: bool,
}

impl Popup {
    /// A left click at `x`, `y` logical pixels from the popup's top left, without moving the pointer.
    pub fn click(&self, x: f32, y: f32) {
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let scale = unsafe { GetDpiForWindow(self.window) } as f32 / 96.0;
        let at = LPARAM((((y * scale) as isize) << 16) | (x * scale) as isize);
        for message in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP] {
            unsafe { SendMessageW(self.window, message, Some(WPARAM(0)), Some(at)) };
        }
    }
}

pub fn popups(process: u32) -> Vec<Popup> {
    visible_windows(process)
        .into_iter()
        .filter(|window| unsafe { GetWindow(*window, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid()))
        .map(|window| {
            let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;
            Popup { window, takes_focus: style & WS_EX_NOACTIVATE.0 == 0, always_on_top: style & WS_EX_TOPMOST.0 != 0 }
        })
        .collect()
}

/// The hit-test code at `x`, `y`, given in the window's logical pixels.
pub fn hit_code(process: u32, x: f32, y: f32) -> isize {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let window = visible_windows(process)
        .into_iter()
        .find(|window| unsafe { GetWindow(*window, GW_OWNER) }.is_err())
        .expect("the app has a window");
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
