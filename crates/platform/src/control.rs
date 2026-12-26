//! One running Hyve: a second start wakes the first. The same hidden window carries the tray icon.

use std::sync::{
    OnceLock,
    atomic::{AtomicIsize, Ordering},
    mpsc::{self, Receiver, Sender},
};

use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{
            Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};

use crate::wide;

const SHOW: u32 = WM_APP + 1;
const TRAY: u32 = WM_APP + 2;
const SET_TRAY: u32 = WM_APP + 3;
const COMMAND_OPEN: usize = 1;
const COMMAND_QUIT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Bring the window back: the tray icon was used or Hyve was started again.
    Show,
    Quit,
}

static SIGNALS: OnceLock<Sender<Signal>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub struct Control {
    pub signals: Receiver<Signal>,
}

/// Becomes the running instance, or wakes the one already running and returns `None`.
/// `name` separates instances that use different data folders.
pub fn claim(name: &str) -> Result<Option<Control>> {
    let class = wide(&format!("HyveControl-{name}"));
    unsafe {
        // The handle stays open until the process ends, which is what holds the name.
        CreateMutexW(None, false, PCWSTR(class.as_ptr())).context("cannot create the instance lock")?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(window) = FindWindowW(PCWSTR(class.as_ptr()), None) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(window), SHOW, WPARAM(0), LPARAM(0));
            }
            return Ok(None);
        }
    }
    let (sender, receiver) = mpsc::channel();
    let _ = SIGNALS.set(sender);
    let (ready, started) = mpsc::channel();
    std::thread::Builder::new().name("hyve-control".into()).spawn(move || run(class, ready))?;
    started.recv().context("the control window did not start")??;
    Ok(Some(Control { signals: receiver }))
}

/// Shows or removes the notification area icon.
pub fn set_tray(visible: bool) {
    let window = WINDOW.load(Ordering::Acquire);
    if window != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(window as *mut _)), SET_TRAY, WPARAM(visible as usize), LPARAM(0));
        }
    }
}

fn run(class: Vec<u16>, ready: Sender<Result<()>>) {
    let window = unsafe {
        let instance = GetModuleHandleW(None).map(|module| module.into()).unwrap_or_default();
        let definition = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&definition);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class.as_ptr()),
            w!("Hyve control"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    };
    match window {
        Ok(window) => {
            WINDOW.store(window.0 as isize, Ordering::Release);
            let _ = ready.send(Ok(()));
        }
        Err(error) => {
            let _ = ready.send(Err(error.into()));
            return;
        }
    }
    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn send(signal: Signal) {
    if let Some(sender) = SIGNALS.get() {
        let _ = sender.send(signal);
    }
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    data.szTip[..4].copy_from_slice(&[72, 121, 118, 101]);
    data.hIcon = unsafe {
        // Resource 1 is the icon built into hyve.exe; the plain one stands in elsewhere.
        GetModuleHandleW(None)
            .ok()
            .and_then(|module| LoadIconW(Some(module.into()), PCWSTR(std::ptr::without_provenance(1))).ok())
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default()
    };
    data
}

unsafe fn show_menu(window: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, COMMAND_OPEN, w!("Open Hyve"));
        let _ = AppendMenuW(menu, MF_STRING, COMMAND_QUIT, w!("Quit"));
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        // Without this the menu would not close when clicking elsewhere.
        let _ = SetForegroundWindow(window);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, point.x, point.y, None, window, None);
        let _ = DestroyMenu(menu);
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    unsafe {
        match message {
            SHOW => send(Signal::Show),
            SET_TRAY => {
                let data = icon_data(window);
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
                if first.0 != 0 {
                    let _ = Shell_NotifyIconW(NIM_ADD, &data);
                }
            }
            TRAY => match second.0 as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => send(Signal::Show),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(window),
                _ => {}
            },
            WM_COMMAND => match first.0 & 0xFFFF {
                COMMAND_OPEN => send(Signal::Show),
                COMMAND_QUIT => send(Signal::Quit),
                _ => {}
            },
            _ => return DefWindowProcW(window, message, first, second),
        }
    }
    LRESULT(0)
}
