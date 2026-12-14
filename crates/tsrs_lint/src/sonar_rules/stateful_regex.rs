//! Port of `SonarJS` rule `stateful-regex` (S6351) from `internal/rules/stateful_regex`.

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::regex;

struct RegexInfo {
    node: P<Node>,
    flags: String,
}

fn build_global_shadowed_message() -> RuleMessage {
    RuleMessage {
        id: "globalShadowed".into(),
        description: "Remove the 'g' flag from this regex as it is shadowed by the 'y' flag."
            .into(),
        help: String::new(),
    }
}

fn build_extract_regex_message() -> RuleMessage {
    RuleMessage {
        id: "extractRegex".into(),
        description: "Extract this regular expression to avoid infinite loop.".into(),
        help: String::new(),
    }
}

fn build_different_inputs_message() -> RuleMessage {
    RuleMessage {
        id: "differentInputs".into(),
        description: "Remove the 'g' flag from this regex as it is used on different inputs."
            .into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct StatefulRegex {
    invocation_vars: Vec<sonar::VariableId>,
    invocation_usages: FxHashMap<sonar::VariableId, Vec<P<Node>>>,
    regexes: Vec<RegexInfo>,
    resets: FxHashSet<sonar::VariableId>,
}

impl Rule for StatefulRegex {
    fn initialize(&mut self, _ctx: &mut RuleContext<'_>) {
        self.invocation_vars.clear();
        self.invocation_usages.clear();
        self.regexes.clear();
        self.resets.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Exit(
                Kind::RegularExpressionLiteral
                    | Kind::CallExpression
                    | Kind::PropertyAccessExpression
                    | Kind::NewExpression
                    | Kind::EndOfFile
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Exit(Kind::RegularExpressionLiteral | Kind::NewExpression) => {
                extract_regex(node, &mut self.regexes, ctx);
            }
            Listener::Exit(Kind::CallExpression) => {
                extract_regex(node, &mut self.regexes, ctx);
                extract_regex_invocation(
                    node,
                    &self.regexes,
                    &mut self.invocation_vars,
                    &mut self.invocation_usages,
                    ctx,
                );
                check_while_condition_regex(node, ctx);
            }
            Listener::Exit(Kind::PropertyAccessExpression) => {
                if ast::is_jsx_tag_name(node) {
                    return;
                }
                extract_reset_regex(node, &self.regexes, &mut self.resets, ctx);
            }
            Listener::Exit(Kind::EndOfFile) => {
                let regexes = std::mem::take(&mut self.regexes);
                let inv_vars = std::mem::take(&mut self.invocation_vars);
                let mut inv_usages = std::mem::take(&mut self.invocation_usages);
                let resets = std::mem::take(&mut self.resets);
                for r in &regexes {
                    check_global_sticky_regex(r, ctx);
                }
                for var_id in inv_vars {
                    if let Some(usages) = inv_usages.remove(&var_id) {
                        check_multiple_inputs_regex(var_id, &usages, &resets, ctx);
                    }
                }
            }
            _ => {}
        }
    }
}

fn regex_literal_flags(node: P<Node>) -> String {
    let text = node.text();
    text.rfind('/').map_or_else(String::new, |idx| text[idx + 1..].to_owned())
}

fn extract_regex(node: P<Node>, acc: &mut Vec<RegexInfo>, ctx: &mut RuleContext<'_>) {
    if sonar::is_regex_literal(node) {
        acc.push(RegexInfo { node, flags: regex_literal_flags(node) });
    } else if regex::is_regexp_constructor(node) {
        let flags = regex::get_flags(node, ctx, false).unwrap_or_default();
        acc.push(RegexInfo { node, flags });
    }
}

fn find_regex(regexes: &[RegexInfo], value: P<Node>) -> Option<&RegexInfo> {
    regexes.iter().find(|r| r.node == value)
}

fn extract_regex_invocation(
    call_expr: P<Node>,
    regexes: &[RegexInfo],
    invocation_vars: &mut Vec<sonar::VariableId>,
    invocation_usages: &mut FxHashMap<sonar::VariableId, Vec<P<Node>>>,
    ctx: &mut RuleContext<'_>,
) {
    if !sonar::is_calling_method(call_expr, 1, &["exec", "test"]) {
        return;
    }
    let Some(callee) = sonar::callee(call_expr) else {
        return;
    };
    let Some(object) = sonar::member_object(callee) else {
        return;
    };
    if object.kind() != Kind::Identifier {
        return;
    }
    let Some(var_id) = sonar::get_variable_from_name(ctx, object.text(), call_expr) else {
        return;
    };
    let var_name = sonar::get_scope_manager(ctx).borrow().var(var_id).name.clone();
    if let Some(value) = sonar::get_unique_write_usage(ctx, &var_name, call_expr)
        && let Some(r) = find_regex(regexes, value)
        && r.flags.contains('g')
    {
        if let Some(usages) = invocation_usages.get_mut(&var_id) {
            usages.push(call_expr);
        } else {
            invocation_vars.push(var_id);
            invocation_usages.insert(var_id, vec![call_expr]);
        }
    }
}

fn extract_reset_regex(
    node: P<Node>,
    regexes: &[RegexInfo],
    resets: &mut FxHashSet<sonar::VariableId>,
    ctx: &mut RuleContext<'_>,
) {
    if !sonar::is_dot_notation(node) {
        return;
    }
    let Some(obj) = sonar::member_object(node) else {
        return;
    };
    let Some(prop) = sonar::member_property(node) else {
        return;
    };
    if obj.kind() != Kind::Identifier || prop.text() != "lastIndex" {
        return;
    }
    let Some(parent) = sonar::get_parent(node) else {
        return;
    };
    if sonar::is_assignment_expression(parent)
        && sonar::unparen(parent.as_binary_expression().left) == node
    {
        let Some(var_id) = sonar::get_variable_from_name(ctx, obj.text(), node) else {
            return;
        };
        let var_name = sonar::get_scope_manager(ctx).borrow().var(var_id).name.clone();
        if let Some(value) = sonar::get_unique_write_usage(ctx, &var_name, node)
            && find_regex(regexes, value).is_some()
        {
            resets.insert(var_id);
        }
    }
}

fn check_while_condition_regex(call_expr: P<Node>, ctx: &mut RuleContext<'_>) {
    if !sonar::is_method_call(call_expr) {
        return;
    }
    let Some(callee) = sonar::callee(call_expr) else {
        return;
    };
    let Some(object) = sonar::member_object(callee) else {
        return;
    };
    let Some(property) = sonar::member_property(callee) else {
        return;
    };
    let is_re = sonar::is_regex_literal(object)
        || (!sonar::has_chain_expression_parent(object) && regex::is_regexp_constructor(object));
    if !is_re || property.text() != "exec" {
        return;
    }
    let flags = if sonar::is_regex_literal(object) {
        Some(regex_literal_flags(object))
    } else {
        regex::get_flags(object, ctx, false)
    };
    if let Some(f) = flags
        && f.contains('g')
        && is_within_while_condition(call_expr)
    {
        ctx.report_node(object, build_extract_regex_message());
    }
}

fn check_global_sticky_regex(r: &RegexInfo, ctx: &mut RuleContext<'_>) {
    if r.flags.contains('g') && r.flags.contains('y') {
        ctx.report_node(r.node, build_global_shadowed_message());
    }
}

fn check_multiple_inputs_regex(
    var_id: sonar::VariableId,
    usages: &[P<Node>],
    resets: &FxHashSet<sonar::VariableId>,
    ctx: &mut RuleContext<'_>,
) {
    if resets.contains(&var_id) {
        return;
    }
    let pattern_node = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let var = sm.var(var_id);
        var.defs
            .iter()
            .find(|def| {
                def.def_type == sonar::DefinitionType::Variable && sonar::init(def.node).is_some()
            })
            .and_then(|def| sonar::init(def.node))
    };
    let mut unique_inputs: FxHashSet<&str> = FxHashSet::default();
    let text = ctx.source_file.text();
    for &call_expr in usages {
        let arg = sonar::unparen(call_expr.arguments()[0]);
        let r = trim_node_range(ctx.source_file, arg);
        unique_inputs.insert(&text[r.pos as usize..r.end as usize]);
    }
    let regex_reset = unique_inputs.contains("''") || unique_inputs.contains("\"\"");
    if let Some(pattern) = pattern_node
        && unique_inputs.len() > 1
        && !regex_reset
    {
        let secondary_locations: Vec<sonar::IssueLocation> = usages
            .iter()
            .enumerate()
            .map(|(idx, &n)| {
                sonar::to_secondary_location(ctx.source_file, n, format!("Usage {}", idx + 1))
            })
            .collect();
        sonar::report_node(ctx, pattern, build_different_inputs_message(), &secondary_locations);
    }
}

fn is_within_while_condition(node: P<Node>) -> bool {
    let mut child = node;
    let mut parent = sonar::get_parent(node);
    while let Some(p) = parent {
        if is_function_like(p, child) {
            break;
        }
        if matches!(p.kind(), Kind::WhileStatement | Kind::DoStatement) {
            return p.expression().map(sonar::unparen) == Some(child);
        }
        child = p;
        parent = sonar::get_parent(p);
    }
    false
}

fn is_function_like(parent: P<Node>, child: P<Node>) -> bool {
    match parent.kind() {
        Kind::FunctionDeclaration
        | Kind::FunctionExpression
        | Kind::ArrowFunction
        | Kind::Constructor => true,
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor => {
            if parent.parent().is_some_and(|gp| gp.kind() == Kind::ObjectLiteralExpression) {
                return parent.name() != Some(child) && child.kind() != Kind::Decorator;
            }
            true
        }
        _ => false,
    }
}
