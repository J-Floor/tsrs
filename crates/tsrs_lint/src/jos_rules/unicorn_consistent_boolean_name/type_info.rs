//! Port of `type_info.go` for `unicorn-consistent-boolean-name`.
//!
//! Type-checker boolean state classification (`getTypeBooleanState` and type-information helpers).

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_checker::{SignatureKind, Type, TypeFlags};
use tsrs_core::P;

use crate::utils::union_type_parts;

use super::jsdoc::is_function_node;
use super::type_state::{TypeState, nullish_type_annotation, type_members};
use super::{BooleanState, Runner};

/// Upstream `combineBooleanStates`: unknown when empty or any unknown, boolean when all are
/// boolean, otherwise non-boolean.
pub(super) fn combine_boolean_states(states: &[BooleanState]) -> BooleanState {
    if states.is_empty() {
        return BooleanState::Unknown;
    }
    let mut all_boolean = true;
    for &state in states {
        if state == BooleanState::Unknown {
            return BooleanState::Unknown;
        }
        if state != BooleanState::Boolean {
            all_boolean = false;
        }
    }
    if all_boolean { BooleanState::Boolean } else { BooleanState::NonBoolean }
}

/// The intrinsic `null` and `undefined` types.
pub(super) fn is_nullish_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::Null | TypeFlags::Undefined)
}

/// Upstream `isUnknownType`: `any`, error, `unknown`.
pub(super) fn is_unknown_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::Any | TypeFlags::Unknown)
}

impl Runner<'_, '_> {
    /// Upstream `getTypeBooleanState` (`get-type-boolean-state.js`).
    pub(super) fn get_type_boolean_state(
        &mut self,
        t: P<Type>,
        visited: &mut FxHashSet<P<Type>>,
        function_types_are_boolean: bool,
    ) -> BooleanState {
        if is_unknown_type(t) || t.flags().intersects(TypeFlags::Never) {
            return BooleanState::Unknown;
        }
        if !visited.insert(t) {
            return BooleanState::Unknown;
        }
        let result = self.get_type_boolean_state_inner(t, visited, function_types_are_boolean);
        visited.remove(&t);
        result
    }

    fn get_type_boolean_state_inner(
        &mut self,
        t: P<Type>,
        visited: &mut FxHashSet<P<Type>>,
        function_types_are_boolean: bool,
    ) -> BooleanState {
        if t.is_type_parameter() {
            let Some(constraint) = self.ctx.checker.get_constraint_of_type_parameter(t) else {
                return BooleanState::Unknown;
            };
            return self.get_type_boolean_state(constraint, visited, function_types_are_boolean);
        }
        let non_nullable = self.ctx.checker.get_non_nullable_type(t);
        if non_nullable != t {
            return self.get_type_boolean_state(non_nullable, visited, function_types_are_boolean);
        }
        if t.is_union() {
            let parts = union_type_parts(&t);
            let mut states = Vec::with_capacity(parts.len());
            for &part in parts {
                if is_nullish_type(part) {
                    continue;
                }
                states.push(self.get_type_boolean_state(part, visited, function_types_are_boolean));
            }
            return combine_boolean_states(&states);
        }
        let signatures = self.ctx.checker.get_signatures_of_type(t, SignatureKind::Call);
        if !signatures.is_empty() {
            if !function_types_are_boolean {
                return BooleanState::NonBoolean;
            }
            let mut states = Vec::with_capacity(signatures.len());
            for &signature in signatures {
                let ret = self.ctx.checker.get_return_type_of_signature(signature);
                states.push(self.get_type_boolean_state(ret, visited, false));
            }
            return combine_boolean_states(&states);
        }
        if let Some(constraint) = self.ctx.checker.get_base_constraint_of_type(t)
            && constraint != t
        {
            return self.get_type_boolean_state(constraint, visited, function_types_are_boolean);
        }
        if self.ctx.checker.get_properties_of_type(t).is_empty() {
            return BooleanState::Unknown;
        }
        if !t.flags().intersects(TypeFlags::BooleanLike) {
            return BooleanState::NonBoolean;
        }
        let base = self.ctx.checker.get_base_type_of_literal_type(t);
        let widened = self.ctx.checker.get_widened_type(base);
        if self.ctx.checker.type_to_string_exported(widened) == "boolean" {
            return BooleanState::Boolean;
        }
        BooleanState::NonBoolean
    }

    /// Awaited-or-promised type upstream reads for a possibly promised type (`None` if not promised).
    pub(super) fn promised_type_of(&mut self, t: P<Type>) -> Option<P<Type>> {
        if t.is_union() {
            return None;
        }
        self.ctx.checker.get_promised_type_of_promise(t)
    }

    /// Upstream `getPossiblyPromisedTypeBooleanState`.
    pub(super) fn get_possibly_promised_type_boolean_state(
        &mut self,
        t: P<Type>,
        allow_nullish: bool,
    ) -> BooleanState {
        if t.is_union() {
            return self.union_awaited_state(t, allow_nullish);
        }
        let Some(awaited) = self.ctx.checker.get_promised_type_of_promise(t) else {
            return BooleanState::Unknown;
        };
        let non_nullable = self.ctx.checker.get_non_nullable_type(awaited);
        if allow_nullish || non_nullable == awaited {
            let mut visited = FxHashSet::default();
            return self.get_type_boolean_state(non_nullable, &mut visited, false);
        }
        BooleanState::Unknown
    }

