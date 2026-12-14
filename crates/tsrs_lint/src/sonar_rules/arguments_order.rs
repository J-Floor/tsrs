//! Port of `SonarJS` rule `arguments-order` (S2234) from `internal/rules/arguments_order`.

use std::sync::OnceLock;

use regex::Regex;
use tsrs_ast::{self as ast, Kind, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::VariableId;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Operand {
    Variable(VariableId),
    Name(String),
}

impl Operand {
    fn of(variable: Option<VariableId>, name: &str) -> Self {
        match variable {
            Some(v) => Self::Variable(v),
            None => Self::Name(name.to_owned()),
        }
    }
}

struct FunctionSignature {
    params: Vec<Option<String>>,
    declaration: Option<P<Node>>,
    declaration_params: Vec<P<Node>>,
    has_params: bool,
}

fn build_arguments_order_message(arg1: &str, arg2: &str) -> RuleMessage {
    RuleMessage {
        id: "argumentsOrder".into(),
        description: format!(
            "Arguments '{arg1}' and '{arg2}' have the same names but not the same order as the function parameters."
        ),
        help: String::new(),
    }
}

fn is_comparison_operator(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::EqualsEqualsToken
            | Kind::ExclamationEqualsToken
            | Kind::EqualsEqualsEqualsToken
            | Kind::ExclamationEqualsEqualsToken
            | Kind::LessThanToken
            | Kind::LessThanEqualsToken
            | Kind::GreaterThanToken
            | Kind::GreaterThanEqualsToken
    )
}

fn identifier_name(node: P<Node>) -> Option<&'static str> {
    let node = sonar::unparen(node);
    (node.kind() == Kind::Identifier).then(|| node.text())
}

#[derive(Default)]
pub struct ArgumentsOrder;

impl Rule for ArgumentsOrder {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::NewExpression | Kind::CallExpression))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::NewExpression) => check_arguments(ctx, node),
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                check_arguments(ctx, node);
            }
            _ => {}
        }
    }
}

fn check_arguments(ctx: &mut RuleContext<'_>, function_call: P<Node>) {
    let args = function_call.arguments();
    let argument_names: Vec<Option<&'static str>> =
        args.iter().map(|&arg| identifier_name(arg)).collect();

    let identifier_count = argument_names.iter().filter(|n| n.is_some()).count();
    if identifier_count < 2 {
        return;
    }

    let Some(resolved_function) = resolve_function_declaration(ctx, function_call) else {
        return;
    };

    if is_crypto_cyclic_rotation(function_call, &resolved_function.params) {
        return;
    }

    for (argument_index, argument_name) in argument_names.iter().enumerate() {
        let Some(arg_name) = *argument_name else {
            continue;
        };
        if arg_name.is_empty() {
            continue;
        }
        if let Some(swapped_arg_name) = get_swapped_argument_name(
            ctx,
            &argument_names,
            &resolved_function.params,
            arg_name,
            argument_index,
            function_call,
        ) && !swapped_arg_name.is_empty()
            && !are_compared_arguments(ctx, [arg_name, &swapped_arg_name], function_call)
            && !is_intentional_comparator_reversal(function_call, arg_name, &swapped_arg_name)
            && !is_in_directional_context(function_call)
            && !is_intentional_ternary_swap(ctx, function_call, arg_name, &swapped_arg_name)
        {
            raise_issue(ctx, arg_name, &swapped_arg_name, &resolved_function, function_call);
            return;
        }
    }
}

fn resolve_member_snapshot(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<VariableId> {
    let node = sonar::unparen(node);
    if node.kind() != Kind::Identifier {
        return None;
    }
    let var_id = sonar::get_variable_from_name(ctx, node.text(), node)?;
    let snapshot_object = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let variable = sm.var(var_id);
        if variable.defs.len() != 1 || variable.defs[0].def_type != sonar::DefinitionType::Variable
        {
            return None;
        }
        let def = &variable.defs[0];
        if def.kind != "const" || def.node.name().is_none_or(|n| n.kind() != Kind::Identifier) {
            return None;
        }
        let snapshot = sonar::init(def.node)?;
        if sonar::get_unique_write_reference(&sm, var_id) != Some(snapshot)
            || sonar::has_chain_expression_parent(snapshot)
            || !(sonar::is_dot_notation(snapshot) || sonar::is_index_notation(snapshot))
        {
            return None;
        }
        let obj = sonar::member_object(snapshot)?;
        (obj.kind() == Kind::Identifier).then_some(obj)?
    };
    sonar::get_variable_from_name(ctx, snapshot_object.text(), snapshot_object)
}

