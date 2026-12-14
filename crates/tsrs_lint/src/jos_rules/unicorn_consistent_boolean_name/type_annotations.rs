//! Port of `type_annotations.go` for `unicorn-consistent-boolean-name`.
//!
//! Type-annotation boolean state analysis through aliases, interfaces, generics, and promises.

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use super::is_boolean::is_function_type_annotation;
use super::type_info::combine_boolean_states;
use super::type_state::{
    TypeBinding, TypeState, expr_of, get_type_arguments, get_type_name,
    get_type_parameter_resolution, get_type_parameter_types, has_type_parameter_reference_in_type,
    has_unresolved_type_parameters, members_of, nullish_type_annotation,
    resolve_type_parameter_type, type_members, unknown_type_annotation,
};
use super::{BooleanState, Runner};

/// The `true | false | undefined` result of `get_promised_interface_state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TriState {
    Undefined,
    True,
    False,
}

/// Upstream `getSimpleTypeAnnotationBooleanState`.
fn get_simple_type_annotation_boolean_state(node: Option<P<Node>>) -> BooleanState {
    let Some(node) = node else {
        return BooleanState::Unknown;
    };
    if nullish_type_annotation(node) || unknown_type_annotation(node) {
        return BooleanState::Unknown;
    }
    if node.kind() == Kind::BooleanKeyword {
        return BooleanState::Boolean;
    }
    if node.kind() == Kind::LiteralType {
        let literal = node.as_literal_type_node().literal;
        if matches!(literal.kind(), Kind::TrueKeyword | Kind::FalseKeyword) {
            return BooleanState::Boolean;
        }
        return BooleanState::NonBoolean;
    }
    if node.kind() == Kind::TypePredicate {
        if node.as_type_predicate_node().asserts_modifier.is_some() {
            return BooleanState::NonBoolean;
        }
        return BooleanState::Boolean;
    }
    BooleanState::NonBoolean
}

/// Target type-name node of a heritage entry (`TypeReference` in `tsrs` interface extends,
/// or `ExpressionWithTypeArguments`).
fn heritage_name_node(heritage: P<Node>) -> Option<P<Node>> {
    match heritage.kind() {
        Kind::TypeReference => Some(heritage.as_type_reference_node().type_name),
        _ => expr_of(heritage),
    }
}

/// Heritage `extends` expressions of an interface (upstream `interfaceNode.extends`).
fn interface_extends(node: P<Node>) -> Vec<P<Node>> {
    let Some(list) = node.as_interface_declaration().heritage_clauses else {
        return Vec::new();
    };
    let mut heritages = Vec::new();
    for &clause in list.nodes() {
        let hc = clause.as_heritage_clause();
        if hc.token != Kind::ExtendsKeyword {
            continue;
        }
        heritages.extend_from_slice(hc.types().nodes());
    }
    heritages
}

fn eval_call_signature_return_type(
    runner: &mut Runner<'_, '_>,
    return_type: Option<P<Node>>,
    return_state: &TypeState,
) -> BooleanState {
    let next = return_state.with_function_types(false);
    runner.get_type_annotation_boolean_state(return_type, &next)
}

fn eval_promised_call_signature_return_type(
    runner: &mut Runner<'_, '_>,
    return_type: Option<P<Node>>,
    return_state: &TypeState,
) -> BooleanState {
    let next = return_state.with_function_types(false);
    runner.get_promised_type_annotation_boolean_state(return_type, &next)
}

fn eval_unknown_return_type(
    _runner: &mut Runner<'_, '_>,
    _return_type: Option<P<Node>>,
    _return_state: &TypeState,
) -> BooleanState {
    BooleanState::Unknown
}

