//! AST utilities for `scslre` 0.3.0, ported from `internal/sonar/scslre/astutil.go`.

use crate::sonar_rules::shared::regex::{AssertionKind, NodeId, RegexAst, RegexNodeKind};

use super::refa::{CharSet, Flags, ScslreError, UnicodeSet};
use super::regexpastanalysis::{
    self as raa, FollowOps, MatchingDirection, StartMode, follow_paths,
};

#[derive(Clone, Debug)]
pub struct ConsumedRepeatedChar {
    pub consume: CharSet,
    pub assert: CharSet,
}

pub fn concat_consumed_repeated_chars(
    mut next: impl FnMut() -> Result<Option<ConsumedRepeatedChar>, ScslreError>,
    flags: Flags,
) -> Result<ConsumedRepeatedChar, ScslreError> {
    let mut consume = raa::chars_empty(flags);
    let mut assert = raa::chars_all(flags);
    while let Some(char_val) = next()? {
        let union_ca = char_val.consume.union(&char_val.assert)?;
        let left = consume.intersect(&union_ca)?;
        let right = char_val.consume.intersect(&assert)?;
        consume = left.union(&right)?;
        assert = assert.intersect(&char_val.assert)?;
        if assert.is_empty() && consume.is_empty() {
            break;
        }
    }
    Ok(ConsumedRepeatedChar { consume, assert })
}

pub fn concat_slice(
    chars: &[ConsumedRepeatedChar],
    flags: Flags,
) -> Result<ConsumedRepeatedChar, ScslreError> {
    if chars.is_empty() {
        return Ok(ConsumedRepeatedChar {
            consume: raa::chars_empty(flags),
            assert: raa::chars_all(flags),
        });
    }
    if chars.len() == 1 {
        return Ok(chars[0].clone());
    }
    let mut i = 0usize;
    concat_consumed_repeated_chars(
        || {
            if i >= chars.len() {
                return Ok(None);
            }
            let item = chars[i].clone();
            i += 1;
            Ok(Some(item))
        },
        flags,
    )
}

pub fn union_consumed_repeated_chars(
    chars: &[ConsumedRepeatedChar],
    flags: Flags,
) -> Result<ConsumedRepeatedChar, ScslreError> {
    if chars.len() == 1 {
        return Ok(chars[0].clone());
    }
    let empty = raa::chars_empty(flags);
    let mut consume = empty.clone();
    let mut assert = empty;
    for other in chars {
        consume = consume.union(&other.consume)?;
        assert = assert.union(&other.assert)?;
    }
    Ok(ConsumedRepeatedChar { consume, assert })
}

pub fn assert_consumed_repeated_char(
    char_val: &ConsumedRepeatedChar,
) -> Result<ConsumedRepeatedChar, ScslreError> {
    Ok(ConsumedRepeatedChar {
        consume: CharSet::empty(char_val.consume.maximum()),
        assert: char_val.consume.union(&char_val.assert)?,
    })
}

fn unicode_set_to_consumed_repeated_char(unicode: UnicodeSet) -> ConsumedRepeatedChar {
    let empty = CharSet::empty(unicode.maximum());
    ConsumedRepeatedChar { consume: unicode.into_chars(), assert: empty }
}

fn get_consumed_repeated_char_alternatives(
    ast: &RegexAst,
    alternatives: &[NodeId],
    flags: Flags,
) -> Result<ConsumedRepeatedChar, ScslreError> {
    let mut chars = Vec::with_capacity(alternatives.len());
    for &alt in alternatives {
        chars.push(get_consumed_repeated_char(ast, alt, flags)?);
    }
    union_consumed_repeated_chars(&chars, flags)
}

