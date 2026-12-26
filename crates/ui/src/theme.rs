//! Colors and corners for both themes. Screens take every color from here.

use gpui_kit::{
    App, Global, Hsla, Pixels, Rgba, Window, WindowAppearance,
    component::{Theme, ThemeMode},
    px, rgb, rgba,
};
use hyve_core::settings::{Accent, Corners, ThemeChoice};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    pub translucent: bool,
    /// Fill of the two floating sidebars.
    pub sidebar: Rgba,
    /// Around the floating sidebars; always the same as `content`.
    pub gutter: Rgba,
    /// The gallery behind the items. Always solid so picture colors are not shifted.
    pub content: Rgba,
    /// Cards, inputs, and dialogs.
    pub surface: Rgba,
    pub surface_raised: Rgba,
    /// Menus and popovers. Nearly solid: GPUI cannot blur behind one element.
    pub popover: Rgba,
    /// Tint over the blur of a popup window.
    pub glass: Rgba,
    /// `muted` on that tint, stronger so it stays readable over any picture.
    pub glass_muted: Rgba,
    /// Toolbar buttons, chips, and short messages.
    pub floating: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub foreground: Rgba,
    pub muted: Rgba,
    pub hover: Rgba,
    pub selected: Rgba,
    pub primary: Rgba,
    pub primary_foreground: Rgba,
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub danger: Rgba,
    /// Behind the preview: black in both themes.
    pub scrim: Rgba,
    pub panel_radius: Pixels,
    pub control_radius: Pixels,
    pub tile_radius: Pixels,
    pub chip_radius: Pixels,
}

impl Global for Tokens {}

fn accent_value(accent: Accent, dark: bool) -> u32 {
    let (light, night) = match accent {
        Accent::Blue => (0x155dfc, 0x51a2ff),
        Accent::Violet => (0x7c3aed, 0x8b5cf6),
        Accent::Pink => (0xdb2777, 0xec4899),
        Accent::Red => (0xdc2626, 0xef4444),
        Accent::Orange => (0xc2410c, 0xf97316),
        Accent::Green => (0x15803d, 0x22c55e),
        Accent::Teal => (0x0f766e, 0x14b8a6),
        Accent::Gray => (0x52525b, 0xa1a1aa),
    };
    if dark { night } else { light }
}

fn faded(color: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..color }
}

/// Text on the accent color: white or near black, whichever reads better.
pub fn on_accent(accent: Rgba) -> Rgba {
    let white = rgb(0xffffff);
    if contrast(white, accent) >= 3.0 { white } else { rgb(0x09090b) }
}

