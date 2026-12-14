//! Basic AST analysis helpers (`regexp-ast-analysis` 0.7.1),
//! ported from `internal/sonar/scslre/regexpastanalysis/basic.go`.

use rustc_hash::FxHashSet;

use crate::sonar_rules::shared::regex::{
    AssertionKind, CharacterSetKind, NodeId, RegexAst, RegexNodeKind,
};

use super::super::refa::{Flags, ScslreError, UnicodeSet};
use super::chars::to_unicode_set;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatchingDirection {
    Ltr,
    Rtl,
}

impl MatchingDirection {
    #[must_use]
    pub fn invert(self) -> Self {
        match self {
            Self::Ltr => Self::Rtl,
            Self::Rtl => Self::Ltr,
        }
    }
}

pub fn has_some_ancestor(
    ast: &RegexAst,
    node: NodeId,
    mut condition: impl FnMut(NodeId) -> bool,
) -> bool {
    let mut parent = ast.parent(node);
    while let Some(p) = parent {
        if condition(p) {
            return true;
        }
        parent = ast.parent(p);
    }
    false
}

pub fn has_some_ancestor_node(ast: &RegexAst, node: NodeId, ancestor: NodeId) -> bool {
    has_some_ancestor(ast, node, |p| p == ancestor)
}

