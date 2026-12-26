//! Double click, start with Windows, and what the close button does.

use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, base::TestSupportExt, div, px,
};
use hyve_core::settings::DoubleClick;
use hyve_ui::{Tokens, widgets};

use super::field;
use crate::Hyve;

impl Hyve {
    pub(super) fn general_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let settings = self.app.settings().clone();
        let double_click = self.choices(
            "double-click",
            settings.double_click,
            &[("Preview", DoubleClick::Preview), ("Default app", DoubleClick::DefaultApp)],
            |this, value, _, cx| this.save(cx, |settings| settings.double_click = value),
            cx,
        );
        let login = self.switch(
            "open-at-login",
            "Open at login",
            settings.open_at_login,
            |this, value, _, cx| this.set_open_at_login(value, cx),
            cx,
        );
        let close = self.choices(
            "close-button",
            settings.close_to_tray,
            &[("Quit", false), ("Keep in tray", true)],
            |this, value, _, cx| this.save(cx, |settings| settings.close_to_tray = value),
            cx,
        );
        let copy = widgets::button("copy-pairing-code", "Copy pairing code", false, cx)
            .on_click(cx.listener(|this, _, _, cx| this.copy_pairing_code(false, cx)))
            .test_support();
        let renew = widgets::button("new-pairing-code", "New code", false, cx)
            .on_click(cx.listener(|this, _, _, cx| this.copy_pairing_code(true, cx)))
            .test_support();
        let pairing = div().flex().gap(px(8.0)).child(copy).child(renew);
        let status = self.api_status();
        div()
            .flex()
            .flex_col()
            .child(field("Double click opens", "Enter does the same.", double_click, &tokens))
            .child(field("Open at login", "Starts in the background when you sign in to Windows.", login, &tokens))
            .child(field("Close button", "In the tray, the browser extension can still save to Hyve.", close, &tokens))
            .child(field("Browser extension", "Paste the code into the extension's options.", pairing, &tokens))
            .child(div().py(px(6.0)).text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(status))
            .into_any_element()
    }
}
