//! Port of `SonarJS` rule `no-invariant-returns` (S3516) from `internal/rules/no_invariant_returns`.

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::{Reference, ScopeId, ScopeManager, VariableId};

#[derive(Default)]
struct BranchFrame {
    has_side_effect: bool,
    has_return: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TryPosition {
    Try,
    Catch,
    Finally,
}

struct TryContext {
    position: TryPosition,
    has_finalizer: bool,
    thrown: bool,
    returned: bool,
}

#[derive(Default)]
struct FunctionContext {
    contains_return_without_value: bool,
    return_statements: Vec<P<Node>>,
    branch_stack: Vec<BranchFrame>,
    has_side_effect_only_branch: bool,
    has_side_effect_branch_with_return: bool,
    has_return_branch_without_side_effect: bool,
}

struct SingleWriteVariable {
    variable: VariableId,
    init_expression: Option<P<Node>>,
}

#[derive(Clone, Debug)]
enum LiteralValue {
    Number(f64),
    String(String),
    Null,
    Boolean(bool),
    BigInt(String),
    RegExp(P<Node>),
}

impl LiteralValue {
    fn strict_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::String(a), Self::String(b)) | (Self::BigInt(a), Self::BigInt(b)) => a == b,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::RegExp(a), Self::RegExp(b)) => a == b,
            (Self::Null, Self::Null) => true,
            _ => false,
        }
    }
}

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: "Refactor this function to not always return the same value.".into(),
        help: String::new(),
    }
}

pub struct NoInvariantReturns {
    function_context_stack: Vec<FunctionContext>,
}

impl Default for NoInvariantReturns {
    fn default() -> Self {
        Self { function_context_stack: vec![FunctionContext::default()] }
    }
}

impl NoInvariantReturns {
    fn current_mut(&mut self) -> &mut FunctionContext {
        self.function_context_stack
            .last_mut()
            .expect("function context stack always has program base")
    }

    fn push_branch_frame(&mut self) {
        self.current_mut().branch_stack.push(BranchFrame::default());
    }

    fn pop_branch_frame(&mut self) {
        let c = self.current_mut();
        let Some(frame) = c.branch_stack.pop() else {
            return;
        };
        if frame.has_side_effect && !frame.has_return {
            c.has_side_effect_only_branch = true;
        }
        if frame.has_side_effect && frame.has_return {
            c.has_side_effect_branch_with_return = true;
        }
        if frame.has_return && !frame.has_side_effect {
            c.has_return_branch_without_side_effect = true;
        }
    }

    fn record_side_effect(&mut self, node: P<Node>) {
        let c = self.current_mut();
        if let Some(frame) = c.branch_stack.last_mut() {
            frame.has_side_effect = true;
        }
        if let Some(expr_stmt) = sonar::get_parent(node)
            && is_branch_body(expr_stmt)
        {
            c.has_side_effect_only_branch = true;
        }
    }
}

