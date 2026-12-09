//! The kit's icons: names a plugin gives (`icon = "cloud-sun"`), each a
//! glyph of the shell's icon font (Phosphor Light, whose names these are).
//! A look's icon font replaces their drawing, never their names.

/// Every icon a plugin may name, with its code point in Phosphor's font,
/// sorted by name.
pub const ICONS: &[(&str, char)] = &[
    ("arrow-left", '\u{e058}'),
    ("arrow-right", '\u{e06c}'),
    ("arrows-clockwise", '\u{e094}'),
    ("battery-full", '\u{e0c0}'),
    ("bell", '\u{e0ce}'),
    ("broadcast", '\u{e0f2}'),
    ("calculator", '\u{e538}'),
    ("calendar", '\u{e108}'),
    ("caret-down", '\u{e136}'),
    ("caret-right", '\u{e13a}'),
    ("cell-signal-full", '\u{e142}'),
    ("chart-bar", '\u{e150}'),
    ("chart-line", '\u{e154}'),
    ("check", '\u{e182}'),
    ("clipboard-text", '\u{e198}'),
    ("clock", '\u{e19a}'),
    ("cloud", '\u{e1aa}'),
    ("cloud-fog", '\u{e53c}'),
    ("cloud-lightning", '\u{e1b2}'),
    ("cloud-moon", '\u{e53e}'),
    ("cloud-rain", '\u{e1b4}'),
    ("cloud-snow", '\u{e1b8}'),
    ("cloud-sun", '\u{e540}'),
    ("code", '\u{e1bc}'),
    ("coffee", '\u{e1c2}'),
    ("columns", '\u{e546}'),
    ("compass", '\u{e1c8}'),
    ("copy", '\u{e1ca}'),
    ("cpu", '\u{e610}'),
    ("dots-three", '\u{e1fe}'),
    ("download", '\u{e20a}'),
    ("drop", '\u{e210}'),
    ("equals", '\u{e21c}'),
    ("eye", '\u{e220}'),
    ("file", '\u{e230}'),
    ("fire", '\u{e242}'),
    ("flag", '\u{e244}'),
    ("folder", '\u{e24a}'),
    ("gauge", '\u{e628}'),
    ("gear", '\u{e270}'),
    ("globe", '\u{e288}'),
    ("hard-drive", '\u{e29e}'),
    ("hash", '\u{e2a2}'),
    ("heart", '\u{e2a8}'),
    ("house", '\u{e2c2}'),
    ("info", '\u{e2ce}'),
    ("keyboard", '\u{e2d8}'),
    ("layout", '\u{e6d6}'),
    ("leaf", '\u{e2da}'),
    ("lightning", '\u{e2de}'),
    ("link", '\u{e2e2}'),
    ("list", '\u{e2f0}'),
    ("lock", '\u{e2fa}'),
    ("magnifying-glass", '\u{e30c}'),
    ("map-pin", '\u{e316}'),
    ("memory", '\u{e9c4}'),
    ("microphone", '\u{e326}'),
    ("minus", '\u{e32a}'),
    ("monitor", '\u{e32e}'),
    ("moon", '\u{e330}'),
    ("music-note", '\u{e33c}'),
    ("note", '\u{e348}'),
    ("pause", '\u{e39e}'),
    ("pencil", '\u{e3ae}'),
    ("percent", '\u{e3b6}'),
    ("play", '\u{e3d0}'),
    ("plug", '\u{e946}'),
    ("plus", '\u{e3d4}'),
    ("power", '\u{e3da}'),
    ("question", '\u{e3e8}'),
    ("rocket", '\u{e3fc}'),
    ("ruler", '\u{e6b8}'),
    ("scales", '\u{e750}'),
    ("sidebar", '\u{eab6}'),
    ("snowflake", '\u{e5aa}'),
    ("sparkle", '\u{e6a2}'),
    ("speaker-high", '\u{e44a}'),
    ("squares-four", '\u{e464}'),
    ("star", '\u{e46a}'),
    ("sun", '\u{e472}'),
    ("sun-horizon", '\u{e5b6}'),
    ("swap", '\u{e83c}'),
    ("terminal", '\u{e47e}'),
    ("thermometer", '\u{e5c6}'),
    ("timer", '\u{e492}'),
    ("translate", '\u{e4a2}'),
    ("trash", '\u{e4a6}'),
    ("umbrella", '\u{e684}'),
    ("upload", '\u{e4be}'),
    ("user", '\u{e4c2}'),
    ("warning", '\u{e4e0}'),
    ("wifi-high", '\u{e4ea}'),
    ("wind", '\u{e5d2}'),
    ("x", '\u{e4f6}'),
];

/// Whether `name` is one of the kit's icons.
pub fn known(name: &str) -> bool {
    glyph(name).is_some()
}

/// The glyph of an icon.
pub fn glyph(name: &str) -> Option<char> {
    ICONS.binary_search_by(|(n, _)| (*n).cmp(name)).ok().map(|i| ICONS[i].1)
}

/// The names, for a message that lists them.
pub fn names() -> String {
    ICONS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_icons_are_sorted_and_found() {
        assert!(super::ICONS.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(super::glyph("magnifying-glass"), Some('\u{e30c}'));
        assert!(!super::known("nope"));
    }
}
