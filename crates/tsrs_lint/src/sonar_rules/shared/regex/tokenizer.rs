//! String literal tokenizer for mapping regex offsets back to JS string literal source positions,
//! ported from `internal/sonar/regex/tokenizer.go`.

use super::regexpp::{
    MAX_CODE_POINT, combine_surrogate_pair, from_utf16, is_lead_surrogate, is_trail_surrogate,
    to_utf16,
};

/// One token of an unquoted string literal with its UTF-16 `[start, end)` range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringLiteralToken {
    pub value: String,
    pub range: [usize; 2],
}

const UNICODE_ESCAPE_LENGTH: usize = 4;
const HEX_ESCAPE_LENGTH: usize = 2;

/// Tokenizes the raw text of a string literal (without enclosing quotes).
pub fn tokenize_string(str_raw: &str) -> Vec<StringLiteralToken> {
    let s = to_utf16(str_raw);
    let mut tokens = Vec::new();
    let mut pos: usize = 0;

    while pos < s.len() {
        let start = pos;
        let c = next_cp(&s, &mut pos);
        if c == i32::from(b'\\') {
            let value = read_escape(&s, &mut pos);
            if !value.is_empty() {
                tokens.push(StringLiteralToken { value, range: [start, pos] });
            }
        } else if c == i32::from(b'/') {
            let forward_slash =
                StringLiteralToken { value: from_code_point(c), range: [start, pos] };
            tokens.push(forward_slash.clone());
            tokens.push(forward_slash);
        } else {
            tokens.push(StringLiteralToken { value: from_code_point(c), range: [start, pos] });
        }
    }
    tokens
}

fn next_cp(s: &[u16], pos: &mut usize) -> i32 {
    let c = code_point_at(s, *pos);
    *pos = inc(*pos, c);
    c
}

fn read_unicode(s: &[u16], pos: &mut usize) -> i32 {
    let u = if *pos < s.len() && s[*pos] == u16::from(b'{') {
        *pos += 1;
        let close_index = index_of_code_unit(s, u16::from(b'}'), *pos);
        if let Some(ci) = close_index {
            let sub = substring(s, *pos, ci);
            *pos = ci + 1;
            sub
        } else {
            // Mirror JS: indexOf returns -1, substring(pos, -1) => substring(0, pos), pos = 0.
            let sub = substring(s, 0, *pos);
            *pos = 0;
            sub
        }
    } else {
        let sub = substring(s, *pos, *pos + UNICODE_ESCAPE_LENGTH);
        *pos += UNICODE_ESCAPE_LENGTH;
        sub
    };
    parse_int_prefix(&u, 16)
}

fn read_hex(s: &[u16], pos: &mut usize) -> i32 {
    let x = parse_int_prefix(&substring(s, *pos, *pos + HEX_ESCAPE_LENGTH), 16);
    *pos += HEX_ESCAPE_LENGTH;
    x
}

fn read_octal(s: &[u16], pos: &mut usize, first_digit: i32) -> String {
    let mut octal = String::new();
    if let Some(ch) = char::from_u32(first_digit as u32) {
        octal.push(ch);
    }
    let mut i = *pos;
    while is_octal_digit_cp(code_point_at(s, i)) && i - *pos < 2 {
        octal.push_str(&substring(s, i, i + 1));
        i += 1;
    }
    let res = parse_int_prefix(&octal, 8);
    *pos = i;
    from_code_point(res)
}

fn read_escape(s: &[u16], pos: &mut usize) -> String {
    let c = next_cp(s, pos);
    match c {
        0x6e /* 'n' */ => "\n".to_owned(),
        0x72 /* 'r' */ => "\r".to_owned(),
        0x74 /* 't' */ => "\t".to_owned(),
        0x62 /* 'b' */ => "\x08".to_owned(),
        0x76 /* 'v' */ => "\x0b".to_owned(),
        0x66 /* 'f' */ => "\x0c".to_owned(),
        0x5c /* '\\' */ => "\\".to_owned(),
        0x0d /* '\r' */ => {
            if code_point_at(s, *pos) == i32::from(b'\n') {
                *pos += 1;
            }
            String::new()
        }
        0x0a /* '\n' */ => String::new(),
        0x75 /* 'u' */ => from_code_point(read_unicode(s, pos)),
        0x78 /* 'x' */ => from_code_point(read_hex(s, pos)),
        _ => {
            if is_octal_digit_cp(c) {
                read_octal(s, pos, c)
            } else {
                from_code_point(c)
            }
        }
    }
}

fn inc(pos: usize, c: i32) -> usize {
    if c >= 0x10000 { pos + 2 } else { pos + 1 }
}

fn is_octal_digit_cp(c: i32) -> bool {
    c != -1 && (i32::from(b'0')..=i32::from(b'7')).contains(&c)
}

fn code_point_at(s: &[u16], i: usize) -> i32 {
    if i >= s.len() {
        return -1;
    }
    let c = i32::from(s[i]);
    if is_lead_surrogate(c) && i + 1 < s.len() && is_trail_surrogate(i32::from(s[i + 1])) {
        return combine_surrogate_pair(c, i32::from(s[i + 1]));
    }
    c
}

fn substring(s: &[u16], start: usize, end: usize) -> String {
    let a = start.min(s.len());
    let b = end.min(s.len());
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    from_utf16(&s[lo..hi])
}

fn index_of_code_unit(s: &[u16], c: u16, from: usize) -> Option<usize> {
    if from >= s.len() {
        return None;
    }
    s[from..].iter().position(|&x| x == c).map(|i| from + i)
}

fn parse_int_prefix(s: &str, radix: u32) -> i32 {
    let trimmed = s.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let bytes = trimmed.as_bytes();
    let mut end = 0usize;
    while end < bytes.len() {
        let c = bytes[end];
        let d = match c {
            b'0'..=b'9' => u32::from(c - b'0'),
            b'a'..=b'z' => u32::from(c - b'a') + 10,
            b'A'..=b'Z' => u32::from(c - b'A') + 10,
            _ => radix,
        };
        if d >= radix {
            break;
        }
        end += 1;
    }
    if end == 0 {
        return -1;
    }
    match i64::from_str_radix(&trimmed[..end], radix) {
        Ok(n) if n <= i64::from(MAX_CODE_POINT) => n as i32,
        _ => MAX_CODE_POINT + 1,
    }
}

fn from_code_point(c: i32) -> String {
    if !(0..=MAX_CODE_POINT).contains(&c) {
        return "\u{FFFD}".to_owned();
    }
    if (0xd800..=0xdfff).contains(&c) {
        return from_utf16(&[c as u16]);
    }
    char::from_u32(c as u32).map_or_else(|| "\u{FFFD}".to_owned(), |ch| ch.to_string())
}
