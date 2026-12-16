//! ECMAScript regular expression parser (`@eslint-community/regexpp` 4.12.4, ES2025),
//! ported from `internal/sonar/regex/regexpp.go`.

use std::fmt;

use rustc_hash::FxHashMap;

use super::ast_full::{
    AssertionKind, CharacterSetKind, FlagsData, RegexAst, RegexNode, RegexNodeKind,
};
use super::parser_state::ParserState;
use super::regexpp_unicode::{
    BINARY_PROPERTIES, BINARY_PROPERTIES_OF_STRINGS, GENERAL_CATEGORY_VALUES,
    LARGE_ID_CONTINUE_RANGES, LARGE_ID_START_RANGES, SCRIPT_VALUES,
};

const ECMA_VERSION: u32 = 2025;

/// Syntax error returned by [`parse_regexp_literal`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegExpSyntaxError {
    pub message: String,
    pub index: usize,
}

impl fmt::Display for RegExpSyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Parses a regular expression literal `/pattern/flags` into a [`RegexAst`].
pub fn parse_regexp_literal(source: &str) -> Result<RegexAst, RegExpSyntaxError> {
    let s = to_utf16(source);
    let mut v = Validator::new(s.clone());
    v.validate_literal(0, s.len())?;
    let pattern = v.state.pattern()?;
    let flags = v.state.get_flags()?;
    let root = v.state.alloc(RegexNode {
        start: 0,
        end: s.len(),
        raw: source.to_owned(),
        parent: None,
        kind: RegexNodeKind::RegExpLiteral { pattern, flags },
    });
    v.state.nodes[pattern.0].parent = Some(root);
    v.state.nodes[flags.0].parent = Some(root);
    Ok(RegexAst { nodes: v.state.nodes, root, pattern, flags })
}

/// Equivalent of `String(new RegExp(pattern, flags))`: returns `Some("/escaped/flags")`
/// or `None` if `flags` are invalid, duplicated, or contain both `u` and `v`.
pub fn new_regexp_literal_source(pattern: &str, flags: &str) -> Option<String> {
    let mut seen = [false; 8];
    let order = b"dgimsuvy";
    for ch in flags.chars() {
        let pos = order.iter().position(|&b| char::from(b) == ch)?;
        if seen[pos] {
            return None;
        }
        seen[pos] = true;
    }
    // u is index 5, v is index 6
    if seen[5] && seen[6] {
        return None;
    }
    let mut canonical = String::with_capacity(8);
    for (idx, &b) in order.iter().enumerate() {
        if seen[idx] {
            canonical.push(char::from(b));
        }
    }
    let escaped = from_utf16(&escape_regexp_source(&to_utf16(pattern)));
    Some(format!("/{escaped}/{canonical}"))
}

fn escape_regexp_source(src: &[u16]) -> Vec<u16> {
    if src.is_empty() {
        return to_utf16("(?:)");
    }
    let mut dst = Vec::with_capacity(src.len() + 8);
    let mut in_character_class = false;
    let mut s = 0;
    while s < src.len() {
        let c = i32::from(src[s]);
        if c == REVERSE_SOLIDUS {
            if s + 1 < src.len() && is_line_terminator(i32::from(src[s + 1])) {
                s += 1;
                continue;
            }
            dst.push(src[s]);
            s += 1;
            if s == src.len() {
                break;
            }
        } else if c == SOLIDUS && !in_character_class {
            dst.push(REVERSE_SOLIDUS as u16);
        } else if c == LEFT_SQUARE_BRACKET {
            in_character_class = true;
        } else if c == RIGHT_SQUARE_BRACKET {
            in_character_class = false;
        } else if c == LINE_FEED {
            dst.extend_from_slice(&[b'\\' as u16, b'n' as u16]);
            s += 1;
            continue;
        } else if c == CARRIAGE_RETURN {
            dst.extend_from_slice(&[b'\\' as u16, b'r' as u16]);
            s += 1;
            continue;
        } else if c == LINE_SEPARATOR {
            dst.extend_from_slice(&to_utf16(r"\u2028"));
            s += 1;
            continue;
        } else if c == PARAGRAPH_SEPARATOR {
            dst.extend_from_slice(&to_utf16(r"\u2029"));
            s += 1;
            continue;
        }
        dst.push(src[s]);
        s += 1;
    }
    dst
}

pub(super) fn to_utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

