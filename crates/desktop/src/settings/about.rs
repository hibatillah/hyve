//! Version, updates, and licenses.

use gpui_kit::{
    AppContext as _, Context, ParentElement, StatefulInteractiveElement, Styled, base::TestSupportExt, div, px,
};
use hyve_app::{LATEST_RELEASE, Update, check_for_update};
use hyve_ui::{Tokens, widgets};

use super::{Row, Section};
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

    pub(super) fn about_page(&mut self, cx: &mut Context<Self>) -> Vec<Section> {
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
        let small = |text: String| div().text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(text);
        let mut updates = vec![
            Row::new("Version", div().flex_none().child(env!("CARGO_PKG_VERSION"))),
            Row::new("Updates", div().flex().gap(px(8.0)).child(check).child(releases)),
        ];
        updates.extend(answer.map(|answer| Row::content(small(answer))));
        let credits = "© Hibatillah Hasanin. Built with GPUI and GPUI Kit (Apache-2.0), Lucide icons (ISC).";
        vec![
            Section::new("Hyve", updates),
            Section::new("Help", vec![Row::new("Logs", logs).detail("For reporting a problem.")]),
            Section::new("Credits", vec![Row::content(small(credits.to_string())).keywords("license")]),
        ]
    }
}
