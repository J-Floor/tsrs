//! Port of `J-Floor/tsgolint`'s `internal/rules/no_domain_decisions/no_domain_decisions.go`.
//!
//! Reports views that compare a domain string-literal union value to a string literal
//! (`===`, `!==`, `switch`, or `["a", "b"].includes(...)`), making a business decision in the
//! client instead of the backend.

use std::collections::BTreeSet;

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, Node, Symbol, SymbolFlags};
use tsrs_checker::{Checker, LiteralValue, Type, TypeFlags};
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::thin_view_scope::Scope;
use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::utils::union_type_parts;

const MAX_OWNER_DEPTH: usize = 3;
const MIN_VARIANTS: usize = 2;
const MESSAGE: &str = "This view compares a domain value to a literal, which makes a business decision. Return the decision from the backend (a field or an allowed-actions map), or map the value with a Record<Union, X> lookup.";

pub struct NoDomainDecisions {
    scope: Scope,
    view_files: Vec<String>,
    domain_sources: Vec<String>,
    skip: bool,
}

impl NoDomainDecisions {
    pub fn new(options: &Value) -> Result<Self, String> {
        let Value::Object(map) = options else {
            return Err("no-domain-decisions: root is required".into());
        };
        let root = match map.get("root") {
            Some(Value::String(s)) if !s.is_empty() => s.as_str(),
            _ => return Err("no-domain-decisions: root is required".into()),
        };
        let view_files = parse_required_string_array(map.get("viewFiles"))?;
        let domain_sources = parse_required_string_array(map.get("domainSources"))?;
        let scope = Scope::new(root)?;
        Ok(Self { scope, view_files, domain_sources, skip: false })
    }

    fn is_domain_value(&self, checker: &mut Checker, node: P<Node>) -> bool {
        let expr = unparen(node);
        let t = checker.get_type_at_location(expr);
        is_literal_union(t)
            && !Self::is_discriminant(checker, expr)
            && !self.is_view_property(checker, expr)
            && self.any_in_domain_sources(&Self::origin_files(checker, expr))
    }

    fn any_in_domain_sources(&self, files: &[String]) -> bool {
        files.iter().any(|file| self.scope.matches(file, &self.domain_sources))
    }

    fn is_view_property(&self, checker: &mut Checker, expr: P<Node>) -> bool {
        if expr.kind() != Kind::PropertyAccessExpression {
            return false;
        }
        let symbol =
            checker.get_symbol_at_location_exported(expr.as_property_access_expression().name());
        declaration_files(symbol).iter().any(|file| self.scope.matches(file, &self.view_files))
    }

    fn origin_files(checker: &mut Checker, expr: P<Node>) -> Vec<String> {
        let expr_type = checker.get_type_at_location(expr);
        let mut files = declaration_files(alias_symbol_of(expr_type));
        if expr.kind() != Kind::PropertyAccessExpression {
            return files;
        }
        let access = expr.as_property_access_expression();
        let prop_sym = checker.get_symbol_at_location_exported(access.name());
        files.extend(declaration_files(prop_sym));
        let narrowed_owner = checker.get_type_at_location(unparen(access.expression));
        let declared_owner = Self::declared_type_of(checker, access.expression);
        for owner in [narrowed_owner, declared_owner] {
            let mut seen = FxHashSet::default();
            owner_files(owner, 0, &mut seen, &mut files);
        }
        files
    }

    fn is_discriminant(checker: &mut Checker, expr: P<Node>) -> bool {
        if expr.kind() != Kind::PropertyAccessExpression {
            return false;
        }
        let access = expr.as_property_access_expression();
        let owner_type = Self::declared_type_of(checker, access.expression);
        let variants: Vec<P<Type>> = union_type_parts(&owner_type)
            .iter()
            .copied()
            .filter(|&part| !is_nullish(part))
            .collect();
        if variants.len() < MIN_VARIANTS {
            return false;
        }
        let Some(sets) =
            Self::literal_sets_of(checker, &variants, access.name().text(), expr)
        else {
            return false;
        };
        pairwise_disjoint(&sets)
    }

    fn literal_sets_of(
        checker: &mut Checker,
        variants: &[P<Type>],
        name: &str,
        location: P<Node>,
    ) -> Option<Vec<BTreeSet<&'static str>>> {
        let mut sets = Vec::with_capacity(variants.len());
        for &variant in variants {
            let property = checker.get_property_of_type(variant, name)?;
            let prop_type = checker.get_type_of_symbol_at_location(property, Some(location))?;
            let literals = literals_of(prop_type)?;
            let set: BTreeSet<&'static str> = literals.into_iter().collect();
            sets.push(set);
        }
        Some(sets)
    }

    fn declared_type_of(checker: &mut Checker, owner: P<Node>) -> P<Type> {
        let owner = unparen(owner);
        let symbol = match owner.kind() {
            Kind::Identifier => checker.get_symbol_at_location_exported(owner),
            Kind::PropertyAccessExpression => {
                checker.get_symbol_at_location_exported(owner.as_property_access_expression().name())
            }
            _ => None,
        };
        let Some(mut symbol) = symbol else {
            return checker.get_type_at_location(owner);
        };
        if symbol.flags().intersects(SymbolFlags::Alias) {
            symbol = checker.get_aliased_symbol(symbol);
        }
        checker.get_type_of_symbol(symbol)
    }
}