impl Rule for NoInvariantReturns {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::ArrowFunction
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
                    | Kind::ClassStaticBlockDeclaration
                    | Kind::ReturnStatement
                    | Kind::Block
                    | Kind::CaseClause
                    | Kind::DefaultClause
                    | Kind::CallExpression
                    | Kind::BinaryExpression
            ) | Listener::Exit(
                Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::ArrowFunction
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
                    | Kind::ClassStaticBlockDeclaration
                    | Kind::Block
                    | Kind::CaseClause
                    | Kind::DefaultClause
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::ClassStaticBlockDeclaration) => {
                self.function_context_stack.push(FunctionContext::default());
            }
            Listener::Exit(Kind::ClassStaticBlockDeclaration) => {
                self.function_context_stack.pop();
            }
            Listener::Enter(Kind::ReturnStatement) => {
                let c = self.current_mut();
                let argument = return_argument(node);
                c.contains_return_without_value =
                    c.contains_return_without_value || argument.is_none();
                c.return_statements.push(node);
                if let Some(frame) = c.branch_stack.last_mut() {
                    frame.has_return = true;
                }
            }
            Listener::Enter(Kind::Block) => {
                if is_branch_body(node) {
                    self.push_branch_frame();
                }
            }
            Listener::Exit(Kind::Block) => {
                if is_branch_body(node) {
                    self.pop_branch_frame();
                }
            }
            Listener::Enter(Kind::CaseClause | Kind::DefaultClause) => {
                self.push_branch_frame();
            }
            Listener::Exit(Kind::CaseClause | Kind::DefaultClause) => {
                self.pop_branch_frame();
            }
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                if is_direct_expression_of_statement(node) {
                    self.record_side_effect(node);
                }
            }
            Listener::Enter(Kind::BinaryExpression) => {
                if sonar::is_assignment_expression(node) && is_direct_expression_of_statement(node)
                {
                    self.record_side_effect(node);
                }
            }
            Listener::Enter(_) => {
                if sonar::is_function_node(node) {
                    self.function_context_stack.push(FunctionContext::default());
                }
            }
            Listener::Exit(_) => {
                if sonar::is_function_node(node)
                    && let Some(func_ctx) = self.function_context_stack.pop()
                {
                    check_invariant_return_statements(ctx, node, &func_ctx);
                }
            }
            _ => {}
        }
    }
}

fn check_invariant_return_statements(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    function_context: &FunctionContext,
) {
    if has_different_return_types(node, function_context) {
        return;
    }
    let returned_values: Vec<P<Node>> = function_context
        .return_statements
        .iter()
        .filter_map(|&rs| return_argument(rs))
        .collect();
    if returned_values.len() != function_context.return_statements.len() || returned_values.is_empty()
    {
        return;
    }
    let scope_id = sonar::get_scope(ctx, node);
    let sm_rc = sonar::get_scope_manager(ctx);
    let (all_same, has_first_value) = {
        let mut sm = sm_rc.borrow_mut();
        let all_same = are_all_same_value(&mut sm, &returned_values, scope_id, ctx.checker);
        let has_first =
            all_same && get_literal_value(&mut sm, returned_values[0], scope_id, ctx.checker).is_some();
        (all_same, has_first)
    };
    if all_same {
        if !has_first_value && function_context.has_side_effect_only_branch {
            return;
        }
        if has_first_value
            && function_context.has_side_effect_branch_with_return
            && !function_context.has_return_branch_without_side_effect
        {
            return;
        }
        let Some(loc) =
            sonar::get_main_function_token_location(ctx.source_file, node, sonar::get_parent(node))
        else {
            return;
        };
        let secondary_locations: Vec<sonar::IssueLocation> = returned_values
            .iter()
            .map(|&rv| sonar::to_secondary_location(ctx.source_file, rv, "Returned value."))
            .collect();
        sonar::report_range(ctx, loc, build_message(), &secondary_locations);
    }
}

fn return_argument(return_statement: P<Node>) -> Option<P<Node>> {
    return_statement.expression().map(sonar::unparen)
}

fn is_direct_expression_of_statement(node: P<Node>) -> bool {
    if sonar::has_chain_expression_parent(node) {
        return false;
    }
    sonar::get_parent(node).is_some_and(|p| p.kind() == Kind::ExpressionStatement)
}

fn has_different_return_types(node: P<Node>, function_context: &FunctionContext) -> bool {
    if function_context.contains_return_without_value
        || function_context.return_statements.len() <= 1
    {
        return true;
    }
    let (has_implicit_return, has_thrown_segments) = analyze_flow(node);
    has_implicit_return || has_thrown_segments
}

