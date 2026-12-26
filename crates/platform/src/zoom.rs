//! Draws a window at another size than the monitor's, the way a change of display scaling does.

use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{GetWindowRect, SendMessageW, WM_DPICHANGED},
    },
};

/// The scale factor Windows asks of this window, before any interface size.
pub fn system_scale(window: isize) -> f32 {
    unsafe { GetDpiForWindow(HWND(window as *mut _)) as f32 / 96.0 }
}

/// Tells the window its scale is now `scale`. Its size on screen stays.
///
/// Runs on another thread, because the window handles the message itself and must not be busy drawing.
pub fn apply(window: isize, scale: f32) {
    std::thread::spawn(move || {
        let handle = HWND(window as *mut _);
        let dpi = (scale * 96.0).round() as usize;
        let wparam = WPARAM(dpi | dpi << 16);
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(handle, &mut rect) }.is_err() {
            return;
        }
        // One pixel wider first: an unchanged size sends no resize, and the content would keep its old measure.
        for rect in [RECT { right: rect.right + 1, ..rect }, rect] {
            unsafe { SendMessageW(handle, WM_DPICHANGED, Some(wparam), Some(LPARAM(&raw const rect as isize))) };
        }
    });
}