pub fn has_some_descendant(
    ast: &RegexAst,
    node: NodeId,
    condition: &mut impl FnMut(NodeId) -> bool,
) -> Result<bool, ScslreError> {
    if condition(node) {
        return Ok(true);
    }
    match ast.kind(node) {
        RegexNodeKind::Alternative { elements }
        | RegexNodeKind::CharacterClass { elements, .. }
        | RegexNodeKind::StringAlternative { elements } => {
            for &el in elements {
                if has_some_descendant(ast, el, condition)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        RegexNodeKind::Assertion { kind, alternatives, .. } => {
            if kind.is_lookaround() {
                for &alt in alternatives {
                    if has_some_descendant(ast, alt, condition)? {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        }
        RegexNodeKind::CapturingGroup { alternatives, .. }
        | RegexNodeKind::Group { alternatives, .. }
        | RegexNodeKind::Pattern { alternatives }
        | RegexNodeKind::ClassStringDisjunction { alternatives } => {
            for &alt in alternatives {
                if has_some_descendant(ast, alt, condition)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        RegexNodeKind::ClassIntersection { left, right }
        | RegexNodeKind::ClassSubtraction { left, right } => Ok(
            has_some_descendant(ast, *left, condition)?
                || has_some_descendant(ast, *right, condition)?,
        ),
        RegexNodeKind::ExpressionCharacterClass { expression, .. } => {
            has_some_descendant(ast, *expression, condition)
        }
        RegexNodeKind::CharacterClassRange { min, max } => Ok(
            has_some_descendant(ast, *min, condition)?
                || has_some_descendant(ast, *max, condition)?,
        ),
        RegexNodeKind::Quantifier { element, .. } => has_some_descendant(ast, *element, condition),
        RegexNodeKind::RegExpLiteral { pattern, flags } => Ok(
            has_some_descendant(ast, *pattern, condition)?
                || has_some_descendant(ast, *flags, condition)?,
        ),
        RegexNodeKind::Backreference { .. }
        | RegexNodeKind::Character { .. }
        | RegexNodeKind::CharacterSet { .. }
        | RegexNodeKind::Flags(_) => Ok(false),
        _ => Err(ScslreError::new(format!("unexpected node type {}", ast.type_name(node)))),
    }
}

pub fn get_matching_direction(ast: &RegexAst, node: NodeId) -> MatchingDirection {
    let mut closest_lookaround: Option<AssertionKind> = None;
    has_some_ancestor(ast, node, |a| {
        if let RegexNodeKind::Assertion { kind, .. } = ast.kind(a) {
            closest_lookaround = Some(*kind);
            return true;
        }
        false
    });
    match closest_lookaround {
        None | Some(AssertionKind::Lookahead) => MatchingDirection::Ltr,
        _ => MatchingDirection::Rtl,
    }
}

pub fn get_matching_direction_from_assertion_kind(kind: AssertionKind) -> MatchingDirection {
    if matches!(kind, AssertionKind::End | AssertionKind::Lookahead) {
        MatchingDirection::Ltr
    } else {
        MatchingDirection::Rtl
    }
}

fn character_is_empty(
    ast: &RegexAst,
    element: NodeId,
    flags: Flags,
) -> Result<bool, ScslreError> {
    match ast.kind(element) {
        RegexNodeKind::Character { .. }
        | RegexNodeKind::CharacterSet { .. }
        | RegexNodeKind::CharacterClassRange { .. } => Ok(false),
        RegexNodeKind::CharacterClass { unicode_sets, negate, elements } => {
            if !(*unicode_sets && !*negate && !elements.is_empty()) {
                return Ok(false);
            }
            for &c in elements {
                if !character_is_empty(ast, c, flags)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        RegexNodeKind::ExpressionCharacterClass { negate, expression } => {
            Ok(!*negate && character_is_empty(ast, *expression, flags)?)
        }
        RegexNodeKind::ClassIntersection { .. } | RegexNodeKind::ClassSubtraction { .. } => {
            let set = to_unicode_set(ast, element, flags)?;
            Ok(matches!(set.get_length_range(), Some((0, 0))))
        }
        RegexNodeKind::ClassStringDisjunction { alternatives } => {
            for &a in alternatives {
                if !character_is_empty(ast, a, flags)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        RegexNodeKind::StringAlternative { elements } => Ok(elements.is_empty()),
        _ => Err(ScslreError::new(format!("unexpected node type {}", ast.type_name(element)))),
    }
}

pub fn is_zero_length(
    ast: &RegexAst,
    element: NodeId,
    flags: Flags,
) -> Result<bool, ScslreError> {
    match ast.kind(element) {
        RegexNodeKind::Alternative { elements } => {
            for &c in elements {
                if !is_zero_length(ast, c, flags)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        RegexNodeKind::Assertion { .. } => Ok(true),
        RegexNodeKind::Character { .. }
        | RegexNodeKind::CharacterSet { .. }
        | RegexNodeKind::CharacterClassRange { .. }
        | RegexNodeKind::CharacterClass { .. }
        | RegexNodeKind::ExpressionCharacterClass { .. }
        | RegexNodeKind::ClassIntersection { .. }
        | RegexNodeKind::ClassSubtraction { .. }
        | RegexNodeKind::ClassStringDisjunction { .. }
        | RegexNodeKind::StringAlternative { .. } => character_is_empty(ast, element, flags),
        RegexNodeKind::Quantifier { max, element: inner, .. } => {
            Ok(*max == 0.0 || is_zero_length(ast, *inner, flags)?)
        }
        RegexNodeKind::Backreference { .. } => is_empty_backreference(ast, element, flags),
        RegexNodeKind::CapturingGroup { alternatives, .. }
        | RegexNodeKind::Group { alternatives, .. } => {
            is_zero_length_alternatives(ast, alternatives, flags)
        }
        _ => Err(ScslreError::new(format!("unexpected node type {}", ast.type_name(element)))),
    }
}

fn is_zero_length_alternatives(
    ast: &RegexAst,
    alternatives: &[NodeId],
    flags: Flags,
) -> Result<bool, ScslreError> {
    if alternatives.is_empty() {
        return Ok(false);
    }
    for &a in alternatives {
        if !is_zero_length(ast, a, flags)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn resolved_group(ast: &RegexAst, backreference: NodeId) -> Result<NodeId, ScslreError> {
    let RegexNodeKind::Backreference { resolved, .. } = ast.kind(backreference) else {
        return Err(ScslreError::new("The two nodes are not part of the same tree."));
    };
    if resolved.len() != 1 {
        return Err(ScslreError::new("The two nodes are not part of the same tree."));
    }
    resolved[0].ok_or_else(|| ScslreError::new("The two nodes are not part of the same tree."))
}

pub fn is_empty_backreference(
    ast: &RegexAst,
    backreference: NodeId,
    flags: Flags,
) -> Result<bool, ScslreError> {
    let group = resolved_group(ast, backreference)?;
    let closest_ancestor = get_closest_ancestor(ast, backreference, group)?;
    if closest_ancestor == group {
        return Ok(true);
    }
    if !matches!(ast.kind(closest_ancestor), RegexNodeKind::Alternative { .. }) {
        return Ok(true);
    }

    let mut backref_ancestors = FxHashSet::default();
    let mut cur = Some(backreference);
    while let Some(a) = cur {
        backref_ancestors.insert(a);
        cur = ast.parent(a);
    }

    let found = find_backreference_empty(ast, group, &backref_ancestors);
    Ok(!found || is_zero_length(ast, group, flags)?)
}

fn find_backreference_empty(
    ast: &RegexAst,
    node: NodeId,
    backref_ancestors: &FxHashSet<NodeId>,
) -> bool {
    let Some(parent) = ast.parent(node) else {
        return false;
    };
    match ast.kind(parent) {
        RegexNodeKind::Alternative { elements } => {
            let index = elements.iter().position(|&e| e == node);
            let next: &[NodeId] = match index {
                Some(idx) => {
                    if get_matching_direction(ast, node) == MatchingDirection::Ltr {
                        if idx + 1 < elements.len() { &elements[idx + 1..] } else { &[] }
                    } else {
                        &elements[..idx]
                    }
                }
                None => {
                    if get_matching_direction(ast, node) == MatchingDirection::Ltr {
                        elements
                    } else {
                        // JS: slice(0, -1)
                        if elements.is_empty() { &[] } else { &elements[..elements.len() - 1] }
                    }
                }
            };
            for &e in next {
                if backref_ancestors.contains(&e) {
                    return true;
                }
            }
            let Some(parent_parent) = ast.parent(parent) else {
                return false;
            };
            match ast.kind(parent_parent) {
                RegexNodeKind::Pattern { .. } | RegexNodeKind::Assertion { negate: true, .. } => {
                    false
                }
                _ => find_backreference_empty(ast, parent_parent, backref_ancestors),
            }
        }
        RegexNodeKind::Quantifier { .. } => {
            find_backreference_empty(ast, parent, backref_ancestors)
        }
        _ => false,
    }
}

pub fn is_strict_backreference(
    ast: &RegexAst,
    backreference: NodeId,
) -> Result<bool, ScslreError> {
    let group = resolved_group(ast, backreference)?;
    let closest_ancestor = get_closest_ancestor(ast, backreference, group)?;
    if closest_ancestor == group {
        return Ok(false);
    }
    if !matches!(ast.kind(closest_ancestor), RegexNodeKind::Alternative { .. }) {
        return Ok(false);
    }

    let mut backref_ancestors = FxHashSet::default();
    let mut cur = Some(backreference);
    while let Some(a) = cur {
        backref_ancestors.insert(a);
        cur = ast.parent(a);
    }

    Ok(find_backreference_strict(ast, group, &backref_ancestors))
}

fn find_backreference_strict(
    ast: &RegexAst,
    node: NodeId,
    backref_ancestors: &FxHashSet<NodeId>,
) -> bool {
    let Some(parent) = ast.parent(node) else {
        return false;
    };
    match ast.kind(parent) {
        RegexNodeKind::Alternative { elements } => {
            let index = elements.iter().position(|&e| e == node);
            let next: &[NodeId] = match index {
                Some(idx) => {
                    if get_matching_direction(ast, node) == MatchingDirection::Ltr {
                        if idx + 1 < elements.len() { &elements[idx + 1..] } else { &[] }
                    } else {
                        &elements[..idx]
                    }
                }
                None => {
                    if get_matching_direction(ast, node) == MatchingDirection::Ltr {
                        elements
                    } else if elements.is_empty() {
                        &[]
                    } else {
                        &elements[..elements.len() - 1]
                    }
                }
            };
            for &e in next {
                if backref_ancestors.contains(&e) {
                    return true;
                }
            }
            let Some(parent_parent) = ast.parent(parent) else {
                return false;
            };
            match ast.kind(parent_parent) {
                RegexNodeKind::Pattern { .. } | RegexNodeKind::Assertion { negate: true, .. } => {
                    false
                }
                _ => {
                    if ast.alternatives(parent_parent).is_some_and(|alts| alts.len() > 1) {
                        return false;
                    }
                    find_backreference_strict(ast, parent_parent, backref_ancestors)
                }
            }
        }
        RegexNodeKind::Quantifier { min, .. } => {
            if *min == 0.0 {
                return false;
            }
            find_backreference_strict(ast, parent, backref_ancestors)
        }
        _ => false,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LengthRange {
    pub min: f64,
    pub max: f64,
}

const ZERO_LENGTH_RANGE: LengthRange = LengthRange { min: 0.0, max: 0.0 };
const ONE_LENGTH_RANGE: LengthRange = LengthRange { min: 1.0, max: 1.0 };

pub(super) fn get_length_range_alternatives(
    ast: &RegexAst,
    alternatives: &[NodeId],
    flags: Flags,
) -> Result<LengthRange, ScslreError> {
    let mut min_val = f64::INFINITY;
    let mut max_val = 0.0f64;

    for &a in alternatives {
        let e_range = get_length_range_element(ast, a, flags)?;
        min_val = min_val.min(e_range.min);
        max_val = max_val.max(e_range.max);
    }
    if min_val > max_val {
        return Err(ScslreError::new(
            "Expected the alternatives array to have at least one alternative.",
        ));
    }
    Ok(LengthRange { min: min_val, max: max_val })
}

fn unicode_set_to_length_range(set: &UnicodeSet) -> LengthRange {
    match set.get_length_range() {
        None => ONE_LENGTH_RANGE,
        Some((min_v, max_v)) => LengthRange { min: min_v as f64, max: max_v as f64 },
    }
}

fn get_length_range_element(
    ast: &RegexAst,
    element: NodeId,
    flags: Flags,
) -> Result<LengthRange, ScslreError> {
    match ast.kind(element) {
        RegexNodeKind::Assertion { .. } => Ok(ZERO_LENGTH_RANGE),
        RegexNodeKind::Character { .. } | RegexNodeKind::CharacterClassRange { .. } => {
            Ok(ONE_LENGTH_RANGE)
        }
        RegexNodeKind::CharacterSet { kind, strings, .. } => {
            if *kind == CharacterSetKind::Property && *strings {
                return Ok(unicode_set_to_length_range(&to_unicode_set(ast, element, flags)?));
            }
            Ok(ONE_LENGTH_RANGE)
        }
        RegexNodeKind::CharacterClass { unicode_sets, negate, elements } => {
            if !*unicode_sets || *negate || elements.is_empty() {
                return Ok(ONE_LENGTH_RANGE);
            }
            get_length_range_alternatives(ast, elements, flags)
        }
        RegexNodeKind::ExpressionCharacterClass { negate, expression } => {
            if *negate {
                return Ok(ONE_LENGTH_RANGE);
            }
            get_length_range_element(ast, *expression, flags)
        }
        RegexNodeKind::ClassIntersection { .. } | RegexNodeKind::ClassSubtraction { .. } => {
            Ok(unicode_set_to_length_range(&to_unicode_set(ast, element, flags)?))
        }
        RegexNodeKind::StringAlternative { elements } => {
            let len = elements.len() as f64;
            Ok(LengthRange { min: len, max: len })
        }
        RegexNodeKind::Quantifier { min, max, element: inner, .. } => {
            if *max == 0.0 {
                return Ok(ZERO_LENGTH_RANGE);
            }
            let elem_range = get_length_range_element(ast, *inner, flags)?;
            if elem_range.max == 0.0 {
                return Ok(ZERO_LENGTH_RANGE);
            }
            Ok(LengthRange { min: elem_range.min * *min, max: elem_range.max * *max })
        }
        RegexNodeKind::Alternative { elements } => {
            let (mut min_v, mut max_v) = (0.0, 0.0);
            for &c in elements {
                let r = get_length_range_element(ast, c, flags)?;
                min_v += r.min;
                max_v += r.max;
            }
            Ok(LengthRange { min: min_v, max: max_v })
        }
        RegexNodeKind::CapturingGroup { alternatives, .. }
        | RegexNodeKind::Group { alternatives, .. }
        | RegexNodeKind::ClassStringDisjunction { alternatives } => {
            get_length_range_alternatives(ast, alternatives, flags)
        }
        RegexNodeKind::Backreference { .. } => {
            if is_empty_backreference(ast, element, flags)? {
                return Ok(ZERO_LENGTH_RANGE);
            }
            let group = resolved_group(ast, element)?;
            let resolved_range = get_length_range_element(ast, group, flags)?;
            if resolved_range.min > 0.0 && !is_strict_backreference(ast, element)? {
                return Ok(LengthRange { min: 0.0, max: resolved_range.max });
            }
            Ok(resolved_range)
        }
        _ => Err(ScslreError::new(format!("unexpected node type {}", ast.type_name(element)))),
    }
}

pub fn get_closest_ancestor(
    ast: &RegexAst,
    a: NodeId,
    b: NodeId,
) -> Result<NodeId, ScslreError> {
    if a == b {
        return Ok(a);
    }
    if let Some(pa) = ast.parent(a)
        && Some(pa) == ast.parent(b)
    {
        return Ok(pa);
    }
    let mut a_path = get_path_to_root(ast, a);
    let mut b_path = get_path_to_root(ast, b);
    loop {
        if a_path.is_empty() {
            return Ok(a);
        }
        if b_path.is_empty() {
            return Ok(b);
        }
        if a_path.last() == b_path.last() {
            a_path.pop();
            b_path.pop();
        } else {
            break;
        }
    }
    if let Some(&last_a) = a_path.last()
        && let Some(p) = ast.parent(last_a)
    {
        return Ok(p);
    }
    Err(ScslreError::new("The two nodes are not part of the same tree."))
}

fn get_path_to_root(ast: &RegexAst, a: NodeId) -> Vec<NodeId> {
    let mut path = Vec::new();
    let mut cur = Some(a);
    while let Some(n) = cur {
        path.push(n);
        cur = ast.parent(n);
    }
    path
}

pub fn get_effective_maximum_repetition(ast: &RegexAst, element: NodeId) -> f64 {
    let mut max_val = 1.0f64;
    let mut cur = ast.parent(element);
    while let Some(n) = cur {
        match ast.kind(n) {
            RegexNodeKind::Quantifier { max, .. } => {
                max_val *= *max;
                if max_val == 0.0 {
                    return 0.0;
                }
            }
            RegexNodeKind::Assertion { .. } => break,
            _ => {}
        }
        cur = ast.parent(n);
    }
    max_val
}