fn are_all_same_value(
    sm: &mut ScopeManager,
    returned_values: &[P<Node>],
    scope_id: ScopeId,
    checker: &mut tsrs_checker::Checker,
) -> bool {
    let first_returned = returned_values[0];
    if let Some(first_value) = get_literal_value(sm, first_returned, scope_id, checker) {
        for &rv in &returned_values[1..] {
            let Some(val) = get_literal_value(sm, rv, scope_id, checker) else {
                return false;
            };
            if !val.strict_eq(&first_value) {
                return false;
            }
        }
        return true;
    }
    if first_returned.kind() == Kind::Identifier
        && let Some(single_write) = get_single_write_definition(sm, first_returned.text(), scope_id, checker)
    {
        let mut read_ref_idents = FxHashSet::default();
        for &ref_id in references_after_first(sm, single_write.variable) {
            read_ref_idents.insert(sm.reference(ref_id).identifier);
        }
        return returned_values.iter().all(|rv| read_ref_idents.contains(rv));
    }
    false
}

fn references_after_first(sm: &ScopeManager, var_id: VariableId) -> &[sonar::ReferenceId] {
    let refs = &sm.var(var_id).references;
    if refs.is_empty() { &[] } else { &refs[1..] }
}

fn get_single_write_definition(
    sm: &mut ScopeManager,
    variable_name: &str,
    scope_id: ScopeId,
    checker: &mut tsrs_checker::Checker,
) -> Option<SingleWriteVariable> {
    let var_id = sm.find_variable(scope_id, variable_name, checker)?;
    let refs = sm.var(var_id).references.clone();
    if refs.len() > 1 {
        for &ref_id in &refs[1..] {
            let r = *sm.reference(ref_id);
            if r.is_write() || is_possible_object_update(&r) {
                return None;
            }
        }
    }
    let var = sm.var(var_id);
    let init_expression = if var.defs.len() == 1
        && var.defs[0].def_type == sonar::DefinitionType::Variable
    {
        sonar::init(var.defs[0].node)
    } else {
        None
    };
    Some(SingleWriteVariable { variable: var_id, init_expression })
}

fn is_possible_object_update(r: &Reference) -> bool {
    let Some(expression_statement) = sonar::find_first_matching_ancestor(r.identifier, |n| {
        n.kind() == Kind::ExpressionStatement || sonar::is_function_node(n)
    }) else {
        return false;
    };
    if expression_statement.kind() != Kind::ExpressionStatement {
        return false;
    }
    if sonar::is_element_write(expression_statement, r, true) {
        return true;
    }
    let Some(expr) = expression_statement.expression().map(sonar::unparen) else {
        return false;
    };
    expr.kind() == Kind::CallExpression
        && expr.expression().is_none_or(|e| e.kind() != Kind::ImportKeyword)
        && !sonar::has_chain_expression_parent(expr)
}

fn get_literal_value(
    sm: &mut ScopeManager,
    returned_value: P<Node>,
    scope_id: ScopeId,
    checker: &mut tsrs_checker::Checker,
) -> Option<LiteralValue> {
    let mut resolving = FxHashSet::default();
    get_literal_value_rec(Some(sm), returned_value, Some(scope_id), Some(checker), &mut resolving)
}

