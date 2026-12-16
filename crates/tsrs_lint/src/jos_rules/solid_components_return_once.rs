//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_components_return_once/solid_components_return_once.go`.
//!
//! Solid components run once, so an early return, or a conditional return, breaks
//! reactivity. Each report carries an autofix that moves the condition into JSX
//! (`<Show />`, `<Switch />`, or a fragment).

use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use super::shared::solid_shared;
use crate::protocol::{Fix, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

const NO_EARLY_RETURN_MESSAGE: &str = "Solid components run once, so an early return breaks reactivity. Move the condition inside a JSX element, such as a fragment or <Show />.";
const NO_CONDITIONAL_RETURN_MESSAGE: &str = "Solid components run once, so a conditional return breaks reactivity. Move the condition inside a JSX element, such as a fragment or <Show />.";

/// Function being walked, as `eslint-plugin-solid` tracks it.
struct FunctionState {
    is_component: bool,
    last_return: Option<P<Node>>,
    early_returns: Vec<P<Node>>,
}

#[derive(Default)]
pub struct SolidComponentsReturnOnce {
    stack: Vec<FunctionState>,
}

impl Rule for SolidComponentsReturnOnce {
    fn initialize(&mut self, _context: &mut RuleContext<'_>) {
        self.stack.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::JsxElement
                    | Kind::JsxSelfClosingElement
                    | Kind::JsxFragment
                    | Kind::ReturnStatement
                    | Kind::ArrowFunction
                    | Kind::FunctionExpression
                    | Kind::FunctionDeclaration
                    | Kind::MethodDeclaration
                    | Kind::Constructor
                    | Kind::GetAccessor
                    | Kind::SetAccessor
            ) | Listener::Exit(
                Kind::ArrowFunction
                    | Kind::FunctionExpression
                    | Kind::FunctionDeclaration
                    | Kind::MethodDeclaration
                    | Kind::Constructor
                    | Kind::GetAccessor
                    | Kind::SetAccessor
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement | Kind::JsxFragment) => {
                if let Some(state) = self.stack.last_mut() {
                    state.is_component = true;
                }
            }
            Listener::Enter(Kind::ReturnStatement) => {
                if let Some(state) = self.stack.last_mut()
                    && state.last_return != Some(node)
                {
                    state.early_returns.push(node);
                }
            }
            Listener::Enter(
                Kind::ArrowFunction
                | Kind::FunctionExpression
                | Kind::FunctionDeclaration
                | Kind::MethodDeclaration
                | Kind::Constructor
                | Kind::GetAccessor
                | Kind::SetAccessor,
            ) => {
                let mut state = FunctionState {
                    is_component: false,
                    last_return: None,
                    early_returns: Vec::new(),
                };
                if let Some(body) = node.body()
                    && body.kind() == Kind::Block
                {
                    // The last statement that is not a declaration (hoisting).
                    for &statement in body.as_block().statements.nodes().iter().rev() {
                        if is_declaration_statement(statement) {
                            continue;
                        }
                        if statement.kind() == Kind::ReturnStatement {
                            state.last_return = Some(statement);
                        }
                        break;
                    }
                }
                self.stack.push(state);
            }
            Listener::Exit(
                Kind::ArrowFunction
                | Kind::FunctionExpression
                | Kind::FunctionDeclaration
                | Kind::MethodDeclaration
                | Kind::Constructor
                | Kind::GetAccessor
                | Kind::SetAccessor,
            ) => {
                let Some(mut state) = self.stack.pop() else {
                    return;
                };
                if is_non_component(node) {
                    state.is_component = false;
                }
                if state.is_component {
                    for early_return in state.early_returns {
                        context.report_node(
                            early_return,
                            RuleMessage {
                                id: "noEarlyReturn".into(),
                                description: NO_EARLY_RETURN_MESSAGE.into(),
                                help: String::new(),
                            },
                        );
                    }
                    if let Some(last_return) = state.last_return
                        && let Some(expression) = last_return.as_return_statement().expression()
                    {
                        report_return(context, expression);
                    }
                }
            }
            _ => {}
        }
    }
}

fn starts_with_ascii_lower(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
}

fn starts_with_ascii_upper(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
}

/// A node that renders nothing: `null`, `false`, `""`, or a fragment of those.
fn is_nothing(node: P<Node>) -> bool {
    let node = solid_shared::unparen(node);
    match node.kind() {
        Kind::NullKeyword | Kind::FalseKeyword => true,
        Kind::StringLiteral => node.text().is_empty(),
        Kind::JsxFragment => node.as_jsx_fragment().children.nodes().iter().all(|&c| is_nothing(c)),
        _ => false,
    }
}

/// The statements `ESTree` names `*Declaration`, which the "last return" search skips (hoisting).
fn is_declaration_statement(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::FunctionDeclaration
            | Kind::ClassDeclaration
            | Kind::VariableStatement
            | Kind::ImportDeclaration
            | Kind::ImportEqualsDeclaration
            | Kind::ExportDeclaration
            | Kind::ExportAssignment
            | Kind::TypeAliasDeclaration
            | Kind::InterfaceDeclaration
            | Kind::EnumDeclaration
            | Kind::ModuleDeclaration
    )
}

/// The functions `eslint-plugin-solid` does not take for components:
/// lowercase-named ones, render props, and callbacks passed to a non-`PascalCase` callee.
fn is_non_component(fn_node: P<Node>) -> bool {
    if solid_shared::function_name(fn_node).is_some_and(starts_with_ascii_lower) {
        return true;
    }
    let Some(parent) = solid_shared::es_parent(fn_node) else {
        return false;
    };
    if parent.kind() == Kind::JsxExpression {
        return true;
    }
    if parent.kind() == Kind::CallExpression && is_argument(parent, fn_node) {
        let callee = solid_shared::unparen(parent.as_call_expression().expression);
        return !(callee.kind() == Kind::Identifier && starts_with_ascii_upper(callee.text()));
    }
    false
}