impl Runner<'_, '_> {
    /// Upstream `getTypeAnnotationBooleanState`.
    pub(super) fn get_type_annotation_boolean_state(
        &mut self,
        node: Option<P<Node>>,
        state: &TypeState,
    ) -> BooleanState {
        if self.has_missing_required_type_arguments(node) {
            return BooleanState::Unknown;
        }
        let Some(node) = node else {
            return BooleanState::Unknown;
        };
        if node.kind() == Kind::ParenthesizedType {
            return self.get_type_annotation_boolean_state(node.type_node(), state);
        }
        if node.kind() == Kind::TypeReference
            && let Some(binding) = get_type_parameter_resolution(Some(node), state)
        {
            return self.get_type_annotation_boolean_state(Some(binding.node), &binding.state);
        }
        if node.kind() == Kind::FunctionType {
            if state.function_types_are_boolean {
                let next = state.with_function_types(false);
                return self.get_type_annotation_boolean_state(node.type_node(), &next);
            }
            return BooleanState::NonBoolean;
        }
        if node.kind() == Kind::UnionType {
            return self.get_union_type_annotation_boolean_state(node, state);
        }
        if node.kind() == Kind::IntersectionType {
            let mut callable_types = Vec::new();
            for &member in type_members(node) {
                if self.is_callable_type_annotation(Some(member), state, &FxHashSet::default()) {
                    callable_types.push(member);
                }
            }
            if callable_types.is_empty() || !state.function_types_are_boolean {
                return BooleanState::NonBoolean;
            }
            let mut states = Vec::with_capacity(callable_types.len());
            for member in callable_types {
                states.push(self.get_type_annotation_boolean_state(Some(member), state));
            }
            return combine_boolean_states(&states);
        }
        if node.kind() == Kind::TypeReference {
            return self.get_type_reference_boolean_state(node, state);
        }
        if node.kind() == Kind::TypeLiteral {
            return self.get_type_members_boolean_state(members_of(node), state);
        }
        get_simple_type_annotation_boolean_state(Some(node))
    }

    /// Upstream `getUnionTypeAnnotationBooleanState`.
    fn get_union_type_annotation_boolean_state(
        &mut self,
        node: P<Node>,
        state: &TypeState,
    ) -> BooleanState {
        let members = type_members(node);
        let mut states = Vec::with_capacity(members.len());
        let mut non_nullish_states = Vec::with_capacity(members.len());
        for &member in members {
            let member_state = self.get_type_annotation_boolean_state(Some(member), state);
            states.push(member_state);
            if !nullish_type_annotation(member) {
                non_nullish_states.push(member_state);
            }
        }
        let non_nullish_state = combine_boolean_states(&non_nullish_states);
        if !state.allow_nullish && non_nullish_state == BooleanState::NonBoolean {
            return BooleanState::NonBoolean;
        }
        if state.allow_nullish {
            return non_nullish_state;
        }
        combine_boolean_states(&states)
    }

    /// Upstream `getTypeReferenceBooleanState`.
    fn get_type_reference_boolean_state(
        &mut self,
        node: P<Node>,
        state: &TypeState,
    ) -> BooleanState {
        if self.is_global_promise_type_reference(Some(node)) {
            return BooleanState::NonBoolean;
        }
        let name = get_type_name(Some(node.as_type_reference_node().type_name));
        let inserted = state.visited_type_reference_nodes.borrow_mut().insert(node);
        if !inserted {
            return BooleanState::Unknown;
        }

        let definitions = self.type_definitions(&name, Some(node));
        let mut result = BooleanState::Unknown;

        let interface_definitions = self.interface_definitions(&name, node);
        if !interface_definitions.is_empty() {
            let mut call_signature_states = Vec::new();
            for &definition in &interface_definitions {
                let definition_state = state.with_type_parameters(get_type_parameter_types(
                    definition,
                    get_type_arguments(Some(node)),
                    state,
                ));
                call_signature_states.extend(self.get_interface_call_signature_boolean_states(
                    definition,
                    &definition_state,
                    eval_call_signature_return_type,
                    &FxHashSet::default(),
                ));
            }
            if call_signature_states.is_empty() {
                let mut members = Vec::new();
                for definition in interface_definitions {
                    members.extend_from_slice(members_of(definition));
                }
                result = self.get_type_members_boolean_state(&members, state);
            } else {
                result = combine_boolean_states(&call_signature_states);
            }
        } else if let Some(&definition) = definitions.first()
            && definition.kind() == Kind::TypeAliasDeclaration
        {
            let definition_state = state.with_type_parameters(get_type_parameter_types(
                definition,
                get_type_arguments(Some(node)),
                state,
            ));
            result = self.get_direct_type_annotation_boolean_state(
                definition.type_node(),
                &definition_state,
            );
        }

        state.visited_type_reference_nodes.borrow_mut().remove(&node);
        if result == BooleanState::Unknown
            && self.can_use_type_information_fallback(node, state, &definitions)
        {
            result = self.get_type_information_boolean_state(
                node,
                state.function_types_are_boolean,
                state.allow_nullish,
            );
        }
        result
    }

