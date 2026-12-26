//! Every duration in one place. Item moves use the spring in `hyve-layout`.

use std::time::Duration;

/// Hover highlights.
pub const HOVER: Duration = Duration::from_millis(120);
/// A sidebar sliding in or out.
pub const PANEL: Duration = Duration::from_millis(240);
/// Menus, dialogs, and the toast.
pub const MENU: Duration = Duration::from_millis(200);
/// The preview growing from its tile, and shrinking back.
pub const PREVIEW: Duration = Duration::from_millis(260);
/// The dragged stack shrinking from the item and flying back after a cancel.
pub const DRAG: Duration = Duration::from_millis(220);
/// How long a closed folder is hovered during a drag before it opens.
pub const SPRING_OPEN: Duration = Duration::from_millis(600);
/// How long the pointer rests on a video before it starts playing.
pub const HOVER_PLAY: Duration = Duration::from_millis(180);
/// How long the toast stays.
pub const TOAST: Duration = Duration::from_millis(5000);

/// Fast start, soft landing.
pub fn ease_out(progress: f32) -> f32 {
    let remaining = 1.0 - progress.clamp(0.0, 1.0);
    1.0 - remaining * remaining * remaining
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_starts_at_zero_and_ends_at_one() {
        assert_eq!(ease_out(-1.0), 0.0);
        assert_eq!(ease_out(2.0), 1.0);
        assert!(ease_out(0.5) > 0.5);
    }
}
