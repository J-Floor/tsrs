//! Destination URL normalization for `links-identical-texts-different-targets` (S1101),
//! ported from `internal/rules/links_identical_texts_different_targets/destination.go`.
//!
//! Implements the subset of the WHATWG basic URL parser needed to match JS `new URL(href, base)`
//! for `protocol`, `host`, `pathname`, `search`, and `hash` (credentials are parsed and dropped;
//! non-ASCII hosts are lowercased without IDNA/Punycode, matching the Go reference).

use std::fmt::Write as _;

/// Two placeholder bases differing only in host: an `href` that carries its own scheme or authority
/// resolves to the same host against both, while a relative one inherits each base's own host.
const DUMMY_BASE_A: &str = "https://sonarjs-placeholder-a.invalid/";
const DUMMY_BASE_B: &str = "https://sonarjs-placeholder-b.invalid/";

const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

/// `ROUTING_FRAGMENT_PATTERN = /^#[!/]/`.
fn is_routing_fragment(hash: &str) -> bool {
    hash.starts_with("#!") || hash.starts_with("#/")
}

/// Normalizes an `href` destination for comparison across sibling links.
pub fn normalize_destination(href: &str) -> String {
    let (Some(url), Some(other_url)) = (parse_url(href, DUMMY_BASE_A), parse_url(href, DUMMY_BASE_B))
    else {
        return href.to_owned();
    };
    // Asks the URL parser itself, so leading whitespace, `\\host` and the like are handled per WHATWG.
    let host_with_port = url.host_with_port();
    let is_base_independent = host_with_port == other_url.host_with_port();
    let scheme = if is_base_independent {
        normalize_scheme(&url.protocol())
    } else {
        String::new()
    };
    let authority = if is_base_independent && !host_with_port.is_empty() {
        format!("//{host_with_port}")
    } else {
        String::new()
    };
    let url_hash = url.hash();
    let hash = if is_routing_fragment(&url_hash) { url_hash } else { String::new() };
    format!("{scheme}{authority}{}{}{hash}", url.pathname(), url.search())
}

fn parse_url(href: &str, base: &str) -> Option<UrlRecord> {
    let base_record = basic_url_parse(base, None)?;
    basic_url_parse(href, Some(&base_record))
}

fn normalize_scheme(protocol: &str) -> String {
    if protocol == "https:" { "http:".to_owned() } else { protocol.to_owned() }
}

// ---------------------------------------------------------------------------
// WHATWG URL record and serialisation (the parts URL's getters expose)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct UrlRecord {
    scheme: String,
    has_host: bool,
    host: String,
    port: Option<u16>,
    opaque: bool,
    opaque_path: String,
    path: Vec<String>,
    query: Option<String>,
    fragment: Option<String>,
}

impl UrlRecord {
    fn protocol(&self) -> String {
        format!("{}:", self.scheme)
    }

    /// `URL.host`.
    fn host_with_port(&self) -> String {
        if !self.has_host {
            return String::new();
        }
        if let Some(port) = self.port {
            format!("{}:{port}", self.host)
        } else {
            self.host.clone()
        }
    }

    fn pathname(&self) -> String {
        if self.opaque {
            return self.opaque_path.clone();
        }
        let mut out = String::new();
        for segment in &self.path {
            out.push('/');
            out.push_str(segment);
        }
        out
    }

    fn search(&self) -> String {
        match &self.query {
            Some(q) if !q.is_empty() => format!("?{q}"),
            _ => String::new(),
        }
    }

    fn hash(&self) -> String {
        match &self.fragment {
            Some(f) if !f.is_empty() => format!("#{f}"),
            _ => String::new(),
        }
    }

    fn is_special(&self) -> bool {
        is_special_scheme(&self.scheme)
    }

    fn shorten_path(&mut self) {
        if self.scheme == "file"
            && self.path.len() == 1
            && is_normalized_windows_drive_letter(&self.path[0])
        {
            return;
        }
        self.path.pop();
    }
}

fn is_special_scheme(scheme: &str) -> bool {
    matches!(scheme, "ftp" | "file" | "http" | "https" | "ws" | "wss")
}

fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "ftp" => Some(21),
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Percent-encode sets
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum EncodeSet {
    C0,
    Fragment,
    Query,
    SpecialQuery,
    Path,
}

fn in_encode_set(c: char, set: EncodeSet) -> bool {
    if c <= '\u{001F}' || c > '\u{007E}' {
        return true;
    }
    match set {
        EncodeSet::C0 => false,
        EncodeSet::Fragment => matches!(c, ' ' | '"' | '<' | '>' | '`'),
        EncodeSet::Query => matches!(c, ' ' | '"' | '#' | '<' | '>'),
        EncodeSet::SpecialQuery => matches!(c, ' ' | '"' | '#' | '<' | '>' | '\''),
        EncodeSet::Path => {
            matches!(c, ' ' | '"' | '#' | '<' | '>' | '?' | '^' | '`' | '{' | '}')
        }
    }
}

fn percent_encode_into(out: &mut String, c: char, set: EncodeSet) {
    if !in_encode_set(c, set) {
        out.push(c);
        return;
    }
    let mut buf = [0u8; 4];
    for &b in c.encode_utf8(&mut buf).as_bytes() {
        out.push('%');
        out.push(char::from(HEX_UPPER[(b >> 4) as usize]));
        out.push(char::from(HEX_UPPER[(b & 0x0F) as usize]));
    }
}

fn percent_encode_chars(out: &mut Vec<char>, c: char, set: EncodeSet) {
    if !in_encode_set(c, set) {
        out.push(c);
        return;
    }
    let mut buf = [0u8; 4];
    for &b in c.encode_utf8(&mut buf).as_bytes() {
        out.push('%');
        out.push(char::from(HEX_UPPER[(b >> 4) as usize]));
        out.push(char::from(HEX_UPPER[(b & 0x0F) as usize]));
    }
}

fn percent_encode_string(s: &str, set: EncodeSet) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        percent_encode_into(&mut out, c, set);
    }
    out
}

fn percent_encode_slice_into(out: &mut String, chars: &[char], set: EncodeSet) {
    for &c in chars {
        percent_encode_into(out, c, set);
    }
}

fn is_windows_drive_letter(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && matches!(bytes[1], b':' | b'|')
}