    /// Upstream `canUseTypeInformationFallback`.
    fn can_use_type_information_fallback(
        &mut self,
        node: P<Node>,
        state: &TypeState,
        definitions: &[P<Node>],
    ) -> bool {
        if has_type_parameter_reference_in_type(node, state)
            || has_unresolved_type_parameters(state)
            || self.has_unresolved_type_parameter_reference(Some(node), state, Some(node), true)
        {
            return false;
        }
        for &definition in definitions {
            if matches!(
                definition.kind(),
                Kind::InterfaceDeclaration | Kind::TypeAliasDeclaration
            ) {
                return true;
            }
        }
        node.as_type_reference_node().type_name.kind() == Kind::QualifiedName
    }

    /// Upstream `getTypeMembersBooleanState`.
    fn get_type_members_boolean_state(
        &mut self,
        members: &[P<Node>],
        state: &TypeState,
    ) -> BooleanState {
        let call_signatures: Vec<P<Node>> =
            members.iter().copied().filter(|m| m.kind() == Kind::CallSignature).collect();
        if !call_signatures.is_empty() {
            if !state.function_types_are_boolean {
                return BooleanState::NonBoolean;
            }
            let next = state.with_function_types(false);
            let mut states = Vec::with_capacity(call_signatures.len());
            for member in call_signatures {
                states.push(self.get_type_annotation_boolean_state(member.type_node(), &next));
            }
            return combine_boolean_states(&states);
        }
        if members.is_empty() { BooleanState::Unknown } else { BooleanState::NonBoolean }
    }

    /// Upstream `getInterfaceCallSignatureBooleanStates`.
    fn get_interface_call_signature_boolean_states(
        &mut self,
        interface_node: P<Node>,
        state: &TypeState,
        get_return_type_boolean_state: fn(
            &mut Runner<'_, '_>,
            Option<P<Node>>,
            &TypeState,
        ) -> BooleanState,
        visited_interfaces: &FxHashSet<P<Node>>,
    ) -> Vec<BooleanState> {
        if visited_interfaces.contains(&interface_node) {
            return Vec::new();
        }
        let mut next_visited = visited_interfaces.clone();
        next_visited.insert(interface_node);

        let mut call_signature_states = Vec::new();
        let members = members_of(interface_node);
        if state.function_types_are_boolean {
            for &member in members {
                if member.kind() == Kind::CallSignature {
                    call_signature_states.push(get_return_type_boolean_state(
                        self,
                        member.type_node(),
                        state,
                    ));
                }
            }
        } else if members.iter().any(|m| m.kind() == Kind::CallSignature) {
            call_signature_states.push(BooleanState::NonBoolean);
        }

        for heritage in interface_extends(interface_node) {
            let name = get_type_name(heritage_name_node(heritage));
            if name.is_empty() {
                continue;
            }
            for definition in self.type_definitions(&name, Some(heritage)) {
                let definition_state = state.with_type_parameters(get_type_parameter_types(
                    definition,
                    get_type_arguments(Some(heritage)),
                    state,
                ));
                if definition.kind() == Kind::InterfaceDeclaration {
                    call_signature_states.extend(
                        self.get_interface_call_signature_boolean_states(
                            definition,
                            &definition_state,
                            get_return_type_boolean_state,
                            &next_visited,
                        ),
                    );
                } else if definition.kind() == Kind::TypeAliasDeclaration {
                    for return_type in self.get_call_signature_return_types(
                        definition.type_node(),
                        &definition_state,
                        &FxHashSet::default(),
                    ) {
                        call_signature_states.push(get_return_type_boolean_state(
                            self,
                            Some(return_type.node),
                            &return_type.state,
                        ));
                    }
                }
            }
        }
        call_signature_states
    }

