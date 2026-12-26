//! Menus and popovers in their own small windows, so Windows can blur what is behind them.
//! GPUI cannot blur behind an element inside a window.

use std::time::Instant;

use gpui_kit::{
    AnyWindowHandle, App as Gpui, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Point,
    Render, Styled, Subscription, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, div, point, px, size,
};
use hyve_platform::popup;
use hyve_ui::Tokens;

use crate::{Hyve, shell::system::window_id};

/// Which popup is wanted; a new opening time or place means a new window.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Popup {
    Menu(Point<Pixels>, Instant),
    View(Point<Pixels>),
}

impl Popup {
    fn anchor(self) -> Point<Pixels> {
        match self {
            Popup::Menu(position, _) | Popup::View(position) => position,
        }
    }
}

#[derive(Default)]
pub(crate) struct Glass {
    /// False where a second window cannot be used, as in headless tests.
    pub allowed: bool,
    main: Option<AnyWindowHandle>,
    wanted: Option<Popup>,
    window: Option<AnyWindowHandle>,
}

struct GlassView {
    hyve: WeakEntity<Hyve>,
    popup: Popup,
    owner: isize,
    placed: Option<gpui_kit::Size<Pixels>>,
    /// The interface size of the main window.
    zoom: f32,
    _observed: Subscription,
}

impl GlassView {
    /// Sizes the window to its content and shows it beside the main window.
    fn place(&mut self, content: gpui_kit::Size<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.placed == Some(content) {
            return;
        }
        self.placed = Some(content);
        let (Some(id), anchor) = (window_id(window), self.popup.anchor()) else { return };
        let rounded = Tokens::get(cx).panel_radius > px(0.0);
        popup::show(
            id,
            self.owner,
            (f32::from(anchor.x), f32::from(anchor.y)),
            (f32::from(content.width), f32::from(content.height)),
            rounded,
            self.zoom,
        );
    }
}

impl Render for GlassView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Not before the popup has its scale: its content would be measured at the wrong size.
        if let Some(id) = window_id(window) {
            let wanted = hyve_platform::zoom::system_scale(id) * self.zoom;
            if (window.scale_factor() - wanted).abs() > 0.01 {
                hyve_platform::zoom::apply(id, wanted);
                self.placed = None;
                return div().into_any_element();
            }
        }
        let tokens = Tokens::get(cx);
        let kind = self.popup;
        let content = self.hyve.update(cx, |hyve, cx| match kind {
            Popup::Menu(..) => hyve.menu_panel(true, window, cx),
            Popup::View(_) => hyve.view_panel(true, window, cx),
        });
        let view = cx.entity();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .font_family(hyve_ui::size::FONT)
            .text_size(px(hyve_ui::size::TEXT))
            .text_color(tokens.foreground)
            .bg(tokens.glass)
            .child(
                div()
                    .flex_none()
                    .on_children_prepainted(move |children, window, cx| {
                        if let Some(bounds) = children.first() {
                            let size = bounds.size;
                            view.update(cx, |view, cx| view.place(size, window, cx));
                        }
                    })
                    .children(content.ok().flatten()),
            )
            .into_any_element()
    }
}

impl Hyve {
    pub(crate) fn allow_glass(&mut self) {
        // The test driver sees one window, so it draws popups inside it unless asked not to.
        #[cfg(feature = "driver")]
        let allowed = std::env::var_os("HYVE_GLASS").is_some() || std::env::var_os("GPUI_KIT_DRIVER").is_none();
        #[cfg(not(feature = "driver"))]
        let allowed = true;
        self.glass.allowed = allowed;
    }

    /// True while menus and popovers belong in their own windows.
    pub(crate) fn glass_on(&self, cx: &Gpui) -> bool {
        self.glass.allowed && Tokens::get(cx).translucent
    }

    /// Opens or closes the popup window to match what is open. Called on every draw.
    pub(crate) fn sync_glass(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self
            .glass_on(cx)
            .then(|| {
                let menu = self.menu.as_ref().map(|menu| Popup::Menu(menu.position, menu.opened));
                menu.or_else(|| self.view_menu.as_ref().map(|menu| Popup::View(menu.position)))
            })
            .flatten();
        if wanted == self.glass.wanted {
            return;
        }
        self.glass.wanted = wanted;
        self.glass.main = Some(window.window_handle());
        let owner = window_id(window);
        let hyve = cx.entity();
        cx.defer(move |cx| open(hyve, wanted, owner, cx));
    }

    /// Runs `action` with the main window, also when the click came from a popup window.
    pub(crate) fn in_main(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        match self.glass.main.filter(|main| *main != window.window_handle()) {
            Some(main) => {
                let hyve = cx.entity();
                cx.defer(move |cx| {
                    let _ = main.update(cx, |_, window, cx| hyve.update(cx, |hyve, cx| action(hyve, window, cx)));
                });
            }
            None => action(self, window, cx),
        }
    }

    /// Closes whatever popup is open, for a click or a focus change outside it.
    pub(crate) fn dismiss_popups(&mut self, cx: &mut Context<Self>) {
        let view_closed = self.view_menu.take().is_some();
        if self.close_menu(cx) || view_closed {
            cx.notify();
        }
    }
}

/// Replaces the popup window with one for `wanted`, or only removes it.
fn open(hyve: Entity<Hyve>, wanted: Option<Popup>, owner: Option<isize>, cx: &mut Gpui) {
    if let Some(old) = hyve.update(cx, |hyve, _| hyve.glass.window.take()) {
        let _ = old.update(cx, |_, window, _| window.remove_window());
    }
    let (Some(popup), Some(owner)) = (wanted, owner) else { return };
    // Off screen until the content is measured, then `popup::show` moves it.
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(-20000.0), px(-20000.0)),
            size: size(px(360.0), px(720.0)),
        })),
        titlebar: None,
        kind: WindowKind::PopUp,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Blurred,
        ..Default::default()
    };
    let opened = cx.open_window(options, {
        let hyve = hyve.clone();
        move |_, cx| {
            cx.new(|cx| GlassView {
                hyve: hyve.downgrade(),
                popup,
                owner,
                placed: None,
                zoom: f32::from(hyve.read(cx).app.settings().interface_size) / 100.0,
                _observed: cx.observe(&hyve, |_, _, cx| cx.notify()),
            })
        }
    });
    cx.spawn(async move |cx| {
        let window = match opened.await {
            Ok(window) => AnyWindowHandle::from(window),
            Err(error) => {
                log::warn!(target: "hyve", "popup window did not open: {error:#}");
                return;
            }
        };
        cx.update(|cx| {
            // Something else may have opened or closed while this one was being made.
            let current = hyve.update(cx, |hyve, _| {
                let current = hyve.glass.wanted == wanted;
                if current {
                    hyve.glass.window = Some(window);
                }
                current
            });
            if !current {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            }
        });
    })
    .detach();
}
