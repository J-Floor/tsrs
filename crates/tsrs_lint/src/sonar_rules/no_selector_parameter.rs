//! Port of `SonarJS` rule `no-selector-parameter` (S2301) from
//! `internal/rules/no_selector_parameter`.

use tsrs_ast::{self as ast, Kind, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

const MESSAGE: &str = r#"Provide multiple methods instead of using "{{parameterName}}" to determine which action to take."#;

fn build_message(parameter_name: &str) -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: sonar::expand_message(MESSAGE, &[("parameterName", parameter_name)]),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoSelectorParameter {
    suspect_test_nodes: Vec<P<Node>>,
    suspect_bodies: Vec<P<Node>>,
    suspect_return_statements: Vec<P<Node>>,
}

impl NoSelectorParameter {
    fn handle_function_body(&mut self, body: P<Node>) {
        let statements = body.as_block().statements.nodes();
        if statements.len() == 1 {
            self.suspect_bodies.push(statements[0]);
        }
    }

    fn visit_function_expression(&mut self, node: P<Node>) {
        if !sonar::is_function_node(node) || is_callback_argument(node) {
            return;
        }
        if let Some(body) = node.body()
            && body.kind() == Kind::Block
        {
            self.handle_function_body(body);
        }
    }
}

impl Rule for NoSelectorParameter {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
                    | Kind::ArrowFunction
                    | Kind::Identifier
                    | Kind::ConditionalExpression
                    | Kind::IfStatement
                    | Kind::ReturnStatement
            ) | Listener::Exit(Kind::IfStatement | Kind::ReturnStatement)
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        match listener {
            Listener::Enter(Kind::FunctionDeclaration) => {
                if let Some(body) = node.body()
                    && body.kind() == Kind::Block
                {
                    self.handle_function_body(body);
                }
            }
            Listener::Enter(
                Kind::FunctionExpression
                | Kind::MethodDeclaration
                | Kind::GetAccessor
                | Kind::SetAccessor
                | Kind::Constructor,
            ) => {
                self.visit_function_expression(node);
            }
            Listener::Enter(Kind::ArrowFunction) => {
                if is_callback_argument(node) {
                    return;
                }
                if let Some(body) = node.body()
                    && body.kind() == Kind::Block
                {
                    self.handle_function_body(body);
                }
            }
            Listener::Enter(Kind::Identifier) => {
                if ast::is_jsx_tag_name(node) || is_jsx_attribute_name(node) {
                    return;
                }
                let is_suspect = self
                    .suspect_test_nodes
                    .iter()
                    .any(|&test_node| test_node == node || is_a_child_of(node, test_node));
                if !is_suspect {
                    return;
                }
                let scope_id = sonar::get_scope(ctx, node);
                let Some(var_id) = sonar::get_variable_from_identifier(ctx, node, scope_id) else {
                    return;
                };
                let (var_name, param_def_name) = {
                    let sm_rc = sonar::get_scope_manager(ctx);
                    let sm = sm_rc.borrow();
                    let variable = sm.var(var_id);
                    let Some(def) = variable.defs.last() else {
                        return;
                    };
                    if def.def_type != sonar::DefinitionType::Parameter {
                        return;
                    }
                    (variable.name.clone(), def.name)
                };
                let t = sonar::get_type_from_tree_node(ctx, param_def_name);
                if sonar::is_boolean_type(t) && !is_estree_property_value(param_def_name) {
                    let secondary = [sonar::to_secondary_location_range(
                        parameter_identifier_range(ctx.source_file, param_def_name),
                        format!(r#"Parameter "{var_name}" was declared here"#),
                    )];
                    sonar::report_node(ctx, node, build_message(&var_name), &secondary);
                }
            }
            Listener::Enter(Kind::ConditionalExpression) => {
                let Some(parent) = sonar::estree_parent(node) else {
                    return;
                };
                if self.suspect_bodies.contains(&parent)
                    || self.suspect_return_statements.contains(&parent)
                {
                    let conditional = node.as_conditional_expression();
                    if !has_side_effects(conditional.when_true)
                        && !has_side_effects(conditional.when_false)
                    {
                        return;
                    }
                    self.suspect_test_nodes.push(sonar::unparen(conditional.condition));
                }
            }
            Listener::Enter(Kind::IfStatement) => {
                if self.suspect_bodies.contains(&node)
                    && node.as_if_statement().else_statement.is_some()
                {
                    self.suspect_test_nodes.push(sonar::unparen(node.as_if_statement().expression));
                }
            }
            Listener::Exit(Kind::IfStatement) => {
                if self.suspect_bodies.contains(&node)
                    && node.as_if_statement().else_statement.is_some()
                {
                    self.suspect_test_nodes.pop();
                }
            }
            Listener::Enter(Kind::ReturnStatement) if self.suspect_bodies.contains(&node) => {
                self.suspect_return_statements.push(node);
            }
            Listener::Exit(Kind::ReturnStatement) if self.suspect_bodies.contains(&node) => {
                self.suspect_return_statements.pop();
            }
            _ => {}
        }
    }
}

fn is_a_child_of(mut identifier: P<Node>, node: P<Node>) -> bool {
    while let Some(parent) = identifier.parent() {
        if parent == node {
            return true;
        }
        identifier = parent;
    }
    false
}