    /// Upstream `getCallSignatureReturnTypes`.
    fn get_call_signature_return_types(
        &mut self,
        node: Option<P<Node>>,
        state: &TypeState,
        visited_ranges: &FxHashSet<P<Node>>,
    ) -> Vec<TypeBinding> {
        if self.has_missing_required_type_arguments(node) {
            return Vec::new();
        }
        let Some(node) = node else {
            return Vec::new();
        };
        match node.kind() {
            Kind::FunctionType => node.type_node().map_or_else(Vec::new, |ret| {
                vec![resolve_type_parameter_type(ret, state)]
            }),
            Kind::TypeLiteral => {
                let mut return_types = Vec::new();
                for &member in members_of(node) {
                    if member.kind() == Kind::CallSignature
                        && let Some(ret) = member.type_node()
                    {
                        return_types.push(resolve_type_parameter_type(ret, state));
                    }
                }
                return_types
            }
            Kind::IntersectionType => {
                let mut return_types = Vec::new();
                for &member in type_members(node) {
                    return_types.extend(self.get_call_signature_return_types(
                        Some(member),
                        state,
                        visited_ranges,
                    ));
                }
                return_types
            }
            Kind::InterfaceDeclaration => {
                let mut return_types = Vec::new();
                for &member in members_of(node) {
                    if member.kind() == Kind::CallSignature
                        && let Some(ret) = member.type_node()
                    {
                        return_types.push(resolve_type_parameter_type(ret, state));
                    }
                }
                for heritage in interface_extends(node) {
                    let name = get_type_name(heritage_name_node(heritage));
                    if name.is_empty() || visited_ranges.contains(&heritage) {
                        continue;
                    }
                    let mut next_visited = visited_ranges.clone();
                    next_visited.insert(heritage);
                    for definition in self.type_definitions(&name, Some(heritage)) {
                        return_types.extend(self.get_call_signature_return_types_from_definition(
                            definition,
                            get_type_arguments(Some(heritage)),
                            state,
                            &next_visited,
                        ));
                    }
                }
                return_types
            }
            Kind::TypeReference => {
                if visited_ranges.contains(&node) {
                    return Vec::new();
                }
                let mut next_visited = visited_ranges.clone();
                next_visited.insert(node);
                let name = get_type_name(Some(node.as_type_reference_node().type_name));
                let mut return_types = Vec::new();
                for definition in self.type_definitions(&name, Some(node)) {
                    return_types.extend(self.get_call_signature_return_types_from_definition(
                        definition,
                        get_type_arguments(Some(node)),
                        state,
                        &next_visited,
                    ));
                }
                return_types
            }
            _ => Vec::new(),
        }
    }

    /// Upstream `getCallSignatureReturnTypesFromDefinition`.
    fn get_call_signature_return_types_from_definition(
        &mut self,
        definition: P<Node>,
        type_arguments: &[P<Node>],
        state: &TypeState,
        visited_ranges: &FxHashSet<P<Node>>,
    ) -> Vec<TypeBinding> {
        let definition_state = state.with_type_parameters(get_type_parameter_types(
            definition,
            type_arguments,
            state,
        ));
        if definition.kind() == Kind::InterfaceDeclaration {
            return self.get_call_signature_return_types(
                Some(definition),
                &definition_state,
                visited_ranges,
            );
        }
        if definition.kind() == Kind::TypeAliasDeclaration {
            return self.get_call_signature_return_types(
                definition.type_node(),
                &definition_state,
                visited_ranges,
            );
        }
        Vec::new()
    }

    /// Upstream `isGlobalPromiseTypeReference`.
    fn is_global_promise_type_reference(&mut self, node: Option<P<Node>>) -> bool {
        let Some(node) = node else {
            return false;
        };
        if node.kind() != Kind::TypeReference {
            return false;
        }
        let name = get_type_name(Some(node.as_type_reference_node().type_name));
        (name == "Promise" || name == "PromiseLike")
            && get_type_arguments(Some(node)).len() == 1
            && self.is_global_type_reference_name(&name, node)
    }

