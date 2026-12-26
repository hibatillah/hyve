//! Turns key presses into commands, using the keys chosen in Settings.

use gpui_kit::{Context, KeyDownEvent, Keystroke, Window};
use hyve_core::shortcuts::{Command, Place, command_for};
use hyve_layout::Direction;

use crate::Hyve;

/// The key as `hyve_core::shortcuts` writes it, such as `ctrl-shift-z`.
pub(crate) fn key_text(stroke: &Keystroke) -> String {
    let modifiers = &stroke.modifiers;
    let mut text = String::new();
    for (held, name) in [
        (modifiers.control, "ctrl-"),
        (modifiers.alt, "alt-"),
        (modifiers.platform, "win-"),
        (modifiers.shift, "shift-"),
    ] {
        if held {
            text.push_str(name);
        }
    }
    text.push_str(&stroke.key);
    text
}

/// Where a movement command goes: a direction, or the first or last item.
pub(crate) fn movement(command: Command) -> Option<(Option<Direction>, bool)> {
    Some(match command {
        Command::MoveLeft => (Some(Direction::Left), false),
        Command::MoveRight => (Some(Direction::Right), false),
        Command::MoveUp => (Some(Direction::Up), false),
        Command::MoveDown => (Some(Direction::Down), false),
        Command::MoveFirst => (None, false),
        Command::MoveLast => (None, true),
        _ => return None,
    })
}

impl Hyve {
    pub(crate) fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        // A modifier on its own is never a command.
        if matches!(stroke.key.as_str(), "control" | "shift" | "alt" | "platform" | "win" | "capslock") {
            return;
        }
        let key = key_text(stroke);
        if self.record_shortcut(&key, window, cx) {
            cx.stop_propagation();
            return;
        }
        let typing = !self.focus.is_focused(window);
        let overrides = self.app.settings().shortcuts.clone();
        if typing {
            if key == "escape" {
                if self.dialog.take().is_none() {
                    self.close_menu(cx);
                }
                window.focus(&self.focus, cx);
                cx.notify();
                cx.stop_propagation();
                return;
            }
            // Only shortcuts that could not be text work while a field has the cursor.
            let modified =
                stroke.modifiers.control || stroke.modifiers.alt || stroke.key.starts_with('f') && stroke.key.len() > 1;
            let command = command_for(&key, &[Place::Everywhere], &overrides)
                .filter(|command| modified && !matches!(command, Command::Undo | Command::Redo));
            if let Some(command) = command.filter(|_| self.dialog.is_none()) {
                self.run(command, window, cx);
                cx.stop_propagation();
            }
            return;
        }
        if self.dialog.is_some() {
            match key.as_str() {
                "escape" => {
                    self.dialog = None;
                    cx.notify();
                }
                "enter" => self.confirm_dialog(window, cx),
                _ => {}
            }
            cx.stop_propagation();
            return;
        }
        if self.settings_panel.is_some() {
            if key == "escape" || command_for(&key, &[Place::Everywhere], &overrides) == Some(Command::OpenSettings) {
                self.settings_panel = None;
                cx.notify();
                cx.stop_propagation();
            }
            return;
        }
        let places: &[Place] = if self.preview.is_some() {
            if self.preview_is_video() {
                &[Place::Video, Place::Preview, Place::Item, Place::Everywhere]
            } else {
                &[Place::Preview, Place::Item, Place::Everywhere]
            }
        } else {
            &[Place::Gallery, Place::Item, Place::Everywhere]
        };
        // Shift with an arrow, Home, or End extends the selection.
        let plain = key.strip_prefix("shift-").filter(|_| stroke.modifiers.shift);
        if let Some(command) = command_for(&key, places, &overrides) {
            self.run(command, window, cx);
            cx.stop_propagation();
        } else if self.preview.is_none()
            && let Some((direction, to_end)) =
                plain.and_then(|plain| command_for(plain, &[Place::Gallery], &overrides)).and_then(movement)
        {
            self.move_selection(direction, to_end, true, cx);
            cx.stop_propagation();
        }
    }
}
