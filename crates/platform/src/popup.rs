//! Turns a plain window into a popup of another one: placed beside it, on top of it, never focused.

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmSetWindowAttribute},
        Gdi::{ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            GWL_EXSTYLE, GWLP_HWNDPARENT, GetClientRect, GetWindowLongPtrW, GetWindowRect, HWND_NOTOPMOST,
            MA_NOACTIVATE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos,
            WM_MOUSEACTIVATE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    },
};

/// Space kept between a popup and the screen edge.
const MARGIN: i32 = 8;

fn handle(window: isize) -> HWND {
    HWND(window as *mut _)
}

/// Where a popup of `size` goes so it stays on a screen spanning `area` (left, top, right, bottom).
fn inside(anchor: (i32, i32), size: (i32, i32), area: (i32, i32, i32, i32)) -> (i32, i32) {
    let x = anchor.0.min(area.2 - size.0 - MARGIN).max(area.0 + MARGIN);
    // Too low: open upward from the anchor.
    let y = if anchor.1 + size.1 + MARGIN > area.3 { anchor.1 - size.1 } else { anchor.1 };
    (x, y.max(area.1 + MARGIN))
}

/// Stops a press on `popup` from taking focus from its owner.
///
/// `WS_EX_NOACTIVATE` is not enough: GPUI answers `WM_MOUSEACTIVATE` itself and asks to be activated.
fn never_activate(popup: HWND) {
    if !unsafe { SetWindowSubclass(popup, Some(refuse_activation), 1, 0) }.as_bool() {
        log::warn!(target: "hyve", "popup may take focus when pressed");
    }
}

unsafe extern "system" fn refuse_activation(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Shows `popup` at `anchor`, given with `size` in the logical pixels of `owner`'s client area.
pub fn show(popup: isize, owner: isize, anchor: (f32, f32), size: (f32, f32), rounded: bool, zoom: f32) {
    let (popup, owner) = (handle(popup), handle(owner));
    never_activate(popup);
    unsafe {
        let style = GetWindowLongPtrW(popup, GWL_EXSTYLE) | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;
        SetWindowLongPtrW(popup, GWL_EXSTYLE, style);
        SetWindowLongPtrW(popup, GWLP_HWNDPARENT, owner.0 as isize);
        let corners = if rounded { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
        // Older Windows has square corners and refuses this.
        let _ = DwmSetWindowAttribute(
            popup,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corners).cast(),
            size_of_val(&corners) as u32,
        );
        let scale = GetDpiForWindow(owner) as f32 / 96.0 * zoom;
        let pixels = |value: f32| (value * scale).round() as i32;
        let mut point = POINT { x: pixels(anchor.0), y: pixels(anchor.1) };
        if !ClientToScreen(owner, &mut point).as_bool() {
            return;
        }
        let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST), &mut monitor).as_bool() {
            return;
        }
        let work = monitor.rcWork;
        // GPUI keeps an invisible resize frame around the client area, so the window is that much larger.
        let (mut outer, mut client, mut corner) = (RECT::default(), RECT::default(), POINT::default());
        if GetWindowRect(popup, &mut outer).is_err()
            || GetClientRect(popup, &mut client).is_err()
            || !ClientToScreen(popup, &mut corner).as_bool()
        {
            return;
        }
        let frame = (corner.x - outer.left, corner.y - outer.top);
        let extra = (outer.right - outer.left - client.right, outer.bottom - outer.top - client.bottom);
        let size = (pixels(size.0), pixels(size.1));
        let (x, y) = inside((point.x, point.y), size, (work.left, work.top, work.right, work.bottom));
        let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS;
        if let Err(error) = SetWindowPos(
            popup,
            Some(HWND_NOTOPMOST),
            x - frame.0,
            y - frame.1,
            size.0 + extra.0,
            size.1 + extra.1,
            flags,
        ) {
            log::warn!(target: "hyve", "popup not placed: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{inside, never_activate};
    use windows::{
        Win32::{
            Foundation::{LPARAM, WPARAM},
            UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, MA_NOACTIVATE, SendMessageW, WINDOW_EX_STYLE, WM_MOUSEACTIVATE,
                WS_POPUP,
            },
        },
        core::w,
    };

    #[test]
    fn a_press_does_not_activate_a_popup() {
        unsafe {
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                None,
                None,
            )
            .expect("a window");
            never_activate(window);
            let answer = SendMessageW(window, WM_MOUSEACTIVATE, Some(WPARAM(0)), Some(LPARAM(0)));
            let _ = DestroyWindow(window);
            assert_eq!(answer.0, MA_NOACTIVATE as isize);
        }
    }

    const SCREEN: (i32, i32, i32, i32) = (0, 0, 1000, 800);

    #[test]
    fn a_popup_stays_on_the_screen() {
        assert_eq!(inside((100, 100), (200, 300), SCREEN), (100, 100));
        assert_eq!(inside((950, 100), (200, 300), SCREEN), (792, 100));
        assert_eq!(inside((100, 700), (200, 300), SCREEN), (100, 400));
        assert_eq!(inside((100, 200), (200, 700), SCREEN), (100, 8));
    }
}