fn get_operand(ctx: &mut RuleContext<'_>, raw: P<Node>) -> Option<Operand> {
    let node = sonar::unparen(raw);
    if sonar::has_chain_expression_parent(node) {
        return None;
    }
    match node.kind() {
        Kind::Identifier => {
            let var = sonar::get_variable_from_name(ctx, node.text(), node);
            Some(Operand::of(var, node.text()))
        }
        Kind::CallExpression => {
            let expr = node.expression()?;
            if expr.kind() == Kind::ImportKeyword {
                return None;
            }
            get_operand(ctx, expr)
        }
        Kind::PropertyAccessExpression | Kind::ElementAccessExpression => {
            get_operand(ctx, node.expression()?)
        }
        _ => None,
    }
}

fn are_compared_arguments(
    ctx: &mut RuleContext<'_>,
    argument_names: [&str; 2],
    node: P<Node>,
) -> bool {
    let mut maybe_if_stmt = None;
    let mut ancestor = node.parent();
    while let Some(anc) = ancestor {
        if anc.kind() == Kind::IfStatement {
            maybe_if_stmt = Some(anc);
            break;
        }
        ancestor = anc.parent();
    }
    let Some(if_stmt) = maybe_if_stmt else {
        return false;
    };
    let test = unwrap_negation(sonar::unparen(if_stmt.as_if_statement().expression));
    let sides_nodes = match test.kind() {
        Kind::BinaryExpression => {
            let bin = test.as_binary_expression();
            if !is_comparison_operator(bin.operator_token.kind()) {
                return false;
            }
            [bin.left, bin.right()]
        }
        Kind::CallExpression => {
            if sonar::has_chain_expression_parent(test)
                || test.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
            {
                return false;
            }
            let args = test.arguments();
            let Some(c) = sonar::callee(test) else {
                return false;
            };
            if args.len() != 1
                || !sonar::is_member_expression(c)
                || sonar::has_chain_expression_parent(c)
            {
                return false;
            }
            let Some(lhs) = c.expression() else {
                return false;
            };
            [lhs, args[0]]
        }
        _ => return false,
    };

    let mut sides: [Vec<Operand>; 2] = [Vec::new(), Vec::new()];
    for (i, side) in sides_nodes.into_iter().enumerate() {
        if let Some(op) = get_operand(ctx, side) {
            sides[i].push(op);
        }
        if let Some(snapshot) = resolve_member_snapshot(ctx, side) {
            sides[i].push(Operand::Variable(snapshot));
        }
    }
    let first =
        Operand::of(sonar::get_variable_from_name(ctx, argument_names[0], node), argument_names[0]);
    let second =
        Operand::of(sonar::get_variable_from_name(ctx, argument_names[1], node), argument_names[1]);
    (sides[0].contains(&first) && sides[1].contains(&second))
        || (sides[0].contains(&second) && sides[1].contains(&first))
}

