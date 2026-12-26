//! Hyve's own icons and font, with GPUI Kit's icons behind them.

use std::borrow::Cow;

use gpui_kit::{App, AssetSource, SharedString};

macro_rules! own {
    ($($name:literal),*) => {
        &[$((concat!("icons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg")) as &[u8])),*]
    };
}

/// Filled, softly shaded icons that replace the outline ones of the same name.
const ICONS: &[(&str, &[u8])] =
    own!("calendar", "clock", "folder", "folder-open", "images", "inbox", "list-filter", "settings", "tag", "trash");

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        match ICONS.iter().find(|(name, _)| *name == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(*bytes))),
            None => gpui_kit::assets::AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        gpui_kit::assets::AllAssets.list(path)
    }
}

/// Makes the embedded Geist weights available under `size::FONT`.
pub fn load_fonts(cx: &App) {
    let fonts = [
        &include_bytes!("../assets/fonts/Geist-Regular.ttf")[..],
        include_bytes!("../assets/fonts/Geist-Medium.ttf"),
        include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts.map(Cow::Borrowed).to_vec()) {
        log::warn!(target: "hyve", "the font did not load: {error:#}");
    }
}
