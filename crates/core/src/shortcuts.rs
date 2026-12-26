//! Every keyboard action, listed once. Menus, tooltips, and the Shortcuts page read this list.
//! Keys are written as GPUI writes them, for example `ctrl-shift-z`.

use std::collections::BTreeMap;

/// Where a key works. Two actions may share a key only when their places never overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Everywhere,
    /// The gallery, not the preview.
    Gallery,
    /// Selected items, in the gallery and in the preview.
    Item,
    Preview,
    Video,
}

impl Place {
    pub fn overlaps(self, other: Place) -> bool {
        use Place::*;
        match (self, other) {
            (Everywhere, _) | (_, Everywhere) => true,
            (Gallery, Preview | Video) | (Preview | Video, Gallery) => false,
            _ => true,
        }
    }
}

macro_rules! commands {
    ($($command:ident => $id:literal, $section:literal, $label:literal, $key:literal, $place:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Command {
            $($command,)*
        }

        impl Command {
            pub const ALL: &'static [Command] = &[$(Command::$command,)*];

            /// Name under which a changed key is stored.
            pub fn id(self) -> &'static str {
                match self { $(Command::$command => $id,)* }
            }

            pub fn section(self) -> &'static str {
                match self { $(Command::$command => $section,)* }
            }

            pub fn label(self) -> &'static str {
                match self { $(Command::$command => $label,)* }
            }

            pub fn default_key(self) -> &'static str {
                match self { $(Command::$command => $key,)* }
            }

            pub fn place(self) -> Place {
                match self { $(Command::$command => Place::$place,)* }
            }
        }
    };
}

