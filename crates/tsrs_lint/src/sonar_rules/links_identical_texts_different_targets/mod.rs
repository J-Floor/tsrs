//! Port of `SonarJS` rule `links-identical-texts-different-targets` (S1101) from
//! `internal/rules/links_identical_texts_different_targets`.

mod accessible_name;
pub mod destination;

use rustc_hash::FxHashMap;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::jsx;

use self::accessible_name::{compute_accessible_name, get_static_href};
pub use self::destination::normalize_destination;

const IDENTICAL_TEXT_DIFFERENT_TARGET_MESSAGE: &str = "Use a distinct text or label, or point to the same target for this link and the one on line {{line}}.";
const SECONDARY_LOCATION_MESSAGE: &str = "Link with the same text or label.";

/// Base props (in addition to `jsx::HIDING_ATTRIBUTES`) whose presence in a spread makes the
/// anchor unresolvable.
const BASE_RELEVANT_PROPS: &[&str] = &["href", "aria-labelledby", "aria-label", "title"];

/// Branch identity within a conditional construct (`AfterGuard` stands for the TS `'after-guard'`
/// marker).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConditionalBranch {
    Node(P<Node>),
    AfterGuard,
}

/// A conditional ancestor: `root` is the construct, `branch` identifies which branch it is in.
#[derive(Clone, Copy, Debug)]
struct ConditionalMatch {
    root: P<Node>,
    branch: ConditionalBranch,
}

struct LinkInfo {
    name: String,
    href: String,
    node: P<Node>,
    scope: P<Node>,
    conditionals: Vec<ConditionalMatch>,
}

/// `SonarJS` `links-identical-texts-different-targets` (S1101) rule.
#[derive(Default)]
pub struct LinksIdenticalTextsDifferentTargets {
    links: Vec<LinkInfo>,
}

impl LinksIdenticalTextsDifferentTargets {
    fn on_jsx_element(&mut self, element: P<Node>, ctx: &mut RuleContext<'_>) {
        let opening = jsx::opening_element(element);
        if !jsx::get_element_type(opening).eq_ignore_ascii_case("a") {
            return;
        }

        let attributes = jsx::attributes(opening);
        if !is_spread_safe(attributes, ctx) {
            return;
        }

        if jsx::get_hidden_state(opening, ctx) == jsx::HiddenState::Hidden
            || has_unsafe_spread_ancestor(element, ctx)
        {
            return;
        }

        let Some(href_attribute) = jsx::get_prop(attributes, "href") else {
            return;
        };
        let Some(href) = get_static_href(href_attribute.value) else {
            return;
        };
        if href.is_empty() {
            return;
        }

        let Some(name) = compute_accessible_name(element, attributes, jsx::get_element_type) else {
            return;
        };
        if name.is_empty() {
            return;
        }

        let (scope, conditionals) = resolve_scope(element);

        self.links.push(LinkInfo {
            name,
            href: normalize_destination(&href),
            node: opening,
            scope,
            conditionals,
        });
    }
}

impl Rule for LinksIdenticalTextsDifferentTargets {
    fn initialize(&mut self, _ctx: &mut RuleContext<'_>) {
        self.links.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement | Kind::EndOfFile)
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement) => {
                self.on_jsx_element(node, ctx);
            }
            Listener::Enter(Kind::EndOfFile) => {
                let links = std::mem::take(&mut self.links);
                check_links(ctx, &links);
            }
            _ => {}
        }
    }
}

fn check_links(ctx: &mut RuleContext<'_>, links: &[LinkInfo]) {
    // Keyed by scope then accessible name; holds every link seen so far, not just the last one.
    let mut candidates_by_scope: FxHashMap<P<Node>, FxHashMap<&str, Vec<&LinkInfo>>> =
        FxHashMap::default();

    for link in links {
        let sibling_candidates = candidates_by_scope.entry(link.scope).or_default();
        let candidates = sibling_candidates.entry(link.name.as_str()).or_default();
        if let Some(conflict) = find_conflict(candidates, link) {
            let (line, _) = sonar::get_line_and_column(
                ctx.source_file,
                trim_node_range(ctx.source_file, conflict.node).pos,
            );
            let line_str = line.to_string();
            let message = RuleMessage {
                id: "identicalTextDifferentTarget".into(),
                description: sonar::expand_message(
                    IDENTICAL_TEXT_DIFFERENT_TARGET_MESSAGE,
                    &[("line", line_str.as_str())],
                ),
                help: String::new(),
            };
            let secondary = sonar::to_secondary_location(
                ctx.source_file,
                conflict.node,
                SECONDARY_LOCATION_MESSAGE,
            );
            sonar::report_node(ctx, link.node, message, &[secondary]);
        }
        candidates.push(link);
    }
}

/// The nearest preceding sibling that can render alongside `link` with a different target.
fn find_conflict<'a>(candidates: &[&'a LinkInfo], link: &LinkInfo) -> Option<&'a LinkInfo> {
    candidates
        .iter()
        .rev()
        .copied()
        .find(|candidate| candidate.href != link.href && !are_exclusive(link, candidate))
}