/// Reports whether `node` is one of `call`'s arguments, parentheses removed.
fn is_argument(call: P<Node>, node: P<Node>) -> bool {
    call.as_call_expression()
        .arguments
        .nodes()
        .iter()
        .any(|&arg| solid_shared::unparen(arg) == node)
}

/// The number of lines a node spans, counted as `ESTree`'s `loc` does.
fn line_length(file: P<SourceFile>, node: P<Node>) -> usize {
    let node = solid_shared::unparen(node);
    let start_line =
        tsrs_scanner::get_ecma_line_of_position(&*file, solid_shared::range(file, node).pos);
    let end_line = tsrs_scanner::get_ecma_line_of_position(
        &*file,
        node.end().expect_source("parsed lint node"),
    );
    end_line - start_line + 1
}

fn unparen_text(file: P<SourceFile>, node: P<Node>) -> &'static str {
    solid_shared::text(file, solid_shared::unparen(node))
}

fn replace_unparen(file: P<SourceFile>, node: P<Node>, replacement: String) -> Fix {
    Fix { range: solid_shared::range(file, solid_shared::unparen(node)), text: replacement }
}

/// Keeps JSX as it is and wraps any other expression in braces.
fn put_into_jsx(file: P<SourceFile>, node: P<Node>) -> String {
    if solid_shared::is_jsx_element(solid_shared::unparen(node)) {
        unparen_text(file, node).to_owned()
    } else {
        format!("{{{}}}", unparen_text(file, node))
    }
}

fn fallback_attr(file: P<SourceFile>, fallback: P<Node>) -> String {
    if is_nothing(fallback) {
        String::new()
    } else {
        format!(" fallback={{{}}}", unparen_text(file, fallback))
    }
}

/// Rewrites a return of `test ? consequent : alternate`.
fn conditional_fix(file: P<SourceFile>, argument: P<Node>) -> Fix {
    let conditional = solid_shared::unparen(argument).as_conditional_expression();
    let (test, consequent, alternate) =
        (conditional.condition, conditional.when_true, conditional.when_false);
    let mut conditions = vec![(test, consequent)];
    let mut fallback = alternate;
    while solid_shared::unparen(fallback).kind() == Kind::ConditionalExpression {
        let next = solid_shared::unparen(fallback).as_conditional_expression();
        conditions.push((next.condition, next.when_true));
        fallback = next.when_false;
    }

    if conditions.len() >= 2 {
        // A nested ternary: <Switch><Match /></Switch>.
        let matches: Vec<String> = conditions
            .iter()
            .map(|&(cond_test, cond_consequent)| {
                format!(
                    "<Match when={{{}}}>{}</Match>",
                    unparen_text(file, cond_test),
                    put_into_jsx(file, cond_consequent)
                )
            })
            .collect();
        return replace_unparen(
            file,
            argument,
            format!("<Switch{}>\n{}\n</Switch>", fallback_attr(file, fallback), matches.join("\n")),
        );
    }
    if is_nothing(consequent) {
        // A single ternary whose consequent is nothing: negate the test into a <Show>.
        return replace_unparen(
            file,
            argument,
            format!(
                "<Show when={{!({})}}>{}</Show>",
                unparen_text(file, test),
                put_into_jsx(file, alternate)
            ),
        );
    }
    if is_nothing(fallback) || line_length(file, consequent) * 2 >= line_length(file, alternate) * 3
    {
        // The alternate is clearly the fallback.
        return replace_unparen(
            file,
            argument,
            format!(
                "<Show when={{{}}}{}>{}</Show>",
                unparen_text(file, test),
                fallback_attr(file, fallback),
                put_into_jsx(file, consequent)
            ),
        );
    }
    // Equal branches: wrap the whole conditional in a fragment.
    replace_unparen(file, argument, format!("<>{}</>", put_into_jsx(file, argument)))
}

/// Reports the value a component returns last, when it is conditional.
fn report_return(context: &mut RuleContext<'_>, argument: P<Node>) {
    let file = context.source_file;
    let expression = solid_shared::unparen(argument);
    let message = RuleMessage {
        id: "noConditionalReturn".into(),
        description: NO_CONDITIONAL_RETURN_MESSAGE.into(),
        help: String::new(),
    };
    if expression.kind() == Kind::ConditionalExpression {
        let report_target = solid_shared::es_parent(expression).unwrap_or(expression);
        context.report_node_with_fixes(report_target, message, || {
            vec![conditional_fix(file, expression)]
        });
    } else if expression.kind() == Kind::BinaryExpression
        && is_logical(expression.as_binary_expression().operator_token.kind())
    {
        let binary = expression.as_binary_expression();
        if binary.operator_token.kind() != Kind::AmpersandAmpersandToken {
            context.report_node(expression, message);
            return;
        }
        context.report_node_with_fixes(expression, message, || {
            vec![replace_unparen(
                file,
                expression,
                format!(
                    "<Show when={{{}}}>{}</Show>",
                    unparen_text(file, binary.left),
                    put_into_jsx(file, binary.right())
                ),
            )]
        });
    }
}

/// The operators `ESTree` gives `LogicalExpression`.
fn is_logical(kind: Kind) -> bool {
    matches!(kind, Kind::AmpersandAmpersandToken | Kind::BarBarToken | Kind::QuestionQuestionToken)
}
