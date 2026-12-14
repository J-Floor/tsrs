//! UTF-16 / UTF-8 offset helpers ported from `internal/sonar/offsets.go`.

/// JS `s.length`: count of UTF-16 code units.
pub fn utf16_length(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Converts a JS (UTF-16) index into `s` to a UTF-8 byte offset.
/// An index falling inside a surrogate pair maps to the start of that scalar;
/// an index past the end maps to `s.len()`.
pub fn utf16_index_to_byte_offset(s: &str, utf16_index: usize) -> usize {
    let mut units = 0usize;
    for (byte_offset, ch) in s.char_indices() {
        if units >= utf16_index {
            return byte_offset;
        }
        units += ch.len_utf16();
        if units > utf16_index {
            return byte_offset;
        }
    }
    s.len()
}

/// Converts a UTF-8 byte offset into `s` to a JS (UTF-16) index.
pub fn byte_offset_to_utf16_index(s: &str, byte_offset: usize) -> usize {
    let clamped = byte_offset.min(s.len());
    let mut units = 0usize;
    for (idx, ch) in s.char_indices() {
        if idx >= clamped {
            break;
        }
        units += ch.len_utf16();
    }
    units
}
