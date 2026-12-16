//! `getFirstCharAfter` (`regexp-ast-analysis` 0.7.1),
//! ported from `internal/sonar/scslre/regexpastanalysis/nextchar.go`.

use rustc_hash::FxHashMap;

use crate::sonar_rules::shared::regex::{AssertionKind, NodeId, RegexAst, RegexNodeKind};

use super::super::refa::{CharSet, Flags, ScslreError};
use super::basic::{
    MatchingDirection, get_length_range_alternatives, get_matching_direction_from_assertion_kind,
    has_some_descendant, is_empty_backreference, is_strict_backreference, resolved_group,
};
use super::chars::{chars_all, chars_empty, chars_line_terminator, chars_word, to_unicode_set};
use super::follow::{FollowOps, StartMode, follow_paths};

#[derive(Clone, Debug)]
pub struct FirstLookChar {
    pub char: CharSet,
    pub edge: bool,
    pub exact: bool,
}

#[derive(Clone, Debug)]
struct FirstConsumedChar {
    char: CharSet,
    empty: bool,
    exact: bool,
    look: Option<FirstLookChar>,
}

fn first_look_chars_all(flags: Flags) -> FirstLookChar {
    FirstLookChar { char: chars_all(flags), exact: true, edge: true }
}

fn first_look_chars_edge(flags: Flags) -> FirstLookChar {
    FirstLookChar { char: chars_empty(flags), exact: true, edge: true }
}

fn first_look_chars_to_consumed(look: FirstLookChar) -> FirstConsumedChar {
    let max_c = look.char.maximum();
    if !look.edge && look.char.is_empty() {
        return FirstConsumedChar {
            char: CharSet::empty(max_c),
            exact: true,
            empty: false,
            look: None,
        };
    }
    FirstConsumedChar { char: CharSet::empty(max_c), exact: true, empty: true, look: Some(look) }
}

struct InexactCharSet {
    char: CharSet,
    exact: bool,
}

struct CharUnion {
    exact_chars: CharSet,
    inexact_chars: CharSet,
}

impl CharUnion {
    fn new(flags: Flags) -> Self {
        Self { exact_chars: chars_empty(flags), inexact_chars: chars_empty(flags) }
    }

    fn char(&self) -> Result<CharSet, ScslreError> {
        self.exact_chars.union(&self.inexact_chars)
    }

    fn exact(&self) -> bool {
        self.exact_chars.is_superset_of(&self.inexact_chars)
    }

    fn add(&mut self, char_set: &CharSet, exact: bool) -> Result<(), ScslreError> {
        if exact {
            self.exact_chars = self.exact_chars.union(char_set)?;
        } else {
            self.inexact_chars = self.inexact_chars.union(char_set)?;
        }
        Ok(())
    }
}

fn union_inexact(
    left: &InexactCharSet,
    right: &InexactCharSet,
) -> Result<InexactCharSet, ScslreError> {
    let char_set = left.char.union(&right.char)?;
    let exact = if left.exact {
        if right.exact { true } else { left.char.is_superset_of(&right.char) }
    } else if right.exact {
        right.char.is_superset_of(&left.char)
    } else {
        false
    };
    Ok(InexactCharSet { char: char_set, exact })
}

fn intersect_inexact(
    left: &InexactCharSet,
    right: &InexactCharSet,
) -> Result<InexactCharSet, ScslreError> {
    let char_set = left.char.intersect(&right.char)?;
    let exact = (left.exact && right.exact) || char_set.is_empty();
    Ok(InexactCharSet { char: char_set, exact })
}

fn first_consumed_chars_empty_concat(flags: Flags) -> FirstConsumedChar {
    FirstConsumedChar {
        char: chars_empty(flags),
        exact: true,
        empty: true,
        look: Some(first_look_chars_all(flags)),
    }
}

fn to_look(consumed: &FirstConsumedChar) -> Result<FirstLookChar, ScslreError> {
    if consumed.empty
        && let Some(ref look) = consumed.look
    {
        let u = union_inexact(
            &InexactCharSet { char: consumed.char.clone(), exact: consumed.exact },
            &InexactCharSet { char: look.char.clone(), exact: look.exact },
        )?;
        return Ok(FirstLookChar { char: u.char, exact: u.exact, edge: look.edge });
    }
    Ok(FirstLookChar { char: consumed.char.clone(), exact: consumed.exact, edge: false })
}