/// Exclusive if any shared conditional ancestor puts them in different branches.
fn are_exclusive(a: &LinkInfo, b: &LinkInfo) -> bool {
    for x in &a.conditionals {
        for y in &b.conditionals {
            if x.root == y.root && x.branch != y.branch {
                return true;
            }
        }
    }
    false
}

fn is_jsx_element_or_fragment(node: P<Node>) -> bool {
    jsx::is_jsx_element(node) || node.kind() == Kind::JsxFragment
}

fn resolve_scope(anchor: P<Node>) -> (P<Node>, Vec<ConditionalMatch>) {
    let mut node = anchor;
    let mut conditionals = Vec::new();
    loop {
        let Some(parent) = sonar::estree_parent(node) else {
            return (node, conditionals);
        };
        if is_jsx_element_or_fragment(parent) {
            return (parent, conditionals);
        }
        conditionals.extend(match_conditional(parent, node));
        if is_scope_boundary(parent) {
            return (parent, conditionals);
        }
        node = parent;
    }
}

/// `child` is conditional if it is a direct branch of `parent`, or follows one or more guards
/// inside it.
fn match_conditional(parent: P<Node>, child: P<Node>) -> Vec<ConditionalMatch> {
    if let Some(branch_root) = jsx::get_conditional_branch_root(parent, child) {
        // A switch case's branch identity is the case itself, not the individual statement.
        let branch = if matches!(parent.kind(), Kind::CaseClause | Kind::DefaultClause) {
            parent
        } else {
            child
        };
        return vec![ConditionalMatch {
            root: branch_root,
            branch: ConditionalBranch::Node(branch),
        }];
    }
    if parent.kind() == Kind::Block
        && parent.parent().is_none_or(|p| p.kind() != Kind::ClassStaticBlockDeclaration)
    {
        return find_early_return_guards(parent, child)
            .into_iter()
            .map(|guard| ConditionalMatch {
                root: guard,
                branch: ConditionalBranch::AfterGuard,
            })
            .collect();
    }
    Vec::new()
}

fn is_scope_boundary(node: P<Node>) -> bool {
    match node.kind() {
        Kind::SourceFile
        | Kind::FunctionDeclaration
        | Kind::MethodDeclaration
        | Kind::GetAccessor
        | Kind::SetAccessor
        | Kind::Constructor => true,
        Kind::FunctionExpression | Kind::ArrowFunction => {
            !jsx::is_argument_of_rendering_call(node)
        }
        _ => false,
    }
}

/// Finds every earlier else-less `if` that always exits, not just the closest one.
fn find_early_return_guards(block: P<Node>, statement: P<Node>) -> Vec<P<Node>> {
    let body = block.as_block().statements.nodes();
    let Some(index) = body.iter().position(|&candidate| candidate == statement) else {
        return Vec::new();
    };
    if index == 0 {
        return Vec::new();
    }
    let mut guards = Vec::new();
    for &candidate in body[..index].iter().rev() {
        if is_early_return_guard(candidate) {
            guards.push(candidate);
        }
    }
    guards
}

fn is_early_return_guard(statement: P<Node>) -> bool {
    if statement.kind() != Kind::IfStatement {
        return false;
    }
    let if_statement = statement.as_if_statement();
    if_statement.else_statement.is_none() && always_exits(if_statement.then_statement)
}

/// Conservative: only recognizes the common return/throw and nested-if-with-both-branches shapes.
fn always_exits(statement: P<Node>) -> bool {
    match statement.kind() {
        Kind::ReturnStatement | Kind::ThrowStatement => true,
        Kind::Block => {
            let body = statement.as_block().statements.nodes();
            body.last().is_some_and(|&last| always_exits(last))
        }
        Kind::IfStatement => {
            let if_statement = statement.as_if_statement();
            if_statement.else_statement.is_some_and(|else_statement| {
                always_exits(if_statement.then_statement) && always_exits(else_statement)
            })
        }
        _ => false,
    }
}

/// True when a wrapping JSX element has a spread that could hide the anchor, e.g.
/// `<div {...props}>`.
fn has_unsafe_spread_ancestor(anchor: P<Node>, ctx: &mut RuleContext<'_>) -> bool {
    sonar::find_first_matching_ancestor(anchor, |node| {
        jsx::is_jsx_element(node)
            && !is_spread_safe(jsx::attributes(jsx::opening_element(node)), ctx)
    })
    .is_some()
}

/// False when a spread attribute could dynamically set `href`, `aria-labelledby`, `aria-label`,
/// `title`, or a visibility prop (`hidden`/`aria-hidden`/`style`), making the anchor unresolvable.
fn is_spread_safe(attributes: &[P<Node>], ctx: &mut RuleContext<'_>) -> bool {
    for &attribute in attributes {
        if attribute.kind() != Kind::JsxSpreadAttribute {
            continue;
        }
        let Some(resolved) = sonar::get_value_of_expression(
            ctx,
            attribute.as_jsx_spread_attribute().expression,
            &sonar::is_object_expression,
            false,
        ) else {
            return false;
        };
        for &prop in BASE_RELEVANT_PROPS.iter().chain(jsx::HIDING_ATTRIBUTES) {
            let (property, found) = sonar::get_property(ctx, resolved, prop);
            if property.is_some() || !found {
                return false;
            }
        }
    }
    true
}
