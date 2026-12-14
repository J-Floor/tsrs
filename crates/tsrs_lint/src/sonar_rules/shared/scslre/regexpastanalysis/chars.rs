//! Character set helpers (`regexp-ast-analysis` 0.7.1),
//! ported from `internal/sonar/scslre/regexpastanalysis/chars.go`.

use crate::sonar_rules::shared::regex::{CharacterSetKind, NodeId, RegexAst};

use super::super::refa::{
    self, Char, CharSet, CharSetItem, Flags, MAXIMUM_UNICODE, MAXIMUM_UTF16,
    PredefinedCharacterSet, ScslreError, UnicodeSet,
};

pub fn chars_max_char(flags: Flags) -> Char {
    if flags.is_unicode_mode() { MAXIMUM_UNICODE } else { MAXIMUM_UTF16 }
}

pub fn chars_empty(flags: Flags) -> CharSet {
    CharSet::empty(chars_max_char(flags))
}

pub fn chars_all(flags: Flags) -> CharSet {
    CharSet::all(chars_max_char(flags))
}

pub fn chars_line_terminator(flags: Flags) -> CharSet {
    refa::create_char_set(
        &[CharSetItem::Set(PredefinedCharacterSet {
            kind: CharacterSetKind::Any,
            negate: false,
            key: String::new(),
            value: None,
            strings: false,
        })],
        Flags { unicode: flags.is_unicode_mode(), ..Flags::default() },
    )
    .expect("valid line terminator set")
    .negate()
}

pub fn chars_word(flags: Flags) -> CharSet {
    let f = if flags.is_unicode_mode() {
        Flags { unicode: true, ignore_case: flags.ignore_case, ..Flags::default() }
    } else {
        Flags::default()
    };
    refa::create_char_set(
        &[CharSetItem::Set(PredefinedCharacterSet {
            kind: CharacterSetKind::Word,
            negate: false,
            key: String::new(),
            value: None,
            strings: false,
        })],
        f,
    )
    .expect("valid word set")
}

pub fn to_unicode_set(
    ast: &RegexAst,
    element: NodeId,
    flags: Flags,
) -> Result<UnicodeSet, ScslreError> {
    if !flags.is_valid() {
        return Err(ScslreError::new("Invalid flags."));
    }
    refa::parse_unicode_set(ast, element, flags)
}