fn first_consumed_chars_union(
    chars: &[FirstConsumedChar],
    flags: Flags,
) -> Result<FirstConsumedChar, ScslreError> {
    let mut union = CharUnion::new(flags);
    let mut looks: Vec<&FirstLookChar> = Vec::new();
    for item in chars {
        union.add(&item.char, item.exact)?;
        if item.empty
            && let Some(ref look) = item.look
        {
            looks.push(look);
        }
    }
    if !looks.is_empty() {
        if looks.len() == 1 {
            return Ok(FirstConsumedChar {
                char: union.char()?,
                exact: union.exact(),
                empty: true,
                look: Some(looks[0].clone()),
            });
        }
        let mut look_union = CharUnion::new(flags);
        let mut edge = false;
        for look in looks {
            look_union.add(&look.char, look.exact)?;
            edge = edge || look.edge;
        }
        return Ok(FirstConsumedChar {
            char: union.char()?,
            exact: union.exact(),
            empty: true,
            look: Some(FirstLookChar { char: look_union.char()?, exact: look_union.exact(), edge }),
        });
    }
    Ok(FirstConsumedChar { char: union.char()?, exact: union.exact(), empty: false, look: None })
}

fn first_consumed_chars_concat(
    mut next: impl FnMut() -> Result<Option<FirstConsumedChar>, ScslreError>,
    flags: Flags,
) -> Result<FirstConsumedChar, ScslreError> {
    let mut union = CharUnion::new(flags);
    let mut look = first_look_chars_all(flags);

    while let Some(item) = next()? {
        let inter = intersect_inexact(
            &InexactCharSet { char: item.char, exact: item.exact },
            &InexactCharSet { char: look.char.clone(), exact: look.exact },
        )?;
        union.add(&inter.char, inter.exact)?;

        if item.empty {
            let item_look = item.look.unwrap_or_else(|| first_look_chars_all(flags));
            let look_inter = intersect_inexact(
                &InexactCharSet { char: look.char, exact: look.exact },
                &InexactCharSet { char: item_look.char, exact: item_look.exact },
            )?;
            look = FirstLookChar {
                char: look_inter.char,
                exact: look_inter.exact,
                edge: look.edge && item_look.edge,
            };
            if !look.edge && look.char.is_empty() {
                return Ok(FirstConsumedChar {
                    char: union.char()?,
                    exact: union.exact(),
                    empty: false,
                    look: None,
                });
            }
        } else {
            return Ok(FirstConsumedChar {
                char: union.char()?,
                exact: union.exact(),
                empty: false,
                look: None,
            });
        }
    }

    Ok(FirstConsumedChar {
        char: union.char()?,
        exact: union.exact(),
        empty: true,
        look: Some(look),
    })
}

fn make_optional(consumed: FirstConsumedChar) -> FirstConsumedChar {
    let max_c = consumed.char.maximum();
    FirstConsumedChar {
        char: consumed.char,
        exact: consumed.exact,
        empty: true,
        look: Some(FirstLookChar { char: CharSet::all(max_c), exact: true, edge: true }),
    }
}

struct ImplOptions {
    current_word_boundaries: Vec<NodeId>,
    ltr_cache: FxHashMap<NodeId, FirstConsumedChar>,
    rtl_cache: FxHashMap<NodeId, FirstConsumedChar>,
}

impl ImplOptions {
    fn new() -> Self {
        Self {
            current_word_boundaries: Vec::new(),
            ltr_cache: FxHashMap::default(),
            rtl_cache: FxHashMap::default(),
        }
    }

    fn get_cached(&self, element: NodeId, dir: MatchingDirection) -> Option<FirstConsumedChar> {
        match dir {
            MatchingDirection::Ltr => self.ltr_cache.get(&element).cloned(),
            MatchingDirection::Rtl => self.rtl_cache.get(&element).cloned(),
        }
    }

    fn set_cached(&mut self, element: NodeId, dir: MatchingDirection, result: FirstConsumedChar) {
        match dir {
            MatchingDirection::Ltr => {
                self.ltr_cache.insert(element, result);
            }
            MatchingDirection::Rtl => {
                self.rtl_cache.insert(element, result);
            }
        }
    }
}

fn get_first_consumed_char_alternatives_impl(
    ast: &RegexAst,
    alternatives: &[NodeId],
    direction: MatchingDirection,
    flags: Flags,
    options: &mut ImplOptions,
) -> Result<FirstConsumedChar, ScslreError> {
    let mut chars = Vec::with_capacity(alternatives.len());
    for &alt in alternatives {
        chars.push(get_first_consumed_char_impl(ast, alt, direction, flags, options)?);
    }
    first_consumed_chars_union(&chars, flags)
}

fn get_first_consumed_char_impl(
    ast: &RegexAst,
    element: NodeId,
    direction: MatchingDirection,
    flags: Flags,
    options: &mut ImplOptions,
) -> Result<FirstConsumedChar, ScslreError> {
    if let Some(cached) = options.get_cached(element, direction) {
        return Ok(cached);
    }
    let result = get_first_consumed_char_uncached_impl(ast, element, direction, flags, options)?;
    options.set_cached(element, direction, result.clone());
    Ok(result)
}