    /// Upstream `isGlobalPromiseTypeAnnotation`.
    fn is_global_promise_type_annotation(&mut self, node: Option<P<Node>>) -> bool {
        let Some(node) = node else {
            return false;
        };
        if node.kind() == Kind::ParenthesizedType {
            return self.is_global_promise_type_annotation(node.type_node());
        }
        if node.kind() == Kind::UnionType {
            let members: Vec<P<Node>> = type_members(node)
                .iter()
                .copied()
                .filter(|&m| !nullish_type_annotation(m))
                .collect();
            if members.is_empty() {
                return false;
            }
            return members
                .into_iter()
                .all(|member| self.is_global_promise_type_annotation(Some(member)));
        }
        self.is_global_promise_type_reference(Some(node))
    }

    /// Upstream `getDirectTypeAnnotationBooleanState`.
    pub(super) fn get_direct_type_annotation_boolean_state(
        &mut self,
        node: Option<P<Node>>,
        state: &TypeState,
    ) -> BooleanState {
        if self.has_missing_required_type_arguments(node) {
            return BooleanState::Unknown;
        }
        if self.is_global_promise_type_annotation(node) {
            return BooleanState::NonBoolean;
        }
        let state_from_fn = self.get_function_type_annotation_boolean_state(node, state);
        if state_from_fn != BooleanState::Unknown {
            return state_from_fn;
        }
        let default_state = TypeState::new();
        let is_callable =
            self.is_callable_type_annotation(node, &default_state, &FxHashSet::default());
        if is_callable {
            let allow_nullish_state = state.with_nullish(true);
            if self.get_promised_type_annotation_boolean_state(node, &allow_nullish_state)
                == BooleanState::Boolean
            {
                return BooleanState::Unknown;
            }
            if self.is_promised_type_annotation(node, &TypeState::new(), &FxHashSet::default()) {
                return BooleanState::Unknown;
            }
        }
        self.get_type_annotation_boolean_state(node, state)
    }

    /// Upstream `getFunctionTypeAnnotationBooleanState`.
    pub(super) fn get_function_type_annotation_boolean_state(
        &mut self,
        node: Option<P<Node>>,
        state: &TypeState,
    ) -> BooleanState {
        if !state.function_types_are_boolean
            || !self.is_callable_type_annotation(node, &TypeState::new(), &FxHashSet::default())
        {
            return BooleanState::Unknown;
        }
        let no_nullish = state.with_nullish(false);
        let state_from_promised =
            self.get_promised_type_annotation_boolean_state(node, &no_nullish);
        if state_from_promised != BooleanState::Unknown
            || self.has_nullable_type(node)
            || self.has_unresolved_type_parameter_reference(node, state, node, false)
        {
            return state_from_promised;
        }
        self.get_function_return_type_information_boolean_state(node, false)
    }

    /// Upstream `getPromisedTypeAnnotationBooleanState`.
    pub(super) fn get_promised_type_annotation_boolean_state(
        &mut self,
        node: Option<P<Node>>,
        state: &TypeState,
    ) -> BooleanState {
        if self.has_missing_required_type_arguments(node) {
            return BooleanState::Unknown;
        }
        let Some(node) = node else {
            return BooleanState::Unknown;
        };
        if node.kind() == Kind::ParenthesizedType {
            return self.get_promised_type_annotation_boolean_state(node.type_node(), state);
        }
        if node.kind() == Kind::FunctionType {
            if !state.function_types_are_boolean {
                return BooleanState::NonBoolean;
            }
            if self.is_callable_type_annotation(node.type_node(), state, &FxHashSet::default()) {
                return BooleanState::Unknown;
            }
            let next = state.with_function_types(false);
            return self.get_promised_type_annotation_boolean_state(node.type_node(), &next);
        }
        if node.kind() == Kind::UnionType {
            let mut states = Vec::new();
            for &member in type_members(node) {
                if !nullish_type_annotation(member) || !state.allow_nullish {
                    states.push(
                        self.get_promised_type_annotation_boolean_state(Some(member), state),
                    );
                }
            }
            return combine_boolean_states(&states);
        }
        if node.kind() == Kind::IntersectionType {
            let mut callable_types = Vec::new();
            for &member in type_members(node) {
                if self.is_callable_type_annotation(Some(member), state, &FxHashSet::default()) {
                    callable_types.push(member);
                }
            }
            if !callable_types.is_empty() {
                if !state.function_types_are_boolean {
                    return BooleanState::NonBoolean;
                }
                let mut states = Vec::with_capacity(callable_types.len());
                for member in callable_types {
                    states.push(
                        self.get_promised_type_annotation_boolean_state(Some(member), state),
                    );
                }
                return combine_boolean_states(&states);
            }
            let mut states = Vec::new();
            for &member in type_members(node) {
                if self.is_promised_type_annotation(Some(member), state, &FxHashSet::default()) {
                    states.push(
                        self.get_promised_type_annotation_boolean_state(Some(member), state),
                    );
                }
            }
            if states.is_empty() {
                return BooleanState::Unknown;
            }
            return combine_boolean_states(&states);
        }
        if node.kind() == Kind::TypeLiteral {
            return self.get_promised_type_members_boolean_state(members_of(node), state);
        }
        if node.kind() == Kind::TypeReference {
            return self.get_promised_type_reference_boolean_state(node, state);
        }
        let next = state.with_function_types(false);
        self.get_type_annotation_boolean_state(Some(node), &next)
    }