fn is_jsx_attribute_name(node: P<Node>) -> bool {
    node.parent()
        .is_some_and(|p| p.kind() == Kind::JsxAttribute && p.name() == Some(node))
}

fn is_estree_property_value(name: P<Node>) -> bool {
    let Some(element) = name.parent() else {
        return false;
    };
    if element.kind() != Kind::BindingElement || element.name() != Some(name) {
        return false;
    }
    if element.parent().is_none_or(|p| p.kind() != Kind::ObjectBindingPattern) {
        return false;
    }
    let binding = element.as_binding_element();
    binding.initializer().is_none() && binding.dot_dot_dot_token().is_none()
}

fn parameter_identifier_range(file: P<SourceFile>, name: P<Node>) -> Range {
    let r = trim_node_range(file, name);
    if let Some(param) = name.parent()
        && param.kind() == Kind::Parameter
        && param.name() == Some(name)
    {
        let p = param.as_parameter_declaration();
        if p.dot_dot_dot_token().is_none() {
            if let Some(type_node) = sonar::estree_type_annotation(p.type_()) {
                return Range { pos: r.pos, end: type_node.end().expect_source("type end") };
            }
            if let Some(q) = p.question_token() {
                return Range { pos: r.pos, end: q.end().expect_source("question end") };
            }
        }
    }
    r
}

fn is_callback_argument(node: P<Node>) -> bool {
    let mut property_key: Option<P<Node>> = None;
    let mut is_property = false;
    let mut parent: Option<P<Node>> = None;

    match node.kind() {
        Kind::MethodDeclaration
        | Kind::GetAccessor
        | Kind::SetAccessor
        | Kind::Constructor => {
            if node.parent().is_some_and(|p| p.kind() == Kind::ObjectLiteralExpression) {
                is_property = true;
                property_key = node.name();
            }
        }
        _ => {
            parent = sonar::estree_parent(node);
            if let Some(p) = parent
                && p.kind() == Kind::PropertyAssignment
                && sonar::unparen(p.as_property_assignment().initializer.get()) == node
            {
                is_property = true;
                property_key = p.name();
            }
        }
    }

    let is_event_handler_property = is_property
        && property_key.is_some_and(|key| {
            key.kind() != Kind::ComputedPropertyName
                && (key.kind() == Kind::Identifier || is_literal_key(key))
                && matches_on_uppercase(property_key_string(key))
        });

    let is_call_argument = parent.is_some_and(|p| {
        p.kind() == Kind::CallExpression
            && p.expression().is_none_or(|e| e.kind() != Kind::ImportKeyword)
            && p.arguments().iter().any(|&arg| sonar::unparen(arg) == node)
    });

    is_call_argument
        || parent.is_some_and(|p| p.kind() == Kind::JsxExpression)
        || is_event_handler_property
}

fn is_literal_key(key: P<Node>) -> bool {
    matches!(key.kind(), Kind::StringLiteral | Kind::NumericLiteral | Kind::BigIntLiteral)
}

fn property_key_string(key: P<Node>) -> &'static str {
    match key.kind() {
        Kind::Identifier | Kind::StringLiteral => key.text(),
        _ => "",
    }
}

fn matches_on_uppercase(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 3 && bytes[0] == b'o' && bytes[1] == b'n' && bytes[2].is_ascii_uppercase()
}

fn has_side_effects(node: P<Node>) -> bool {
    let node = sonar::unparen(node);
    match node.kind() {
        Kind::CallExpression => {
            !sonar::has_chain_expression_parent(node)
                && node.expression().is_none_or(|e| e.kind() != Kind::ImportKeyword)
        }
        Kind::NewExpression
        | Kind::YieldExpression
        | Kind::AwaitExpression
        | Kind::PostfixUnaryExpression
        | Kind::DeleteExpression => true,
        Kind::PrefixUnaryExpression => {
            let prefix = node.as_prefix_unary_expression();
            if matches!(prefix.operator, Kind::PlusPlusToken | Kind::MinusMinusToken) {
                return true;
            }
            has_side_effects(prefix.operand)
        }
        Kind::TypeOfExpression | Kind::VoidExpression => {
            node.expression().is_some_and(has_side_effects)
        }
        Kind::BinaryExpression => {
            if sonar::is_assignment_expression(node) {
                return true;
            }
            let binary = node.as_binary_expression();
            has_side_effects(binary.left) || has_side_effects(binary.right())
        }
        Kind::ConditionalExpression => {
            let conditional = node.as_conditional_expression();
            has_side_effects(conditional.when_true) || has_side_effects(conditional.when_false)
        }
        Kind::PropertyAccessExpression | Kind::ElementAccessExpression => {
            if sonar::has_chain_expression_parent(node) {
                return false;
            }
            sonar::member_object(node).is_some_and(has_side_effects)
        }
        Kind::ArrayLiteralExpression => {
            if !sonar::is_array_expression(node) {
                return false;
            }
            node.as_array_literal_expression()
                .elements
                .nodes()
                .iter()
                .any(|&el| el.kind() != Kind::OmittedExpression && has_side_effects(el))
        }
        Kind::ObjectLiteralExpression => {
            if sonar::is_destructuring_pattern(node) {
                return false;
            }
            node.as_object_literal_expression().properties.nodes().iter().any(|&prop| {
                prop.kind() == Kind::PropertyAssignment
                    && has_side_effects(prop.as_property_assignment().initializer.get())
            })
        }
        _ => false,
    }
}
