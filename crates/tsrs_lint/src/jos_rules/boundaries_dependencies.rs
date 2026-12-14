//! Port of `J-Floor/tsgolint`'s `internal/rules/boundaries_dependencies/boundaries_dependencies.go`.
//!
//! Port of `eslint-plugin-boundaries`' `dependencies` rule for the subset J-OS configures.

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_checker::Program as _;
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::boundaries_shared::{self, Entity, Matcher, Options};
use super::shared::thin_view_scope::clean_path;
use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const RULE_NAME: &str = "boundaries-dependencies";

const MODULE_EXTENSIONS: &[&str] =
    &[".ts", ".tsx", ".d.ts", ".js", ".jsx", ".mjs", ".cjs", ".mts", ".cts"];

pub struct BoundariesDependencies {
    matcher: Matcher,
    from: Entity,
    file_name: String,
    skip: bool,
}

impl BoundariesDependencies {
    pub fn new(options: &Value) -> Result<Self, String> {
        let opts = Options::parse(options, RULE_NAME)?;
        let matcher = Matcher::compile(opts).map_err(|err| format!("{RULE_NAME}: {err}"))?;
        Ok(Self { matcher, from: Entity::default(), file_name: String::new(), skip: false })
    }

    fn check(&self, context: &mut RuleContext<'_>, node: P<Node>, literal: P<Node>) {
        let specifier = literal.text();
        let to = resolve_target(context, &self.matcher, literal, specifier, &self.file_name);
        let verdict = self.matcher.check(&self.from, &to);
        if !verdict.checked || verdict.allowed {
            return;
        }
        // The message id is the message text, matching Go's boundaries-dependencies rule.
        context.report_node(
            node,
            RuleMessage {
                id: verdict.message.clone(),
                description: verdict.message,
                help: String::new(),
            },
        );
    }
}

impl Rule for BoundariesDependencies {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        context.source_file.file_name().clone_into(&mut self.file_name);
        let rel = self.matcher.rel_path(&self.file_name);
        self.from = self.matcher.describe_file(&rel);
        self.skip = self.from.file.is_ignored
            || (self.from.file.is_unknown && self.from.element.is_unknown);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        !self.skip
            && matches!(
                listener,
                Listener::Enter(
                    Kind::ImportDeclaration
                        | Kind::ExportDeclaration
                        | Kind::ImportEqualsDeclaration
                        | Kind::ImportType
                        | Kind::CallExpression
                )
            )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if self.skip {
            return;
        }
        match listener {
            Listener::Enter(Kind::ImportDeclaration) => {
                let source = node.as_import_declaration().module_specifier;
                if ast::is_string_literal_like(source) {
                    self.check(context, source, source);
                }
            }
            Listener::Enter(Kind::ExportDeclaration) => {
                if let Some(source) = node.as_export_declaration().module_specifier
                    && ast::is_string_literal_like(source)
                {
                    self.check(context, source, source);
                }
            }
            Listener::Enter(Kind::ImportEqualsDeclaration) => {
                let reference = node.as_import_equals_declaration().module_reference;
                if reference.kind() != Kind::ExternalModuleReference {
                    return;
                }
                let literal = reference.as_external_module_reference().expression();
                if ast::is_string_literal_like(literal) {
                    self.check(context, literal, literal);
                }
            }
            Listener::Enter(Kind::ImportType) => {
                let argument = node.as_import_type_node().argument;
                if argument.kind() != Kind::LiteralType {
                    return;
                }
                let literal = argument.as_literal_type_node().literal;
                if ast::is_string_literal_like(literal) {
                    self.check(context, literal, literal);
                }
            }
            Listener::Enter(Kind::CallExpression) => {
                let call = node.as_call_expression();
                let callee = call.expression;
                let is_require = callee.kind() == Kind::Identifier && callee.text() == "require";
                if !is_require && callee.kind() != Kind::ImportKeyword {
                    return;
                }
                for &argument in call.arguments.nodes() {
                    let expression = skip_parentheses(argument);
                    if let Some(literal) = source_literal(expression) {
                        self.check(context, expression, literal);
                    }
                }
            }
            _ => {}
        }
    }
}

fn skip_parentheses(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

fn source_literal(mut node: P<Node>) -> Option<P<Node>> {
    loop {
        match node.kind() {
            Kind::AsExpression => node = node.as_as_expression().expression,
            Kind::SatisfiesExpression => node = node.as_satisfies_expression().expression,
            Kind::TypeAssertionExpression => node = node.as_type_assertion().expression,
            Kind::NonNullExpression => node = node.as_non_null_expression().expression(),
            Kind::ParenthesizedExpression => node = node.as_parenthesized_expression().expression(),
            _ => return ast::is_string_literal_like(node).then_some(node),
        }
    }
}

fn resolve_target(
    context: &RuleContext<'_>,
    matcher: &Matcher,
    literal: P<Node>,
    specifier: &str,
    file_name: &str,
) -> Entity {
    if let Some(resolved) =
        context.program.get_resolved_module_from_module_specifier(context.source_file, literal)
        && resolved.is_resolved()
    {
        let file = resolved.resolved_file_name;
        let in_node_modules =
            resolved.is_external_library_import || file.contains("/node_modules/");
        let origin = boundaries_shared::origin_for(specifier, in_node_modules);
        if origin != boundaries_shared::ORIGIN_LOCAL {
            return module_entity(specifier, origin);
        }
        return describe_target(matcher, &matcher.rel_path(file), specifier);
    }
    let origin = boundaries_shared::origin_unresolved(specifier);
    if origin != boundaries_shared::ORIGIN_LOCAL {
        return module_entity(specifier, origin);
    }
    if specifier.starts_with('.')
        && let Some(target) = existing_relative(context, file_name, specifier)
    {
        return describe_target(matcher, &matcher.rel_path(&target), specifier);
    }
    boundaries_shared::unknown_target(boundaries_shared::ORIGIN_LOCAL, specifier)
}

fn posix_dir(path: &str) -> &str {
    match path.rfind('/') {
        None => ".",
        Some(0) => "/",
        Some(idx) => &path[..idx],
    }
}

fn existing_relative(
    context: &RuleContext<'_>,
    file_name: &str,
    specifier: &str,
) -> Option<String> {
    let dir = posix_dir(file_name);
    let joined = if dir == "/" { format!("/{specifier}") } else { format!("{dir}/{specifier}") };
    let target = clean_path(&joined);
    let stripped = target.split('?').next().unwrap_or(&target);
    if context.program.file_exists(stripped) {
        return Some(target);
    }
    let mut candidates = Vec::with_capacity(2 * MODULE_EXTENSIONS.len() + 2);
    for ext in MODULE_EXTENSIONS {
        candidates.push(format!("{stripped}{ext}"));
    }
    if let Some(base) = stripped.strip_suffix(".js") {
        candidates.push(format!("{base}.ts"));
        candidates.push(format!("{base}.tsx"));
    }
    for ext in MODULE_EXTENSIONS {
        candidates.push(format!("{stripped}/index{ext}"));
    }
    candidates.into_iter().find(|candidate| context.program.file_exists(candidate))
}

fn module_entity(specifier: &str, origin: &str) -> Entity {
    let mut entity = boundaries_shared::unknown_target(origin, specifier);
    entity.source = boundaries_shared::module_source(specifier);
    entity
}

fn describe_target(matcher: &Matcher, rel_path: &str, specifier: &str) -> Entity {
    let mut entity = matcher.describe_file(rel_path);
    specifier.clone_into(&mut entity.specifier);
    entity
}
