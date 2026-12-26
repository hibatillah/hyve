//! Version, updates, and licenses.

use gpui_kit::{
    AnyElement, AppContext as _, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    base::TestSupportExt, div, prelude::FluentBuilder, px,
};
use hyve_app::{LATEST_RELEASE, Update, check_for_update};
use hyve_ui::{Tokens, widgets};

use super::field;
use crate::Hyve;

const RELEASES: &str = "https://github.com/hibatillah/hyve/releases";

impl Hyve {
    fn check_updates(&mut self, cx: &mut Context<Self>) {
        self.show_update("Checking…".into(), cx);
        let check = cx.background_spawn(async { check_for_update(LATEST_RELEASE, env!("CARGO_PKG_VERSION")) });
        cx.spawn(async move |this, cx| {
            let answer = match check.await {
                Ok(Update::Newer(version)) => format!("Version {version} is available."),
                Ok(Update::UpToDate) => "This is the newest version.".to_string(),
                Ok(Update::NonePublished) => "No release is published yet.".to_string(),
                Err(error) => format!("{error:#}"),
            };
            let _ = this.update(cx, |this, cx| this.show_update(answer, cx));
        })
        .detach();
    }

    fn show_update(&mut self, answer: String, cx: &mut Context<Self>) {
        if let Some(panel) = &mut self.settings_panel {
            panel.update = Some(answer);
            cx.notify();
        }
    }

    pub(super) fn about_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let answer = self.settings_panel.as_ref().and_then(|panel| panel.update.clone());
        let check = widgets::button("check-updates", "Check for updates", false, cx)
            .on_click(cx.listener(|this, _, _, cx| this.check_updates(cx)))
            .test_support();
        let releases = widgets::button("open-releases", "Releases page", false, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                if let Err(error) = hyve_platform::shell::open_link(RELEASES) {
                    this.failed(&error, cx);
                }
            }))
            .test_support();
        let logs = widgets::button("open-logs", "Open logs", false, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                if let Err(error) = hyve_platform::shell::open_file(&this.app.paths().logs()) {
                    this.failed(&error, cx);
                }
            }))
            .test_support();
        div()
            .flex()
            .flex_col()
            .child(field("Version", "", div().flex_none().child(env!("CARGO_PKG_VERSION")), &tokens))
            .child(field("Updates", "", div().flex().gap(px(8.0)).child(check).child(releases), &tokens))
            .when_some(answer, |page, answer| {
                page.child(
                    div().py(px(6.0)).text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(answer),
                )
            })
            .child(field("Logs", "For reporting a problem.", logs, &tokens))
            .child(
                div()
                    .pt(px(12.0))
                    .text_size(px(hyve_ui::size::TEXT_SMALL))
                    .text_color(tokens.muted)
                    .child("© Hibatillah Hasanin. Built with GPUI and GPUI Kit (Apache-2.0), Lucide icons (ISC)."),
            )
            .into_any_element()
    }
}