fn get_first_consumed_char_assertion_impl(
    ast: &RegexAst,
    element: NodeId,
    direction: MatchingDirection,
    flags: Flags,
    options: &mut ImplOptions,
) -> Result<FirstConsumedChar, ScslreError> {
    let misdirected = || {
        first_look_chars_to_consumed(FirstLookChar {
            char: chars_all(flags),
            edge: true,
            exact: false,
        })
    };
    let word_assertion = |negate: bool| {
        let word = chars_word(flags);
        let char_set = if negate { word.negate() } else { word };
        first_look_chars_to_consumed(FirstLookChar { char: char_set, edge: negate, exact: true })
    };

    let RegexNodeKind::Assertion { kind, negate, alternatives } = ast.kind(element) else {
        return Err(ScslreError::new(format!("unexpected node type {}", ast.type_name(element))));
    };

    match *kind {
        AssertionKind::Word => {
            if options.current_word_boundaries.contains(&element) {
                return Ok(misdirected());
            }
            options.current_word_boundaries.push(element);
            let before =
                get_first_char_after_impl(ast, element, direction.invert(), flags, options);
            options.current_word_boundaries.pop();
            let before = before?;

            let word = chars_word(flags);
            if before.edge {
                if before.char.is_disjoint_with(&word) {
                    return Ok(word_assertion(*negate));
                }
                return Ok(misdirected());
            }
            if before.char.is_disjoint_with(&word) {
                return Ok(word_assertion(*negate));
            }
            if before.char.is_subset_of(&word) {
                return Ok(word_assertion(!*negate));
            }
            Ok(misdirected())
        }
        AssertionKind::Start | AssertionKind::End => {
            if get_matching_direction_from_assertion_kind(*kind) == direction {
                if flags.multiline {
                    return Ok(first_look_chars_to_consumed(FirstLookChar {
                        char: chars_line_terminator(flags),
                        edge: true,
                        exact: true,
                    }));
                }
                return Ok(first_look_chars_to_consumed(first_look_chars_edge(flags)));
            }
            Ok(misdirected())
        }
        AssertionKind::Lookahead | AssertionKind::Lookbehind => {
            if get_matching_direction_from_assertion_kind(*kind) == direction {
                if *negate {
                    let has_nested_assertion = has_some_descendant(ast, element, &mut |d| {
                        d != element && matches!(ast.kind(d), RegexNodeKind::Assertion { .. })
                    })?;
                    if has_nested_assertion {
                        return Ok(misdirected());
                    }
                    let first_char = get_first_consumed_char_alternatives_impl(
                        ast,
                        alternatives,
                        direction,
                        flags,
                        options,
                    )?;
                    let rng = get_length_range_alternatives(ast, alternatives, flags)?;
                    if first_char.empty {
                        return Ok(FirstConsumedChar {
                            char: chars_empty(flags),
                            empty: false,
                            exact: true,
                            look: None,
                        });
                    }
                    #[expect(
                        clippy::float_cmp,
                        reason = "exact integer length comparison from JS rng.max !== 1"
                    )]
                    let not_len_one = rng.max != 1.0;
                    if !first_char.exact || not_len_one {
                        return Ok(misdirected());
                    }
                    return Ok(first_look_chars_to_consumed(FirstLookChar {
                        char: first_char.char.negate(),
                        edge: true,
                        exact: true,
                    }));
                }
                let first_char = get_first_consumed_char_alternatives_impl(
                    ast,
                    alternatives,
                    direction,
                    flags,
                    options,
                )?;
                return Ok(first_look_chars_to_consumed(to_look(&first_char)?));
            }
            Ok(misdirected())
        }
    }
}