pub(super) fn from_utf16(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

// ---------------------------------------------------------------------------
// Unicode constants & helpers
// ---------------------------------------------------------------------------

const BACKSPACE: i32 = 0x08;
const CHARACTER_TABULATION: i32 = 0x09;
const LINE_FEED: i32 = 0x0a;
const LINE_TABULATION: i32 = 0x0b;
const FORM_FEED: i32 = 0x0c;
const CARRIAGE_RETURN: i32 = 0x0d;
const EXCLAMATION_MARK: i32 = 0x21;
const NUMBER_SIGN: i32 = 0x23;
const DOLLAR_SIGN: i32 = 0x24;
const PERCENT_SIGN: i32 = 0x25;
const AMPERSAND: i32 = 0x26;
const LEFT_PARENTHESIS: i32 = 0x28;
const RIGHT_PARENTHESIS: i32 = 0x29;
const ASTERISK: i32 = 0x2a;
const PLUS_SIGN: i32 = 0x2b;
const COMMA: i32 = 0x2c;
pub(super) const HYPHEN_MINUS: i32 = 0x2d;
const FULL_STOP: i32 = 0x2e;
const SOLIDUS: i32 = 0x2f;
const DIGIT_ZERO: i32 = 0x30;
const DIGIT_ONE: i32 = 0x31;
const DIGIT_SEVEN: i32 = 0x37;
const DIGIT_NINE: i32 = 0x39;
const COLON: i32 = 0x3a;
const SEMICOLON: i32 = 0x3b;
const LESS_THAN_SIGN: i32 = 0x3c;
const EQUALS_SIGN: i32 = 0x3d;
const GREATER_THAN_SIGN: i32 = 0x3e;
const QUESTION_MARK: i32 = 0x3f;
const COMMERCIAL_AT: i32 = 0x40;
const LATIN_CAPITAL_A: i32 = 0x41;
const LATIN_CAPITAL_B: i32 = 0x42;
const LATIN_CAPITAL_D: i32 = 0x44;
const LATIN_CAPITAL_F: i32 = 0x46;
const LATIN_CAPITAL_P: i32 = 0x50;
const LATIN_CAPITAL_S: i32 = 0x53;
const LATIN_CAPITAL_W: i32 = 0x57;
const LATIN_CAPITAL_Z: i32 = 0x5a;
const LOW_LINE: i32 = 0x5f;
const LATIN_SMALL_A: i32 = 0x61;
const LATIN_SMALL_B: i32 = 0x62;
const LATIN_SMALL_C: i32 = 0x63;
const LATIN_SMALL_D: i32 = 0x64;
const LATIN_SMALL_F: i32 = 0x66;
const LATIN_SMALL_G: i32 = 0x67;
const LATIN_SMALL_I: i32 = 0x69;
const LATIN_SMALL_K: i32 = 0x6b;
const LATIN_SMALL_M: i32 = 0x6d;
const LATIN_SMALL_N: i32 = 0x6e;
const LATIN_SMALL_P: i32 = 0x70;
const LATIN_SMALL_Q: i32 = 0x71;
const LATIN_SMALL_R: i32 = 0x72;
const LATIN_SMALL_S: i32 = 0x73;
const LATIN_SMALL_T: i32 = 0x74;
const LATIN_SMALL_U: i32 = 0x75;
const LATIN_SMALL_V: i32 = 0x76;
const LATIN_SMALL_W: i32 = 0x77;
const LATIN_SMALL_X: i32 = 0x78;
const LATIN_SMALL_Y: i32 = 0x79;
const LATIN_SMALL_Z: i32 = 0x7a;
const LEFT_SQUARE_BRACKET: i32 = 0x5b;
const REVERSE_SOLIDUS: i32 = 0x5c;
const RIGHT_SQUARE_BRACKET: i32 = 0x5d;
const CIRCUMFLEX_ACCENT: i32 = 0x5e;
const GRAVE_ACCENT: i32 = 0x60;
const LEFT_CURLY_BRACKET: i32 = 0x7b;
const VERTICAL_LINE: i32 = 0x7c;
const RIGHT_CURLY_BRACKET: i32 = 0x7d;
const TILDE: i32 = 0x7e;
const ZERO_WIDTH_NON_JOINER: i32 = 0x200c;
const ZERO_WIDTH_JOINER: i32 = 0x200d;
const LINE_SEPARATOR: i32 = 0x2028;
const PARAGRAPH_SEPARATOR: i32 = 0x2029;
const MIN_CODE_POINT: i32 = 0x00;
pub(super) const MAX_CODE_POINT: i32 = 0x10_ffff;

fn is_latin_letter(code: i32) -> bool {
    (LATIN_CAPITAL_A..=LATIN_CAPITAL_Z).contains(&code)
        || (LATIN_SMALL_A..=LATIN_SMALL_Z).contains(&code)
}

fn is_decimal_digit(code: i32) -> bool {
    (DIGIT_ZERO..=DIGIT_NINE).contains(&code)
}

fn is_octal_digit(code: i32) -> bool {
    (DIGIT_ZERO..=DIGIT_SEVEN).contains(&code)
}

fn is_hex_digit(code: i32) -> bool {
    (DIGIT_ZERO..=DIGIT_NINE).contains(&code)
        || (LATIN_CAPITAL_A..=LATIN_CAPITAL_F).contains(&code)
        || (LATIN_SMALL_A..=LATIN_SMALL_F).contains(&code)
}

fn is_line_terminator(code: i32) -> bool {
    matches!(code, LINE_FEED | CARRIAGE_RETURN | LINE_SEPARATOR | PARAGRAPH_SEPARATOR)
}

fn is_valid_unicode(code: i32) -> bool {
    (MIN_CODE_POINT..=MAX_CODE_POINT).contains(&code)
}

fn digit_to_int(code: i32) -> i32 {
    if (LATIN_SMALL_A..=LATIN_SMALL_F).contains(&code) {
        return code - LATIN_SMALL_A + 10;
    }
    if (LATIN_CAPITAL_A..=LATIN_CAPITAL_F).contains(&code) {
        return code - LATIN_CAPITAL_A + 10;
    }
    code - DIGIT_ZERO
}

pub(super) fn is_lead_surrogate(code: i32) -> bool {
    (0xd800..=0xdbff).contains(&code)
}

pub(super) fn is_trail_surrogate(code: i32) -> bool {
    (0xdc00..=0xdfff).contains(&code)
}

pub(super) fn combine_surrogate_pair(lead: i32, trail: i32) -> i32 {
    (lead - 0xd800) * 0x400 + (trail - 0xdc00) + 0x10000
}

fn is_id_start(cp: i32) -> bool {
    if cp < 0x41 {
        return false;
    }
    if cp < 0x5b {
        return true;
    }
    if cp < 0x61 {
        return false;
    }
    if cp < 0x7b {
        return true;
    }
    is_in_range(cp, LARGE_ID_START_RANGES)
}

fn is_id_continue(cp: i32) -> bool {
    if cp < 0x30 {
        return false;
    }
    if cp < 0x3a {
        return true;
    }
    if cp < 0x41 {
        return false;
    }
    if cp < 0x5b {
        return true;
    }
    if cp == 0x5f {
        return true;
    }
    if cp < 0x61 {
        return false;
    }
    if cp < 0x7b {
        return true;
    }
    is_in_range(cp, LARGE_ID_START_RANGES) || is_in_range(cp, LARGE_ID_CONTINUE_RANGES)
}

fn is_in_range(cp: i32, ranges: &[i32]) -> bool {
    let mut l = 0usize;
    let mut r = ranges.len() / 2;
    while l < r {
        let i = l.midpoint(r);
        let lo = ranges[2 * i];
        let hi = ranges[2 * i + 1];
        if cp < lo {
            r = i;
        } else if cp > hi {
            l = i + 1;
        } else {
            return true;
        }
    }
    false
}

fn is_valid_unicode_property(name: &str, value: &str) -> bool {
    if name == "General_Category" || name == "gc" {
        return GENERAL_CATEGORY_VALUES.binary_search(&value).is_ok();
    }
    if matches!(name, "Script" | "Script_Extensions" | "sc" | "scx") {
        return SCRIPT_VALUES.binary_search(&value).is_ok();
    }
    false
}

fn is_valid_lone_unicode_property(value: &str) -> bool {
    BINARY_PROPERTIES.binary_search(&value).is_ok()
}

fn is_valid_lone_unicode_property_of_string(value: &str) -> bool {
    BINARY_PROPERTIES_OF_STRINGS.binary_search(&value).is_ok()
}

// ---------------------------------------------------------------------------
// Group specifiers (ES2025: duplicate named groups in separate alternatives)
// ---------------------------------------------------------------------------

struct BranchNode {
    parent: Option<usize>,
    base: usize,
    mark: Option<usize>,
    marked_child: Option<usize>,
}

struct GroupSpecifiersAsES2025 {
    branches: Vec<BranchNode>,
    current: usize,
    group_names: FxHashMap<String, Vec<usize>>,
}

impl GroupSpecifiersAsES2025 {
    fn new() -> Self {
        let mut g = Self { branches: Vec::new(), current: 0, group_names: FxHashMap::default() };
        g.current = g.new_branch(None, None);
        g
    }

    fn new_branch(&mut self, parent: Option<usize>, base: Option<usize>) -> usize {
        let id = self.branches.len();
        self.branches.push(BranchNode {
            parent,
            base: base.unwrap_or(id),
            mark: None,
            marked_child: None,
        });
        id
    }

    fn clear(&mut self) {
        self.branches.clear();
        self.group_names.clear();
        self.current = self.new_branch(None, None);
    }

    fn is_empty(&self) -> bool {
        self.group_names.is_empty()
    }

    fn enter_disjunction(&mut self) {
        self.current = self.new_branch(Some(self.current), None);
    }

    fn enter_alternative(&mut self, index: usize) {
        if index == 0 {
            return;
        }
        let parent = self.branches[self.current].parent;
        let base = self.branches[self.current].base;
        self.current = self.new_branch(parent, Some(base));
    }

    fn leave_disjunction(&mut self) {
        if let Some(p) = self.branches[self.current].parent {
            self.current = p;
        }
    }

    fn has_in_pattern(&self, name: &str) -> bool {
        self.group_names.contains_key(name)
    }

    fn are_separated(&mut self, first: usize, second: usize) -> bool {
        let mut child: Option<usize> = None;
        let mut cur = Some(first);
        while let Some(b) = cur {
            self.branches[b].mark = Some(first);
            self.branches[b].marked_child = child;
            child = Some(b);
            cur = self.branches[b].parent;
        }
        let mut child2: Option<usize> = None;
        let mut cur2 = Some(second);
        while let Some(b) = cur2 {
            if self.branches[b].mark == Some(first) {
                return match (child2, self.branches[b].marked_child) {
                    (Some(c2), Some(mc)) => self.branches[mc].base == self.branches[c2].base,
                    _ => false,
                };
            }
            child2 = Some(b);
            cur2 = self.branches[b].parent;
        }
        false
    }

    fn has_in_scope(&mut self, name: &str) -> bool {
        let Some(branches) = self.group_names.get(name) else {
            return false;
        };
        let branches_copy = branches.clone();
        let cur = self.current;
        for b in branches_copy {
            if !self.are_separated(b, cur) {
                return true;
            }
        }
        false
    }

    fn add_to_scope(&mut self, name: String) {
        self.group_names.entry(name).or_default().push(self.current);
    }
}

// ---------------------------------------------------------------------------
// Reader
// ---------------------------------------------------------------------------

struct Reader {
    unicode: bool,
    s: Vec<u16>,
    i: usize,
    end: usize,
    cp1: i32,
    w1: usize,
    cp2: i32,
    w2: usize,
    cp3: i32,
    w3: usize,
    cp4: i32,
}

impl Reader {
    fn new(source: Vec<u16>) -> Self {
        Self {
            unicode: false,
            s: source,
            i: 0,
            end: 0,
            cp1: -1,
            w1: 1,
            cp2: -1,
            w2: 1,
            cp3: -1,
            w3: 1,
            cp4: -1,
        }
    }

    fn at(&self, i: usize) -> i32 {
        if i >= self.end || i >= self.s.len() {
            return -1;
        }
        let c = i32::from(self.s[i]);
        if self.unicode && is_lead_surrogate(c) && i + 1 < self.s.len() {
            let d = i32::from(self.s[i + 1]);
            if is_trail_surrogate(d) {
                return combine_surrogate_pair(c, d);
            }
        }
        c
    }

    fn width(&self, c: i32) -> usize {
        if self.unicode && c > 0xffff { 2 } else { 1 }
    }

    fn reset(&mut self, start: usize, end: usize, u_flag: bool) {
        self.unicode = u_flag;
        self.end = end;
        self.rewind(start);
    }

    fn rewind(&mut self, index: usize) {
        self.i = index;
        self.cp1 = self.at(index);
        self.w1 = self.width(self.cp1);
        self.cp2 = self.at(index + self.w1);
        self.w2 = self.width(self.cp2);
        self.cp3 = self.at(index + self.w1 + self.w2);
        self.w3 = self.width(self.cp3);
        self.cp4 = self.at(index + self.w1 + self.w2 + self.w3);
    }

    fn advance(&mut self) {
        if self.cp1 != -1 {
            self.i += self.w1;
            self.cp1 = self.cp2;
            self.w1 = self.w2;
            self.cp2 = self.cp3;
            self.w2 = self.width(self.cp2);
            self.cp3 = self.cp4;
            self.w3 = self.width(self.cp3);
            self.cp4 = self.at(self.i + self.w1 + self.w2 + self.w3);
        }
    }

    fn eat(&mut self, cp: i32) -> bool {
        if self.cp1 == cp {
            self.advance();
            return true;
        }
        false
    }

    fn eat2(&mut self, cp1: i32, cp2: i32) -> bool {
        if self.cp1 == cp1 && self.cp2 == cp2 {
            self.advance();
            self.advance();
            return true;
        }
        false
    }

    fn eat3(&mut self, cp1: i32, cp2: i32, cp3: i32) -> bool {
        if self.cp1 == cp1 && self.cp2 == cp2 && self.cp3 == cp3 {
            self.advance();
            self.advance();
            self.advance();
            return true;
        }
        false
    }
}

// ---------------------------------------------------------------------------
// Validator
// ---------------------------------------------------------------------------

fn is_syntax_character(cp: i32) -> bool {
    matches!(
        cp,
        CIRCUMFLEX_ACCENT
            | DOLLAR_SIGN
            | REVERSE_SOLIDUS
            | FULL_STOP
            | ASTERISK
            | PLUS_SIGN
            | QUESTION_MARK
            | LEFT_PARENTHESIS
            | RIGHT_PARENTHESIS
            | LEFT_SQUARE_BRACKET
            | RIGHT_SQUARE_BRACKET
            | LEFT_CURLY_BRACKET
            | RIGHT_CURLY_BRACKET
            | VERTICAL_LINE
    )
}

fn is_class_set_reserved_double_punctuator_character(cp: i32) -> bool {
    matches!(
        cp,
        AMPERSAND
            | EXCLAMATION_MARK
            | NUMBER_SIGN
            | DOLLAR_SIGN
            | PERCENT_SIGN
            | ASTERISK
            | PLUS_SIGN
            | COMMA
            | FULL_STOP
            | COLON
            | SEMICOLON
            | LESS_THAN_SIGN
            | EQUALS_SIGN
            | GREATER_THAN_SIGN
            | QUESTION_MARK
            | COMMERCIAL_AT
            | CIRCUMFLEX_ACCENT
            | GRAVE_ACCENT
            | TILDE
    )
}

fn is_class_set_syntax_character(cp: i32) -> bool {
    matches!(
        cp,
        LEFT_PARENTHESIS
            | RIGHT_PARENTHESIS
            | LEFT_SQUARE_BRACKET
            | RIGHT_SQUARE_BRACKET
            | LEFT_CURLY_BRACKET
            | RIGHT_CURLY_BRACKET
            | SOLIDUS
            | HYPHEN_MINUS
            | REVERSE_SOLIDUS
            | VERTICAL_LINE
    )
}

fn is_class_set_reserved_punctuator(cp: i32) -> bool {
    matches!(
        cp,
        AMPERSAND
            | HYPHEN_MINUS
            | EXCLAMATION_MARK
            | NUMBER_SIGN
            | PERCENT_SIGN
            | COMMA
            | COLON
            | SEMICOLON
            | LESS_THAN_SIGN
            | EQUALS_SIGN
            | GREATER_THAN_SIGN
            | COMMERCIAL_AT
            | GRAVE_ACCENT
            | TILDE
    )
}

fn is_identifier_start_char(cp: i32) -> bool {
    is_id_start(cp) || cp == DOLLAR_SIGN || cp == LOW_LINE
}

fn is_identifier_part_char(cp: i32) -> bool {
    is_id_continue(cp)
        || cp == DOLLAR_SIGN
        || cp == ZERO_WIDTH_NON_JOINER
        || cp == ZERO_WIDTH_JOINER
}

fn is_unicode_property_name_character(cp: i32) -> bool {
    is_latin_letter(cp) || cp == LOW_LINE
}

fn is_unicode_property_value_character(cp: i32) -> bool {
    is_unicode_property_name_character(cp) || is_decimal_digit(cp)
}

fn is_regular_expression_modifier(ch: i32) -> bool {
    matches!(ch, LATIN_SMALL_I | LATIN_SMALL_M | LATIN_SMALL_S)
}

#[derive(Clone, Copy, Default)]
struct ClassResult {
    may_contain_strings: bool,
}

struct UnicodePropertyResult {
    key: String,
    value: Option<String>,
    strings: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct ModifierFlagsVal {
    pub ignore_case: bool,
    pub multiline: bool,
    pub dot_all: bool,
}

struct Validator {
    state: ParserState,
    reader: Reader,
    unicode_mode: bool,
    unicode_sets_mode: bool,
    n_flag: bool,
    last_int_value: i32,
    last_num_value: f64,
    last_range_min: f64,
    last_range_max: f64,
    last_str_value: String,
    last_assertion_is_quantifiable: bool,
    num_capturing_parens: usize,
    backreference_names: Vec<String>,
    group_specifiers: GroupSpecifiersAsES2025,
}

impl Validator {
    fn new(source: Vec<u16>) -> Self {
        Self {
            state: ParserState::new(source.clone()),
            reader: Reader::new(source),
            unicode_mode: false,
            unicode_sets_mode: false,
            n_flag: false,
            last_int_value: 0,
            last_num_value: 0.0,
            last_range_min: 0.0,
            last_range_max: 0.0,
            last_str_value: String::new(),
            last_assertion_is_quantifiable: false,
            num_capturing_parens: 0,
            backreference_names: Vec::new(),
            group_specifiers: GroupSpecifiersAsES2025::new(),
        }
    }

    fn strict(&self) -> bool {
        self.unicode_mode
    }

    fn index(&self) -> usize {
        self.reader.i
    }

    fn current_code_point(&self) -> i32 {
        self.reader.cp1
    }

    fn next_code_point(&self) -> i32 {
        self.reader.cp2
    }

    fn next_code_point2(&self) -> i32 {
        self.reader.cp3
    }

    fn next_code_point3(&self) -> i32 {
        self.reader.cp4
    }

    fn rewind(&mut self, index: usize) {
        self.reader.rewind(index);
    }

    fn advance(&mut self) {
        self.reader.advance();
    }

    fn eat(&mut self, cp: i32) -> bool {
        self.reader.eat(cp)
    }

    fn eat2(&mut self, a: i32, b: i32) -> bool {
        self.reader.eat2(a, b)
    }

    fn eat3(&mut self, a: i32, b: i32, c: i32) -> bool {
        self.reader.eat3(a, b, c)
    }

    fn reset(&mut self, start: usize, end: usize) {
        self.reader.reset(start, end, self.unicode_mode);
    }

    fn raise(&self, message: &str) -> RegExpSyntaxError {
        Self::raise_at(message, self.index())
    }

    fn raise_at(message: &str, index: usize) -> RegExpSyntaxError {
        RegExpSyntaxError { message: format!("Invalid regular expression: {message}"), index }
    }

    fn validate_literal(&mut self, start: usize, end: usize) -> Result<(), RegExpSyntaxError> {
        self.unicode_sets_mode = false;
        self.unicode_mode = false;
        self.n_flag = false;
        self.reset(start, end);
        if self.eat(SOLIDUS) && self.eat_regexp_body()? && self.eat(SOLIDUS) {
            let flag_start = self.index();
            let unicode = self.reader.s[flag_start..].contains(&(LATIN_SMALL_U as u16));
            let unicode_sets = self.reader.s[flag_start..].contains(&(LATIN_SMALL_V as u16));
            self.validate_flags_internal(flag_start, end)?;
            self.validate_pattern_internal(start + 1, flag_start - 1, unicode, unicode_sets)?;
            Ok(())
        } else if start >= end {
            Err(self.raise("Empty"))
        } else {
            let ch = char::from_u32(self.current_code_point() as u32).unwrap_or('\u{FFFD}');
            Err(self.raise(&format!("Unexpected character '{ch}'")))
        }
    }

    fn validate_pattern_internal(
        &mut self,
        start: usize,
        end: usize,
        unicode: bool,
        unicode_sets: bool,
    ) -> Result<(), RegExpSyntaxError> {
        let (unicode_mode, n_flag, unicode_sets_mode) =
            Self::parse_flags_option_to_mode(unicode, unicode_sets, end)?;
        self.unicode_mode = unicode_mode;
        self.n_flag = n_flag;
        self.unicode_sets_mode = unicode_sets_mode;
        self.reset(start, end);
        self.consume_pattern()?;
        if !self.n_flag && ECMA_VERSION >= 2018 && !self.group_specifiers.is_empty() {
            self.n_flag = true;
            self.rewind(start);
            self.consume_pattern()?;
        }
        Ok(())
    }

    fn validate_flags_internal(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let flags = self.parse_flags(start, end)?;
        self.state.on_regexp_flags(start, end, flags);
        Ok(())
    }

    fn parse_flags_option_to_mode(
        mut unicode: bool,
        mut unicode_sets: bool,
        source_end: usize,
    ) -> Result<(bool, bool, bool), RegExpSyntaxError> {
        if ECMA_VERSION < 2015 {
            unicode = false;
            unicode_sets = false;
        }
        if ECMA_VERSION < 2024 {
            unicode_sets = false;
        }
        if unicode && unicode_sets {
            return Err(Self::raise_at("Invalid regular expression flags", source_end + 1));
        }
        let unicode_mode = unicode || unicode_sets;
        let n_flag = (unicode && ECMA_VERSION >= 2018) || unicode_sets;
        Ok((unicode_mode, n_flag, unicode_sets))
    }

    fn eat_regexp_body(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let mut in_class = false;
        let mut escaped = false;
        loop {
            let cp = self.current_code_point();
            if cp == -1 || is_line_terminator(cp) {
                let kind = if in_class { "character class" } else { "regular expression" };
                return Err(self.raise(&format!("Unterminated {kind}")));
            }
            if escaped {
                escaped = false;
            } else if cp == REVERSE_SOLIDUS {
                escaped = true;
            } else if cp == LEFT_SQUARE_BRACKET {
                in_class = true;
            } else if cp == RIGHT_SQUARE_BRACKET {
                in_class = false;
            } else if (cp == SOLIDUS && !in_class) || (cp == ASTERISK && self.index() == start) {
                break;
            }
            self.advance();
        }
        Ok(self.index() != start)
    }

    fn consume_pattern(&mut self) -> Result<(), RegExpSyntaxError> {
        let start = self.index();
        self.num_capturing_parens = self.count_capturing_parens();
        self.group_specifiers.clear();
        self.backreference_names.clear();
        self.state.on_pattern_enter(start);
        self.consume_disjunction()?;
        let cp = self.current_code_point();
        if cp != -1 {
            if cp == RIGHT_PARENTHESIS {
                return Err(self.raise("Unmatched ')'"));
            }
            if cp == REVERSE_SOLIDUS {
                return Err(self.raise("\\ at end of pattern"));
            }
            if cp == RIGHT_SQUARE_BRACKET || cp == RIGHT_CURLY_BRACKET {
                return Err(self.raise("Lone quantifier brackets"));
            }
            let ch = char::from_u32(cp as u32).unwrap_or('\u{FFFD}');
            return Err(self.raise(&format!("Unexpected character '{ch}'")));
        }
        for name in &self.backreference_names {
            if !self.group_specifiers.has_in_pattern(name) {
                return Err(self.raise("Invalid named capture referenced"));
            }
        }
        self.state.on_pattern_leave(start, self.index())
    }

    fn count_capturing_parens(&mut self) -> usize {
        let start = self.index();
        let mut in_class = false;
        let mut escaped = false;
        let mut count = 0usize;
        loop {
            let cp = self.current_code_point();
            if cp == -1 {
                break;
            }
            if escaped {
                escaped = false;
            } else if cp == REVERSE_SOLIDUS {
                escaped = true;
            } else if cp == LEFT_SQUARE_BRACKET {
                in_class = true;
            } else if cp == RIGHT_SQUARE_BRACKET {
                in_class = false;
            } else if cp == LEFT_PARENTHESIS
                && !in_class
                && (self.next_code_point() != QUESTION_MARK
                    || (self.next_code_point2() == LESS_THAN_SIGN
                        && self.next_code_point3() != EQUALS_SIGN
                        && self.next_code_point3() != EXCLAMATION_MARK))
            {
                count += 1;
            }
            self.advance();
        }
        self.rewind(start);
        count
    }

    fn consume_disjunction(&mut self) -> Result<(), RegExpSyntaxError> {
        let mut i = 0usize;
        self.group_specifiers.enter_disjunction();
        loop {
            self.consume_alternative(i)?;
            i += 1;
            if !self.eat(VERTICAL_LINE) {
                break;
            }
        }
        if self.consume_quantifier(true)? {
            return Err(self.raise("Nothing to repeat"));
        }
        if self.eat(LEFT_CURLY_BRACKET) {
            return Err(self.raise("Lone quantifier brackets"));
        }
        self.group_specifiers.leave_disjunction();
        Ok(())
    }

    fn consume_alternative(&mut self, i: usize) -> Result<(), RegExpSyntaxError> {
        let start = self.index();
        self.group_specifiers.enter_alternative(i);
        self.state.on_alternative_enter(start)?;
        while self.current_code_point() != -1 && self.consume_term()? {}
        self.state.on_alternative_leave(start, self.index())
    }

    fn consume_term(&mut self) -> Result<bool, RegExpSyntaxError> {
        if self.unicode_mode || self.strict() {
            if self.consume_assertion()? {
                return Ok(true);
            }
            if self.consume_atom()? {
                self.consume_optional_quantifier()?;
                return Ok(true);
            }
            return Ok(false);
        }
        if self.consume_assertion()? {
            if self.last_assertion_is_quantifiable {
                self.consume_optional_quantifier()?;
            }
            return Ok(true);
        }
        if self.consume_extended_atom()? {
            self.consume_optional_quantifier()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_optional_quantifier(&mut self) -> Result<(), RegExpSyntaxError> {
        self.consume_quantifier(false)?;
        Ok(())
    }

    fn consume_assertion(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        self.last_assertion_is_quantifiable = false;
        if self.eat(CIRCUMFLEX_ACCENT) {
            self.state.on_edge_assertion(start, self.index(), AssertionKind::Start)?;
            return Ok(true);
        }
        if self.eat(DOLLAR_SIGN) {
            self.state.on_edge_assertion(start, self.index(), AssertionKind::End)?;
            return Ok(true);
        }
        if self.eat2(REVERSE_SOLIDUS, LATIN_CAPITAL_B) {
            self.state.on_word_boundary_assertion(start, self.index(), true)?;
            return Ok(true);
        }
        if self.eat2(REVERSE_SOLIDUS, LATIN_SMALL_B) {
            self.state.on_word_boundary_assertion(start, self.index(), false)?;
            return Ok(true);
        }
        if self.eat2(LEFT_PARENTHESIS, QUESTION_MARK) {
            let lookbehind = ECMA_VERSION >= 2018 && self.eat(LESS_THAN_SIGN);
            let mut negate = false;
            let matched = if self.eat(EQUALS_SIGN) {
                true
            } else if self.eat(EXCLAMATION_MARK) {
                negate = true;
                true
            } else {
                false
            };
            if matched {
                let kind =
                    if lookbehind { AssertionKind::Lookbehind } else { AssertionKind::Lookahead };
                self.state.on_lookaround_assertion_enter(start, kind, negate)?;
                self.consume_disjunction()?;
                if !self.eat(RIGHT_PARENTHESIS) {
                    return Err(self.raise("Unterminated group"));
                }
                self.last_assertion_is_quantifiable = !lookbehind && !self.strict();
                self.state.on_lookaround_assertion_leave(start, self.index())?;
                return Ok(true);
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn consume_quantifier(&mut self, no_consume: bool) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let (min, max) = if self.eat(ASTERISK) {
            (0.0, f64::INFINITY)
        } else if self.eat(PLUS_SIGN) {
            (1.0, f64::INFINITY)
        } else if self.eat(QUESTION_MARK) {
            (0.0, 1.0)
        } else if self.eat_braced_quantifier(no_consume)? {
            (self.last_range_min, self.last_range_max)
        } else {
            return Ok(false);
        };
        let greedy = !self.eat(QUESTION_MARK);
        if !no_consume {
            self.state.on_quantifier(start, self.index(), min, max, greedy)?;
        }
        Ok(true)
    }

    fn eat_braced_quantifier(&mut self, no_error: bool) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(LEFT_CURLY_BRACKET) {
            if self.eat_decimal_digits() {
                let min = self.last_num_value;
                let mut max = min;
                if self.eat(COMMA) {
                    if self.eat_decimal_digits() {
                        max = self.last_num_value;
                    } else {
                        max = f64::INFINITY;
                    }
                }
                if self.eat(RIGHT_CURLY_BRACKET) {
                    if !no_error && max < min {
                        return Err(self.raise("numbers out of order in {} quantifier"));
                    }
                    self.last_range_min = min;
                    self.last_range_max = max;
                    return Ok(true);
                }
            }
            if !no_error && (self.unicode_mode || self.strict()) {
                return Err(self.raise("Incomplete quantifier"));
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn consume_atom(&mut self) -> Result<bool, RegExpSyntaxError> {
        Ok(self.consume_pattern_character()?
            || self.consume_dot()?
            || self.consume_reverse_solidus_atom_escape()?
            || self.consume_character_class()?.is_some()
            || self.consume_capturing_group()?
            || self.consume_uncapturing_group()?)
    }

    fn consume_dot(&mut self) -> Result<bool, RegExpSyntaxError> {
        if self.eat(FULL_STOP) {
            let end = self.index();
            self.state.on_any_character_set(end - 1, end)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_reverse_solidus_atom_escape(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(REVERSE_SOLIDUS) {
            if self.consume_atom_escape()? {
                return Ok(true);
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn consume_uncapturing_group(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat2(LEFT_PARENTHESIS, QUESTION_MARK) {
            self.state.on_group_enter(start)?;
            if ECMA_VERSION >= 2025 {
                self.consume_modifiers()?;
            }
            if !self.eat(COLON) {
                self.rewind(start + 1);
                return Err(self.raise("Invalid group"));
            }
            self.consume_disjunction()?;
            if !self.eat(RIGHT_PARENTHESIS) {
                return Err(self.raise("Unterminated group"));
            }
            self.state.on_group_leave(start, self.index())?;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_modifiers(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let has_add_modifiers = self.eat_modifiers();
        let add_modifiers_end = self.index();
        let has_hyphen = self.eat(HYPHEN_MINUS);
        if !has_add_modifiers && !has_hyphen {
            return Ok(false);
        }
        self.state.on_modifiers_enter(start)?;
        let add_modifiers = self.parse_modifiers(start, add_modifiers_end)?;
        self.state.on_add_modifiers(start, add_modifiers_end, add_modifiers)?;
        if has_hyphen {
            let modifiers_start = self.index();
            if !self.eat_modifiers() && !has_add_modifiers && self.current_code_point() == COLON {
                return Err(self.raise("Invalid empty flags"));
            }
            let modifiers = self.parse_modifiers(modifiers_start, self.index())?;
            if modifiers.ignore_case && add_modifiers.ignore_case {
                return Err(self.raise("Duplicated flag 'i'"));
            }
            if modifiers.multiline && add_modifiers.multiline {
                return Err(self.raise("Duplicated flag 'm'"));
            }
            if modifiers.dot_all && add_modifiers.dot_all {
                return Err(self.raise("Duplicated flag 's'"));
            }
            self.state.on_remove_modifiers(modifiers_start, self.index(), modifiers)?;
        }
        self.state.on_modifiers_leave(start, self.index())?;
        Ok(true)
    }

    fn consume_capturing_group(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(LEFT_PARENTHESIS) {
            let mut name = None;
            if ECMA_VERSION >= 2018 {
                if self.consume_group_specifier()? {
                    name = Some(self.last_str_value.clone());
                } else if self.current_code_point() == QUESTION_MARK {
                    self.rewind(start);
                    return Ok(false);
                }
            } else if self.current_code_point() == QUESTION_MARK {
                self.rewind(start);
                return Ok(false);
            }
            self.state.on_capturing_group_enter(start, name)?;
            self.consume_disjunction()?;
            if !self.eat(RIGHT_PARENTHESIS) {
                return Err(self.raise("Unterminated group"));
            }
            self.state.on_capturing_group_leave(start, self.index())?;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_extended_atom(&mut self) -> Result<bool, RegExpSyntaxError> {
        Ok(self.consume_dot()?
            || self.consume_reverse_solidus_atom_escape()?
            || self.consume_reverse_solidus_followed_by_c()?
            || self.consume_character_class()?.is_some()
            || self.consume_capturing_group()?
            || self.consume_uncapturing_group()?
            || self.consume_invalid_braced_quantifier()?
            || self.consume_extended_pattern_character()?)
    }

    fn consume_reverse_solidus_followed_by_c(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.current_code_point() == REVERSE_SOLIDUS && self.next_code_point() == LATIN_SMALL_C {
            self.last_int_value = self.current_code_point();
            self.advance();
            self.state.on_character(start, self.index(), REVERSE_SOLIDUS)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_invalid_braced_quantifier(&mut self) -> Result<bool, RegExpSyntaxError> {
        if self.eat_braced_quantifier(true)? {
            return Err(self.raise("Nothing to repeat"));
        }
        Ok(false)
    }

    fn consume_pattern_character(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let cp = self.current_code_point();
        if cp != -1 && !is_syntax_character(cp) {
            self.advance();
            self.state.on_character(start, self.index(), cp)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_extended_pattern_character(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let cp = self.current_code_point();
        if cp != -1
            && !matches!(
                cp,
                CIRCUMFLEX_ACCENT
                    | DOLLAR_SIGN
                    | REVERSE_SOLIDUS
                    | FULL_STOP
                    | ASTERISK
                    | PLUS_SIGN
                    | QUESTION_MARK
                    | LEFT_PARENTHESIS
                    | RIGHT_PARENTHESIS
                    | LEFT_SQUARE_BRACKET
                    | VERTICAL_LINE
            )
        {
            self.advance();
            self.state.on_character(start, self.index(), cp)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_group_specifier(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(QUESTION_MARK) {
            if self.eat_group_name()? {
                let name = self.last_str_value.clone();
                if !self.group_specifiers.has_in_scope(&name) {
                    self.group_specifiers.add_to_scope(name);
                    return Ok(true);
                }
                return Err(self.raise("Duplicate capture group name"));
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn consume_atom_escape(&mut self) -> Result<bool, RegExpSyntaxError> {
        if self.consume_backreference()?
            || self.consume_character_class_escape()?.is_some()
            || self.consume_character_escape()?
            || (self.n_flag && self.consume_k_group_name()?)
        {
            return Ok(true);
        }
        if self.strict() || self.unicode_mode {
            return Err(self.raise("Invalid escape"));
        }
        Ok(false)
    }

    fn consume_backreference(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat_decimal_escape() {
            let n = self.last_num_value;
            if n <= self.num_capturing_parens as f64 {
                self.state.on_backreference_number(start - 1, self.index(), n as i32)?;
                return Ok(true);
            }
            if self.strict() || self.unicode_mode {
                return Err(self.raise("Invalid escape"));
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn consume_character_class_escape(&mut self) -> Result<Option<ClassResult>, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(LATIN_SMALL_D) {
            self.last_int_value = -1;
            self.state.on_escape_character_set(
                start - 1,
                self.index(),
                CharacterSetKind::Digit,
                false,
            )?;
            return Ok(Some(ClassResult::default()));
        }
        if self.eat(LATIN_CAPITAL_D) {
            self.last_int_value = -1;
            self.state.on_escape_character_set(
                start - 1,
                self.index(),
                CharacterSetKind::Digit,
                true,
            )?;
            return Ok(Some(ClassResult::default()));
        }
        if self.eat(LATIN_SMALL_S) {
            self.last_int_value = -1;
            self.state.on_escape_character_set(
                start - 1,
                self.index(),
                CharacterSetKind::Space,
                false,
            )?;
            return Ok(Some(ClassResult::default()));
        }
        if self.eat(LATIN_CAPITAL_S) {
            self.last_int_value = -1;
            self.state.on_escape_character_set(
                start - 1,
                self.index(),
                CharacterSetKind::Space,
                true,
            )?;
            return Ok(Some(ClassResult::default()));
        }
        if self.eat(LATIN_SMALL_W) {
            self.last_int_value = -1;
            self.state.on_escape_character_set(
                start - 1,
                self.index(),
                CharacterSetKind::Word,
                false,
            )?;
            return Ok(Some(ClassResult::default()));
        }
        if self.eat(LATIN_CAPITAL_W) {
            self.last_int_value = -1;
            self.state.on_escape_character_set(
                start - 1,
                self.index(),
                CharacterSetKind::Word,
                true,
            )?;
            return Ok(Some(ClassResult::default()));
        }
        let mut negate = false;
        if self.unicode_mode && ECMA_VERSION >= 2018 {
            let mut matched = self.eat(LATIN_SMALL_P);
            if !matched {
                negate = self.eat(LATIN_CAPITAL_P);
                matched = negate;
            }
            if matched {
                self.last_int_value = -1;
                if self.eat(LEFT_CURLY_BRACKET)
                    && let Some(result) = self.eat_unicode_property_value_expression()?
                    && self.eat(RIGHT_CURLY_BRACKET)
                {
                    if negate && result.strings {
                        return Err(self.raise("Invalid property name"));
                    }
                    self.state.on_unicode_property_character_set(
                        start - 1,
                        self.index(),
                        result.key,
                        result.value,
                        negate,
                        result.strings,
                    )?;
                    return Ok(Some(ClassResult { may_contain_strings: result.strings }));
                }
                return Err(self.raise("Invalid property name"));
            }
        }
        Ok(None)
    }

    fn consume_character_escape(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat_control_escape()
            || self.eat_c_control_letter()
            || self.eat_zero()
            || self.eat_hex_escape_sequence()?
            || self.eat_regexp_unicode_escape_sequence(false)?
            || (!self.strict() && !self.unicode_mode && self.eat_legacy_octal_escape_sequence())
            || self.eat_identity_escape()
        {
            self.state.on_character(start - 1, self.index(), self.last_int_value)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_k_group_name(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(LATIN_SMALL_K) {
            if self.eat_group_name()? {
                let group_name = self.last_str_value.clone();
                if !self.backreference_names.iter().any(|s| s == &group_name) {
                    self.backreference_names.push(group_name.clone());
                }
                self.state.on_backreference_name(start - 1, self.index(), group_name)?;
                return Ok(true);
            }
            return Err(self.raise("Invalid named reference"));
        }
        Ok(false)
    }

    fn consume_character_class(&mut self) -> Result<Option<ClassResult>, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(LEFT_SQUARE_BRACKET) {
            let negate = self.eat(CIRCUMFLEX_ACCENT);
            self.state.on_character_class_enter(start, negate, self.unicode_sets_mode)?;
            let result = self.consume_class_contents()?;
            if !self.eat(RIGHT_SQUARE_BRACKET) {
                if self.current_code_point() == -1 {
                    return Err(self.raise("Unterminated character class"));
                }
                return Err(self.raise("Invalid character in character class"));
            }
            if negate && result.may_contain_strings {
                return Err(self.raise("Negated character class may contain strings"));
            }
            self.state.on_character_class_leave(start, self.index())?;
            return Ok(Some(result));
        }
        Ok(None)
    }

    fn consume_class_contents(&mut self) -> Result<ClassResult, RegExpSyntaxError> {
        if self.unicode_sets_mode {
            if self.current_code_point() == RIGHT_SQUARE_BRACKET {
                return Ok(ClassResult::default());
            }
            return self.consume_class_set_expression();
        }
        let strict = self.strict() || self.unicode_mode;
        loop {
            let range_start = self.index();
            if !self.consume_class_atom()? {
                break;
            }
            let min = self.last_int_value;
            if !self.eat(HYPHEN_MINUS) {
                continue;
            }
            let hy_end = self.index();
            self.state.on_character(hy_end - 1, hy_end, HYPHEN_MINUS)?;
            if !self.consume_class_atom()? {
                break;
            }
            let max = self.last_int_value;
            if min == -1 || max == -1 {
                if strict {
                    return Err(self.raise("Invalid character class"));
                }
                continue;
            }
            if min > max {
                return Err(self.raise("Range out of order in character class"));
            }
            self.state.on_character_class_range(range_start, self.index())?;
        }
        Ok(ClassResult::default())
    }

    fn consume_class_atom(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let cp = self.current_code_point();
        if cp != -1 && cp != REVERSE_SOLIDUS && cp != RIGHT_SQUARE_BRACKET {
            self.advance();
            self.last_int_value = cp;
            self.state.on_character(start, self.index(), self.last_int_value)?;
            return Ok(true);
        }
        if self.eat(REVERSE_SOLIDUS) {
            if self.consume_class_escape()? {
                return Ok(true);
            }
            if !self.strict() && self.current_code_point() == LATIN_SMALL_C {
                self.last_int_value = REVERSE_SOLIDUS;
                self.state.on_character(start, self.index(), self.last_int_value)?;
                return Ok(true);
            }
            if self.strict() || self.unicode_mode {
                return Err(self.raise("Invalid escape"));
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn consume_class_escape(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(LATIN_SMALL_B) {
            self.last_int_value = BACKSPACE;
            self.state.on_character(start - 1, self.index(), self.last_int_value)?;
            return Ok(true);
        }
        if self.unicode_mode && self.eat(HYPHEN_MINUS) {
            self.last_int_value = HYPHEN_MINUS;
            self.state.on_character(start - 1, self.index(), self.last_int_value)?;
            return Ok(true);
        }
        if !self.strict() && !self.unicode_mode && self.current_code_point() == LATIN_SMALL_C {
            let cp = self.next_code_point();
            if is_decimal_digit(cp) || cp == LOW_LINE {
                self.advance();
                self.advance();
                self.last_int_value = cp % 0x20;
                self.state.on_character(start - 1, self.index(), self.last_int_value)?;
                return Ok(true);
            }
        }
        Ok(self.consume_character_class_escape()?.is_some() || self.consume_character_escape()?)
    }

    fn consume_class_set_expression(&mut self) -> Result<ClassResult, RegExpSyntaxError> {
        let start = self.index();
        let mut may_contain_strings = false;
        if self.consume_class_set_character()? {
            if self.consume_class_set_range_from_operator(start)? {
                self.consume_class_union_right(ClassResult::default())?;
                return Ok(ClassResult::default());
            }
        } else if let Some(result) = self.consume_class_set_operand()? {
            may_contain_strings = result.may_contain_strings;
        } else {
            let cp = self.current_code_point();
            if cp == REVERSE_SOLIDUS {
                self.advance();
                return Err(self.raise("Invalid escape"));
            }
            if cp == self.next_code_point() && is_class_set_reserved_double_punctuator_character(cp)
            {
                return Err(self.raise("Invalid set operation in character class"));
            }
            return Err(self.raise("Invalid character in character class"));
        }
        if self.eat2(AMPERSAND, AMPERSAND) {
            while self.current_code_point() != AMPERSAND {
                let Some(result) = self.consume_class_set_operand()? else {
                    break;
                };
                self.state.on_class_intersection(start, self.index())?;
                if !result.may_contain_strings {
                    may_contain_strings = false;
                }
                if self.eat2(AMPERSAND, AMPERSAND) {
                    continue;
                }
                return Ok(ClassResult { may_contain_strings });
            }
            return Err(self.raise("Invalid character in character class"));
        }
        if self.eat2(HYPHEN_MINUS, HYPHEN_MINUS) {
            while self.consume_class_set_operand()?.is_some() {
                self.state.on_class_subtraction(start, self.index())?;
                if self.eat2(HYPHEN_MINUS, HYPHEN_MINUS) {
                    continue;
                }
                return Ok(ClassResult { may_contain_strings });
            }
            return Err(self.raise("Invalid character in character class"));
        }
        self.consume_class_union_right(ClassResult { may_contain_strings })
    }

    fn consume_class_union_right(
        &mut self,
        left_result: ClassResult,
    ) -> Result<ClassResult, RegExpSyntaxError> {
        let mut may_contain_strings = left_result.may_contain_strings;
        loop {
            let start = self.index();
            if self.consume_class_set_character()? {
                self.consume_class_set_range_from_operator(start)?;
                continue;
            }
            if let Some(result) = self.consume_class_set_operand()? {
                if result.may_contain_strings {
                    may_contain_strings = true;
                }
                continue;
            }
            break;
        }
        Ok(ClassResult { may_contain_strings })
    }

    fn consume_class_set_range_from_operator(
        &mut self,
        start: usize,
    ) -> Result<bool, RegExpSyntaxError> {
        let current_start = self.index();
        let min = self.last_int_value;
        if self.eat(HYPHEN_MINUS) {
            if self.consume_class_set_character()? {
                let max = self.last_int_value;
                if min == -1 || max == -1 {
                    return Err(self.raise("Invalid character class"));
                }
                if min > max {
                    return Err(self.raise("Range out of order in character class"));
                }
                self.state.on_character_class_range(start, self.index())?;
                return Ok(true);
            }
            self.rewind(current_start);
        }
        Ok(false)
    }

    fn consume_class_set_operand(&mut self) -> Result<Option<ClassResult>, RegExpSyntaxError> {
        if let Some(result) = self.consume_nested_class()? {
            return Ok(Some(result));
        }
        if let Some(result) = self.consume_class_string_disjunction()? {
            return Ok(Some(result));
        }
        if self.consume_class_set_character()? {
            return Ok(Some(ClassResult::default()));
        }
        Ok(None)
    }

    fn consume_nested_class(&mut self) -> Result<Option<ClassResult>, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(LEFT_SQUARE_BRACKET) {
            let negate = self.eat(CIRCUMFLEX_ACCENT);
            self.state.on_character_class_enter(start, negate, true)?;
            let result = self.consume_class_contents()?;
            if !self.eat(RIGHT_SQUARE_BRACKET) {
                return Err(self.raise("Unterminated character class"));
            }
            if negate && result.may_contain_strings {
                return Err(self.raise("Negated character class may contain strings"));
            }
            self.state.on_character_class_leave(start, self.index())?;
            return Ok(Some(result));
        }
        if self.eat(REVERSE_SOLIDUS) {
            if let Some(result) = self.consume_character_class_escape()? {
                return Ok(Some(result));
            }
            self.rewind(start);
        }
        Ok(None)
    }

    fn consume_class_string_disjunction(
        &mut self,
    ) -> Result<Option<ClassResult>, RegExpSyntaxError> {
        let start = self.index();
        if self.eat3(REVERSE_SOLIDUS, LATIN_SMALL_Q, LEFT_CURLY_BRACKET) {
            self.state.on_class_string_disjunction_enter(start)?;
            let mut may_contain_strings = false;
            loop {
                if self.consume_class_string()?.may_contain_strings {
                    may_contain_strings = true;
                }
                if !self.eat(VERTICAL_LINE) {
                    break;
                }
            }
            if self.eat(RIGHT_CURLY_BRACKET) {
                self.state.on_class_string_disjunction_leave(start, self.index())?;
                return Ok(Some(ClassResult { may_contain_strings }));
            }
            return Err(self.raise("Unterminated class string disjunction"));
        }
        Ok(None)
    }

    fn consume_class_string(&mut self) -> Result<ClassResult, RegExpSyntaxError> {
        let start = self.index();
        let mut count = 0usize;
        self.state.on_string_alternative_enter(start)?;
        while self.current_code_point() != -1 && self.consume_class_set_character()? {
            count += 1;
        }
        self.state.on_string_alternative_leave(start, self.index())?;
        Ok(ClassResult { may_contain_strings: count != 1 })
    }

    fn consume_class_set_character(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let cp = self.current_code_point();
        if (cp != self.next_code_point() || !is_class_set_reserved_double_punctuator_character(cp))
            && cp != -1
            && !is_class_set_syntax_character(cp)
        {
            self.last_int_value = cp;
            self.advance();
            self.state.on_character(start, self.index(), self.last_int_value)?;
            return Ok(true);
        }
        if self.eat(REVERSE_SOLIDUS) {
            if self.consume_character_escape()? {
                return Ok(true);
            }
            if is_class_set_reserved_punctuator(self.current_code_point()) {
                self.last_int_value = self.current_code_point();
                self.advance();
                self.state.on_character(start, self.index(), self.last_int_value)?;
                return Ok(true);
            }
            if self.eat(LATIN_SMALL_B) {
                self.last_int_value = BACKSPACE;
                self.state.on_character(start, self.index(), self.last_int_value)?;
                return Ok(true);
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn eat_group_name(&mut self) -> Result<bool, RegExpSyntaxError> {
        if self.eat(LESS_THAN_SIGN) {
            if self.eat_regexp_identifier_name()? && self.eat(GREATER_THAN_SIGN) {
                return Ok(true);
            }
            return Err(self.raise("Invalid capture group name"));
        }
        Ok(false)
    }

    fn eat_regexp_identifier_name(&mut self) -> Result<bool, RegExpSyntaxError> {
        if self.eat_regexp_identifier_start()? {
            let mut b = String::new();
            if let Some(ch) = char::from_u32(self.last_int_value as u32) {
                b.push(ch);
            }
            while self.eat_regexp_identifier_part()? {
                if let Some(ch) = char::from_u32(self.last_int_value as u32) {
                    b.push(ch);
                }
            }
            self.last_str_value = b;
            return Ok(true);
        }
        Ok(false)
    }

    fn eat_regexp_identifier_start(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let force_u_flag = !self.unicode_mode && ECMA_VERSION >= 2020;
        let mut cp = self.current_code_point();
        self.advance();
        if cp == REVERSE_SOLIDUS && self.eat_regexp_unicode_escape_sequence(force_u_flag)? {
            cp = self.last_int_value;
        } else if force_u_flag
            && is_lead_surrogate(cp)
            && is_trail_surrogate(self.current_code_point())
        {
            cp = combine_surrogate_pair(cp, self.current_code_point());
            self.advance();
        }
        if is_identifier_start_char(cp) {
            self.last_int_value = cp;
            return Ok(true);
        }
        if self.index() != start {
            self.rewind(start);
        }
        Ok(false)
    }

    fn eat_regexp_identifier_part(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let force_u_flag = !self.unicode_mode && ECMA_VERSION >= 2020;
        let mut cp = self.current_code_point();
        self.advance();
        if cp == REVERSE_SOLIDUS && self.eat_regexp_unicode_escape_sequence(force_u_flag)? {
            cp = self.last_int_value;
        } else if force_u_flag
            && is_lead_surrogate(cp)
            && is_trail_surrogate(self.current_code_point())
        {
            cp = combine_surrogate_pair(cp, self.current_code_point());
            self.advance();
        }
        if is_identifier_part_char(cp) {
            self.last_int_value = cp;
            return Ok(true);
        }
        if self.index() != start {
            self.rewind(start);
        }
        Ok(false)
    }

    fn eat_c_control_letter(&mut self) -> bool {
        let start = self.index();
        if self.eat(LATIN_SMALL_C) {
            if self.eat_control_letter() {
                return true;
            }
            self.rewind(start);
        }
        false
    }

    fn eat_zero(&mut self) -> bool {
        if self.current_code_point() == DIGIT_ZERO && !is_decimal_digit(self.next_code_point()) {
            self.last_int_value = 0;
            self.advance();
            return true;
        }
        false
    }

    fn eat_control_escape(&mut self) -> bool {
        if self.eat(LATIN_SMALL_F) {
            self.last_int_value = FORM_FEED;
            return true;
        }
        if self.eat(LATIN_SMALL_N) {
            self.last_int_value = LINE_FEED;
            return true;
        }
        if self.eat(LATIN_SMALL_R) {
            self.last_int_value = CARRIAGE_RETURN;
            return true;
        }
        if self.eat(LATIN_SMALL_T) {
            self.last_int_value = CHARACTER_TABULATION;
            return true;
        }
        if self.eat(LATIN_SMALL_V) {
            self.last_int_value = LINE_TABULATION;
            return true;
        }
        false
    }

    fn eat_control_letter(&mut self) -> bool {
        let cp = self.current_code_point();
        if is_latin_letter(cp) {
            self.advance();
            self.last_int_value = cp % 0x20;
            return true;
        }
        false
    }

    fn eat_regexp_unicode_escape_sequence(
        &mut self,
        force_u_flag: bool,
    ) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        let u_flag = force_u_flag || self.unicode_mode;
        if self.eat(LATIN_SMALL_U) {
            if (u_flag && self.eat_regexp_unicode_surrogate_pair_escape())
                || self.eat_fixed_hex_digits(4)
                || (u_flag && self.eat_regexp_unicode_code_point_escape())
            {
                return Ok(true);
            }
            if self.strict() || u_flag {
                return Err(self.raise("Invalid unicode escape"));
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn eat_regexp_unicode_surrogate_pair_escape(&mut self) -> bool {
        let start = self.index();
        if self.eat_fixed_hex_digits(4) {
            let lead = self.last_int_value;
            if is_lead_surrogate(lead)
                && self.eat(REVERSE_SOLIDUS)
                && self.eat(LATIN_SMALL_U)
                && self.eat_fixed_hex_digits(4)
            {
                let trail = self.last_int_value;
                if is_trail_surrogate(trail) {
                    self.last_int_value = combine_surrogate_pair(lead, trail);
                    return true;
                }
            }
            self.rewind(start);
        }
        false
    }

    fn eat_regexp_unicode_code_point_escape(&mut self) -> bool {
        let start = self.index();
        if self.eat(LEFT_CURLY_BRACKET)
            && self.eat_hex_digits()
            && self.eat(RIGHT_CURLY_BRACKET)
            && is_valid_unicode(self.last_int_value)
        {
            return true;
        }
        self.rewind(start);
        false
    }

    fn eat_identity_escape(&mut self) -> bool {
        let cp = self.current_code_point();
        if self.is_valid_identity_escape(cp) {
            self.last_int_value = cp;
            self.advance();
            return true;
        }
        false
    }

    fn is_valid_identity_escape(&self, cp: i32) -> bool {
        if cp == -1 {
            return false;
        }
        if self.unicode_mode {
            return is_syntax_character(cp) || cp == SOLIDUS;
        }
        if self.strict() {
            return !is_id_continue(cp);
        }
        if self.n_flag {
            return !(cp == LATIN_SMALL_C || cp == LATIN_SMALL_K);
        }
        cp != LATIN_SMALL_C
    }

    fn eat_decimal_escape(&mut self) -> bool {
        self.last_num_value = 0.0;
        let mut cp = self.current_code_point();
        if (DIGIT_ONE..=DIGIT_NINE).contains(&cp) {
            loop {
                self.last_num_value =
                    10.0f64.mul_add(self.last_num_value, f64::from(cp - DIGIT_ZERO));
                self.advance();
                cp = self.current_code_point();
                if !(DIGIT_ZERO..=DIGIT_NINE).contains(&cp) {
                    break;
                }
            }
            return true;
        }
        false
    }

    fn eat_unicode_property_value_expression(
        &mut self,
    ) -> Result<Option<UnicodePropertyResult>, RegExpSyntaxError> {
        let start = self.index();
        if self.eat_unicode_property_name() && self.eat(EQUALS_SIGN) {
            let key = self.last_str_value.clone();
            if self.eat_unicode_property_value() {
                let value = self.last_str_value.clone();
                if is_valid_unicode_property(&key, &value) {
                    return Ok(Some(UnicodePropertyResult {
                        key,
                        value: Some(value),
                        strings: false,
                    }));
                }
                return Err(self.raise("Invalid property name"));
            }
        }
        self.rewind(start);
        if self.eat_lone_unicode_property_name_or_value() {
            let name_or_value = self.last_str_value.clone();
            if is_valid_unicode_property("General_Category", &name_or_value) {
                return Ok(Some(UnicodePropertyResult {
                    key: "General_Category".to_owned(),
                    value: Some(name_or_value),
                    strings: false,
                }));
            }
            if is_valid_lone_unicode_property(&name_or_value) {
                return Ok(Some(UnicodePropertyResult {
                    key: name_or_value,
                    value: None,
                    strings: false,
                }));
            }
            if self.unicode_sets_mode && is_valid_lone_unicode_property_of_string(&name_or_value) {
                return Ok(Some(UnicodePropertyResult {
                    key: name_or_value,
                    value: None,
                    strings: true,
                }));
            }
            return Err(self.raise("Invalid property name"));
        }
        Ok(None)
    }

    fn eat_unicode_property_name(&mut self) -> bool {
        let mut b = String::new();
        while is_unicode_property_name_character(self.current_code_point()) {
            b.push(char::from(self.current_code_point() as u8));
            self.advance();
        }
        self.last_str_value = b;
        !self.last_str_value.is_empty()
    }

    fn eat_unicode_property_value(&mut self) -> bool {
        let mut b = String::new();
        while is_unicode_property_value_character(self.current_code_point()) {
            b.push(char::from(self.current_code_point() as u8));
            self.advance();
        }
        self.last_str_value = b;
        !self.last_str_value.is_empty()
    }

    fn eat_lone_unicode_property_name_or_value(&mut self) -> bool {
        self.eat_unicode_property_value()
    }

    fn eat_hex_escape_sequence(&mut self) -> Result<bool, RegExpSyntaxError> {
        let start = self.index();
        if self.eat(LATIN_SMALL_X) {
            if self.eat_fixed_hex_digits(2) {
                return Ok(true);
            }
            if self.unicode_mode || self.strict() {
                return Err(self.raise("Invalid escape"));
            }
            self.rewind(start);
        }
        Ok(false)
    }

    fn eat_decimal_digits(&mut self) -> bool {
        let start = self.index();
        self.last_num_value = 0.0;
        while is_decimal_digit(self.current_code_point()) {
            self.last_num_value = 10.0f64
                .mul_add(self.last_num_value, f64::from(digit_to_int(self.current_code_point())));
            self.advance();
        }
        self.index() != start
    }

    fn eat_hex_digits(&mut self) -> bool {
        let start = self.index();
        self.last_int_value = 0;
        while is_hex_digit(self.current_code_point()) {
            self.last_int_value =
                16 * self.last_int_value + digit_to_int(self.current_code_point());
            if self.last_int_value > MAX_CODE_POINT + 1 {
                self.last_int_value = MAX_CODE_POINT + 1;
            }
            self.advance();
        }
        self.index() != start
    }

    fn eat_legacy_octal_escape_sequence(&mut self) -> bool {
        if self.eat_octal_digit() {
            let n1 = self.last_int_value;
            if self.eat_octal_digit() {
                let n2 = self.last_int_value;
                if n1 <= 3 && self.eat_octal_digit() {
                    self.last_int_value += n1 * 64 + n2 * 8;
                } else {
                    self.last_int_value = n1 * 8 + n2;
                }
            } else {
                self.last_int_value = n1;
            }
            return true;
        }
        false
    }

    fn eat_octal_digit(&mut self) -> bool {
        let cp = self.current_code_point();
        if is_octal_digit(cp) {
            self.advance();
            self.last_int_value = cp - DIGIT_ZERO;
            return true;
        }
        self.last_int_value = 0;
        false
    }

    fn eat_fixed_hex_digits(&mut self, length: usize) -> bool {
        let start = self.index();
        self.last_int_value = 0;
        for _ in 0..length {
            let cp = self.current_code_point();
            if !is_hex_digit(cp) {
                self.rewind(start);
                return false;
            }
            self.last_int_value = 16 * self.last_int_value + digit_to_int(cp);
            self.advance();
        }
        true
    }

    fn eat_modifiers(&mut self) -> bool {
        let mut ate = false;
        while is_regular_expression_modifier(self.current_code_point()) {
            self.advance();
            ate = true;
        }
        ate
    }

    fn parse_modifiers(
        &self,
        start: usize,
        end: usize,
    ) -> Result<ModifierFlagsVal, RegExpSyntaxError> {
        let flags = self.parse_flags(start, end)?;
        Ok(ModifierFlagsVal {
            ignore_case: flags.ignore_case,
            multiline: flags.multiline,
            dot_all: flags.dot_all,
        })
    }

    fn parse_flags(&self, start: usize, end: usize) -> Result<FlagsData, RegExpSyntaxError> {
        let mut flags = FlagsData::default();
        for i in start..end {
            let flag = i32::from(self.reader.s[i]);
            let prop: Option<&mut bool> = match flag {
                LATIN_SMALL_G => Some(&mut flags.global),
                LATIN_SMALL_I => Some(&mut flags.ignore_case),
                LATIN_SMALL_M => Some(&mut flags.multiline),
                LATIN_SMALL_U if ECMA_VERSION >= 2015 => Some(&mut flags.unicode),
                LATIN_SMALL_Y if ECMA_VERSION >= 2015 => Some(&mut flags.sticky),
                LATIN_SMALL_S if ECMA_VERSION >= 2018 => Some(&mut flags.dot_all),
                LATIN_SMALL_D if ECMA_VERSION >= 2022 => Some(&mut flags.has_indices),
                LATIN_SMALL_V if ECMA_VERSION >= 2024 => Some(&mut flags.unicode_sets),
                _ => None,
            };
            if let Some(p) = prop {
                if *p {
                    let s = from_utf16(&self.reader.s[i..=i]);
                    return Err(Self::raise_at(&format!("Duplicated flag '{s}'"), start));
                }
                *p = true;
            } else {
                let s = from_utf16(&self.reader.s[i..=i]);
                return Err(Self::raise_at(&format!("Invalid flag '{s}'"), start));
            }
        }
        Ok(flags)
    }
}
