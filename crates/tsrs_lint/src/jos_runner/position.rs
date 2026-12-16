//! Line and column positions as `ESLint` and editors show them.
//!
//! They are 1-based, the column counted in UTF-16 code units. A line starts after LF, U+2028, U+2029, or a CR not followed by LF (a CRLF pair breaks after its LF).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineColumn {
    pub line: u32,
    pub column: u32,
}

/// A converter for one file's text, from a UTF-8 byte offset to a line and column. Build it once per file.
pub struct Locator {
    /// For each byte offset (and the end), the UTF-16 index of the character holding that byte.
    index_at_byte: Vec<u32>,
    /// The UTF-16 index where each line starts.
    line_starts: Vec<u32>,
}

impl Locator {
    pub fn new(text: &str) -> Self {
        let mut index_at_byte = Vec::with_capacity(text.len() + 1);
        let mut line_starts = vec![0];
        let mut index = 0u32;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            index_at_byte.extend(std::iter::repeat_n(index, c.len_utf8()));
            index += c.len_utf16() as u32;
            let starts_line = matches!(c, '\n' | '\u{2028}' | '\u{2029}')
                || (c == '\r' && chars.peek() != Some(&'\n'));
            if starts_line {
                line_starts.push(index);
            }
        }
        index_at_byte.push(index);
        Self { index_at_byte, line_starts }
    }

    /// The line and column of a UTF-8 byte offset, clamped to the text.
    pub fn at_byte(&self, offset: u32) -> LineColumn {
        let clamped = (offset as usize).min(self.index_at_byte.len() - 1);
        self.at_index(self.index_at_byte[clamped])
    }

    /// The line and column of a UTF-16 index.
    pub fn at_index(&self, index: u32) -> LineColumn {
        let line = self.line_starts.partition_point(|&start| start <= index).max(1) - 1;
        LineColumn { line: line as u32 + 1, column: index - self.line_starts[line] + 1 }
    }
}