fn get_literal_value_rec(
    sm: Option<&mut ScopeManager>,
    returned_value: P<Node>,
    scope_id: Option<ScopeId>,
    checker: Option<&mut tsrs_checker::Checker>,
    resolving: &mut FxHashSet<VariableId>,
) -> Option<LiteralValue> {
    let returned_value = sonar::unparen(returned_value);
    match returned_value.kind() {
        Kind::StringLiteral => Some(LiteralValue::String(returned_value.text().to_owned())),
        Kind::NumericLiteral => {
            Some(LiteralValue::Number(jsnum::from_string(returned_value.text()).0))
        }
        Kind::BigIntLiteral => Some(LiteralValue::BigInt(returned_value.text().to_owned())),
        Kind::TrueKeyword => Some(LiteralValue::Boolean(true)),
        Kind::FalseKeyword => Some(LiteralValue::Boolean(false)),
        Kind::NullKeyword => Some(LiteralValue::Null),
        Kind::RegularExpressionLiteral => Some(LiteralValue::RegExp(returned_value)),
        Kind::PrefixUnaryExpression => {
            let prefix = returned_value.as_prefix_unary_expression();
            if !matches!(
                prefix.operator,
                Kind::MinusToken | Kind::PlusToken | Kind::TildeToken | Kind::ExclamationToken
            ) {
                return None;
            }
            let inner = get_literal_value_rec(sm, prefix.operand, scope_id, checker, resolving)?;
            evaluate_unary_literal_expression(prefix.operator, &inner)
        }
        Kind::TypeOfExpression => {
            let inner = get_literal_value_rec(
                sm,
                returned_value.expression()?,
                scope_id,
                checker,
                resolving,
            )?;
            Some(LiteralValue::String(type_of(&inner).to_owned()))
        }
        Kind::Identifier => {
            let (Some(sm_ref), Some(sid), Some(chk_ref)) = (sm, scope_id, checker) else {
                return None;
            };
            let single_write =
                get_single_write_definition(sm_ref, returned_value.text(), sid, chk_ref)?;
            let init_expr = single_write.init_expression?;
            if !resolving.insert(single_write.variable) {
                return None;
            }
            let res = get_literal_value_rec(
                Some(sm_ref),
                init_expr,
                Some(sid),
                Some(chk_ref),
                resolving,
            );
            resolving.remove(&single_write.variable);
            res
        }
        _ => None,
    }
}

fn evaluate_unary_literal_expression(operator: Kind, inner: &LiteralValue) -> Option<LiteralValue> {
    match operator {
        Kind::MinusToken => Some(LiteralValue::Number(-to_number(inner))),
        Kind::PlusToken => Some(LiteralValue::Number(to_number(inner))),
        Kind::TildeToken => {
            Some(LiteralValue::Number(jsnum::Number(to_number(inner)).bitwise_not().0))
        }
        Kind::ExclamationToken => Some(LiteralValue::Boolean(!to_boolean(inner))),
        _ => None,
    }
}

fn to_number(value: &LiteralValue) -> f64 {
    match value {
        LiteralValue::Number(n) => *n,
        LiteralValue::String(s) => jsnum::from_string(s).0,
        LiteralValue::Null => 0.0,
        LiteralValue::Boolean(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        LiteralValue::BigInt(s) => jsnum::from_string(s.trim_end_matches('n')).0,
        LiteralValue::RegExp(_) => f64::NAN,
    }
}

fn to_boolean(value: &LiteralValue) -> bool {
    match value {
        LiteralValue::Number(n) => *n != 0.0 && !n.is_nan(),
        LiteralValue::String(s) => !s.is_empty(),
        LiteralValue::Null => false,
        LiteralValue::Boolean(b) => *b,
        LiteralValue::BigInt(s) => s != "0n",
        LiteralValue::RegExp(_) => true,
    }
}

fn type_of(value: &LiteralValue) -> &'static str {
    match value {
        LiteralValue::Number(_) => "number",
        LiteralValue::String(_) => "string",
        LiteralValue::Boolean(_) => "boolean",
        LiteralValue::BigInt(_) => "bigint",
        LiteralValue::Null | LiteralValue::RegExp(_) => "object",
    }
}

fn is_branch_body(node: P<Node>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    if parent.kind() == Kind::IfStatement {
        let if_stmt = parent.as_if_statement();
        return node == if_stmt.then_statement || Some(node) == if_stmt.else_statement;
    }
    if matches!(
        parent.kind(),
        Kind::WhileStatement
            | Kind::DoStatement
            | Kind::ForStatement
            | Kind::ForInStatement
            | Kind::ForOfStatement
    ) {
        return parent.statement() == node;
    }
    false
}

fn is_in_jsx_tag_name(node: P<Node>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::JsxAttribute | Kind::JsxNamespacedName => return true,
        Kind::PropertyAccessExpression => return is_in_jsx_tag_name(parent),
        _ => {}
    }
    ast::is_jsx_tag_name(node)
}

