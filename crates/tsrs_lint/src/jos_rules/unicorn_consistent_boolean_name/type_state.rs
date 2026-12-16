//! Port of `type_state.go` for `unicorn-consistent-boolean-name`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use super::Runner;

/// Mirrors the upstream type state object. `visited_type_reference_nodes` is shared by copies,
/// as the JavaScript spread copies references to the same `Set`.
#[derive(Clone)]
pub(super) struct TypeState {
    pub(super) visited_type_reference_nodes: Rc<RefCell<FxHashSet<P<Node>>>>,
    pub(super) visited_type_parameter_nodes: Rc<FxHashSet<P<Node>>>,
    pub(super) function_types_are_boolean: bool,
    pub(super) allow_nullish: bool,
    pub(super) type_parameter_types: Rc<BTreeMap<String, TypeBinding>>,
}

/// A type node together with the state it must be read in.
#[derive(Clone)]
pub(super) struct TypeBinding {
    pub(super) node: P<Node>,
    pub(super) state: TypeState,
}

impl TypeState {
    /// Upstream `getTypeState()` with no overrides.
    pub(super) fn new() -> Self {
        Self {
            visited_type_reference_nodes: Rc::new(RefCell::new(FxHashSet::default())),
            visited_type_parameter_nodes: Rc::new(FxHashSet::default()),
            function_types_are_boolean: true,
            allow_nullish: true,
            type_parameter_types: Rc::new(BTreeMap::new()),
        }
    }

    /// Upstream `getTypeState(partial)` where `partial` sets only the flags given.
    pub(super) fn from_flags(
        function_types_are_boolean: Option<bool>,
        allow_nullish: Option<bool>,
    ) -> Self {
        let mut state = Self::new();
        if let Some(value) = function_types_are_boolean {
            state.function_types_are_boolean = value;
        }
        if let Some(value) = allow_nullish {
            state.allow_nullish = value;
        }
        state
    }

    /// `{...typeState, typeParameterTypes}`.
    pub(super) fn with_type_parameters(
        &self,
        type_parameter_types: BTreeMap<String, TypeBinding>,
    ) -> Self {
        let mut next = self.clone();
        next.type_parameter_types = Rc::new(type_parameter_types);
        next
    }

    /// `{...typeState, functionTypesAreBoolean}`.
    pub(super) fn with_function_types(&self, function_types_are_boolean: bool) -> Self {
        let mut next = self.clone();
        next.function_types_are_boolean = function_types_are_boolean;
        next
    }

    /// `{...typeState, allowNullish}`.
    pub(super) fn with_nullish(&self, allow_nullish: bool) -> Self {
        let mut next = self.clone();
        next.allow_nullish = allow_nullish;
        next
    }
}

/// Upstream `getTypeName`: a dotted name for an `Identifier` or a `QualifiedName`.
pub(super) fn get_type_name(node: Option<P<Node>>) -> String {
    let Some(node) = node else {
        return String::new();
    };
    match node.kind() {
        Kind::Identifier => node.text().to_owned(),
        Kind::QualifiedName => {
            let qn = node.as_qualified_name();
            let left = get_type_name(Some(qn.left));
            if left.is_empty() {
                return String::new();
            }
            format!("{left}.{}", qn.right.text())
        }
        _ => String::new(),
    }
}

/// Upstream `getTypeArguments`: the type arguments of a reference or heritage clause.
pub(super) fn get_type_arguments(node: Option<P<Node>>) -> &'static [P<Node>] {
    let Some(node) = node else {
        return &[];
    };
    type_arguments_of(node)
}

/// Returns the type parameter declarations of a definition (upstream `typeParameters?.params`).
pub(super) fn type_parameter_of(definition: P<Node>) -> &'static [P<Node>] {
    type_parameters_of(definition)
}

/// Upstream `getTypeParameterResolution`: a reference to a bound type parameter resolves to
/// the bound type, following chains of bindings.
pub(super) fn get_type_parameter_resolution(
    node: Option<P<Node>>,
    state: &TypeState,
) -> Option<TypeBinding> {
    let mut current_node = node?;
    let mut current_state = state.clone();
    loop {
        let name = if current_node.kind() == Kind::TypeReference {
            get_type_name(Some(current_node.as_type_reference_node().type_name))
        } else {
            String::new()
        };
        if name.is_empty() {
            return None;
        }
        let type_param_type = current_state.type_parameter_types.get(&name)?.clone();
        if current_state.visited_type_parameter_nodes.contains(&type_param_type.node) {
            return None;
        }
        let mut visited = (*current_state.visited_type_parameter_nodes).clone();
        visited.insert(type_param_type.node);
        let mut next_state = current_state.clone();
        next_state.visited_type_parameter_nodes = Rc::new(visited);

        let next_name = if type_param_type.node.kind() == Kind::TypeReference {
            get_type_name(Some(type_param_type.node.as_type_reference_node().type_name))
        } else {
            String::new()
        };
        let next_binding = next_state.type_parameter_types.get(&next_name);
        if next_binding.is_none_or(|b| next_state.visited_type_parameter_nodes.contains(&b.node)) {
            return Some(TypeBinding { node: type_param_type.node, state: next_state });
        }
        current_node = type_param_type.node;
        current_state = next_state;
    }
}