fn is_intentional_comparator_reversal(
    function_call: P<Node>,
    arg1_name: &str,
    arg2_name: &str,
) -> bool {
    let Some(enclosing_func) = find_enclosing_function_expression(function_call) else {
        return false;
    };
    let params = enclosing_func.parameters();
    if params.len() != 2 {
        return false;
    }
    let (Some(param0_name), Some(param1_name)) =
        (estree_identifier_param_name(params[0]), estree_identifier_param_name(params[1]))
    else {
        return false;
    };
    if sonar::utf16_length(param0_name) > 1 || sonar::utf16_length(param1_name) > 1 {
        return false;
    }
    let has_param_name = |name: &str| name == param0_name || name == param1_name;
    if !has_param_name(arg1_name) || !has_param_name(arg2_name) {
        return false;
    }
    let is_the_call = |node: Option<P<Node>>| {
        node.is_some_and(|n| {
            sonar::unparen(n) == function_call && !sonar::has_chain_expression_parent(function_call)
        })
    };
    let Some(body) = enclosing_func.body() else {
        return false;
    };
    if is_the_call(Some(body)) {
        return true;
    }
    if body.kind() == Kind::Block {
        let statements = body.as_block().statements.nodes();
        if statements.len() == 1
            && statements[0].kind() == Kind::ReturnStatement
            && is_the_call(statements[0].as_return_statement().expression())
        {
            return true;
        }
    }
    false
}

fn is_in_directional_context(node: P<Node>) -> bool {
    let mut ancestor = node.parent();
    while let Some(anc) = ancestor {
        if let Some(key) = estree_property_key(anc)
            && matches!(key.kind(), Kind::Identifier | Kind::StringLiteral)
            && matches_directional_keyword(key.text())
        {
            return true;
        }
        ancestor = anc.parent();
    }
    false
}

fn is_intentional_ternary_swap(
    ctx: &RuleContext<'_>,
    function_call: P<Node>,
    arg1_name: &str,
    arg2_name: &str,
) -> bool {
    if sonar::has_chain_expression_parent(function_call) {
        return false;
    }
    let Some(parent) = sonar::estree_parent(function_call) else {
        return false;
    };
    if parent.kind() != Kind::ConditionalExpression {
        return false;
    }
    let conditional = parent.as_conditional_expression();
    let other_branch = if sonar::unparen(conditional.when_true) == function_call {
        Some(sonar::unparen(conditional.when_false))
    } else if sonar::unparen(conditional.when_false) == function_call {
        Some(sonar::unparen(conditional.when_true))
    } else {
        None
    };
    let Some(other_call) = other_branch else {
        return false;
    };
    if other_call.kind() != Kind::CallExpression
        || sonar::has_chain_expression_parent(other_call)
        || other_call.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
    {
        return false;
    }
    let (Some(callee1), Some(callee2)) = (sonar::callee(function_call), sonar::callee(other_call))
    else {
        return false;
    };
    if get_text(ctx, callee1) != get_text(ctx, callee2) {
        return false;
    }
    let args = function_call.arguments();
    let other_args = other_call.arguments();
    if other_args.len() != args.len() {
        return false;
    }
    let find_index =
        |name: &str| args.iter().position(|&a| identifier_name(a) == Some(name));
    let (Some(idx1), Some(idx2)) = (find_index(arg1_name), find_index(arg2_name)) else {
        return false;
    };
    if !(identifier_name(other_args[idx1]) == Some(arg2_name)
        && identifier_name(other_args[idx2]) == Some(arg1_name))
    {
        return false;
    }
    let test = sonar::unparen(conditional.condition);
    if test.kind() != Kind::BinaryExpression {
        return false;
    }
    let bin = test.as_binary_expression();
    if !is_comparison_operator(bin.operator_token.kind()) {
        return false;
    }
    let (Some(left_name), Some(right_name)) =
        (identifier_name(bin.left), identifier_name(bin.right()))
    else {
        return false;
    };
    let has_cond_name = |name: &str| name == left_name || name == right_name;
    has_cond_name(arg1_name) && has_cond_name(arg2_name)
}

fn resolve_function_declaration(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
) -> Option<FunctionSignature> {
    let signature = sonar::get_signature_from_callee(ctx, node);
    let declaration = signature.declaration()?;
    let params = signature.parameters().iter().map(|p| Some(p.name().to_owned())).collect();
    let mut result = FunctionSignature {
        params,
        declaration: None,
        declaration_params: Vec::new(),
        has_params: false,
    };
    if ast::get_source_file_of_node(declaration) == Some(ctx.source_file) {
        result.declaration = Some(declaration);
        if let Some(decl_params) = estree_declaration_params(declaration) {
            result.declaration_params = decl_params;
            result.has_params = true;
        }
    }
    Some(result)
}