    /// Union branch of `getPossiblyPromisedTypeBooleanState`.
    fn union_awaited_state(&mut self, t: P<Type>, allow_nullish: bool) -> BooleanState {
        let parts = union_type_parts(&t);
        let mut states = Vec::with_capacity(parts.len());
        for &part in parts {
            let awaited = self.ctx.checker.get_promised_type_of_promise(part).unwrap_or(part);
            let non_nullable = self.ctx.checker.get_non_nullable_type(awaited);
            if !allow_nullish && non_nullable != awaited {
                return BooleanState::Unknown;
            }
            let mut visited = FxHashSet::default();
            states.push(self.get_type_boolean_state(non_nullable, &mut visited, false));
        }
        combine_boolean_states(&states)
    }

    /// `checker.getAwaitedType(t) === t`: `t` is not a thenable.
    fn awaited_is_self(&mut self, t: P<Type>) -> bool {
        if t.is_union() {
            for &part in union_type_parts(&t) {
                if self.ctx.checker.get_promised_type_of_promise(part).is_some() {
                    return false;
                }
            }
            return true;
        }
        self.ctx.checker.get_promised_type_of_promise(t).is_none()
    }

    /// Upstream `getTypeInformationBooleanState`.
    pub(super) fn get_type_information_boolean_state(
        &mut self,
        node: P<Node>,
        function_types_are_boolean: bool,
        allow_nullish: bool,
    ) -> BooleanState {
        let t = self.type_of(node);
        let non_nullable = self.ctx.checker.get_non_nullable_type(t);
        if !allow_nullish && non_nullable != t {
            return BooleanState::Unknown;
        }
        if !allow_nullish && self.has_nullable_type(Some(node)) {
            return BooleanState::Unknown;
        }
        let mut visited = FxHashSet::default();
        self.get_type_boolean_state(t, &mut visited, function_types_are_boolean)
    }

    /// Upstream `getPromisedTypeInformationBooleanState`.
    pub(super) fn get_promised_type_information_boolean_state(
        &mut self,
        node: P<Node>,
        allow_nullish: bool,
    ) -> BooleanState {
        let t = self.type_of(node);
        let non_nullable = self.ctx.checker.get_non_nullable_type(t);
        if !allow_nullish && non_nullable != t {
            return BooleanState::Unknown;
        }
        if !allow_nullish && self.has_nullable_type(Some(node)) {
            return BooleanState::Unknown;
        }
        self.get_possibly_promised_type_boolean_state(non_nullable, allow_nullish)
    }

    /// Upstream `hasNullableType`.
    pub(super) fn has_nullable_type(&mut self, node: Option<P<Node>>) -> bool {
        let Some(node) = node else {
            return false;
        };
        if node.kind() == Kind::ParenthesizedType {
            return self.has_nullable_type(node.type_node());
        }
        if node.kind() == Kind::UnionType
            && type_members(node).iter().any(|&member| nullish_type_annotation(member))
        {
            return true;
        }
        let t = self.type_of(node);
        let mut visited = FxHashSet::default();
        self.has_nullish_type(t, &mut visited)
    }

    fn has_nullish_type(&mut self, t: P<Type>, visited: &mut FxHashSet<P<Type>>) -> bool {
        if !visited.insert(t) {
            return false;
        }
        if self.ctx.checker.get_non_nullable_type(t) != t {
            return true;
        }
        if t.is_union() {
            for &part in union_type_parts(&t) {
                if self.has_nullish_type(part, visited) {
                    return true;
                }
            }
        }
        if let Some(promised) = self.ctx.checker.get_promised_type_of_promise(t)
            && self.has_nullish_type(promised, visited)
        {
            return true;
        }
        for &signature in self.ctx.checker.get_signatures_of_type(t, SignatureKind::Call) {
            let ret = self.ctx.checker.get_return_type_of_signature(signature);
            if self.has_nullish_type(ret, visited) {
                return true;
            }
        }
        false
    }

    /// `type.getCallSignatures().length > 0` for `node`'s type.
    pub(super) fn type_information_has_call_signatures(&mut self, node: P<Node>) -> bool {
        let t = self.type_of(node);
        !self.ctx.checker.get_signatures_of_type(t, SignatureKind::Call).is_empty()
    }

    /// Upstream `getFunctionReturnTypeInformationBooleanState`.
    pub(super) fn get_function_return_type_information_boolean_state(
        &mut self,
        mut node: Option<P<Node>>,
        allow_nullish: bool,
    ) -> BooleanState {
        while let Some(n) = node {
            if n.kind() != Kind::ParenthesizedType {
                break;
            }
            node = n.type_node();
        }
        let Some(node) = node else {
            return BooleanState::Unknown;
        };
        let signatures = if is_function_node(node) {
            vec![self.ctx.checker.get_signature_from_declaration_exported(node)]
        } else {
            let t = self.type_of(node);
            self.ctx.checker.get_signatures_of_type(t, SignatureKind::Call).to_vec()
        };
        let mut states = Vec::with_capacity(signatures.len());
        for signature in signatures {
            let return_type = self.ctx.checker.get_return_type_of_signature(signature);
            let non_nullable_return_type = self.ctx.checker.get_non_nullable_type(return_type);
            if !allow_nullish && non_nullable_return_type != return_type {
                states.push(BooleanState::Unknown);
                continue;
            }
            if self.awaited_is_self(non_nullable_return_type) {
                let mut visited = FxHashSet::default();
                states.push(self.get_type_boolean_state(
                    non_nullable_return_type,
                    &mut visited,
                    false,
                ));
                continue;
            }
            let default_state = TypeState::new();
            if self.has_unresolved_type_parameter_reference(
                node.type_node(),
                &default_state,
                Some(node),
                false,
            ) {
                states.push(BooleanState::Unknown);
                continue;
            }
            states.push(
                self.get_possibly_promised_type_boolean_state(
                    non_nullable_return_type,
                    allow_nullish,
                ),
            );
        }
        combine_boolean_states(&states)
    }
}