    /// Upstream `getPromisedTypeMembersBooleanState`.
    fn get_promised_type_members_boolean_state(
        &mut self,
        members: &[P<Node>],
        state: &TypeState,
    ) -> BooleanState {
        let call_signatures: Vec<P<Node>> =
            members.iter().copied().filter(|m| m.kind() == Kind::CallSignature).collect();
        if !call_signatures.is_empty() {
            if !state.function_types_are_boolean {
                return BooleanState::NonBoolean;
            }
            let next = state.with_function_types(false);
            let mut states = Vec::with_capacity(call_signatures.len());
            for member in call_signatures {
                states.push(
                    self.get_promised_type_annotation_boolean_state(member.type_node(), &next),
                );
            }
            return combine_boolean_states(&states);
        }
        if members.is_empty() { BooleanState::Unknown } else { BooleanState::NonBoolean }
    }

    /// Upstream `getPromisedTypeReferenceBooleanState`.
    fn get_promised_type_reference_boolean_state(
        &mut self,
        node: P<Node>,
        state: &TypeState,
    ) -> BooleanState {
        if let Some(binding) = get_type_parameter_resolution(Some(node), state) {
            return self.get_promised_type_annotation_boolean_state(
                Some(binding.node),
                &binding.state,
            );
        }
        let type_arguments = get_type_arguments(Some(node));
        if self.is_global_promise_type_reference(Some(node)) {
            let next = state.with_function_types(false);
            return self.get_type_annotation_boolean_state(type_arguments.first().copied(), &next);
        }
        let name = get_type_name(Some(node.as_type_reference_node().type_name));
        if name.is_empty() {
            return BooleanState::Unknown;
        }
        let inserted = state.visited_type_reference_nodes.borrow_mut().insert(node);
        if !inserted {
            return BooleanState::Unknown;
        }

        let definitions = self.type_definitions(&name, Some(node));
        let mut result = BooleanState::Unknown;
        let interface_definitions = self.interface_definitions(&name, node);
        if !interface_definitions.is_empty() {
            let mut call_signature_states = Vec::new();
            for definition in interface_definitions {
                let definition_state = state.with_type_parameters(get_type_parameter_types(
                    definition,
                    type_arguments,
                    state,
                ));
                call_signature_states.extend(self.get_interface_call_signature_boolean_states(
                    definition,
                    &definition_state,
                    eval_promised_call_signature_return_type,
                    &FxHashSet::default(),
                ));
            }
            result = combine_boolean_states(&call_signature_states);
        } else if let Some(&definition) = definitions.first()
            && definition.kind() == Kind::TypeAliasDeclaration
        {
            let definition_state = state.with_type_parameters(get_type_parameter_types(
                definition,
                type_arguments,
                state,
            ));
            result = self.get_promised_type_annotation_boolean_state(
                definition.type_node(),
                &definition_state,
            );
        }

        state.visited_type_reference_nodes.borrow_mut().remove(&node);
        if result == BooleanState::Unknown
            && self.can_use_type_information_fallback(node, state, &definitions)
        {
            if self.is_callable_type_annotation(Some(node), state, &FxHashSet::default()) {
                result = self.get_function_return_type_information_boolean_state(
                    Some(node),
                    state.allow_nullish,
                );
            } else {
                result =
                    self.get_promised_type_information_boolean_state(node, state.allow_nullish);
            }
        }
        result
    }