/// Upstream `resolveTypeParameterType`: eager at the top level.
pub(super) fn resolve_type_parameter_type(node: P<Node>, state: &TypeState) -> TypeBinding {
    if let Some(binding) = get_type_parameter_resolution(Some(node), state) {
        return binding;
    }
    TypeBinding { node, state: state.clone() }
}

/// Upstream `getTypeParameterTypes`.
pub(super) fn get_type_parameter_types(
    definition: P<Node>,
    type_arguments: &[P<Node>],
    state: &TypeState,
) -> BTreeMap<String, TypeBinding> {
    let mut type_parameter_types = (*state.type_parameter_types).clone();
    for (index, &parameter) in type_parameter_of(definition).iter().enumerate() {
        let Some(param_name) = parameter.name() else {
            continue;
        };
        let name = param_name.text().to_owned();
        if let Some(&arg) = type_arguments.get(index) {
            type_parameter_types.insert(name, resolve_type_parameter_type(arg, state));
        } else if let Some(default_type) = default_type_of(parameter) {
            let inner = state.with_type_parameters(type_parameter_types.clone());
            type_parameter_types.insert(name, resolve_type_parameter_type(default_type, &inner));
        } else {
            type_parameter_types.remove(&name);
        }
    }
    type_parameter_types
}

/// Upstream `hasTypeParameterReference`: a type reference named `name` occurs under `node`.
pub(super) fn has_type_parameter_reference(node: P<Node>, name: &str) -> bool {
    fn visit(current: P<Node>, name: &str, found: &mut bool) {
        if *found {
            return;
        }
        if current.kind() == Kind::TypeReference
            && get_type_name(Some(current.as_type_reference_node().type_name)) == name
        {
            *found = true;
            return;
        }
        current.for_each_child(&mut |child| {
            visit(child, name, found);
            *found
        });
    }
    let mut found = false;
    visit(node, name, &mut found);
    found
}

/// Upstream `hasTypeParameterReferenceInType`.
pub(super) fn has_type_parameter_reference_in_type(node: P<Node>, state: &TypeState) -> bool {
    state.type_parameter_types.keys().any(|name| has_type_parameter_reference(node, name))
}

/// Upstream `hasUnresolvedTypeParameters`.
pub(super) fn has_unresolved_type_parameters(state: &TypeState) -> bool {
    state
        .type_parameter_types
        .iter()
        .any(|(name, binding)| has_type_parameter_reference(binding.node, name))
}

impl Runner<'_, '_> {
    /// Upstream `hasUnresolvedTypeParameterReference`: a reference to a type parameter
    /// that is not bound in `state`.
    pub(super) fn has_unresolved_type_parameter_reference(
        &mut self,
        node: Option<P<Node>>,
        state: &TypeState,
        location: Option<P<Node>>,
        check_node: bool,
    ) -> bool {
        let Some(node) = node else {
            return false;
        };
        let mut stack = vec![(node, check_node)];
        let mut visited = FxHashSet::default();
        while let Some((current, should_check)) = stack.pop() {
            if !visited.insert(current) {
                continue;
            }
            let name = if current.kind() == Kind::TypeReference {
                get_type_name(Some(current.as_type_reference_node().type_name))
            } else {
                String::new()
            };
            if should_check
                && !name.is_empty()
                && get_type_parameter_resolution(Some(current), state).is_none()
            {
                for declaration in self.type_definitions(&name, location) {
                    if declaration.kind() == Kind::TypeParameter {
                        return true;
                    }
                }
            }
            current.for_each_child(&mut |child| {
                stack.push((child, true));
                false
            });
        }
        false
    }

