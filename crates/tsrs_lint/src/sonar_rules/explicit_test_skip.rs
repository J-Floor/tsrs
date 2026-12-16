//! Port of `SonarJS` rule `explicit-test-skip` (S8968) from `internal/rules/explicit_test_skip`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::testing;

const PLAYWRIGHT_MODULES: &[&str] = &["@playwright/test"];
const NODE_TEST_MODULES: &[&str] = &["node:test"];
const BUN_MODULES: &[&str] = &["bun:test"];
const VITEST_MODULES: &[&str] = &["vitest"];
const MOCHA_MODULES: &[&str] = &["mocha"];
const JEST_IMPORTS: &[&str] = &["jest", "@jest/globals"];
const JEST_DEPENDENCIES: &[&str] = &["jest"];
const JASMINE_MODULES: &[&str] = &["jasmine", "jasmine-core", "jasmine-node", "karma-jasmine"];
const AVA_MODULES: &[&str] = &["ava"];
const QUNIT_MODULES: &[&str] = &["qunit"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Framework {
    Mocha,
    Vitest,
    Playwright,
    NodeTest,
    Bun,
}

fn build_message(framework: Framework) -> RuleMessage {
    let (id, description) = match framework {
        Framework::Mocha => ("mocha", "Call `this.skip()` instead of returning early."),
        Framework::Vitest => {
            ("vitest", "Call the test context's `skip()` instead of returning early.")
        }
        Framework::Playwright => {
            ("playwright", "Call `test.skip(condition)` instead of returning early.")
        }
        Framework::NodeTest => {
            ("nodeTest", "Call the test context's `skip()` before returning early.")
        }
        Framework::Bun => {
            ("bun", "Move the condition to `test.skipIf()` instead of returning early.")
        }
    };
    RuleMessage { id: id.into(), description: description.into(), help: String::new() }
}

fn build_suggestion_message(id: &str) -> RuleMessage {
    let description = match id {
        "suggestMochaSkip" => "Replace with `this.skip()`.",
        "suggestVitestSkip" => "Replace with the test context's `skip()`.",
        "suggestPlaywrightSkip" => "Replace with `test.skip(condition)`.",
        "suggestNodeTestSkip" => "Call the test context's `skip()` before returning.",
        "suggestBunSkipIf" => "Move the condition to `test.skipIf()`.",
        _ => "",
    };
    RuleMessage { id: id.into(), description: description.into(), help: String::new() }
}

fn detect_framework(ctx: &mut RuleContext<'_>) -> Option<Framework> {
    if sonar::imports_module(ctx, PLAYWRIGHT_MODULES) {
        return Some(Framework::Playwright);
    }
    if sonar::imports_module(ctx, NODE_TEST_MODULES) {
        return Some(Framework::NodeTest);
    }
    if sonar::imports_module(ctx, BUN_MODULES) {
        return Some(Framework::Bun);
    }
    if sonar::imports_module(ctx, VITEST_MODULES) {
        return Some(Framework::Vitest);
    }
    if sonar::imports_module(ctx, MOCHA_MODULES) {
        return Some(Framework::Mocha);
    }
    if sonar::imports_or_depends_on_module(ctx, JEST_IMPORTS, JEST_DEPENDENCIES) {
        return None;
    }
    if sonar::imports_or_depends_on_module(ctx, JASMINE_MODULES, JASMINE_MODULES) {
        return None;
    }
    if sonar::imports_or_depends_on_module(ctx, AVA_MODULES, AVA_MODULES) {
        return None;
    }
    if sonar::imports_or_depends_on_module(ctx, QUNIT_MODULES, QUNIT_MODULES) {
        return None;
    }
    if sonar::imports_or_depends_on_module(ctx, PLAYWRIGHT_MODULES, PLAYWRIGHT_MODULES) {
        return Some(Framework::Playwright);
    }
    if sonar::imports_or_depends_on_module(ctx, VITEST_MODULES, VITEST_MODULES) {
        return Some(Framework::Vitest);
    }
    if sonar::imports_or_depends_on_module(ctx, MOCHA_MODULES, MOCHA_MODULES) {
        return Some(Framework::Mocha);
    }
    None
}

#[derive(Default)]
pub struct ExplicitTestSkip {
    framework: Option<Framework>,
}

impl Rule for ExplicitTestSkip {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.framework = detect_framework(ctx);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        self.framework.is_some() && listener == Listener::Exit(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if listener != Listener::Exit(Kind::CallExpression) {
            return;
        }
        let Some(framework) = self.framework else {
            return;
        };
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let Some(callback) = extract_callback(ctx, node, framework) else {
            return;
        };
        let Some(body) = callback.body() else {
            return;
        };
        if body.kind() != Kind::Block {
            return;
        }
        let statements = body.as_block().statements.nodes();
        if statements.len() < 2 || statements[0].kind() != Kind::IfStatement {
            return;
        }
        let guard = statements[0];
        let if_stmt = guard.as_if_statement();
        if if_stmt.else_statement.is_some() {
            return;
        }
        let Some(return_statement) = get_sole_return_without_value(if_stmt.then_statement) else {
            return;
        };

        let suggestions = build_suggestions(ctx, framework, node, callback, guard);
        if suggestions.is_empty() {
            ctx.report_node(return_statement, build_message(framework));
        } else {
            ctx.report_node_with_suggestions(return_statement, build_message(framework), || {
                suggestions
            });
        }
    }
}

fn extract_callback(
    ctx: &mut RuleContext<'_>,
    call: P<Node>,
    framework: Framework,
) -> Option<P<Node>> {
    if !is_recognized_test_call(ctx, call, framework) {
        return None;
    }
    let callee = sonar::callee(call)?;
    if sonar::is_member_expression(callee)
        && !sonar::is_computed_member(callee)
        && sonar::is_identifier(sonar::member_property(callee), &["skip"])
    {
        return None;
    }
    let &last_arg = call.arguments().last()?;
    let last_argument = sonar::unparen(last_arg);
    matches!(last_argument.kind(), Kind::FunctionExpression | Kind::ArrowFunction)
        .then_some(last_argument)
}

fn is_recognized_test_call(ctx: &mut RuleContext<'_>, call: P<Node>, framework: Framework) -> bool {
    match framework {
        Framework::Mocha | Framework::Vitest => {
            testing::is_mocha_test_construct(ctx, call, testing::TEST_FUNCTION_NAMES, false)
        }
        Framework::Playwright => {
            let Some(callee) = sonar::callee(call) else {
                return false;
            };
            let Some(qualifiers) = testing::get_playwright_test_qualifiers(ctx, callee) else {
                return false;
            };
            qualifiers
                .iter()
                .all(|q| q == "skip" || testing::PLAYWRIGHT_TEST_MODIFIERS.contains(&q.as_str()))
        }
        Framework::NodeTest | Framework::Bun => testing::is_test_case(call),
    }
}

fn get_sole_return_without_value(statement: P<Node>) -> Option<P<Node>> {
    if statement.kind() == Kind::ReturnStatement {
        return statement.expression().is_none().then_some(statement);
    }
    if statement.kind() == Kind::Block {
        let statements = statement.as_block().statements.nodes();
        if statements.len() == 1 {
            return get_sole_return_without_value(statements[0]);
        }
    }
    None
}

fn node_text<'a>(ctx: &'a RuleContext<'_>, node: P<Node>) -> &'a str {
    let r = trim_node_range(ctx.source_file, node);
    &ctx.source_file.text()[r.pos as usize..r.end as usize]
}

fn build_suggestions(
    ctx: &RuleContext<'_>,
    framework: Framework,
    call: P<Node>,
    callback: P<Node>,
    guard: P<Node>,
) -> Vec<Suggestion> {
    let if_stmt = guard.as_if_statement();
    let condition = node_text(ctx, sonar::unparen(if_stmt.expression));
    let consequent = if_stmt.then_statement;

    match framework {
        Framework::Playwright => {
            let Some(callee) = sonar::callee(call) else {
                return Vec::new();
            };
            let (base, _) = testing::collect_member_chain(callee);
            let callee_name = node_text(ctx, base);
            vec![Suggestion {
                message: build_suggestion_message("suggestPlaywrightSkip"),
                fixes: vec![replace_node(
                    ctx.source_file,
                    guard,
                    format!("{callee_name}.skip({condition});"),
                )],
            }]
        }
        Framework::NodeTest => {
            let Some(context_param_name) = get_first_identifier_param_name(callback) else {
                return Vec::new();
            };
            vec![Suggestion {
                message: build_suggestion_message("suggestNodeTestSkip"),
                fixes: vec![replace_node(
                    ctx.source_file,
                    consequent,
                    format!("{{ {context_param_name}.skip(); return; }}"),
                )],
            }]
        }
        Framework::Vitest => {
            let Some(skip_accessor) = get_vitest_skip_accessor(callback) else {
                return Vec::new();
            };
            vec![Suggestion {
                message: build_suggestion_message("suggestVitestSkip"),
                fixes: vec![replace_node(
                    ctx.source_file,
                    consequent,
                    format!("{{ {skip_accessor}(); }}"),
                )],
            }]
        }
        Framework::Bun => {
            let Some(callee) = sonar::callee(call) else {
                return Vec::new();
            };
            if callee.kind() != Kind::Identifier || !callback.parameters().is_empty() {
                return Vec::new();
            }
            let callee_name = callee.text();
            vec![Suggestion {
                message: build_suggestion_message("suggestBunSkipIf"),
                fixes: vec![
                    replace_node(
                        ctx.source_file,
                        callee,
                        format!("{callee_name}.skipIf({condition})"),
                    ),
                    remove_lines(ctx, guard),
                ],
            }]
        }
        Framework::Mocha => {
            if callback.kind() != Kind::FunctionExpression {
                return Vec::new();
            }
            vec![Suggestion {
                message: build_suggestion_message("suggestMochaSkip"),
                fixes: vec![replace_node(
                    ctx.source_file,
                    consequent,
                    "{ this.skip(); }".to_owned(),
                )],
            }]
        }
    }
}

fn remove_lines(ctx: &RuleContext<'_>, node: P<Node>) -> Fix {
    let text = ctx.source_file.text();
    let bytes = text.as_bytes();
    let node_range = trim_node_range(ctx.source_file, node);
    let mut line_start = node_range.pos as usize;
    while line_start > 0 && bytes[line_start - 1] != b'\n' && bytes[line_start - 1] != b'\r' {
        line_start -= 1;
    }
    let node_end = node_range.end as usize;
    let rest = &text[node_end..];
    let end = if rest.starts_with("\r\n") {
        node_end + 2
    } else if rest.starts_with('\n') {
        node_end + 1
    } else {
        node_end
    };
    Fix { text: String::new(), range: Range { pos: line_start as u32, end: end as u32 } }
}

fn is_plain_identifier_parameter(param: P<Node>) -> bool {
    param.kind() == Kind::Parameter
        && param.name().is_some_and(|n| n.kind() == Kind::Identifier)
        && param.as_parameter_declaration().dot_dot_dot_token().is_none()
        && param.as_parameter_declaration().initializer().is_none()
}

fn get_first_identifier_param_name(callback: P<Node>) -> Option<&'static str> {
    let params = callback.parameters();
    if let Some(&first) = params.first()
        && is_plain_identifier_parameter(first)
    {
        return first.name().map(|n| n.text());
    }
    None
}

fn get_vitest_skip_accessor(callback: P<Node>) -> Option<String> {
    let &first_param = callback.parameters().first()?;
    if is_plain_identifier_parameter(first_param) {
        return first_param.name().map(|n| format!("{}.skip", n.text()));
    }
    if first_param.kind() == Kind::Parameter
        && let Some(param_name) = first_param.name()
        && param_name.kind() == Kind::ObjectBindingPattern
        && first_param.as_parameter_declaration().dot_dot_dot_token().is_none()
        && first_param.as_parameter_declaration().initializer().is_none()
    {
        for &property in param_name.as_binding_pattern().elements.nodes() {
            if property.kind() != Kind::BindingElement {
                continue;
            }
            let binding = property.as_binding_element();
            if binding.dot_dot_dot_token().is_some() || binding.initializer().is_some() {
                continue;
            }
            let key = binding.property_name().or(binding.name);
            if sonar::is_identifier(key, &["skip"])
                && let Some(name) = binding.name
                && name.kind() == Kind::Identifier
            {
                return Some(name.text().to_owned());
            }
        }
    }
    None
}