    /// Upstream `isPromisedTypeAnnotation`.
    fn is_promised_type_annotation(
        &mut self,
        node: Option<P<Node>>,
        state: &TypeState,
        visited: &FxHashSet<P<Node>>,
    ) -> bool {
        if self.has_missing_required_type_arguments(node) {
            return false;
        }
        if let Some(binding) = get_type_parameter_resolution(node, state) {
            return self.is_promised_type_annotation(Some(binding.node), &binding.state, visited);
        }
        let Some(node) = node else {
            return false;
        };
        match node.kind() {
            Kind::ParenthesizedType => {
                self.is_promised_type_annotation(node.type_node(), state, visited)
            }
            Kind::FunctionType => {
                if self.is_callable_type_annotation(node.type_node(), state, &FxHashSet::default())
                {
                    return false;
                }
                self.is_promised_type_annotation(node.type_node(), state, visited)
            }
            Kind::IntersectionType => {
                let mut callable_types = Vec::new();
                for &member in type_members(node) {
                    if self.is_callable_type_annotation(Some(member), state, &FxHashSet::default())
                    {
                        callable_types.push(member);
                    }
                }
                if !callable_types.is_empty() {
                    return callable_types.into_iter().all(|member| {
                        self.is_promised_type_annotation(Some(member), state, visited)
                    });
                }
                type_members(node).iter().any(|&member| {
                    self.is_promised_type_annotation(Some(member), state, visited)
                })
            }
            Kind::TypeLiteral => {
                let call_signatures: Vec<P<Node>> = members_of(node)
                    .iter()
                    .copied()
                    .filter(|m| m.kind() == Kind::CallSignature)
                    .collect();
                if call_signatures.is_empty() {
                    return false;
                }
                call_signatures.into_iter().all(|member| {
                    self.is_promised_type_annotation(member.type_node(), state, visited)
                })
            }
            Kind::UnionType => {
                let members: Vec<P<Node>> = type_members(node)
                    .iter()
                    .copied()
                    .filter(|&m| !nullish_type_annotation(m))
                    .collect();
                if members.is_empty() {
                    return false;
                }
                members.into_iter().all(|member| {
                    self.is_promised_type_annotation(Some(member), state, visited)
                })
            }
            Kind::TypeReference => self.is_promised_type_reference(node, state, visited),
            _ => false,
        }
    }

    /// Upstream `isPromisedTypeReference`.
    fn is_promised_type_reference(
        &mut self,
        node: P<Node>,
        state: &TypeState,
        visited: &FxHashSet<P<Node>>,
    ) -> bool {
        if self.is_global_promise_type_reference(Some(node)) {
            return true;
        }
        let name = get_type_name(Some(node.as_type_reference_node().type_name));
        let definitions = self.type_definitions(&name, Some(node));
        if definitions.is_empty() || visited.contains(&node) {
            return false;
        }
        let mut next_visited = visited.clone();
        next_visited.insert(node);

        let mut saw_true = false;
        let mut saw_false = false;
        for definition in definitions {
            let definition_state = state.with_type_parameters(get_type_parameter_types(
                definition,
                get_type_arguments(Some(node)),
                state,
            ));
            match definition.kind() {
                Kind::TypeAliasDeclaration => {
                    if self.is_promised_type_annotation(
                        definition.type_node(),
                        &definition_state,
                        &next_visited,
                    ) {
                        saw_true = true;
                    } else {
                        saw_false = true;
                    }
                }
                Kind::InterfaceDeclaration => {
                    match self.get_promised_interface_state(
                        definition,
                        &definition_state,
                        &next_visited,
                    ) {
                        TriState::True => saw_true = true,
                        TriState::False => saw_false = true,
                        TriState::Undefined => {}
                    }
                }
                _ => saw_false = true,
            }
        }
        saw_true && !saw_false
    }

