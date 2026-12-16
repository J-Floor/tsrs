//! Port of `SonarJS` rule `no-identical-functions` (S4144) from
//! `internal/rules/no_identical_functions`.

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::equivalence::TokenCache;

const DEFAULT_MIN_LINES: usize = 3;

fn parse_min_lines(options: &Value) -> usize {
    let target = match options {
        Value::Array(items) => items.first(),
        other => Some(other),
    };
    let parsed = target.and_then(|val| match val {
        Value::Integer(n) => Some(*n),
        Value::Number(n) if n.is_finite() => Some(*n as i64),
        Value::Object(map) => match map.get("minLines") {
            Some(Value::Integer(n)) => Some(*n),
            Some(Value::Number(n)) if n.is_finite() => Some(*n as i64),
            _ => None,
        },
        _ => None,
    });
    match parsed {
        Some(n) if n > 0 => usize::try_from(n).unwrap_or(DEFAULT_MIN_LINES),
        _ => DEFAULT_MIN_LINES,
    }
}

fn build_identical_functions_message(line: usize) -> RuleMessage {
    let line_str = line.to_string();
    RuleMessage {
        id: "identicalFunctions".into(),
        description: sonar::expand_message(
            "Update this function so that its implementation is not identical to the one on line {{line}}.",
            &[("line", &line_str)],
        ),
        help: String::new(),
    }
}

fn is_big_enough(cache: &mut TokenCache, min_lines: usize, node: P<Node>) -> bool {
    let (first_start, last_end) = {
        let mut tokens = cache.tokens(node);
        if tokens.first().is_some_and(|t| t.value == "{") {
            tokens = &tokens[1..];
        }
        if tokens.last().is_some_and(|t| t.value == "}") {
            tokens = &tokens[..tokens.len() - 1];
        }
        let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
            return false;
        };
        (first.start, last.end)
    };
    let first_line = cache.line(first_start);
    let last_line = cache.line(last_end.saturating_sub(1));
    last_line.saturating_sub(first_line) + 1 >= min_lines
}

fn is_variable_declarator_init(node: P<Node>) -> bool {
    sonar::get_parent(node).is_some_and(|parent| parent.kind() == Kind::VariableDeclaration)
}

/// Returns `fn.loc.start.line` of the `ESTree` function node.
fn start_line(ctx: &RuleContext<'_>, cache: &TokenCache, fn_node: P<Node>) -> usize {
    let file = ctx.source_file;
    match fn_node.kind() {
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor => {
            // The FunctionExpression value starts at `(` (or `<`), after the key.
            let mut pos = fn_node.pos().expect_source("function pos");
            if let Some(name) = fn_node.name() {
                pos = name.end().expect_source("function name end");
            } else if let Some(modifiers) = fn_node.modifiers()
                && let Some(&last_mod) = modifiers.nodes().last()
            {
                pos = last_mod.end().expect_source("modifier end");
            }
            let fn_end = fn_node.end().expect_source("function end");
            let mut s = tsrs_scanner::get_scanner_for_source_file(file, pos);
            while s.token() != Kind::EndOfFile && s.token_start() < fn_end {
                if matches!(s.token(), Kind::OpenParenToken | Kind::LessThanToken) {
                    return cache.line(s.token_start() as usize);
                }
                s.scan();
            }
            cache.line(trim_node_range(file, fn_node).pos as usize)
        }
        Kind::FunctionDeclaration => {
            // `export`, `default` and `declare` belong to wrapping ESTree nodes.
            let mut pos = fn_node.pos().expect_source("function pos");
            if let Some(modifiers) = fn_node.modifiers() {
                for &modifier in modifiers.nodes() {
                    if matches!(
                        modifier.kind(),
                        Kind::ExportKeyword | Kind::DefaultKeyword | Kind::DeclareKeyword
                    ) {
                        pos = modifier.end().expect_source("modifier end");
                    }
                }
            }
            let s = tsrs_scanner::get_scanner_for_source_file(file, pos);
            cache.line(s.token_start() as usize)
        }
        _ => cache.line(trim_node_range(file, fn_node).pos as usize),
    }
}

pub struct NoIdenticalFunctions {
    min_lines: usize,
    functions: Vec<P<Node>>,
    cache: Option<TokenCache>,
}

impl Default for NoIdenticalFunctions {
    fn default() -> Self {
        Self { min_lines: DEFAULT_MIN_LINES, functions: Vec::new(), cache: None }
    }
}

impl NoIdenticalFunctions {
    pub fn new(options: &Value) -> Self {
        Self { min_lines: parse_min_lines(options), functions: Vec::new(), cache: None }
    }

    fn visit_function(&mut self, node: P<Node>, ctx: &RuleContext<'_>) {
        let Some(body) = node.body() else {
            return;
        };
        let cache = self.cache.get_or_insert_with(|| TokenCache::new(ctx.source_file));
        if is_big_enough(cache, self.min_lines, body) {
            self.functions.push(node);
        }
    }

    fn process_functions(&mut self, ctx: &mut RuleContext<'_>) {
        let functions = std::mem::take(&mut self.functions);
        let cache = self.cache.get_or_insert_with(|| TokenCache::new(ctx.source_file));
        for (i, &duplicating_function) in functions.iter().enumerate().skip(1) {
            for &original_function in &functions[..i] {
                if cache
                    .are_equivalent_default(duplicating_function.body(), original_function.body())
                {
                    let loc = sonar::get_main_function_token_location(
                        ctx.source_file,
                        duplicating_function,
                        sonar::get_parent(duplicating_function),
                    );
                    let original_function_loc = sonar::get_main_function_token_location(
                        ctx.source_file,
                        original_function,
                        sonar::get_parent(original_function),
                    );
                    let message = build_identical_functions_message(start_line(
                        ctx,
                        cache,
                        original_function,
                    ));
                    if let Some(loc_range) = loc {
                        let mut secondary_locations = Vec::new();
                        if let Some(orig_range) = original_function_loc {
                            secondary_locations.push(sonar::to_secondary_location_range(
                                orig_range,
                                "Original implementation",
                            ));
                        }
                        sonar::report_range(ctx, loc_range, message, &secondary_locations);
                    } else {
                        sonar::report_node(ctx, duplicating_function, message, &[]);
                    }
                    break;
                }
            }
        }
    }
}

impl Rule for NoIdenticalFunctions {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.functions.clear();
        self.cache = Some(TokenCache::new(ctx.source_file));
    }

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
                    | Kind::EndOfFile
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::FunctionDeclaration) => {
                self.visit_function(node, ctx);
            }
            // 'VariableDeclarator > FunctionExpression' and 'VariableDeclarator > ArrowFunctionExpression'
            Listener::Enter(Kind::FunctionExpression | Kind::ArrowFunction) => {
                if is_variable_declarator_init(node) {
                    self.visit_function(node, ctx);
                }
            }
            // 'MethodDefinition > FunctionExpression'
            Listener::Enter(
                Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor,
            ) => {
                if node.parent().is_some_and(ast::is_class_like) {
                    self.visit_function(node, ctx);
                }
            }
            // 'Program:exit'
            Listener::Enter(Kind::EndOfFile) => {
                self.process_functions(ctx);
            }
            _ => {}
        }
    }
}
