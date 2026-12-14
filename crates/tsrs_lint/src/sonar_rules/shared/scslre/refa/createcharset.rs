//! `JS.createCharSet` and `getCharacterProperty`, ported from
//! `internal/sonar/scslre/refa/createcharset.go`.

use crate::sonar_rules::shared::regex::CharacterSetKind;

use super::charenv::{CharEnv, Flags, get_char_env};
use super::charset::{Char, CharRange, CharSet, MAXIMUM_UNICODE, ScslreError};
use super::unicode_tables::{is_property_of_strings, property_ranges};

#[derive(Clone, Debug)]
pub struct PredefinedCharacterSet {
    pub kind: CharacterSetKind,
    pub negate: bool,
    pub key: String,
    pub value: Option<String>,
    pub strings: bool,
}

#[derive(Clone, Debug)]
pub enum CharSetItem {
    Char(Char),
    Range(CharRange),
    Set(PredefinedCharacterSet),
}

pub fn create_char_set(chars: &[CharSetItem], flags: Flags) -> Result<CharSet, ScslreError> {
    let env = get_char_env(flags);
    let mut ranges: Vec<CharRange> = Vec::new();
    let mut full_case_check = false;

    let add_char = |char_val: Char, ranges: &mut Vec<CharRange>, full_case_check: bool| {
        if env.ignore_case
            && !full_case_check
            && let Some(fold) = env.fold(char_val)
        {
            for &variation in fold {
                ranges.push(CharRange { min: variation, max: variation });
            }
            return;
        }
        ranges.push(CharRange { min: char_val, max: char_val });
    };

    for item in chars {
        match item {
            CharSetItem::Set(set) => {
                let cs = get_predefined_set(set, flags, env)?;
                if cs.is_all() {
                    return Ok(cs);
                }
                ranges.extend_from_slice(cs.ranges());
            }
            CharSetItem::Range(r) => {
                if r.min == r.max {
                    add_char(r.min, &mut ranges, full_case_check);
                } else {
                    if env.ignore_case
                        && !full_case_check
                        && env.case_varying().is_some_and(|cv| !cv.is_disjoint_with_range(*r))
                    {
                        full_case_check = true;
                    }
                    ranges.push(*r);
                }
            }
            CharSetItem::Char(c) => {
                add_char(*c, &mut ranges, full_case_check);
            }
        }
    }

    let cs = env.empty.union_ranges(&ranges)?;
    if !env.ignore_case || !full_case_check {
        return Ok(cs);
    }
    env.with_case_varying_characters(&cs)
}

fn get_predefined_set(
    set: &PredefinedCharacterSet,
    flags: Flags,
    env: &CharEnv,
) -> Result<CharSet, ScslreError> {
    match set.kind {
        CharacterSetKind::Any => {
            if flags.dot_all {
                Ok(env.all.clone())
            } else {
                Ok(env.non_line_terminator.clone())
            }
        }
        CharacterSetKind::Digit => {
            if set.negate {
                Ok(env.non_digit.clone())
            } else {
                Ok(env.digit.clone())
            }
        }
        CharacterSetKind::Space => {
            if set.negate {
                Ok(env.non_space.clone())
            } else {
                Ok(env.space.clone())
            }
        }
        CharacterSetKind::Word => {
            if set.negate {
                Ok(env.non_word.clone())
            } else {
                Ok(env.word.clone())
            }
        }
        CharacterSetKind::Property => {
            if set.strings {
                return Err(ScslreError::new(format!(
                    "The given property {} is a property of strings, which is invalid for 'getCharacterProperty'.",
                    set.key
                )));
            }
            if !env.unicode {
                return Err(ScslreError::new(
                    "Unicode property escapes cannot be used without the u flag.",
                ));
            }
            get_character_property(
                &set.key,
                set.value.as_deref(),
                set.negate,
                env,
                flags.unicode_sets,
            )
        }
    }
}

fn get_character_property(
    key: &str,
    value: Option<&str>,
    negated: bool,
    env: &CharEnv,
    unicode_sets: bool,
) -> Result<CharSet, ScslreError> {
    if value.is_none() && is_property_of_strings(key) {
        return Err(ScslreError::new(format!(
            "The given property {key} is a property of strings, which is invalid for 'getCharacterProperty'."
        )));
    }
    let ranges = property_ranges(key, value)?;
    let set = CharSet::empty(MAXIMUM_UNICODE).union_ranges(&ranges)?;

    if env.ignore_case {
        if unicode_sets {
            let v = env.with_case_varying_characters(&set)?;
            return Ok(if negated { v.negate() } else { v });
        }
        return if negated {
            env.with_case_varying_characters(&set.negate())
        } else {
            env.with_case_varying_characters(&set)
        };
    }
    Ok(if negated { set.negate() } else { set })
}