fn is_normalized_windows_drive_letter(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn starts_with_windows_drive_letter(chars: &[char]) -> bool {
    if chars.len() < 2
        || !chars[0].is_ascii_alphabetic()
        || !matches!(chars[1], ':' | '|')
    {
        return false;
    }
    chars.len() == 2 || matches!(chars[2], '/' | '\\' | '?' | '#')
}

fn is_single_dot(s: &str) -> bool {
    s == "." || s.eq_ignore_ascii_case("%2e")
}

fn is_double_dot(s: &str) -> bool {
    s == ".."
        || s.eq_ignore_ascii_case(".%2e")
        || s.eq_ignore_ascii_case("%2e.")
        || s.eq_ignore_ascii_case("%2e%2e")
}

// ---------------------------------------------------------------------------
// Host parsing
// ---------------------------------------------------------------------------

fn hex_byte_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn hex_char_value(c: char) -> Option<u8> {
    u8::try_from(c).ok().and_then(hex_byte_value)
}

fn percent_decode(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_byte_value(bytes[i + 1]), hex_byte_value(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn is_forbidden_host_code_point(c: char) -> bool {
    matches!(
        c,
        '\u{0000}'
            | '\t'
            | '\n'
            | '\r'
            | ' '
            | '#'
            | '/'
            | ':'
            | '<'
            | '>'
            | '?'
            | '@'
            | '['
            | '\\'
            | ']'
            | '^'
            | '|'
    )
}

fn is_forbidden_domain_code_point(c: char) -> bool {
    is_forbidden_host_code_point(c) || c <= '\u{001F}' || c == '%' || c == '\u{007F}'
}

fn parse_host(input: &str, is_opaque: bool) -> Option<String> {
    if let Some(rest) = input.strip_prefix('[') {
        let inner = rest.strip_suffix(']')?;
        return parse_ipv6(inner);
    }
    if is_opaque {
        if input.chars().any(is_forbidden_host_code_point) {
            return None;
        }
        return Some(percent_encode_string(input, EncodeSet::C0));
    }
    let decoded = String::from_utf8(percent_decode(input)).ok()?;
    let domain = if decoded.is_ascii() {
        decoded.to_ascii_lowercase()
    } else {
        decoded.to_lowercase()
    };
    if domain.is_empty() || domain.chars().any(is_forbidden_domain_code_point) {
        return None;
    }
    if ends_in_a_number(&domain) {
        return parse_ipv4(&domain);
    }
    Some(domain)
}

fn ends_in_a_number(input: &str) -> bool {
    let mut parts: Vec<&str> = input.split('.').collect();
    if parts.last() == Some(&"") {
        if parts.len() == 1 {
            return false;
        }
        parts.pop();
    }
    let Some(&last) = parts.last() else {
        return false;
    };
    if !last.is_empty() && last.as_bytes().iter().all(u8::is_ascii_digit) {
        return true;
    }
    parse_ipv4_number(last).is_some()
}

fn parse_ipv4_number(mut input: &str) -> Option<u64> {
    if input.is_empty() {
        return None;
    }
    let mut radix: u64 = 10;
    if let Some(rest) = input.strip_prefix("0x").or_else(|| input.strip_prefix("0X")) {
        input = rest;
        radix = 16;
    } else if input.len() >= 2
        && let Some(rest) = input.strip_prefix('0')
    {
        input = rest;
        radix = 8;
    }
    if input.is_empty() {
        return Some(0);
    }
    let mut value: u64 = 0;
    for c in input.chars() {
        let digit = u64::from(hex_char_value(c)?);
        if digit >= radix {
            return None;
        }
        if value < (1u64 << 40) {
            value = value * radix + digit;
        }
    }
    Some(value)
}

fn parse_ipv4(input: &str) -> Option<String> {
    let mut parts: Vec<&str> = input.split('.').collect();
    if parts.last() == Some(&"") && parts.len() > 1 {
        parts.pop();
    }
    if parts.len() > 4 {
        return None;
    }
    let mut numbers = Vec::with_capacity(parts.len());
    for part in parts {
        numbers.push(parse_ipv4_number(part)?);
    }
    let (&last, prefix) = numbers.split_last()?;
    if prefix.iter().any(|&n| n > 255) {
        return None;
    }
    let limit = 1u64 << (8 * (5 - numbers.len()));
    if last >= limit {
        return None;
    }
    let mut ipv4 = last;
    for (i, &n) in prefix.iter().enumerate() {
        ipv4 += n << (8 * (3 - i));
    }
    Some(format!(
        "{}.{}.{}.{}",
        (ipv4 >> 24) & 255,
        (ipv4 >> 16) & 255,
        (ipv4 >> 8) & 255,
        ipv4 & 255
    ))
}

// ---------------------------------------------------------------------------
// IPv6 parser and serialiser
// ---------------------------------------------------------------------------

fn parse_ipv6(input: &str) -> Option<String> {
    let mut address = [0u16; 8];
    let mut piece_index = 0usize;
    let mut compress: Option<usize> = None;
    let mut pointer = 0usize;
    let chars: Vec<char> = input.chars().collect();

    if chars.get(pointer) == Some(&':') {
        if chars.get(pointer + 1) != Some(&':') {
            return None;
        }
        pointer += 2;
        piece_index += 1;
        compress = Some(piece_index);
    }

    while let Some(&ch) = chars.get(pointer) {
        if piece_index == 8 {
            return None;
        }
        if ch == ':' {
            if compress.is_some() {
                return None;
            }
            pointer += 1;
            piece_index += 1;
            compress = Some(piece_index);
            continue;
        }
        let mut value: u16 = 0;
        let mut length = 0usize;
        while length < 4
            && let Some(&hex_ch) = chars.get(pointer)
            && let Some(d) = hex_char_value(hex_ch)
        {
            value = value * 16 + u16::from(d);
            pointer += 1;
            length += 1;
        }
        match chars.get(pointer).copied() {
            Some('.') => {
                if length == 0 || piece_index > 6 {
                    return None;
                }
                pointer -= length;
                piece_index = parse_ipv6_ipv4_tail(&chars, pointer, &mut address, piece_index)?;
                break;
            }
            Some(':') => {
                pointer += 1;
                chars.get(pointer)?;
            }
            Some(_) => return None,
            None => {}
        }
        address[piece_index] = value;
        piece_index += 1;
    }

    if let Some(comp) = compress {
        let mut swaps = piece_index - comp;
        piece_index = 7;
        while piece_index != 0 && swaps > 0 {
            let other = comp + swaps - 1;
            address.swap(piece_index, other);
            piece_index -= 1;
            swaps -= 1;
        }
    } else if piece_index != 8 {
        return None;
    }

    Some(serialize_ipv6(&address))
}

fn parse_ipv6_ipv4_tail(
    chars: &[char],
    mut pointer: usize,
    address: &mut [u16; 8],
    mut piece_index: usize,
) -> Option<usize> {
    let mut numbers_seen = 0usize;
    while chars.get(pointer).is_some() {
        let mut ipv4_piece: Option<u16> = None;
        if numbers_seen > 0 {
            if chars.get(pointer) == Some(&'.') && numbers_seen < 4 {
                pointer += 1;
            } else {
                return None;
            }
        }
        if !chars.get(pointer).is_some_and(char::is_ascii_digit) {
            return None;
        }
        while let Some(&digit_ch) = chars.get(pointer)
            && digit_ch.is_ascii_digit()
        {
            let number = u16::from(digit_ch as u8 - b'0');
            let next_piece = match ipv4_piece {
                None => number,
                Some(0) => return None,
                Some(prev) => prev * 10 + number,
            };
            if next_piece > 255 {
                return None;
            }
            ipv4_piece = Some(next_piece);
            pointer += 1;
        }
        address[piece_index] = address[piece_index] * 0x100 + ipv4_piece.unwrap_or(0);
        numbers_seen += 1;
        if numbers_seen == 2 || numbers_seen == 4 {
            piece_index += 1;
        }
    }
    (numbers_seen == 4).then_some(piece_index)
}

fn serialize_ipv6(address: &[u16; 8]) -> String {
    // Compress the first longest run of two or more zero pieces.
    let mut best: Option<usize> = None;
    let mut best_len = 1usize;
    let mut i = 0usize;
    while i < 8 {
        if address[i] != 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < 8 && address[j] == 0 {
            j += 1;
        }
        if j - i > best_len {
            best = Some(i);
            best_len = j - i;
        }
        i = j;
    }

    let mut out = String::new();
    out.push('[');
    let mut ignore_zero = false;
    for (idx, &piece) in address.iter().enumerate() {
        if ignore_zero && piece == 0 {
            continue;
        }
        ignore_zero = false;
        if best == Some(idx) {
            if idx == 0 {
                out.push_str("::");
            } else {
                out.push(':');
            }
            ignore_zero = true;
            continue;
        }
        let _ = write!(out, "{piece:x}");
        if idx != 7 {
            out.push(':');
        }
    }
    out.push(']');
    out
}

// ---------------------------------------------------------------------------
// Basic URL parser
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum ParserState {
    SchemeStart,
    Scheme,
    NoScheme,
    SpecialRelativeOrAuthority,
    PathOrAuthority,
    Relative,
    RelativeSlash,
    SpecialAuthoritySlashes,
    SpecialAuthorityIgnoreSlashes,
    Authority,
    Host,
    Port,
    File,
    FileSlash,
    FileHost,
    PathStart,
    Path,
    OpaquePath,
    Query,
    Fragment,
}

struct BasicUrlParser<'a> {
    chars: Vec<char>,
    base: Option<&'a UrlRecord>,
    url: UrlRecord,
    state: ParserState,
    buffer: Vec<char>,
    at_sign_seen: bool,
    inside_brackets: bool,
    pointer: isize,
}

fn basic_url_parse(input: &str, base: Option<&UrlRecord>) -> Option<UrlRecord> {
    let trimmed = input.trim_matches(|c: char| c <= '\u{0020}');
    let chars: Vec<char> =
        trimmed.chars().filter(|&c| !matches!(c, '\t' | '\n' | '\r')).collect();
    let parser = BasicUrlParser {
        chars,
        base,
        url: UrlRecord::default(),
        state: ParserState::SchemeStart,
        buffer: Vec::new(),
        at_sign_seen: false,
        inside_brackets: false,
        pointer: 0,
    };
    parser.run()
}

impl BasicUrlParser<'_> {
    fn run(mut self) -> Option<UrlRecord> {
        loop {
            let c = usize::try_from(self.pointer).ok().and_then(|idx| self.chars.get(idx).copied());
            if !self.step(c) {
                return None;
            }
            if c.is_none() && self.pointer >= self.chars.len() as isize {
                break;
            }
            self.pointer += 1;
        }
        Some(self.url)
    }

    fn next_char_is(&self, expected: char) -> bool {
        usize::try_from(self.pointer + 1).ok().and_then(|idx| self.chars.get(idx))
            == Some(&expected)
    }

    fn step(&mut self, c: Option<char>) -> bool {
        let special = self.url.is_special();
        match self.state {
            ParserState::SchemeStart => {
                self.step_scheme_start(c);
                true
            }
            ParserState::Scheme => {
                self.step_scheme(c);
                true
            }
            ParserState::NoScheme => self.step_no_scheme(c),
            ParserState::SpecialRelativeOrAuthority => {
                self.step_special_relative_or_authority(c);
                true
            }
            ParserState::PathOrAuthority => {
                self.step_path_or_authority(c);
                true
            }
            ParserState::Relative => self.step_relative(c),
            ParserState::RelativeSlash => self.step_relative_slash(c, special),
            ParserState::SpecialAuthoritySlashes => {
                self.step_special_authority_slashes(c);
                true
            }
            ParserState::SpecialAuthorityIgnoreSlashes => {
                self.step_special_authority_ignore_slashes(c);
                true
            }
            ParserState::Authority => self.step_authority(c, special),
            ParserState::Host => self.step_host(c, special),
            ParserState::Port => self.step_port(c, special),
            ParserState::File => {
                self.step_file(c);
                true
            }
            ParserState::FileSlash => {
                self.step_file_slash(c);
                true
            }
            ParserState::FileHost => self.step_file_host(c, special),
            ParserState::PathStart => {
                self.step_path_start(c, special);
                true
            }
            ParserState::Path => {
                self.step_path(c, special);
                true
            }
            ParserState::OpaquePath => {
                self.step_opaque_path(c);
                true
            }
            ParserState::Query => {
                self.step_query(c, special);
                true
            }
            ParserState::Fragment => {
                self.step_fragment(c);
                true
            }
        }
    }

    fn step_scheme_start(&mut self, c: Option<char>) {
        if let Some(ch) = c
            && ch.is_ascii_alphabetic()
        {
            self.buffer.push(ch.to_ascii_lowercase());
            self.state = ParserState::Scheme;
        } else {
            self.state = ParserState::NoScheme;
            self.pointer -= 1;
        }
    }

    fn step_scheme(&mut self, c: Option<char>) {
        match c {
            Some(ch) if ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.') => {
                self.buffer.push(ch.to_ascii_lowercase());
            }
            Some(':') => {
                self.url.scheme = self.buffer.iter().collect();
                self.buffer.clear();
                if self.url.scheme == "file" {
                    self.state = ParserState::File;
                } else if self.url.is_special()
                    && self.base.is_some_and(|b| b.scheme == self.url.scheme)
                {
                    self.state = ParserState::SpecialRelativeOrAuthority;
                } else if self.url.is_special() {
                    self.state = ParserState::SpecialAuthoritySlashes;
                } else if self.next_char_is('/') {
                    self.state = ParserState::PathOrAuthority;
                    self.pointer += 1;
                } else {
                    self.url.opaque = true;
                    self.state = ParserState::OpaquePath;
                }
            }
            _ => {
                self.buffer.clear();
                self.state = ParserState::NoScheme;
                self.pointer = -1;
            }
        }
    }

    fn step_no_scheme(&mut self, c: Option<char>) -> bool {
        let Some(base) = self.base else {
            return false;
        };
        if base.opaque {
            if c != Some('#') {
                return false;
            }
            self.url.scheme.clone_from(&base.scheme);
            self.url.opaque = true;
            self.url.opaque_path.clone_from(&base.opaque_path);
            self.url.query.clone_from(&base.query);
            self.url.fragment = Some(String::new());
            self.state = ParserState::Fragment;
        } else if base.scheme == "file" {
            self.state = ParserState::File;
            self.pointer -= 1;
        } else {
            self.state = ParserState::Relative;
            self.pointer -= 1;
        }
        true
    }

    fn step_special_relative_or_authority(&mut self, c: Option<char>) {
        if c == Some('/') && self.next_char_is('/') {
            self.state = ParserState::SpecialAuthorityIgnoreSlashes;
            self.pointer += 1;
        } else {
            self.state = ParserState::Relative;
            self.pointer -= 1;
        }
    }

    fn step_path_or_authority(&mut self, c: Option<char>) {
        if c == Some('/') {
            self.state = ParserState::Authority;
        } else {
            self.state = ParserState::Path;
            self.pointer -= 1;
        }
    }

    fn step_relative(&mut self, c: Option<char>) -> bool {
        let Some(base) = self.base else {
            return false;
        };
        self.url.scheme.clone_from(&base.scheme);
        let special = self.url.is_special();
        if c == Some('/') || (special && c == Some('\\')) {
            self.state = ParserState::RelativeSlash;
            return true;
        }
        self.url.has_host = base.has_host;
        self.url.host.clone_from(&base.host);
        self.url.port = base.port;
        self.url.path.clone_from(&base.path);
        self.url.query.clone_from(&base.query);
        match c {
            Some('?') => {
                self.url.query = Some(String::new());
                self.state = ParserState::Query;
            }
            Some('#') => {
                self.url.fragment = Some(String::new());
                self.state = ParserState::Fragment;
            }
            Some(_) => {
                self.url.query = None;
                self.url.shorten_path();
                self.state = ParserState::Path;
                self.pointer -= 1;
            }
            None => {}
        }
        true
    }

    fn step_relative_slash(&mut self, c: Option<char>, special: bool) -> bool {
        if special && matches!(c, Some('/' | '\\')) {
            self.state = ParserState::SpecialAuthorityIgnoreSlashes;
        } else if c == Some('/') {
            self.state = ParserState::Authority;
        } else {
            let Some(base) = self.base else {
                return false;
            };
            self.url.has_host = base.has_host;
            self.url.host.clone_from(&base.host);
            self.url.port = base.port;
            self.state = ParserState::Path;
            self.pointer -= 1;
        }
        true
    }

    fn step_special_authority_slashes(&mut self, c: Option<char>) {
        self.state = ParserState::SpecialAuthorityIgnoreSlashes;
        if c == Some('/') && self.next_char_is('/') {
            self.pointer += 1;
        } else {
            self.pointer -= 1;
        }
    }

    fn step_special_authority_ignore_slashes(&mut self, c: Option<char>) {
        if !matches!(c, Some('/' | '\\')) {
            self.state = ParserState::Authority;
            self.pointer -= 1;
        }
    }

    fn step_authority(&mut self, c: Option<char>, special: bool) -> bool {
        if c == Some('@') {
            self.at_sign_seen = true;
            // Credentials are parsed and dropped.
            self.buffer.clear();
        } else if matches!(c, None | Some('/' | '?' | '#')) || (special && c == Some('\\')) {
            if self.at_sign_seen && self.buffer.is_empty() {
                return false;
            }
            self.pointer -= self.buffer.len() as isize + 1;
            self.buffer.clear();
            self.state = ParserState::Host;
        } else if let Some(ch) = c {
            self.buffer.push(ch);
        }
        true
    }

    fn step_host(&mut self, c: Option<char>, special: bool) -> bool {
        if c == Some(':') && !self.inside_brackets {
            if self.buffer.is_empty() {
                return false;
            }
            let host_str: String = self.buffer.iter().collect();
            let Some(host) = parse_host(&host_str, !special) else {
                return false;
            };
            self.url.has_host = true;
            self.url.host = host;
            self.buffer.clear();
            self.state = ParserState::Port;
            return true;
        }
        if matches!(c, None | Some('/' | '?' | '#')) || (special && c == Some('\\')) {
            self.pointer -= 1;
            if special && self.buffer.is_empty() {
                return false;
            }
            let host_str: String = self.buffer.iter().collect();
            let Some(host) = parse_host(&host_str, !special) else {
                return false;
            };
            self.url.has_host = true;
            self.url.host = host;
            self.buffer.clear();
            self.state = ParserState::PathStart;
            return true;
        }
        if let Some(ch) = c {
            if ch == '[' {
                self.inside_brackets = true;
            }
            if ch == ']' {
                self.inside_brackets = false;
            }
            self.buffer.push(ch);
        }
        true
    }

    fn step_port(&mut self, c: Option<char>, special: bool) -> bool {
        if let Some(ch) = c
            && ch.is_ascii_digit()
        {
            self.buffer.push(ch);
            return true;
        }
        if matches!(c, None | Some('/' | '?' | '#')) || (special && c == Some('\\')) {
            if !self.buffer.is_empty() {
                let port_str: String = self.buffer.iter().collect();
                let Ok(port) = port_str.parse::<u16>() else {
                    return false;
                };
                self.url.port =
                    if default_port(&self.url.scheme) == Some(port) { None } else { Some(port) };
                self.buffer.clear();
            }
            self.state = ParserState::PathStart;
            self.pointer -= 1;
            return true;
        }
        false
    }

    fn step_file(&mut self, c: Option<char>) {
        "file".clone_into(&mut self.url.scheme);
        self.url.has_host = true;
        self.url.host.clear();
        if matches!(c, Some('/' | '\\')) {
            self.state = ParserState::FileSlash;
            return;
        }
        if let Some(base) = self.base
            && base.scheme == "file"
        {
            self.url.has_host = base.has_host;
            self.url.host.clone_from(&base.host);
            self.url.path.clone_from(&base.path);
            self.url.query.clone_from(&base.query);
            match c {
                Some('?') => {
                    self.url.query = Some(String::new());
                    self.state = ParserState::Query;
                }
                Some('#') => {
                    self.url.fragment = Some(String::new());
                    self.state = ParserState::Fragment;
                }
                Some(_) => {
                    self.url.query = None;
                    if starts_with_windows_drive_letter(&self.chars[self.pointer as usize..]) {
                        self.url.path.clear();
                    } else {
                        self.url.shorten_path();
                    }
                    self.state = ParserState::Path;
                    self.pointer -= 1;
                }
                None => {}
            }
            return;
        }
        self.state = ParserState::Path;
        self.pointer -= 1;
    }

    fn step_file_slash(&mut self, c: Option<char>) {
        if matches!(c, Some('/' | '\\')) {
            self.state = ParserState::FileHost;
            return;
        }
        if let Some(base) = self.base
            && base.scheme == "file"
        {
            self.url.has_host = base.has_host;
            self.url.host.clone_from(&base.host);
            let idx = usize::try_from(self.pointer).unwrap_or(0).min(self.chars.len());
            if !starts_with_windows_drive_letter(&self.chars[idx..])
                && let Some(first) = base.path.first()
                && is_normalized_windows_drive_letter(first)
            {
                self.url.path.push(first.clone());
            }
        }
        self.state = ParserState::Path;
        self.pointer -= 1;
    }

    fn step_file_host(&mut self, c: Option<char>, special: bool) -> bool {
        if matches!(c, None | Some('/' | '\\' | '?' | '#')) {
            self.pointer -= 1;
            let buf_str: String = self.buffer.iter().collect();
            if is_windows_drive_letter(&buf_str) {
                self.state = ParserState::Path;
            } else if buf_str.is_empty() {
                self.url.has_host = true;
                self.url.host.clear();
                self.state = ParserState::PathStart;
            } else {
                let Some(mut host) = parse_host(&buf_str, !special) else {
                    return false;
                };
                if host == "localhost" {
                    host.clear();
                }
                self.url.has_host = true;
                self.url.host = host;
                self.buffer.clear();
                self.state = ParserState::PathStart;
            }
            return true;
        }
        if let Some(ch) = c {
            self.buffer.push(ch);
        }
        true
    }

    fn step_path_start(&mut self, c: Option<char>, special: bool) {
        if special {
            self.state = ParserState::Path;
            if !matches!(c, Some('/' | '\\')) {
                self.pointer -= 1;
            }
        } else if c == Some('?') {
            self.url.query = Some(String::new());
            self.state = ParserState::Query;
        } else if c == Some('#') {
            self.url.fragment = Some(String::new());
            self.state = ParserState::Fragment;
        } else if c.is_some() {
            self.state = ParserState::Path;
            if c != Some('/') {
                self.pointer -= 1;
            }
        }
    }

    fn step_path(&mut self, c: Option<char>, special: bool) {
        if matches!(c, None | Some('/' | '?' | '#')) || (special && c == Some('\\')) {
            let slash_end = c == Some('/') || (special && c == Some('\\'));
            let buf_str: String = self.buffer.iter().collect();
            if is_double_dot(&buf_str) {
                self.url.shorten_path();
                if !slash_end {
                    self.url.path.push(String::new());
                }
            } else if is_single_dot(&buf_str) {
                if !slash_end {
                    self.url.path.push(String::new());
                }
            } else {
                let segment = if self.url.scheme == "file"
                    && self.url.path.is_empty()
                    && is_windows_drive_letter(&buf_str)
                {
                    format!("{}:", &buf_str[..1])
                } else {
                    buf_str
                };
                self.url.path.push(segment);
            }
            self.buffer.clear();
            match c {
                Some('?') => {
                    self.url.query = Some(String::new());
                    self.state = ParserState::Query;
                }
                Some('#') => {
                    self.url.fragment = Some(String::new());
                    self.state = ParserState::Fragment;
                }
                _ => {}
            }
        } else if let Some(ch) = c {
            percent_encode_chars(&mut self.buffer, ch, EncodeSet::Path);
        }
    }

    fn step_opaque_path(&mut self, c: Option<char>) {
        match c {
            Some('?' | '#') => {
                // A trailing space of the opaque path is kept as %20 before a query or fragment
                // (a trailing space at the end of the input is already trimmed).
                if self.url.opaque_path.ends_with(' ') {
                    self.url.opaque_path.pop();
                    self.url.opaque_path.push_str("%20");
                }
                if c == Some('?') {
                    self.url.query = Some(String::new());
                    self.state = ParserState::Query;
                } else {
                    self.url.fragment = Some(String::new());
                    self.state = ParserState::Fragment;
                }
            }
            None => {}
            Some(ch) => percent_encode_into(&mut self.url.opaque_path, ch, EncodeSet::C0),
        }
    }

    fn step_query(&mut self, c: Option<char>, special: bool) {
        if matches!(c, None | Some('#')) {
            let set = if special { EncodeSet::SpecialQuery } else { EncodeSet::Query };
            if let Some(query) = &mut self.url.query {
                percent_encode_slice_into(query, &self.buffer, set);
            }
            self.buffer.clear();
            if c == Some('#') {
                self.url.fragment = Some(String::new());
                self.state = ParserState::Fragment;
            }
        } else if let Some(ch) = c {
            self.buffer.push(ch);
        }
    }

    fn step_fragment(&mut self, c: Option<char>) {
        if let Some(ch) = c
            && let Some(fragment) = &mut self.url.fragment
        {
            percent_encode_into(fragment, ch, EncodeSet::Fragment);
        }
    }
}
