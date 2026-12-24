//! The characters that print as nothing: which they are, and what each is called.
//!
//! G3 asks about them in a change and R6 in the tree, so the reading is here and
//! neither rule imports the other.

/// The character git takes a file for binary over.
pub const NUL: char = '\u{0}';

/// A control character other than the three every text file is made of.
#[must_use]
pub fn is_unprintable(character: char) -> bool {
    character.is_ascii_control() && !matches!(character, '\t' | '\n' | '\r')
}

/// A control character the way a finding writes it: its code point and its name.
#[must_use]
pub fn point(character: char) -> String {
    format!("U+{:04X} ({})", u32::from(character), name(character))
}

/// What a control character is called, in the words of the Unicode standard.
fn name(character: char) -> &'static str {
    match u32::from(character) {
        0x00 => "null",
        0x01 => "start of heading",
        0x02 => "start of text",
        0x03 => "end of text",
        0x04 => "end of transmission",
        0x05 => "enquiry",
        0x06 => "acknowledge",
        0x07 => "bell",
        0x08 => "backspace",
        0x0b => "line tabulation",
        0x0c => "form feed",
        0x0e => "shift out",
        0x0f => "shift in",
        0x10 => "data link escape",
        0x11 => "device control one",
        0x12 => "device control two",
        0x13 => "device control three",
        0x14 => "device control four",
        0x15 => "negative acknowledge",
        0x16 => "synchronous idle",
        0x17 => "end of transmission block",
        0x18 => "cancel",
        0x19 => "end of medium",
        0x1a => "substitute",
        0x1b => "escape",
        0x1c => "file separator",
        0x1d => "group separator",
        0x1e => "record separator",
        0x1f => "unit separator",
        0x7f => "delete",
        _ => "control character",
    }
}