fn have_compatible_types(ctx: &mut RuleContext<'_>, arg1: P<Node>, arg2: P<Node>) -> bool {
    let t1 = sonar::get_type_as_string(ctx, sonar::unparen(arg1));
    let t2 = sonar::get_type_as_string(ctx, sonar::unparen(arg2));
    normalize_type(&t1) == normalize_type(&t2)
}

fn get_swapped_argument_name(
    ctx: &mut RuleContext<'_>,
    argument_names: &[Option<&str>],
    function_parameters: &[Option<String>],
    argument_name: &str,
    argument_index: usize,
    node: P<Node>,
) -> Option<String> {
    let index_in_decl = function_parameters
        .iter()
        .position(|p| p.as_deref() == Some(argument_name))?;
    if index_in_decl == argument_index {
        return None;
    }
    let potentially_swapped = argument_names.get(index_in_decl).copied().flatten()?;
    if potentially_swapped.is_empty() {
        return None;
    }
    let param_at_arg_index = function_parameters.get(argument_index)?.as_deref()?;
    if potentially_swapped == param_at_arg_index
        && have_compatible_types(ctx, node.arguments()[argument_index], node.arguments()[index_in_decl])
    {
        return Some(potentially_swapped.to_owned());
    }
    None
}

fn raise_issue(
    ctx: &mut RuleContext<'_>,
    arg1: &str,
    arg2: &str,
    signature: &FunctionSignature,
    node: P<Node>,
) {
    let loc = get_parameters_clause_location(ctx.source_file, node.arguments());
    let secondary = get_secondary_locations(ctx.source_file, signature);
    sonar::report_range(ctx, loc, build_arguments_order_message(arg1, arg2), &secondary);
}

fn get_text(ctx: &RuleContext<'_>, node: P<Node>) -> String {
    tsrs_scanner::get_source_text_of_node_from_source_file(ctx.source_file, node, false)
}

fn find_enclosing_function_expression(node: P<Node>) -> Option<P<Node>> {
    let mut prev = node;
    let mut ancestor = node.parent();
    while let Some(anc) = ancestor {
        match anc.kind() {
            Kind::ArrowFunction | Kind::FunctionExpression => return Some(anc),
            Kind::MethodDeclaration
            | Kind::GetAccessor
            | Kind::SetAccessor
            | Kind::Constructor
                if anc.body().is_some()
                    && anc.name() != Some(prev)
                    && prev.kind() != Kind::Decorator =>
            {
                return Some(anc);
            }
            _ => {}
        }
        prev = anc;
        ancestor = anc.parent();
    }
    None
}

fn estree_identifier_param_name(param: P<Node>) -> Option<&'static str> {
    if param.kind() != Kind::Parameter {
        return None;
    }
    let decl = param.as_parameter_declaration();
    if decl.dot_dot_dot_token().is_some() || decl.initializer().is_some() {
        return None;
    }
    if let Some(modifiers) = param.modifiers()
        && modifiers.nodes().iter().any(|m| m.kind() != Kind::Decorator)
    {
        return None;
    }
    let name = param.name()?;
    (name.kind() == Kind::Identifier).then(|| name.text())
}

fn estree_property_key(node: P<Node>) -> Option<P<Node>> {
    let mut key = match node.kind() {
        Kind::PropertyAssignment | Kind::ShorthandPropertyAssignment => node.name()?,
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor => {
            if node.parent().is_none_or(|p| p.kind() != Kind::ObjectLiteralExpression) {
                return None;
            }
            node.name()?
        }
        Kind::BindingElement => {
            if node.parent().is_none_or(|p| p.kind() != Kind::ObjectBindingPattern)
                || node.as_binding_element().dot_dot_dot_token().is_some()
            {
                return None;
            }
            node.property_name().or_else(|| node.name())?
        }
        _ => return None,
    };
    if key.kind() == Kind::ComputedPropertyName {
        key = sonar::unparen(key.as_computed_property_name().expression);
    }
    Some(key)
}