commands! {
    ViewGrid => "view.grid", "View", "Grid", "alt-1", Gallery;
    ViewMasonry => "view.masonry", "View", "Masonry", "alt-2", Gallery;
    ViewList => "view.list", "View", "List", "alt-3", Gallery;
    Larger => "view.larger", "View", "Bigger items", "ctrl-=", Gallery;
    Smaller => "view.smaller", "View", "Smaller items", "ctrl--", Gallery;
    DefaultSize => "view.default_size", "View", "Default size", "ctrl-0", Gallery;
    ViewMenu => "view.menu", "View", "Open the View menu", "alt-v", Gallery;
    LeftSidebar => "view.left_sidebar", "View", "Left sidebar", "ctrl-b", Everywhere;
    RightSidebar => "view.right_sidebar", "View", "Right sidebar", "ctrl-alt-b", Everywhere;
    BothSidebars => "view.both_sidebars", "View", "Both sidebars", "ctrl-shift-b", Everywhere;
    FullScreen => "view.full_screen", "View", "Full screen", "f11", Everywhere;
    GoInbox => "go.inbox", "Navigation", "Inbox", "ctrl-1", Everywhere;
    GoAll => "go.all", "Navigation", "All", "ctrl-2", Everywhere;
    GoFolders => "go.folders", "Navigation", "Folders", "ctrl-3", Everywhere;
    GoTrash => "go.trash", "Navigation", "Trash", "ctrl-4", Everywhere;
    Back => "go.back", "Navigation", "Back", "alt-left", Everywhere;
    Forward => "go.forward", "Navigation", "Forward", "alt-right", Everywhere;
    MoveLeft => "move.left", "Navigation", "Move left", "left", Gallery;
    MoveRight => "move.right", "Navigation", "Move right", "right", Gallery;
    MoveUp => "move.up", "Navigation", "Move up", "up", Gallery;
    MoveDown => "move.down", "Navigation", "Move down", "down", Gallery;
    MoveFirst => "move.first", "Navigation", "First item", "home", Gallery;
    MoveLast => "move.last", "Navigation", "Last item", "end", Gallery;
    Search => "find.search", "Search", "Search", "ctrl-f", Everywhere;
    OpenFilters => "find.filters", "Search", "Open filters", "ctrl-shift-f", Everywhere;
    ClearFilters => "find.clear", "Search", "Clear all filters", "ctrl-shift-x", Everywhere;
    SelectAll => "select.all", "Select", "Select all", "ctrl-a", Gallery;
    Cancel => "select.cancel", "Select", "Cancel or close", "escape", Everywhere;
    Preview => "item.preview", "Item", "Preview", "space", Item;
    Open => "item.open", "Item", "Open", "enter", Item;
    OpenWithDefaultApp => "item.open_default", "Item", "Open in default app", "ctrl-enter", Item;
    ShowInExplorer => "item.reveal", "Item", "Show in Explorer", "ctrl-shift-r", Item;
    Rename => "item.rename", "Item", "Rename", "f2", Item;
    AddTag => "item.tag", "Item", "Add tag", "t", Item;
    AddToFolder => "item.folder", "Item", "Add to folder", "f", Item;
    WriteNote => "item.note", "Item", "Write a note", "n", Item;
    Copy => "item.copy", "Item", "Copy", "ctrl-c", Item;
    Paste => "item.paste", "Item", "Paste", "ctrl-v", Gallery;
    CopyLink => "item.copy_link", "Item", "Copy link", "ctrl-shift-c", Item;
    RotateRight => "item.rotate_right", "Item", "Rotate right", "r", Item;
    RotateLeft => "item.rotate_left", "Item", "Rotate left", "shift-r", Item;
    FlipHorizontal => "item.flip_horizontal", "Item", "Flip horizontally", "h", Item;
    FlipVertical => "item.flip_vertical", "Item", "Flip vertically", "v", Item;
    Export => "item.export", "Item", "Export", "ctrl-e", Item;
    MoveToTrash => "item.trash", "Item", "Move to Trash", "delete", Item;
    PutBack => "item.put_back", "Item", "Put back", "ctrl-backspace", Item;
    DeleteForever => "item.delete_forever", "Item", "Delete forever (Trash only)", "shift-delete", Item;
    AddFiles => "create.files", "Create", "Add files", "ctrl-o", Everywhere;
    NewFolder => "create.folder", "Create", "New folder", "ctrl-shift-n", Everywhere;
    PreviousItem => "preview.previous", "Preview", "Previous item", "left", Preview;
    NextItem => "preview.next", "Preview", "Next item", "right", Preview;
    ZoomIn => "preview.zoom_in", "Preview", "Zoom in", "=", Preview;
    ZoomOut => "preview.zoom_out", "Preview", "Zoom out", "-", Preview;
    FitScreen => "preview.fit", "Preview", "Fit to screen", "0", Preview;
    ActualSize => "preview.actual_size", "Preview", "Actual size", "1", Preview;
    PlayPause => "video.play", "Video", "Play or pause", "k", Video;
    Mute => "video.mute", "Video", "Mute", "m", Video;
    SeekBack => "video.back", "Video", "Back 5 seconds", "j", Video;
    SeekForward => "video.forward", "Video", "Forward 5 seconds", "l", Video;
    Undo => "app.undo", "Application", "Undo", "ctrl-z", Everywhere;
    Redo => "app.redo", "Application", "Redo", "ctrl-shift-z", Everywhere;
    OpenSettings => "app.settings", "Application", "Settings", "ctrl-,", Everywhere;
    ShortcutList => "app.shortcuts", "Application", "Keyboard shortcuts", "ctrl-/", Everywhere;
    CloseWindow => "app.close", "Application", "Close window", "ctrl-w", Everywhere;
}

/// Changed keys by command id; an empty key means the command has none.
pub type Overrides = BTreeMap<String, String>;

impl Command {
    /// The key in effect, or `None` when the command has none.
    pub fn key(self, overrides: &Overrides) -> Option<&str> {
        match overrides.get(self.id()) {
            Some(key) => (!key.is_empty()).then_some(key.as_str()),
            None => Some(self.default_key()),
        }
    }
}