    /// Upstream `hasMissingRequiredTypeArguments`.
    pub(super) fn has_missing_required_type_arguments(
        &mut self,
        mut node: Option<P<Node>>,
    ) -> bool {
        while let Some(n) = node {
            if n.kind() != Kind::ParenthesizedType {
                break;
            }
            node = n.type_node();
        }
        let Some(node) = node else {
            return false;
        };
        if node.kind() != Kind::TypeReference {
            return false;
        }
        let name = get_type_name(Some(node.as_type_reference_node().type_name));
        let type_arguments = get_type_arguments(Some(node));
        for declaration in self.type_definitions(&name, Some(node)) {
            for (index, &parameter) in type_parameter_of(declaration).iter().enumerate() {
                if index >= type_arguments.len() && default_type_of(parameter).is_none() {
                    return true;
                }
            }
        }
        false
    }
}

/// Reports the nullish keyword types upstream lists in `nullishTypeAnnotationTypes`.
pub(super) fn nullish_type_annotation(node: P<Node>) -> bool {
    if node.kind() == Kind::LiteralType {
        return node.as_literal_type_node().literal.kind() == Kind::NullKeyword;
    }
    matches!(node.kind(), Kind::NullKeyword | Kind::UndefinedKeyword)
}

/// Reports the type nodes upstream lists in `unknownTypeAnnotationTypes`.
pub(super) fn unknown_type_annotation(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::AnyKeyword | Kind::NeverKeyword | Kind::UnknownKeyword | Kind::ConditionalType
    )
}

/// The member type list of a union or intersection type (`ESTree` `types`).
pub(super) fn type_members(node: P<Node>) -> &'static [P<Node>] {
    match node.kind() {
        Kind::UnionType => node.as_union_type_node().types().nodes(),
        Kind::IntersectionType => node.as_intersection_type_node().types().nodes(),
        _ => &[],
    }
}

/// The `default` of a type parameter declaration.
pub(super) fn default_type_of(parameter: P<Node>) -> Option<P<Node>> {
    parameter.as_type_parameter_declaration().default_type
}

/// The modifier list of a node, or empty.
pub(super) fn modifier_nodes(node: P<Node>) -> &'static [P<Node>] {
    node.modifiers().map_or(&[], |list| list.nodes())
}

/// The initializer of a declaration, or `None`.
pub(super) fn init_of(node: P<Node>) -> Option<P<Node>> {
    match node.kind() {
        Kind::VariableDeclaration
        | Kind::Parameter
        | Kind::PropertyDeclaration
        | Kind::BindingElement
        | Kind::ForInStatement
        | Kind::ForOfStatement => node.initializer(),
        _ => None,
    }
}

/// The `expression` of a node that has one, or `None`.
pub(super) fn expr_of(node: P<Node>) -> Option<P<Node>> {
    match node.kind() {
        Kind::ParenthesizedExpression
        | Kind::AsExpression
        | Kind::TypeAssertionExpression
        | Kind::SatisfiesExpression
        | Kind::NonNullExpression
        | Kind::PropertyAccessExpression
        | Kind::ElementAccessExpression
        | Kind::CallExpression
        | Kind::ExpressionWithTypeArguments
        | Kind::AwaitExpression
        | Kind::ReturnStatement
        | Kind::ExpressionStatement
        | Kind::ForInStatement
        | Kind::ForOfStatement
        | Kind::NewExpression
        | Kind::TypeOfExpression
        | Kind::VoidExpression
        | Kind::DeleteExpression
        | Kind::SpreadElement
        | Kind::YieldExpression => node.expression(),
        _ => None,
    }
}

/// The type parameter list of a declaration that can have one.
pub(super) fn type_parameters_of(node: P<Node>) -> &'static [P<Node>] {
    match node.kind() {
        Kind::InterfaceDeclaration
        | Kind::TypeAliasDeclaration
        | Kind::FunctionDeclaration
        | Kind::FunctionExpression
        | Kind::ArrowFunction
        | Kind::MethodDeclaration
        | Kind::ClassDeclaration
        | Kind::ClassExpression
        | Kind::CallSignature
        | Kind::FunctionType => node.type_parameters(),
        _ => &[],
    }
}

/// The type argument list of a reference, heritage clause, or call.
pub(super) fn type_arguments_of(node: P<Node>) -> &'static [P<Node>] {
    match node.kind() {
        Kind::TypeReference
        | Kind::ExpressionWithTypeArguments
        | Kind::CallExpression
        | Kind::NewExpression => node.type_arguments(),
        _ => &[],
    }
}

/// The member list of an interface, type literal, or class.
pub(super) fn members_of(node: P<Node>) -> &'static [P<Node>] {
    match node.kind() {
        Kind::InterfaceDeclaration
        | Kind::TypeLiteral
        | Kind::ClassDeclaration
        | Kind::ClassExpression => node.members(),
        _ => &[],
    }
}
