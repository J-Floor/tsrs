//! Flag environments and predefined character sets for `refa`,
//! ported from `internal/sonar/scslre/refa/charenv.go`.

use std::sync::LazyLock;

use rustc_hash::FxHashSet;

use super::charset::{Char, CharRange, CharSet, MAXIMUM_UNICODE, MAXIMUM_UTF16, ScslreError};
use super::unicode_tables::{CaseFolding, unicode_case_folding, utf16_case_folding};

/// `refa`'s `UncheckedFlags`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub dot_all: bool,
    pub global: bool,
    pub has_indices: bool,
    pub ignore_case: bool,
    pub multiline: bool,
    pub sticky: bool,
    pub unicode: bool,
    pub unicode_sets: bool,
}

impl Flags {
    pub fn is_valid(self) -> bool {
        !(self.unicode && self.unicode_sets)
    }

    pub fn is_unicode_mode(self) -> bool {
        self.unicode || self.unicode_sets
    }
}

/// Predefined character sets and case-folding table for one `(unicode, ignore_case)` mode.
pub struct CharEnv {
    pub max_character: Char,
    pub all: CharSet,
    pub empty: CharSet,
    pub line_terminator: CharSet,
    pub non_line_terminator: CharSet,
    pub space: CharSet,
    pub non_space: CharSet,
    pub digit: CharSet,
    pub non_digit: CharSet,
    pub word: CharSet,
    pub non_word: CharSet,
    pub ignore_case: bool,
    pub unicode: bool,
    case_folding: Option<&'static CaseFolding>,
}

impl CharEnv {
    pub fn fold(&self, c: Char) -> Option<&'static [i32]> {
        self.case_folding?.fold(c)
    }

    pub fn case_varying(&self) -> Option<&CharSet> {
        self.case_folding.map(|cf| &cf.varying)
    }

    pub fn with_case_varying_characters(&self, cs: &CharSet) -> Result<CharSet, ScslreError> {
        let Some(folding) = self.case_folding else {
            return Ok(cs.clone());
        };
        with_case_varying_characters(cs, folding)
    }
}

fn with_case_varying_characters(
    cs: &CharSet,
    folding: &CaseFolding,
) -> Result<CharSet, ScslreError> {
    if cs.is_superset_of(&folding.varying) {
        return Ok(cs.clone());
    }
    let actual = cs.intersect(&folding.varying)?;
    if actual.is_empty() {
        return Ok(cs.clone());
    }
    let mut seen = FxHashSet::default();
    let mut variations = Vec::new();
    for r in actual.ranges() {
        for i in r.min..=r.max {
            if let Some(cls) = folding.fold(i) {
                for &v in cls {
                    if seen.insert(v) {
                        variations.push(v);
                    }
                }
            }
        }
    }
    variations.sort_unstable();
    let var_set = CharSet::from_characters(cs.maximum(), &variations)?;
    cs.union(&var_set)
}

const DIGIT_RANGES: &[CharRange] = &[CharRange { min: 0x30, max: 0x39 }];
const SPACE_RANGES: &[CharRange] = &[
    CharRange { min: 0x09, max: 0x0d },
    CharRange { min: 0x20, max: 0x20 },
    CharRange { min: 0xa0, max: 0xa0 },
    CharRange { min: 0x1680, max: 0x1680 },
    CharRange { min: 0x2000, max: 0x200a },
    CharRange { min: 0x2028, max: 0x2029 },
    CharRange { min: 0x202f, max: 0x202f },
    CharRange { min: 0x205f, max: 0x205f },
    CharRange { min: 0x3000, max: 0x3000 },
    CharRange { min: 0xfeff, max: 0xfeff },
];
const WORD_RANGES: &[CharRange] = &[
    CharRange { min: 0x30, max: 0x39 },
    CharRange { min: 0x41, max: 0x5a },
    CharRange { min: 0x5f, max: 0x5f },
    CharRange { min: 0x61, max: 0x7a },
];
const LINE_TERMINATOR_RANGES: &[CharRange] = &[
    CharRange { min: 0x0a, max: 0x0a },
    CharRange { min: 0x0d, max: 0x0d },
    CharRange { min: 0x2028, max: 0x2029 },
];

fn new_char_env(maximum: Char, ignore_case: bool, unicode: bool) -> CharEnv {
    let empty = CharSet::empty(maximum);
    let all = CharSet::all(maximum);
    let line_terminator = empty.union_ranges(LINE_TERMINATOR_RANGES).expect("valid ranges");
    let non_line_terminator = line_terminator.negate();
    let space = empty.union_ranges(SPACE_RANGES).expect("valid ranges");
    let non_space = space.negate();
    let digit = empty.union_ranges(DIGIT_RANGES).expect("valid ranges");
    let non_digit = digit.negate();
    let mut word = empty.union_ranges(WORD_RANGES).expect("valid ranges");
    let case_folding = if ignore_case {
        if unicode {
            let cf = unicode_case_folding();
            word = with_case_varying_characters(&word, cf).expect("valid word folding");
            Some(cf)
        } else {
            Some(utf16_case_folding())
        }
    } else {
        None
    };
    let non_word = word.negate();
    CharEnv {
        max_character: maximum,
        all,
        empty,
        line_terminator,
        non_line_terminator,
        space,
        non_space,
        digit,
        non_digit,
        word,
        non_word,
        ignore_case,
        unicode,
        case_folding,
    }
}

static CHAR_ENV: LazyLock<CharEnv> = LazyLock::new(|| new_char_env(MAXIMUM_UTF16, false, false));
static CHAR_ENV_I: LazyLock<CharEnv> = LazyLock::new(|| new_char_env(MAXIMUM_UTF16, true, false));
static CHAR_ENV_U: LazyLock<CharEnv> = LazyLock::new(|| new_char_env(MAXIMUM_UNICODE, false, true));
static CHAR_ENV_IU: LazyLock<CharEnv> = LazyLock::new(|| new_char_env(MAXIMUM_UNICODE, true, true));

pub fn get_char_env(flags: Flags) -> &'static CharEnv {
    if flags.unicode || flags.unicode_sets {
        if flags.ignore_case { &CHAR_ENV_IU } else { &CHAR_ENV_U }
    } else if flags.ignore_case {
        &CHAR_ENV_I
    } else {
        &CHAR_ENV
    }
}