fn is_identifier_reference(node: P<Node>) -> bool {
    let Some(parent) = node.parent() else {
        return true;
    };
    match parent.kind() {
        Kind::LabeledStatement
        | Kind::BreakStatement
        | Kind::ContinueStatement
        | Kind::ImportSpecifier
        | Kind::ImportClause
        | Kind::NamespaceImport => false,
        Kind::Parameter => {
            parent.as_parameter_declaration().dot_dot_dot_token().is_none()
                || parent.name() != Some(node)
        }
        Kind::BindingElement => {
            let binding = parent.as_binding_element();
            if binding.property_name() == Some(node) {
                return false;
            }
            if parent.name() == Some(node) {
                if binding.dot_dot_dot_token().is_some() {
                    return false;
                }
                if parent.parent().is_some_and(|gp| gp.kind() == Kind::ArrayBindingPattern)
                    && binding.initializer().is_none()
                {
                    return false;
                }
            }
            true
        }
        Kind::VariableDeclaration
        | Kind::FunctionDeclaration
        | Kind::FunctionExpression
        | Kind::ClassDeclaration
        | Kind::ClassExpression
        | Kind::PropertyAssignment
        | Kind::PropertyDeclaration
        | Kind::MethodDeclaration
        | Kind::GetAccessor
        | Kind::SetAccessor => parent.name() != Some(node),
        Kind::ArrayLiteralExpression => !sonar::is_destructuring_pattern(parent),
        Kind::SpreadElement => !parent.parent().is_some_and(sonar::is_destructuring_pattern),
        _ => true,
    }
}

struct JumpTarget {
    labels: Vec<String>,
    is_loop: bool,
    is_switch: bool,
    broke: bool,
    continued: bool,
}

#[derive(Default)]
struct FlowWalker {
    tries: Vec<TryContext>,
    targets: Vec<JumpTarget>,
    has_thrown: bool,
    pending_labs: Vec<String>,
}

fn analyze_flow(fn_node: P<Node>) -> (bool, bool) {
    let Some(body) = fn_node.body() else {
        return (true, false);
    };
    if body.kind() != Kind::Block {
        return (true, false);
    }
    let mut w = FlowWalker::default();
    let end = w.stmt(Some(body), true);
    (end, w.has_thrown)
}

impl FlowWalker {
    fn get_throw_context_idx(&self) -> Option<usize> {
        for i in (0..self.tries.len()).rev() {
            let c = &self.tries[i];
            if c.position == TryPosition::Try
                || (c.has_finalizer && c.position == TryPosition::Catch)
            {
                return Some(i);
            }
        }
        None
    }

    fn make_throw(&mut self) {
        if let Some(idx) = self.get_throw_context_idx() {
            self.tries[idx].thrown = true;
        } else {
            self.has_thrown = true;
        }
    }

    fn make_return(&mut self) {
        for i in (0..self.tries.len()).rev() {
            if self.tries[i].has_finalizer && self.tries[i].position != TryPosition::Finally {
                self.tries[i].returned = true;
                return;
            }
        }
    }

    fn make_first_throwable_path_in_try_block(&mut self) {
        if let Some(idx) = self.get_throw_context_idx()
            && self.tries[idx].position == TryPosition::Try
            && !self.tries[idx].thrown
        {
            self.tries[idx].thrown = true;
        }
    }

    fn expr(&mut self, node: Option<P<Node>>) {
        let Some(node) = node else {
            return;
        };
        match node.kind() {
            Kind::ClassStaticBlockDeclaration
            | Kind::FunctionDeclaration
            | Kind::FunctionExpression
            | Kind::ArrowFunction => return,
            Kind::MethodDeclaration
            | Kind::GetAccessor
            | Kind::SetAccessor
            | Kind::Constructor
            | Kind::PropertyDeclaration => {
                if let Some(name) = node.name()
                    && name.kind() == Kind::ComputedPropertyName
                {
                    self.expr(name.expression());
                }
                return;
            }
            Kind::CallExpression
            | Kind::NewExpression
            | Kind::ElementAccessExpression
            | Kind::YieldExpression => {
                self.make_first_throwable_path_in_try_block();
            }
            Kind::PropertyAccessExpression if !is_in_jsx_tag_name(node) => {
                self.make_first_throwable_path_in_try_block();
            }
            Kind::Identifier if is_identifier_reference(node) && !is_in_jsx_tag_name(node) => {
                self.make_first_throwable_path_in_try_block();
            }
            _ => {}
        }
        node.for_each_child(&mut |child| {
            self.expr(Some(child));
            false
        });
    }