pub fn get_consumed_repeated_char(
    ast: &RegexAst,
    node: NodeId,
    flags: Flags,
) -> Result<ConsumedRepeatedChar, ScslreError> {
    match ast.kind(node) {
        RegexNodeKind::Alternative { elements } => {
            let mut i = 0usize;
            concat_consumed_repeated_chars(
                || {
                    if i >= elements.len() {
                        return Ok(None);
                    }
                    let el = elements[i];
                    i += 1;
                    Ok(Some(get_consumed_repeated_char(ast, el, flags)?))
                },
                flags,
            )
        }
        RegexNodeKind::Assertion { kind, negate, alternatives } => match *kind {
            AssertionKind::Start | AssertionKind::End => {
                if flags.multiline {
                    Ok(ConsumedRepeatedChar {
                        consume: raa::chars_empty(flags),
                        assert: raa::chars_line_terminator(flags),
                    })
                } else {
                    Ok(ConsumedRepeatedChar {
                        consume: raa::chars_empty(flags),
                        assert: raa::chars_empty(flags),
                    })
                }
            }
            AssertionKind::Word => {
                let word = raa::chars_word(flags);
                let non_word = word.negate();
                for direction in [MatchingDirection::Ltr, MatchingDirection::Rtl] {
                    let after = raa::get_first_char_after(ast, node, direction, flags)?;
                    if !after.edge {
                        if after.char.is_subset_of(&word) {
                            let assert = if *negate { word } else { non_word };
                            return Ok(ConsumedRepeatedChar {
                                consume: raa::chars_empty(flags),
                                assert,
                            });
                        }
                        if after.char.is_subset_of(&non_word) {
                            let assert = if *negate { non_word } else { word };
                            return Ok(ConsumedRepeatedChar {
                                consume: raa::chars_empty(flags),
                                assert,
                            });
                        }
                    }
                }
                if *negate {
                    Ok(ConsumedRepeatedChar {
                        consume: raa::chars_empty(flags),
                        assert: raa::chars_all(flags),
                    })
                } else {
                    Ok(ConsumedRepeatedChar {
                        consume: raa::chars_empty(flags),
                        assert: raa::chars_empty(flags),
                    })
                }
            }
            AssertionKind::Lookahead | AssertionKind::Lookbehind => {
                let alts = get_consumed_repeated_char_alternatives(ast, alternatives, flags)?;
                let assert = assert_consumed_repeated_char(&alts)?;
                if *negate {
                    Ok(ConsumedRepeatedChar {
                        consume: raa::chars_empty(flags),
                        assert: assert.assert.negate(),
                    })
                } else {
                    Ok(assert)
                }
            }
        },
        RegexNodeKind::CapturingGroup { alternatives, .. }
        | RegexNodeKind::Group { alternatives, .. }
        | RegexNodeKind::Pattern { alternatives } => {
            get_consumed_repeated_char_alternatives(ast, alternatives, flags)
        }
        RegexNodeKind::Character { .. }
        | RegexNodeKind::CharacterClass { .. }
        | RegexNodeKind::CharacterSet { .. }
        | RegexNodeKind::ExpressionCharacterClass { .. }
        | RegexNodeKind::ClassIntersection { .. }
        | RegexNodeKind::ClassSubtraction { .. }
        | RegexNodeKind::ClassStringDisjunction { .. }
        | RegexNodeKind::StringAlternative { .. } => {
            Ok(unicode_set_to_consumed_repeated_char(raa::to_unicode_set(ast, node, flags)?))
        }
        RegexNodeKind::Quantifier { min, max, element, .. } => {
            if *max == 0.0 {
                return Ok(ConsumedRepeatedChar {
                    consume: raa::chars_empty(flags),
                    assert: raa::chars_all(flags),
                });
            }
            if *min == 0.0 {
                let inner = get_consumed_repeated_char(ast, *element, flags)?;
                return Ok(ConsumedRepeatedChar {
                    consume: inner.consume,
                    assert: raa::chars_all(flags),
                });
            }
            get_consumed_repeated_char(ast, *element, flags)
        }
        RegexNodeKind::RegExpLiteral { pattern, .. } => {
            get_consumed_repeated_char(ast, *pattern, flags)
        }
        RegexNodeKind::Backreference { .. } => {
            if raa::is_empty_backreference(ast, node, flags)? {
                return Ok(ConsumedRepeatedChar {
                    consume: raa::chars_empty(flags),
                    assert: raa::chars_all(flags),
                });
            }
            let group = raa::resolved_group(ast, node)?;
            let char_val = get_consumed_repeated_char(ast, group, flags)?;
            if raa::is_strict_backreference(ast, node)? {
                return Ok(char_val);
            }
            Ok(ConsumedRepeatedChar { consume: char_val.consume, assert: raa::chars_all(flags) })
        }
        RegexNodeKind::CharacterClassRange { .. } | RegexNodeKind::Flags(_) => {
            Err(ScslreError::new("This doesn't make any sense"))
        }
        _ => Err(ScslreError::new(format!("unexpected node type {}", ast.type_name(node)))),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReachState {
    Continue,
    Found,
    Stop,
}

struct ReachChildOps<'a> {
    ast: &'a RegexAst,
    parent: NodeId,
    child: NodeId,
    repeated_char: &'a CharSet,
    flags: Flags,
}

impl FollowOps<ReachState> for ReachChildOps<'_> {
    fn fork(&mut self, state: &ReachState, _direction: MatchingDirection) -> ReachState {
        *state
    }

    fn join(
        &mut self,
        states: Vec<ReachState>,
        _direction: MatchingDirection,
    ) -> Result<ReachState, ScslreError> {
        let mut every = true;
        let mut some = false;
        for s in states {
            if s != ReachState::Stop {
                every = false;
            }
            if s == ReachState::Found {
                some = true;
            }
        }
        if every {
            Ok(ReachState::Stop)
        } else if some {
            Ok(ReachState::Found)
        } else {
            Ok(ReachState::Continue)
        }
    }

    fn on_assert(
        &mut self,
        state: ReachState,
        _direction: MatchingDirection,
        assertion: ReachState,
        _assertion_direction: MatchingDirection,
    ) -> Result<ReachState, ScslreError> {
        Ok(if assertion == ReachState::Found { assertion } else { state })
    }

    fn continue_after(
        &mut self,
        e: NodeId,
        state: &ReachState,
        _direction: MatchingDirection,
    ) -> bool {
        e != self.parent && *state == ReachState::Continue
    }

    fn continue_into(
        &mut self,
        _element: NodeId,
        state: &ReachState,
        _direction: MatchingDirection,
    ) -> bool {
        *state == ReachState::Continue
    }

    fn enter(
        &mut self,
        element: NodeId,
        state: ReachState,
        _direction: MatchingDirection,
    ) -> Result<ReachState, ScslreError> {
        Ok(if element == self.child { ReachState::Found } else { state })
    }

    fn leave(
        &mut self,
        element: NodeId,
        state: ReachState,
        _direction: MatchingDirection,
    ) -> Result<ReachState, ScslreError> {
        if state != ReachState::Continue {
            return Ok(state);
        }
        match self.ast.kind(element) {
            RegexNodeKind::Assertion { .. }
            | RegexNodeKind::Backreference { .. }
            | RegexNodeKind::Character { .. }
            | RegexNodeKind::CharacterClass { .. }
            | RegexNodeKind::CharacterSet { .. }
            | RegexNodeKind::ExpressionCharacterClass { .. } => {
                let element_char = get_consumed_repeated_char(self.ast, element, self.flags)?;
                let combined_char = element_char.consume.union(&element_char.assert)?;
                if self.repeated_char.is_subset_of(&combined_char) {
                    Ok(ReachState::Continue)
                } else {
                    Ok(ReachState::Stop)
                }
            }
            RegexNodeKind::CapturingGroup { .. }
            | RegexNodeKind::Group { .. }
            | RegexNodeKind::Quantifier { .. } => Ok(state),
            _ => Err(ScslreError::new(format!(
                "unexpected element type {}",
                self.ast.type_name(element)
            ))),
        }
    }
}

pub fn can_reach_child(
    ast: &RegexAst,
    parent: NodeId,
    child: NodeId,
    repeated_char: &CharSet,
    direction: MatchingDirection,
    flags: Flags,
) -> Result<bool, ScslreError> {
    let mut ops = ReachChildOps { ast, parent, child, repeated_char, flags };
    let res = follow_paths(
        ast,
        parent,
        StartMode::Enter,
        ReachState::Continue,
        &mut ops,
        Some(direction),
    )?;
    Ok(res == ReachState::Found)
}

pub fn is_stared(ast: &RegexAst, element: NodeId) -> bool {
    let mut max_val = raa::get_effective_maximum_repetition(ast, element);
    if let RegexNodeKind::Quantifier { max, .. } = ast.kind(element) {
        max_val *= *max;
    }
    max_val > 20.0
}
