//! Names that are safe as Windows file names.

use std::path::Path;

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Longest name kept, in characters.
const MAXIMUM_LENGTH: usize = 120;

pub fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => ' ',
            character if character.is_control() => ' ',
            character => character,
        })
        .take(MAXIMUM_LENGTH)
        .collect();
    let joined = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = joined.trim_end_matches('.').trim();
    if trimmed.is_empty() {
        return "Untitled".into();
    }
    if RESERVED.iter().any(|reserved| trimmed.eq_ignore_ascii_case(reserved)) {
        return format!("{trimmed}_");
    }
    trimmed.to_string()
}

/// The item name taken from a dropped file.
pub fn name_from_path(path: &Path) -> String {
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().trim();
    if stem.is_empty() { "Untitled".into() } else { stem.to_string() }
}

/// `name.ext`, then `name (2).ext`, until `is_taken` says the candidate is free.
pub fn unique_file_name(name: &str, extension: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let base = sanitize(name);
    let mut candidate = format!("{base}.{extension}");
    let mut number = 2;
    while is_taken(&candidate) {
        candidate = format!("{base} ({number}).{extension}");
        number += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_characters_and_reserved_names_are_replaced() {
        assert_eq!(sanitize("a<b>:c?"), "a b c");
        assert_eq!(sanitize("con"), "con_");
        assert_eq!(sanitize("  ... "), "Untitled");
        assert_eq!(sanitize(&"x".repeat(300)).len(), MAXIMUM_LENGTH);
    }

    #[test]
    fn taken_names_get_a_number() {
        let name = unique_file_name("photo", "png", |candidate| candidate == "photo.png");
        assert_eq!(name, "photo (2).png");
    }

    #[test]
    fn name_comes_from_the_file_stem() {
        assert_eq!(name_from_path(Path::new("C:/a/Poster v2.final.png")), "Poster v2.final");
    }
}