fn get_first_consumed_char_uncached_impl(
    ast: &RegexAst,
    element: NodeId,
    direction: MatchingDirection,
    flags: Flags,
    options: &mut ImplOptions,
) -> Result<FirstConsumedChar, ScslreError> {
    match ast.kind(element) {
        RegexNodeKind::Assertion { .. } => {
            get_first_consumed_char_assertion_impl(ast, element, direction, flags, options)
        }
        RegexNodeKind::Character { .. }
        | RegexNodeKind::CharacterSet { .. }
        | RegexNodeKind::CharacterClass { .. }
        | RegexNodeKind::ExpressionCharacterClass { .. } => {
            let set = to_unicode_set(ast, element, flags)?;
            Ok(FirstConsumedChar { char: set.into_chars(), empty: false, exact: true, look: None })
        }
        RegexNodeKind::Quantifier { min, max, element: inner, .. } => {
            if *max == 0.0 {
                return Ok(first_consumed_chars_empty_concat(flags));
            }
            let first_char = get_first_consumed_char_impl(ast, *inner, direction, flags, options)?;
            if *min == 0.0 {
                return Ok(make_optional(first_char));
            }
            Ok(first_char)
        }
        RegexNodeKind::Alternative { elements } => {
            let mut i = 0usize;
            first_consumed_chars_concat(
                || {
                    if i >= elements.len() {
                        return Ok(None);
                    }
                    let el = if direction == MatchingDirection::Rtl {
                        elements[elements.len() - 1 - i]
                    } else {
                        elements[i]
                    };
                    i += 1;
                    Ok(Some(get_first_consumed_char_impl(ast, el, direction, flags, options)?))
                },
                flags,
            )
        }
        RegexNodeKind::CapturingGroup { alternatives, .. }
        | RegexNodeKind::Group { alternatives, .. } => {
            get_first_consumed_char_alternatives_impl(ast, alternatives, direction, flags, options)
        }
        RegexNodeKind::Backreference { .. } => {
            if is_empty_backreference(ast, element, flags)? {
                return Ok(first_consumed_chars_empty_concat(flags));
            }
            let group = resolved_group(ast, element)?;
            let mut resolved_char =
                get_first_consumed_char_impl(ast, group, direction, flags, options)?;
            if resolved_char.exact && resolved_char.char.size() > 1 {
                resolved_char.exact = false;
            }
            if is_strict_backreference(ast, element)? {
                return Ok(resolved_char);
            }
            Ok(make_optional(resolved_char))
        }
        _ => Err(ScslreError::new(format!("unexpected node type {}", ast.type_name(element)))),
    }
}

struct AfterOps<'a> {
    ast: &'a RegexAst,
    flags: Flags,
    options: &'a mut ImplOptions,
}

impl FollowOps<FirstConsumedChar> for AfterOps<'_> {
    fn fork(
        &mut self,
        state: &FirstConsumedChar,
        _direction: MatchingDirection,
    ) -> FirstConsumedChar {
        state.clone()
    }

    fn join(
        &mut self,
        states: Vec<FirstConsumedChar>,
        _direction: MatchingDirection,
    ) -> Result<FirstConsumedChar, ScslreError> {
        first_consumed_chars_union(&states, self.flags)
    }

    fn enter(
        &mut self,
        element: NodeId,
        state: FirstConsumedChar,
        direction: MatchingDirection,
    ) -> Result<FirstConsumedChar, ScslreError> {
        let first =
            get_first_consumed_char_impl(self.ast, element, direction, self.flags, self.options)?;
        let mut items = [Some(state), Some(first)].into_iter();
        first_consumed_chars_concat(|| Ok(items.next().flatten()), self.flags)
    }

    fn continue_into(
        &mut self,
        _element: NodeId,
        _state: &FirstConsumedChar,
        _direction: MatchingDirection,
    ) -> bool {
        false
    }

    fn continue_after(
        &mut self,
        _element: NodeId,
        state: &FirstConsumedChar,
        _direction: MatchingDirection,
    ) -> bool {
        state.empty
    }

    fn continue_outside(
        &mut self,
        assertion: NodeId,
        _state: &FirstConsumedChar,
        direction: MatchingDirection,
    ) -> bool {
        match self.ast.kind(assertion) {
            RegexNodeKind::Assertion { kind, .. } => {
                get_matching_direction_from_assertion_kind(*kind) != direction
            }
            _ => false,
        }
    }
}

fn get_first_consumed_char_after_impl(
    ast: &RegexAst,
    after_this: NodeId,
    direction: MatchingDirection,
    flags: Flags,
    options: &mut ImplOptions,
) -> Result<FirstConsumedChar, ScslreError> {
    let mut ops = AfterOps { ast, flags, options };
    follow_paths(
        ast,
        after_this,
        StartMode::Next,
        first_consumed_chars_empty_concat(flags),
        &mut ops,
        Some(direction),
    )
}

pub fn get_first_char_after(
    ast: &RegexAst,
    after_this: NodeId,
    direction: MatchingDirection,
    flags: Flags,
) -> Result<FirstLookChar, ScslreError> {
    let mut options = ImplOptions::new();
    get_first_char_after_impl(ast, after_this, direction, flags, &mut options)
}

fn get_first_char_after_impl(
    ast: &RegexAst,
    after_this: NodeId,
    direction: MatchingDirection,
    flags: Flags,
    options: &mut ImplOptions,
) -> Result<FirstLookChar, ScslreError> {
    let consumed = get_first_consumed_char_after_impl(ast, after_this, direction, flags, options)?;
    to_look(&consumed)
}