/// WCAG contrast ratio of two solid colors.
pub fn contrast(first: Rgba, second: Rgba) -> f32 {
    fn luminance(color: Rgba) -> f32 {
        let linear = |value: f32| {
            if value <= 0.03928 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    }
    let (a, b) = (luminance(first), luminance(second));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `top` painted over the solid color `below`.
pub fn over(top: Rgba, below: Rgba) -> Rgba {
    let mix = |a: f32, b: f32| a * top.a + b * (1.0 - top.a);
    Rgba { r: mix(top.r, below.r), g: mix(top.g, below.g), b: mix(top.b, below.b), a: 1.0 }
}

impl Tokens {
    pub fn new(dark: bool, accent: Accent, corners: Corners, translucent: bool) -> Self {
        let accent = rgb(accent_value(accent, dark));
        // Radii of the Hibatillah design system: cards 14, controls 10, chips 6.
        let (panel, control, tile, chip) = match corners {
            Corners::Rounded => (14.0, 10.0, 10.0, 6.0),
            Corners::Subtle => (8.0, 6.0, 4.0, 4.0),
            Corners::Square => (0.0, 0.0, 0.0, 0.0),
        };
        let shared = Self {
            dark,
            translucent,
            accent,
            accent_soft: faded(accent, 0.16),
            panel_radius: px(panel),
            control_radius: px(control),
            tile_radius: px(tile),
            chip_radius: px(chip),
            sidebar: rgb(0xffffff),
            gutter: rgb(0xf5f5f5),
            content: rgb(0xf5f5f5),
            surface: rgb(0xffffff),
            surface_raised: rgb(0xfafafa),
            popover: rgba(0xfffffff7),
            glass: rgba(0xffffffb3),
            glass_muted: rgb(0x3f3f46),
            floating: rgba(0xffffffd9),
            border: rgb(0xe5e5e5),
            border_strong: rgb(0xd4d4d4),
            foreground: rgb(0x0a0a0a),
            // Neutral 600: the system's 500 falls under 4.5 to 1 on the content background.
            muted: rgb(0x525252),
            hover: rgba(0x0000000d),
            selected: rgba(0x00000017),
            primary: accent,
            primary_foreground: on_accent(accent),
            danger: rgb(0xe7000b),
            scrim: rgb(0x000000),
        };
        if dark {
            Self {
                sidebar: rgb(0x171717),
                gutter: rgb(0x010101),
                content: rgb(0x010101),
                surface: rgb(0x171717),
                surface_raised: rgb(0x262626),
                popover: rgba(0x171717f7),
                glass: rgba(0x171717b8),
                glass_muted: rgb(0xd4d4d8),
                floating: rgba(0x262626d9),
                border: rgb(0x2a2a2a),
                border_strong: rgb(0x404040),
                foreground: rgb(0xfafafa),
                muted: rgb(0xa1a1a1),
                hover: rgba(0xffffff12),
                selected: rgba(0xffffff21),
                danger: rgb(0xff6467),
                ..shared
            }
        } else {
            shared
        }
    }

    /// The tokens for content drawn on a popup window's blur.
    pub fn on_glass(self) -> Self {
        Self { popover: self.glass, muted: self.glass_muted, ..self }
    }

    pub fn get(cx: &App) -> Tokens {
        *cx.global::<Tokens>()
    }

    pub fn hsla(color: Rgba) -> Hsla {
        color.into()
    }

    /// Makes these tokens current and gives GPUI Kit's own widgets the same colors.
    pub fn apply(self, window: Option<&mut Window>, cx: &mut App) {
        cx.set_global(self);
        Theme::change(if self.dark { ThemeMode::Dark } else { ThemeMode::Light }, window, cx);
        let theme = Theme::global_mut(cx);
        theme.font_size = px(crate::size::TEXT);
        theme.font_family = crate::size::FONT.into();
        theme.radius = self.control_radius;
        theme.radius_lg = self.panel_radius;
        let colors = &mut theme.colors;
        colors.background = self.surface.into();
        colors.foreground = self.foreground.into();
        colors.border = self.border.into();
        colors.input = self.border.into();
        colors.popover = self.popover.into();
        colors.popover_foreground = self.foreground.into();
        colors.muted_foreground = self.muted.into();
        colors.primary = self.accent.into();
        colors.primary_foreground = on_accent(self.accent).into();
        colors.ring = faded(if self.dark { rgb(0x737373) } else { rgb(0xa1a1a1) }, 0.5).into();
        colors.caret = self.foreground.into();
        colors.selection = faded(self.accent, 0.35).into();
    }
}

pub fn is_dark(choice: ThemeChoice, system: WindowAppearance) -> bool {
    match choice {
        ThemeChoice::Light => false,
        ThemeChoice::Dark => true,
        ThemeChoice::System => matches!(system, WindowAppearance::Dark | WindowAppearance::VibrantDark),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_keeps_at_least_4_5_to_1_even_over_the_worst_wallpaper() {
        for dark in [false, true] {
            for translucent in [false, true] {
                let tokens = Tokens::new(dark, Accent::Blue, Corners::Rounded, translucent);
                // The least helpful thing that can be behind the window.
                let wallpaper = if dark { rgb(0xffffff) } else { rgb(0x000000) };
                let surfaces = [
                    over(tokens.sidebar, over(tokens.gutter, wallpaper)),
                    tokens.content,
                    tokens.surface,
                    over(tokens.popover, wallpaper),
                ];
                // A popup window can sit over a picture of any colour.
                let glass = over(tokens.glass, wallpaper);
                for text in [tokens.foreground, tokens.glass_muted] {
                    let ratio = contrast(text, glass);
                    assert!(ratio >= 4.5, "dark {dark}: {ratio} on glass");
                }
                for surface in surfaces {
                    for text in [tokens.foreground, tokens.muted] {
                        let ratio = contrast(text, surface);
                        assert!(ratio >= 4.5, "dark {dark} translucent {translucent}: {ratio} on {surface:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn base_colors_follow_the_plan() {
        let light = Tokens::new(false, Accent::Blue, Corners::Rounded, false);
        let dark = Tokens::new(true, Accent::Blue, Corners::Square, false);
        assert_eq!((light.sidebar, light.content), (rgb(0xffffff), rgb(0xf5f5f5)));
        assert_eq!((dark.sidebar, dark.content), (rgb(0x171717), rgb(0x010101)));
        assert_eq!(dark.tile_radius, px(0.0));
    }

    #[test]
    fn one_background_behind_sidebars_and_content_and_a_black_preview() {
        for (dark, translucent) in [(false, false), (false, true), (true, false), (true, true)] {
            let tokens = Tokens::new(dark, Accent::Blue, Corners::Rounded, translucent);
            assert_eq!(tokens.gutter, tokens.content);
            assert_eq!(tokens.scrim, rgb(0x000000));
        }
    }

    #[test]
    fn system_choice_follows_windows() {
        assert!(is_dark(ThemeChoice::System, WindowAppearance::Dark));
        assert!(!is_dark(ThemeChoice::Light, WindowAppearance::Dark));
    }
}
