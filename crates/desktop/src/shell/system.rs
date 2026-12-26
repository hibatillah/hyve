//! Where the window meets Windows: theme, translucency, tray, sign-in start, and closing.

use std::time::Duration;

use gpui_kit::{Context, Window};
use hyve_platform::{control, system};
use hyve_ui::{Tokens, theme};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::Hyve;

pub(crate) fn window_id(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

impl Hyve {
    /// Applies theme, accent, corners, translucency, and animation from Settings and Windows.
    pub(crate) fn refresh_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.app.settings().clone();
        let translucent = settings.translucent && system::transparency_enabled();
        let dark = theme::is_dark(settings.theme, window.appearance());
        Tokens::new(dark, settings.accent, settings.corners, translucent).apply(Some(window), cx);
        self.gallery.animate = settings.animation && system::animations_enabled();
        cx.notify();
    }

    /// Draws the window at the chosen interface size; also after it moves to a monitor with other scaling.
    pub(crate) fn keep_interface_size(&mut self, window: &Window) {
        let Some(id) = window_id(window) else { return };
        let wanted = hyve_platform::zoom::system_scale(id) * f32::from(self.app.settings().interface_size) / 100.0;
        if (window.scale_factor() - wanted).abs() <= 0.01 {
            self.scale_requested = None;
        } else if self.scale_requested != Some(wanted) {
            self.scale_requested = Some(wanted);
            hyve_platform::zoom::apply(id, wanted);
        }
    }

    /// Ctrl+W and the close button: stay in the tray or quit, as chosen in Settings.
    pub(crate) fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.should_close(window, cx) {
            window.remove_window();
            cx.quit();
        }
    }

    /// Returns false when the window only hides.
    pub(crate) fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.commit_fields(cx);
        if !self.app.settings().close_to_tray {
            return true;
        }
        let Some(id) = window_id(window) else { return true };
        self.preview = None;
        self.hover_video_stop();
        control::set_tray(true);
        system::set_window_visible(id, false);
        false
    }

    pub(crate) fn bring_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = window_id(window) {
            system::set_window_visible(id, true);
        }
        control::set_tray(false);
        window.activate_window();
        cx.notify();
    }

    /// Hides straight into the tray, for starting with Windows.
    pub(crate) fn start_hidden(&mut self, window: &mut Window) {
        match window_id(window).filter(|_| self.app.settings().close_to_tray) {
            Some(id) => {
                control::set_tray(true);
                system::set_window_visible(id, false);
            }
            None => window.minimize_window(),
        }
    }

    pub(crate) fn set_open_at_login(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let result = std::env::current_exe()
            .map_err(anyhow::Error::from)
            .and_then(|executable| system::set_open_at_login(&executable, enabled));
        match result {
            Ok(()) => self.save(cx, |settings| settings.open_at_login = enabled),
            Err(error) => self.failed(&error, cx),
        }
        cx.notify();
    }

    /// Refreshes the screen when the upload worker finishes something, and makes the daily backup.
    pub(crate) fn watch_sync(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut seen = 0;
            for second in 1u64.. {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| {
                    // Soon after start, then hourly; the app makes at most one a day.
                    if second % 3600 == 10
                        && let Err(error) = this.app.back_up_if_due()
                    {
                        log::warn!(target: "hyve", "backup: {error:#}");
                    }
                    let status = this.app.sync_status();
                    if status.rounds != seen {
                        seen = status.rounds;
                        this.gallery.thumbnails.retry_failed();
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
    }
}