    /// Upstream `getPromisedInterfaceState`.
    fn get_promised_interface_state(
        &mut self,
        interface_node: P<Node>,
        state: &TypeState,
        visited: &FxHashSet<P<Node>>,
    ) -> TriState {
        let mut has_call_signature = false;
        for &member in members_of(interface_node) {
            if member.kind() != Kind::CallSignature {
                continue;
            }
            has_call_signature = true;
            if !self.is_promised_type_annotation(member.type_node(), state, visited) {
                return TriState::False;
            }
        }
        for heritage in interface_extends(interface_node) {
            let name = get_type_name(heritage_name_node(heritage));
            if name.is_empty() || visited.contains(&heritage) {
                continue;
            }
            let mut next_visited = visited.clone();
            next_visited.insert(heritage);
            for definition in self.type_definitions(&name, Some(heritage)) {
                let definition_state = state.with_type_parameters(get_type_parameter_types(
                    definition,
                    get_type_arguments(Some(heritage)),
                    state,
                ));
                if definition.kind() == Kind::InterfaceDeclaration {
                    match self.get_promised_interface_state(
                        definition,
                        &definition_state,
                        &next_visited,
                    ) {
                        TriState::False => return TriState::False,
                        TriState::True => has_call_signature = true,
                        TriState::Undefined => {}
                    }
                } else if definition.kind() == Kind::TypeAliasDeclaration {
                    let return_types = self.get_call_signature_return_types(
                        definition.type_node(),
                        &definition_state,
                        &FxHashSet::default(),
                    );
                    if !return_types.is_empty() {
                        has_call_signature = true;
                        for return_type in return_types {
                            if !self.is_promised_type_annotation(
                                Some(return_type.node),
                                &return_type.state,
                                &next_visited,
                            ) {
                                return TriState::False;
                            }
                        }
                    }
                }
            }
        }
        if has_call_signature { TriState::True } else { TriState::Undefined }
    }

    /// Upstream `isCallableTypeAnnotation`.
    pub(super) fn is_callable_type_annotation(
        &mut self,
        node: Option<P<Node>>,
        state: &TypeState,
        visited: &FxHashSet<P<Node>>,
    ) -> bool {
        if self.has_missing_required_type_arguments(node) {
            return false;
        }
        if let Some(binding) = get_type_parameter_resolution(node, state) {
            return self.is_callable_type_annotation(Some(binding.node), &binding.state, visited);
        }
        if is_function_type_annotation(node, self) {
            return true;
        }
        let Some(node) = node else {
            return false;
        };
        match node.kind() {
            Kind::ParenthesizedType => {
                return self.is_callable_type_annotation(node.type_node(), state, visited);
            }
            Kind::UnionType => {
                let members: Vec<P<Node>> = type_members(node)
                    .iter()
                    .copied()
                    .filter(|&m| !nullish_type_annotation(m))
                    .collect();
                if members.is_empty() {
                    return false;
                }
                return members.into_iter().all(|member| {
                    self.is_callable_type_annotation(Some(member), state, visited)
                });
            }
            Kind::IntersectionType => {
                return type_members(node).iter().any(|&member| {
                    self.is_callable_type_annotation(Some(member), state, visited)
                });
            }
            Kind::TypeReference => {}
            _ => return false,
        }

        let type_name = node.as_type_reference_node().type_name;
        if type_name.kind() == Kind::QualifiedName {
            return self.type_information_has_call_signatures(node);
        }
        let name = get_type_name(Some(type_name));
        if name.is_empty() || visited.contains(&node) {
            return false;
        }
        let definitions = self.type_definitions(&name, Some(node));
        if definitions.is_empty() {
            return false;
        }
        let mut next_visited = visited.clone();
        next_visited.insert(node);
        for definition in definitions {
            let definition_state = state.with_type_parameters(get_type_parameter_types(
                definition,
                get_type_arguments(Some(node)),
                state,
            ));
            if definition.kind() == Kind::InterfaceDeclaration {
                if !self
                    .get_interface_call_signature_boolean_states(
                        definition,
                        &definition_state,
                        eval_unknown_return_type,
                        &FxHashSet::default(),
                    )
                    .is_empty()
                {
                    return true;
                }
            } else if definition.kind() == Kind::TypeAliasDeclaration
                && self.is_callable_type_annotation(
                    definition.type_node(),
                    &definition_state,
                    &next_visited,
                )
            {
                return true;
            }
        }
        false
    }
}