/// `+` and `=` are one physical key, so Shift does not matter for it.
pub fn normalize(key: &str) -> String {
    let mut key = key.to_ascii_lowercase();
    if let Some(rest) = key.strip_suffix('+') {
        key = format!("{rest}=");
    }
    if key.ends_with('=') { key.replace("shift-", "") } else { key }
}

/// The command a pressed key runs, given where the user is. Earlier places win.
pub fn command_for(key: &str, places: &[Place], overrides: &Overrides) -> Option<Command> {
    let pressed = normalize(key);
    places.iter().find_map(|place| {
        Command::ALL.iter().copied().find(|command| {
            command.place() == *place && command.key(overrides).is_some_and(|key| normalize(key) == pressed)
        })
    })
}

/// The other command that already uses `key` where `command` works.
pub fn conflict(command: Command, key: &str, overrides: &Overrides) -> Option<Command> {
    let wanted = normalize(key);
    Command::ALL.iter().copied().find(|other| {
        *other != command
            && other.place().overlaps(command.place())
            && other.key(overrides).is_some_and(|key| normalize(key) == wanted)
    })
}

/// "Ctrl+Shift+Z" for menus and the Shortcuts page.
pub fn display(key: &str) -> String {
    let (key, last_is_minus) = match key.strip_suffix("--") {
        Some(rest) => (rest, true),
        None if key == "-" => ("", true),
        None => (key, false),
    };
    let mut parts: Vec<String> = key
        .split('-')
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            "ctrl" => "Ctrl".into(),
            "alt" => "Alt".into(),
            "shift" => "Shift".into(),
            "win" | "platform" => "Win".into(),
            "escape" => "Esc".into(),
            "delete" => "Del".into(),
            "backspace" => "Backspace".into(),
            "left" => "←".into(),
            "right" => "→".into(),
            "up" => "↑".into(),
            "down" => "↓".into(),
            other => {
                let mut characters = other.chars();
                characters.next().map(|first| first.to_uppercase().chain(characters).collect()).unwrap_or_default()
            }
        })
        .collect();
    if last_is_minus {
        parts.push("-".into());
    }
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_keys_never_collide() {
        let overrides = Overrides::new();
        for command in Command::ALL {
            let key = command.default_key();
            assert_eq!(conflict(*command, key, &overrides), None, "{command:?} {key}");
        }
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = Command::ALL.iter().map(|command| command.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Command::ALL.len());
    }

    #[test]
    fn the_same_key_means_different_things_in_gallery_and_preview() {
        let overrides = Overrides::new();
        let gallery = [Place::Gallery, Place::Item, Place::Everywhere];
        let preview = [Place::Preview, Place::Item, Place::Everywhere];
        assert_eq!(command_for("left", &gallery, &overrides), Some(Command::MoveLeft));
        assert_eq!(command_for("left", &preview, &overrides), Some(Command::PreviousItem));
        assert_eq!(command_for("shift-=", &preview, &overrides), Some(Command::ZoomIn));
        assert_eq!(command_for("shift-+", &preview, &overrides), Some(Command::ZoomIn));
    }

    #[test]
    fn changed_keys_replace_defaults_and_report_the_clashing_action() {
        let mut overrides = Overrides::new();
        assert_eq!(conflict(Command::Rename, "delete", &overrides), Some(Command::MoveToTrash));
        overrides.insert(Command::MoveToTrash.id().into(), "ctrl-d".into());
        assert_eq!(conflict(Command::Rename, "delete", &overrides), None);
        assert_eq!(command_for("delete", &[Place::Item], &overrides), None);
        overrides.insert(Command::Rename.id().into(), String::new());
        assert_eq!(Command::Rename.key(&overrides), None);
    }

    #[test]
    fn keys_read_like_menus() {
        assert_eq!(display("ctrl-shift-z"), "Ctrl+Shift+Z");
        assert_eq!(display("ctrl--"), "Ctrl+-");
        assert_eq!(display("-"), "-");
        assert_eq!(display("ctrl-,"), "Ctrl+,");
        assert_eq!(display("f11"), "F11");
    }
}