fn parse_required_string_array(value: Option<&Value>) -> Result<Vec<String>, String> {
    let Some(Value::Array(items)) = value else {
        return Err("no-domain-decisions: viewFiles and domainSources are required".into());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Value::String(s) = item else {
            return Err(
                "no-domain-decisions: viewFiles and domainSources entries must be strings".into(),
            );
        };
        out.push(s.clone());
    }
    Ok(out)
}

impl Rule for NoDomainDecisions {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        self.skip = !self.scope.matches(context.source_file.file_name(), &self.view_files);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        !self.skip
            && matches!(
                listener,
                Listener::Enter(
                    Kind::BinaryExpression | Kind::SwitchStatement | Kind::CallExpression
                )
            )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if self.skip {
            return;
        }
        let report_msg = || RuleMessage {
            id: "askTheBackend".into(),
            description: MESSAGE.into(),
            help: String::new(),
        };
        match listener {
            Listener::Enter(Kind::BinaryExpression) => {
                let binary = node.as_binary_expression();
                let op = binary.operator_token.kind();
                if op != Kind::EqualsEqualsEqualsToken && op != Kind::ExclamationEqualsEqualsToken {
                    return;
                }
                if let Some(compared) = compared_side(binary.left, binary.right())
                    && self.is_domain_value(context.checker, compared)
                {
                    context.report_node(node, report_msg());
                }
            }
            Listener::Enter(Kind::SwitchStatement) => {
                let sw = node.as_switch_statement();
                let has_literal_case = sw
                    .case_block
                    .as_case_block()
                    .clauses
                    .nodes()
                    .iter()
                    .any(|&clause| {
                        clause.kind() == Kind::CaseClause
                            && is_string_literal(clause.as_case_clause().expression)
                    });
                if has_literal_case && self.is_domain_value(context.checker, sw.expression) {
                    context.report_node(unparen(sw.expression), report_msg());
                }
            }
            Listener::Enter(Kind::CallExpression) => {
                if let Some(value) = included_value(node)
                    && self.is_domain_value(context.checker, value)
                {
                    context.report_node(node, report_msg());
                }
            }
            _ => {}
        }
    }
}

fn unparen(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

fn is_string_literal(node: P<Node>) -> bool {
    unparen(node).kind() == Kind::StringLiteral
}

fn compared_side(left: P<Node>, right: P<Node>) -> Option<P<Node>> {
    if is_string_literal(right) {
        Some(left)
    } else if is_string_literal(left) {
        Some(right)
    } else {
        None
    }
}

fn included_value(node: P<Node>) -> Option<P<Node>> {
    let call = node.as_call_expression();
    let callee = unparen(call.expression);
    if callee.kind() != Kind::PropertyAccessExpression {
        return None;
    }
    let access = callee.as_property_access_expression();
    if access.name().text() != "includes" {
        return None;
    }
    let array = unparen(access.expression);
    if array.kind() != Kind::ArrayLiteralExpression {
        return None;
    }
    let elements = array.as_array_literal_expression().elements.nodes();
    if elements.is_empty() || !elements.iter().all(|&el| is_string_literal(el)) {
        return None;
    }
    let &value = call.arguments.nodes().first()?;
    if value.kind() == Kind::SpreadElement {
        return None;
    }
    Some(value)
}

fn is_nullish(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::Nullable)
}

fn is_literal_union(t: P<Type>) -> bool {
    let mut has_literal = false;
    for &part in union_type_parts(&t) {
        if part.is_string_literal() {
            has_literal = true;
        } else if !is_nullish(part) {
            return false;
        }
    }
    has_literal
}

fn literals_of(t: P<Type>) -> Option<Vec<&'static str>> {
    let parts = union_type_parts(&t);
    let mut values = Vec::with_capacity(parts.len());
    for &part in parts {
        if !part.is_string_literal() {
            return None;
        }
        let Some(LiteralValue::String(value)) = part.as_literal_type().value() else {
            return None;
        };
        values.push(value);
    }
    Some(values)
}

fn pairwise_disjoint(sets: &[BTreeSet<&str>]) -> bool {
    for (i, set) in sets.iter().enumerate() {
        for other in &sets[i + 1..] {
            if !set.is_disjoint(other) {
                return false;
            }
        }
    }
    true
}

fn alias_symbol_of(t: P<Type>) -> Option<P<Symbol>> {
    let alias = t.alias()?;
    alias.symbol()
}

fn declaration_files(symbol: Option<P<Symbol>>) -> Vec<String> {
    let Some(symbol) = symbol else {
        return Vec::new();
    };
    let decls = symbol.declarations();
    let mut files = Vec::with_capacity(decls.len());
    for &decl in decls {
        if let Some(sf) = ast::get_source_file_of_node(decl) {
            files.push(sf.file_name().to_owned());
        }
    }
    files
}

fn owner_files(
    t: P<Type>,
    depth: usize,
    seen: &mut FxHashSet<P<Type>>,
    out: &mut Vec<String>,
) {
    if depth > MAX_OWNER_DEPTH || !seen.insert(t) {
        return;
    }
    out.extend(declaration_files(alias_symbol_of(t)));
    out.extend(declaration_files(t.symbol()));
    if t.flags().intersects(TypeFlags::UnionOrIntersection) {
        for &part in t.types() {
            owner_files(part, depth + 1, seen, out);
        }
    }
}
