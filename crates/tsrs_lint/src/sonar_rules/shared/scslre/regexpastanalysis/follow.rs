//! `followPaths` (`regexp-ast-analysis` 0.7.1),
//! ported from `internal/sonar/scslre/regexpastanalysis/follow.go`.

use crate::sonar_rules::shared::regex::{NodeId, RegexAst, RegexNodeKind};

use super::super::refa::ScslreError;
use super::basic::{
    MatchingDirection, get_matching_direction, get_matching_direction_from_assertion_kind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowEndReason {
    Pattern,
    Assertion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartMode {
    Enter,
    Next,
}

pub trait FollowOps<S> {
    fn fork(&mut self, state: &S, _direction: MatchingDirection) -> S;

    fn join(&mut self, states: Vec<S>, direction: MatchingDirection) -> Result<S, ScslreError>;

    fn on_assert(
        &mut self,
        state: S,
        _direction: MatchingDirection,
        _assertion: S,
        _assertion_direction: MatchingDirection,
    ) -> Result<S, ScslreError> {
        Ok(state)
    }

    fn enter(
        &mut self,
        _element: NodeId,
        state: S,
        _direction: MatchingDirection,
    ) -> Result<S, ScslreError> {
        Ok(state)
    }

    fn leave(
        &mut self,
        _element: NodeId,
        state: S,
        _direction: MatchingDirection,
    ) -> Result<S, ScslreError> {
        Ok(state)
    }

    fn end_path(
        &mut self,
        state: S,
        _direction: MatchingDirection,
        _reason: FollowEndReason,
    ) -> Result<S, ScslreError> {
        Ok(state)
    }

    fn continue_into(
        &mut self,
        _element: NodeId,
        _state: &S,
        _direction: MatchingDirection,
    ) -> bool {
        true
    }

    fn continue_after(
        &mut self,
        _element: NodeId,
        _state: &S,
        _direction: MatchingDirection,
    ) -> bool {
        true
    }

    fn continue_outside(
        &mut self,
        _assertion: NodeId,
        _state: &S,
        _direction: MatchingDirection,
    ) -> bool {
        false
    }
}

enum NextKind {
    None,
    Element(NodeId),
    Pattern,
    Assertion,
}

struct NextElement {
    quants: Vec<NodeId>,
    kind: NextKind,
}

pub fn follow_paths<S, O: FollowOps<S>>(
    ast: &RegexAst,
    mut start: NodeId,
    mut start_mode: StartMode,
    mut initial_state: S,
    ops: &mut O,
    direction: Option<MatchingDirection>,
) -> Result<S, ScslreError> {
    let direction = direction.unwrap_or_else(|| get_matching_direction(ast, start));

    if let RegexNodeKind::Alternative { elements } = ast.kind(start) {
        if elements.is_empty() {
            start_mode = StartMode::Next;
        }
        if start_mode == StartMode::Enter {
            start = if direction == MatchingDirection::Ltr {
                elements[0]
            } else {
                elements[elements.len() - 1]
            };
        } else {
            let parent = ast
                .parent(start)
                .ok_or_else(|| ScslreError::new("alternative has no parent"))?;
            match ast.kind(parent) {
                RegexNodeKind::Pattern { .. } => {
                    return ops.end_path(initial_state, direction, FollowEndReason::Pattern);
                }
                RegexNodeKind::Assertion { .. } => {
                    if !ops.continue_outside(parent, &initial_state, direction) {
                        return ops.end_path(initial_state, direction, FollowEndReason::Assertion);
                    }
                    start = parent;
                }
                _ => {
                    start = parent;
                }
            }
        }
    }

    if start_mode == StartMode::Enter {
        initial_state = op_enter(ast, start, initial_state, direction, ops)?;
    }
    op_next(ast, start, initial_state, direction, ops)
}

fn join_alternatives<S, O: FollowOps<S>>(
    ast: &RegexAst,
    alternatives: &[NodeId],
    state: &S,
    direction: MatchingDirection,
    alt_direction: MatchingDirection,
    ops: &mut O,
) -> Result<S, ScslreError> {
    let mut states = Vec::with_capacity(alternatives.len());
    for &a in alternatives {
        let forked = ops.fork(state, direction);
        states.push(enter_alternative(ast, a, forked, alt_direction, ops)?);
    }
    ops.join(states, alt_direction)
}

fn op_enter<S, O: FollowOps<S>>(
    ast: &RegexAst,
    element: NodeId,
    mut state: S,
    direction: MatchingDirection,
    ops: &mut O,
) -> Result<S, ScslreError> {
    state = ops.enter(element, state, direction)?;

    if ops.continue_into(element, &state, direction) {
        match ast.kind(element) {
            RegexNodeKind::Assertion { kind, alternatives, .. } if kind.is_lookaround() => {
                let assertion_dir = get_matching_direction_from_assertion_kind(*kind);
                let assertion =
                    join_alternatives(ast, alternatives, &state, direction, assertion_dir, ops)?;
                state = ops.end_path(state, assertion_dir, FollowEndReason::Assertion)?;
                state = ops.on_assert(state, direction, assertion, assertion_dir)?;
            }
            RegexNodeKind::Group { alternatives, .. }
            | RegexNodeKind::CapturingGroup { alternatives, .. } => {
                state = join_alternatives(ast, alternatives, &state, direction, direction, ops)?;
            }
            RegexNodeKind::Quantifier { min, max, element: inner, .. } => {
                if *max == 0.0 {
                    // do nothing
                } else if *min == 0.0 {
                    let forked = ops.fork(&state, direction);
                    let entered = op_enter(ast, *inner, forked, direction, ops)?;
                    state = ops.join(vec![state, entered], direction)?;
                } else {
                    state = op_enter(ast, *inner, state, direction, ops)?;
                }
            }
            _ => {}
        }
    }

    ops.leave(element, state, direction)
}

fn enter_alternative<S, O: FollowOps<S>>(
    ast: &RegexAst,
    alternative: NodeId,
    mut state: S,
    direction: MatchingDirection,
    ops: &mut O,
) -> Result<S, ScslreError> {
    let elements = ast.alternative_elements(alternative);
    if direction == MatchingDirection::Ltr {
        for &el in elements {
            state = op_enter(ast, el, state, direction, ops)?;
            if !ops.continue_after(el, &state, direction) {
                break;
            }
        }
    } else {
        for &el in elements.iter().rev() {
            state = op_enter(ast, el, state, direction, ops)?;
            if !ops.continue_after(el, &state, direction) {
                break;
            }
        }
    }
    Ok(state)
}

fn op_next<S, O: FollowOps<S>>(
    ast: &RegexAst,
    mut element: NodeId,
    mut state: S,
    direction: MatchingDirection,
    ops: &mut O,
) -> Result<S, ScslreError> {
    loop {
        let after = get_next_element(ast, element, &state, direction, ops)?;
        for quant in after.quants {
            let forked = ops.fork(&state, direction);
            let entered = op_enter(ast, quant, forked, direction, ops)?;
            state = ops.join(vec![state, entered], direction)?;
        }
        match after.kind {
            NextKind::None => return Ok(state),
            NextKind::Assertion => {
                return ops.end_path(state, direction, FollowEndReason::Assertion);
            }
            NextKind::Pattern => return ops.end_path(state, direction, FollowEndReason::Pattern),
            NextKind::Element(next_el) => {
                state = op_enter(ast, next_el, state, direction, ops)?;
                element = next_el;
            }
        }
    }
}

fn get_next_element<S, O: FollowOps<S>>(
    ast: &RegexAst,
    element: NodeId,
    state: &S,
    direction: MatchingDirection,
    ops: &mut O,
) -> Result<NextElement, ScslreError> {
    let parent = ast
        .parent(element)
        .ok_or_else(|| ScslreError::new("element has no parent"))?;
    match ast.kind(parent) {
        RegexNodeKind::CharacterClass { .. }
        | RegexNodeKind::CharacterClassRange { .. }
        | RegexNodeKind::ClassIntersection { .. }
        | RegexNodeKind::ClassSubtraction { .. }
        | RegexNodeKind::ExpressionCharacterClass { .. }
        | RegexNodeKind::StringAlternative { .. } => {
            return Err(ScslreError::new("The given element cannot be part of a character class."));
        }
        _ => {}
    }

    if !ops.continue_after(element, state, direction) {
        return Ok(NextElement { quants: Vec::new(), kind: NextKind::None });
    }

    match ast.kind(parent) {
        RegexNodeKind::Quantifier { max, .. } => {
            if *max <= 1.0 {
                return get_next_element(ast, parent, state, direction, ops);
            }
            let mut inner = get_next_element(ast, parent, state, direction, ops)?;
            inner.quants.insert(0, parent);
            Ok(inner)
        }
        RegexNodeKind::Alternative { elements } => {
            let idx = elements.iter().position(|&e| e == element);
            let next_el = match (idx, direction) {
                (Some(i), MatchingDirection::Ltr) => elements.get(i + 1).copied(),
                (Some(i), MatchingDirection::Rtl) if i > 0 => Some(elements[i - 1]),
                (None, MatchingDirection::Ltr) => elements.first().copied(),
                _ => None,
            };
            if let Some(el) = next_el {
                return Ok(NextElement { quants: Vec::new(), kind: NextKind::Element(el) });
            }
            let parent_parent = ast
                .parent(parent)
                .ok_or_else(|| ScslreError::new("alternative has no parent"))?;
            match ast.kind(parent_parent) {
                RegexNodeKind::Pattern { .. } => {
                    Ok(NextElement { quants: Vec::new(), kind: NextKind::Pattern })
                }
                RegexNodeKind::Assertion { .. } => {
                    if ops.continue_outside(parent_parent, state, direction) {
                        get_next_element(ast, parent_parent, state, direction, ops)
                    } else {
                        Ok(NextElement { quants: Vec::new(), kind: NextKind::Assertion })
                    }
                }
                RegexNodeKind::CapturingGroup { .. } | RegexNodeKind::Group { .. } => {
                    get_next_element(ast, parent_parent, state, direction, ops)
                }
                _ => Err(ScslreError::new(format!(
                    "unexpected parent type {}",
                    ast.type_name(parent_parent)
                ))),
            }
        }
        _ => Err(ScslreError::new(format!("unexpected parent type {}", ast.type_name(parent)))),
    }
}