fn estree_declaration_params(declaration: P<Node>) -> Option<Vec<P<Node>>> {
    match declaration.kind() {
        Kind::FunctionDeclaration
        | Kind::FunctionExpression
        | Kind::ArrowFunction
        | Kind::MethodSignature
        | Kind::CallSignature
        | Kind::ConstructSignature
        | Kind::FunctionType
        | Kind::ConstructorType => Some(declaration.parameters().to_vec()),
        Kind::GetAccessor | Kind::SetAccessor => {
            if declaration
                .parent()
                .is_some_and(|p| matches!(p.kind(), Kind::InterfaceDeclaration | Kind::TypeLiteral))
            {
                Some(declaration.parameters().to_vec())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn unwrap_negation(node: P<Node>) -> P<Node> {
    if node.kind() == Kind::PrefixUnaryExpression {
        let prefix = node.as_prefix_unary_expression();
        if prefix.operator == Kind::ExclamationToken {
            return sonar::unparen(prefix.operand);
        }
    }
    node
}

fn directional_keyword_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(rtl|ltr|reverse|flip|swap|forward|backward)\b")
            .expect("valid directional regex")
    })
}

fn crypto_function_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(md[45]_?)?(ff|gg|hh|ii)$").expect("valid crypto regex"))
}

const CRYPTO_STATE_PARAM_COUNT: usize = 4;

fn matches_directional_keyword(s: &str) -> bool {
    directional_keyword_pattern().is_match(&s.to_ascii_lowercase())
}

fn is_crypto_cyclic_rotation(
    function_call: P<Node>,
    function_parameters: &[Option<String>],
) -> bool {
    let Some(c) = sonar::callee(function_call) else {
        return false;
    };
    let callee_name = if sonar::has_chain_expression_parent(c) {
        ""
    } else if c.kind() == Kind::Identifier {
        c.text()
    } else if sonar::is_member_expression(c)
        && let Some(prop) = sonar::member_property(c)
        && prop.kind() == Kind::Identifier
    {
        prop.text()
    } else {
        ""
    };
    if callee_name.is_empty() || !crypto_function_pattern().is_match(&callee_name.to_ascii_lowercase())
    {
        return false;
    }
    let args = function_call.arguments();
    if function_parameters.len() < CRYPTO_STATE_PARAM_COUNT
        || args.len() < CRYPTO_STATE_PARAM_COUNT
    {
        return false;
    }
    let mut arg_names = Vec::with_capacity(CRYPTO_STATE_PARAM_COUNT);
    for &arg in &args[..CRYPTO_STATE_PARAM_COUNT] {
        let Some(name) = identifier_name(arg) else {
            return false;
        };
        arg_names.push(name);
    }
    let param_names = &function_parameters[..CRYPTO_STATE_PARAM_COUNT];
    if param_names.iter().any(Option::is_none) {
        return false;
    }
    for k in 1..CRYPTO_STATE_PARAM_COUNT {
        let every = arg_names.iter().enumerate().all(|(i, &arg)| {
            param_names[(i + k) % CRYPTO_STATE_PARAM_COUNT].as_deref() == Some(arg)
        });
        if every {
            return true;
        }
    }
    false
}

fn get_secondary_locations(
    file: P<SourceFile>,
    signature: &FunctionSignature,
) -> Vec<sonar::IssueLocation> {
    if signature.declaration.is_some()
        && signature.has_params
        && !signature.declaration_params.is_empty()
    {
        let r = get_parameters_clause_location(file, &signature.declaration_params);
        return vec![sonar::to_secondary_location_range(r, "Formal parameters")];
    }
    Vec::new()
}

fn get_parameters_clause_location(file: P<SourceFile>, parameters: &[P<Node>]) -> Range {
    let first = trim_node_range(file, sonar::unparen(parameters[0]));
    let last = trim_node_range(file, sonar::unparen(parameters[parameters.len() - 1]));
    Range { pos: first.pos, end: last.end }
}

fn normalize_type(type_as_string: &str) -> &str {
    match type_as_string {
        "String" => "string",
        "Boolean" => "boolean",
        "Number" => "number",
        other => other,
    }
}
