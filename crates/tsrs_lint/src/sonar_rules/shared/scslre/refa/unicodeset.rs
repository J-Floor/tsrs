//! `UnicodeSet` and AST-to-character-set compiler (`refa` 0.12.1),
//! ported from `internal/sonar/scslre/refa/unicodeset.go`.

use crate::sonar_rules::shared::regex::{
    CharacterSetKind, FlagsData, NodeId, RegexAst, RegexNodeKind,
};

use super::charenv::{Flags, get_char_env};
use super::charset::{Char, CharRange, CharSet, MAXIMUM_UNICODE, ScslreError, sorted_copy};
use super::createcharset::{CharSetItem, PredefinedCharacterSet, create_char_set};

/// `refa`'s `UnicodeSet` (single-character subset without strings).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnicodeSet {
    chars: CharSet,
}

impl UnicodeSet {
    pub fn empty(maximum: Char) -> Self {
        Self { chars: CharSet::empty(maximum) }
    }

    pub fn from_chars(chars: CharSet) -> Self {
        Self { chars }
    }

    pub fn chars(&self) -> &CharSet {
        &self.chars
    }

    pub fn into_chars(self) -> CharSet {
        self.chars
    }

    pub fn maximum(&self) -> Char {
        self.chars.maximum()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn union(&self, other: &Self) -> Result<Self, ScslreError> {
        Ok(Self { chars: self.chars.union(&other.chars)? })
    }

    pub fn intersect(&self, other: &Self) -> Result<Self, ScslreError> {
        Ok(Self { chars: self.chars.intersect(&other.chars)? })
    }

    pub fn without(&self, other: &Self) -> Result<Self, ScslreError> {
        Ok(Self { chars: self.chars.without(&other.chars)? })
    }

    pub fn get_length_range(&self) -> Option<(usize, usize)> {
        if self.chars.is_empty() { None } else { Some((1, 1)) }
    }
}

pub fn flags_from_ast(f: FlagsData) -> Flags {
    Flags {
        dot_all: f.dot_all,
        global: f.global,
        has_indices: f.has_indices,
        ignore_case: f.ignore_case,
        multiline: f.multiline,
        sticky: f.sticky,
        unicode: f.unicode,
        unicode_sets: f.unicode_sets,
    }
}

pub fn parse_unicode_set(
    ast: &RegexAst,
    element: NodeId,
    flags: Flags,
) -> Result<UnicodeSet, ScslreError> {
    if !flags.unicode_sets {
        match ast.kind(element) {
            RegexNodeKind::ExpressionCharacterClass { .. }
            | RegexNodeKind::ClassIntersection { .. }
            | RegexNodeKind::ClassSubtraction { .. }
            | RegexNodeKind::ClassStringDisjunction { .. }
            | RegexNodeKind::StringAlternative { .. }
            | RegexNodeKind::CharacterClass { unicode_sets: true, .. }
            | RegexNodeKind::CharacterSet {
                kind: CharacterSetKind::Property, strings: true, ..
            } => {
                return Err(ScslreError::new(
                    "Invalid flags. The AST contains elements exclusive to Unicode-sets mode even though the `v` flag is not set.",
                ));
            }
            _ => {}
        }
        return Ok(UnicodeSet::from_chars(parse_char_set(ast, element, flags)?));
    }
    if matches!(ast.kind(element), RegexNodeKind::CharacterClass { unicode_sets: false, .. }) {
        return Err(ScslreError::new(
            "Invalid flags. The AST contains elements exclusive to non-Unicode-sets mode even though the `v` flag is set.",
        ));
    }
    compile_element(ast, element, flags)
}

fn compile_element(
    ast: &RegexAst,
    element: NodeId,
    flags: Flags,
) -> Result<UnicodeSet, ScslreError> {
    match ast.kind(element) {
        RegexNodeKind::Character { value } => {
            Ok(UnicodeSet::from_chars(create_char_set_from_char(*value, flags)?))
        }
        RegexNodeKind::CharacterClassRange { min, max } => {
            let min_val = ast.character_value(*min).unwrap_or(0);
            let max_val = ast.character_value(*max).unwrap_or(0);
            Ok(UnicodeSet::from_chars(create_char_set(
                &[CharSetItem::Range(CharRange { min: min_val, max: max_val })],
                flags,
            )?))
        }
        RegexNodeKind::CharacterSet { kind, negate, strings, key, value } => {
            if *kind == CharacterSetKind::Property && *strings {
                return Err(ScslreError::unsupported(format!(
                    "Properties of strings (\\p{{{key}}} with the v flag) are not supported."
                )));
            }
            let predef = PredefinedCharacterSet {
                kind: *kind,
                negate: *negate,
                key: key.clone(),
                value: value.clone(),
                strings: *strings,
            };
            Ok(UnicodeSet::from_chars(create_char_set(&[CharSetItem::Set(predef)], flags)?))
        }
        RegexNodeKind::CharacterClass { negate, elements, .. } => {
            let chars = compile_class_element(ast, elements, flags)?;
            if *negate {
                Ok(UnicodeSet::from_chars(chars.chars.negate()))
            } else {
                Ok(chars)
            }
        }
        RegexNodeKind::ClassIntersection { left, right } => {
            let l = compile_element(ast, *left, flags)?;
            let r = compile_element(ast, *right, flags)?;
            l.intersect(&r)
        }
        RegexNodeKind::ClassSubtraction { left, right } => {
            let l = compile_element(ast, *left, flags)?;
            let r = compile_element(ast, *right, flags)?;
            l.without(&r)
        }
        RegexNodeKind::ExpressionCharacterClass { negate, expression } => {
            let expr = compile_element(ast, *expression, flags)?;
            if *negate {
                Ok(UnicodeSet::from_chars(expr.chars.negate()))
            } else {
                Ok(expr)
            }
        }
        RegexNodeKind::ClassStringDisjunction { alternatives } => {
            let env = get_char_env(flags);
            let mut chars = Vec::new();
            for &alt in alternatives {
                let RegexNodeKind::StringAlternative { elements } = ast.kind(alt) else {
                    return Err(ScslreError::new("Unsupported element"));
                };
                if elements.len() != 1 {
                    return Err(ScslreError::unsupported(
                        "String alternatives of \\q{...} with other than one character are not supported.",
                    ));
                }
                let val = ast.character_value(elements[0]).unwrap_or(0);
                chars.push(CharSetItem::Char(val));
            }
            let mut char_set = if chars.is_empty() {
                env.empty.clone()
            } else {
                create_char_set(&chars, flags)?
            };
            if env.ignore_case {
                char_set = env.with_case_varying_characters(&char_set)?;
            }
            Ok(UnicodeSet::from_chars(char_set))
        }
        RegexNodeKind::StringAlternative { elements } => {
            if elements.len() != 1 {
                return Err(ScslreError::unsupported(
                    "String alternatives with other than one character are not supported.",
                ));
            }
            let val = ast.character_value(elements[0]).unwrap_or(0);
            Ok(UnicodeSet::from_chars(char_case_folding_to_char_set(val, flags)?))
        }
        _ => Err(ScslreError::new("Unsupported element")),
    }
}

fn compile_class_element(
    ast: &RegexAst,
    elements: &[NodeId],
    flags: Flags,
) -> Result<UnicodeSet, ScslreError> {
    let empty = UnicodeSet::empty(MAXIMUM_UNICODE);
    if elements.is_empty() {
        return Ok(empty);
    }
    if elements.len() == 1 {
        return compile_element(ast, elements[0], flags);
    }

    let mut single_chars = Vec::new();
    let mut with_strings = Vec::new();

    for &e in elements {
        match ast.kind(e) {
            RegexNodeKind::Character { value } => single_chars.push(CharSetItem::Char(*value)),
            RegexNodeKind::CharacterClassRange { min, max } => {
                let min_val = ast.character_value(*min).unwrap_or(0);
                let max_val = ast.character_value(*max).unwrap_or(0);
                single_chars.push(CharSetItem::Range(CharRange { min: min_val, max: max_val }));
            }
            RegexNodeKind::CharacterSet { kind, negate, strings, key, value } => {
                if *kind == CharacterSetKind::Property && *strings {
                    with_strings.push(compile_element(ast, e, flags)?);
                } else {
                    single_chars.push(CharSetItem::Set(PredefinedCharacterSet {
                        kind: *kind,
                        negate: *negate,
                        key: key.clone(),
                        value: value.clone(),
                        strings: *strings,
                    }));
                }
            }
            _ => with_strings.push(compile_element(ast, e, flags)?),
        }
    }

    let chars = UnicodeSet::from_chars(create_char_set(&single_chars, flags)?);
    if with_strings.is_empty() {
        return Ok(chars);
    }
    let mut acc = empty;
    for ws in &with_strings {
        acc = acc.union(ws)?;
    }
    acc.union(&chars)
}

pub fn parse_char_set(
    ast: &RegexAst,
    element: NodeId,
    flags: Flags,
) -> Result<CharSet, ScslreError> {
    match ast.kind(element) {
        RegexNodeKind::Character { value } => create_char_set_from_char(*value, flags),
        RegexNodeKind::CharacterClassRange { min, max } => {
            let min_val = ast.character_value(*min).unwrap_or(0);
            let max_val = ast.character_value(*max).unwrap_or(0);
            create_char_set(
                &[CharSetItem::Range(CharRange { min: min_val, max: max_val })],
                flags,
            )
        }
        RegexNodeKind::CharacterSet { kind, negate, strings, key, value } => create_char_set(
            &[CharSetItem::Set(PredefinedCharacterSet {
                kind: *kind,
                negate: *negate,
                key: key.clone(),
                value: value.clone(),
                strings: *strings,
            })],
            flags,
        ),
        RegexNodeKind::CharacterClass { negate, elements, .. } => {
            let mut items = Vec::with_capacity(elements.len());
            for &c in elements {
                match ast.kind(c) {
                    RegexNodeKind::Character { value } => items.push(CharSetItem::Char(*value)),
                    RegexNodeKind::CharacterClassRange { min, max } => {
                        let min_val = ast.character_value(*min).unwrap_or(0);
                        let max_val = ast.character_value(*max).unwrap_or(0);
                        items.push(CharSetItem::Range(CharRange { min: min_val, max: max_val }));
                    }
                    RegexNodeKind::CharacterSet { kind, negate, strings, key, value } => {
                        items.push(CharSetItem::Set(PredefinedCharacterSet {
                            kind: *kind,
                            negate: *negate,
                            key: key.clone(),
                            value: value.clone(),
                            strings: *strings,
                        }));
                    }
                    _ => return Err(ScslreError::new("Unsupported element")),
                }
            }
            let characters = create_char_set(&items, flags)?;
            Ok(if *negate { characters.negate() } else { characters })
        }
        _ => Err(ScslreError::new("Unsupported element")),
    }
}

fn create_char_set_from_char(char_val: Char, flags: Flags) -> Result<CharSet, ScslreError> {
    let env = get_char_env(flags);
    if env.ignore_case
        && let Some(eq_class) = env.fold(char_val)
    {
        return CharSet::from_characters(env.max_character, &sorted_copy(eq_class));
    }
    CharSet::from_character(env.max_character, char_val)
}

fn char_case_folding_to_char_set(char_val: Char, flags: Flags) -> Result<CharSet, ScslreError> {
    create_char_set_from_char(char_val, flags)
}