    fn block(&mut self, statements: &[P<Node>], mut reach: bool) -> bool {
        for &statement in statements {
            reach = self.stmt(Some(statement), reach);
        }
        reach
    }

    fn push_target(&mut self, labels: Vec<String>, is_loop: bool, is_switch: bool) {
        self.targets.push(JumpTarget {
            labels,
            is_loop,
            is_switch,
            broke: false,
            continued: false,
        });
    }

    fn pop_target(&mut self) -> JumpTarget {
        self.targets.pop().expect("balanced jump target push/pop")
    }

    fn find_target_mut(
        &mut self,
        label: Option<P<Node>>,
        for_continue: bool,
    ) -> Option<&mut JumpTarget> {
        let label_text = label.map(|l| l.text());
        for target in self.targets.iter_mut().rev() {
            if let Some(lt) = label_text {
                if target.labels.iter().any(|l| l == lt) {
                    return Some(target);
                }
            } else if target.is_loop || (!for_continue && target.is_switch) {
                return Some(target);
            }
        }
        None
    }

    fn stmt(&mut self, node: Option<P<Node>>, reach: bool) -> bool {
        let Some(node) = node else {
            return false;
        };
        if !reach {
            return false;
        }
        let mut labels = std::mem::take(&mut self.pending_labs);
        match node.kind() {
            Kind::Block => return self.block(node.as_block().statements.nodes(), reach),
            Kind::IfStatement => {
                let if_stmt = node.as_if_statement();
                self.expr(Some(if_stmt.expression));
                let then_end = self.stmt(Some(if_stmt.then_statement), reach);
                let else_end = if if_stmt.else_statement.is_some() {
                    self.stmt(if_stmt.else_statement, reach)
                } else {
                    reach
                };
                return then_end || else_end;
            }
            Kind::ReturnStatement => {
                self.expr(node.expression());
                self.make_return();
                return false;
            }
            Kind::ThrowStatement => {
                self.expr(node.expression());
                self.make_throw();
                return false;
            }
            Kind::BreakStatement => {
                if let Some(target) = self.find_target_mut(node.label(), false) {
                    target.broke = true;
                }
                return false;
            }
            Kind::ContinueStatement => {
                if let Some(target) = self.find_target_mut(node.label(), true) {
                    target.continued = true;
                }
                return false;
            }
            Kind::LabeledStatement => {
                let labeled = node.as_labeled_statement();
                labels.push(labeled.label.text().to_owned());
                let inner = labeled.statement;
                if matches!(
                    inner.kind(),
                    Kind::LabeledStatement
                        | Kind::WhileStatement
                        | Kind::DoStatement
                        | Kind::ForStatement
                        | Kind::ForInStatement
                        | Kind::ForOfStatement
                        | Kind::SwitchStatement
                ) {
                    self.pending_labs = labels;
                    return self.stmt(Some(inner), reach);
                }
                self.push_target(labels, false, false);
                let end = self.stmt(Some(inner), reach);
                let target = self.pop_target();
                return end || target.broke;
            }
            Kind::WhileStatement => {
                let ws = node.as_while_statement();
                self.expr(Some(ws.expression));
                let (value, is_constant) = constant_test(Some(ws.expression));
                self.push_target(labels, true, false);
                self.stmt(Some(ws.statement()), !is_constant || value);
                let target = self.pop_target();
                return !(is_constant && value) || target.broke;
            }
            Kind::DoStatement => {
                let ds = node.as_do_statement();
                self.push_target(labels, true, false);
                let body_end = self.stmt(Some(ds.statement()), reach);
                let target = self.pop_target();
                let test_reach = body_end || target.continued;
                if test_reach {
                    self.expr(Some(ds.expression));
                }
                let (value, is_constant) = constant_test(Some(ds.expression));
                return (test_reach && !(is_constant && value)) || target.broke;
            }
            Kind::ForStatement => {
                let fs = node.as_for_statement();
                self.expr(fs.initializer);
                self.expr(fs.condition);
                let (value, is_constant) = constant_test(fs.condition);
                self.push_target(labels, true, false);
                let body_end = self.stmt(Some(fs.statement()), !is_constant || value);
                let target = self.pop_target();
                if body_end || target.continued {
                    self.expr(fs.incrementor);
                }
                return !(is_constant && value) || target.broke;
            }
            Kind::ForInStatement | Kind::ForOfStatement => {
                let f = node.as_for_in_or_of_statement();
                self.expr(Some(f.expression()));
                self.expr(Some(f.initializer()));
                self.push_target(labels, true, false);
                self.stmt(Some(f.statement()), reach);
                self.pop_target();
                return true;
            }
            Kind::SwitchStatement => {
                let sw = node.as_switch_statement();
                self.expr(Some(sw.expression));
                self.push_target(labels, false, true);
                let mut has_default = false;
                let mut previous_end = false;
                for &clause in sw.case_block.as_case_block().clauses.nodes() {
                    if clause.kind() == Kind::DefaultClause {
                        has_default = true;
                        previous_end =
                            self.block(clause.as_default_clause().statements().nodes(), true);
                    } else {
                        self.expr(clause.expression());
                        previous_end =
                            self.block(clause.as_case_clause().statements().nodes(), true);
                    }
                }
                let target = self.pop_target();
                return previous_end || target.broke || !has_default;
            }
            Kind::TryStatement => {
                let ts = node.as_try_statement();
                let has_finalizer = ts.finally_block.is_some();
                self.tries.push(TryContext {
                    position: TryPosition::Try,
                    has_finalizer,
                    thrown: false,
                    returned: false,
                });
                let try_end = self.stmt(Some(ts.try_block), reach);
                let mut catch_end = false;
                if let Some(catch_clause) = ts.catch_clause {
                    let try_thrown = self.tries.last().expect("try context").thrown;
                    let catch_reach = try_end || try_thrown;
                    let ctx_mut = self.tries.last_mut().expect("try context");
                    ctx_mut.position = TryPosition::Catch;
                    ctx_mut.thrown = false;
                    catch_end =
                        self.stmt(Some(catch_clause.as_catch_clause().block), catch_reach);
                }
                let normal_end = try_end || catch_end;
                if let Some(finally_block) = ts.finally_block {
                    let (thrown, returned) = {
                        let c = self.tries.last().expect("try context");
                        (c.thrown, c.returned)
                    };
                    let finally_reach = normal_end || thrown || returned;
                    self.tries.last_mut().expect("try context").position = TryPosition::Finally;
                    let finally_end = self.stmt(Some(finally_block), finally_reach);
                    let popped = self.tries.pop().expect("try context");
                    if popped.thrown {
                        self.make_throw();
                    }
                    return finally_end && normal_end;
                }
                self.tries.pop();
                return normal_end;
            }
            _ => {}
        }
        self.expr(Some(node));
        true
    }
}

fn constant_test(test: Option<P<Node>>) -> (bool, bool) {
    let Some(test) = test else {
        return (true, true);
    };
    let test = sonar::unparen(test);
    if !sonar::is_literal(test) {
        return (false, false);
    }
    let mut resolving = FxHashSet::default();
    let Some(literal) = get_literal_value_rec(None, test, None, None, &mut resolving) else {
        return (false, false);
    };
    (to_boolean(&literal), true)
}
