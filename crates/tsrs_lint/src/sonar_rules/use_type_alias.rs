//! Port of `SonarJS` rule `use-type-alias` (S4323) from `internal/rules/use_type_alias`.

use rustc_hash::FxHashMap;
use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

const TYPE_THRESHOLD: usize = 2;
const USAGE_THRESHOLD: usize = 2;

fn build_message(is_union: bool) -> RuleMessage {
    if is_union {
        RuleMessage {
            id: "unionType".into(),
            description: "Replace this union type with a type alias.".into(),
            help: String::new(),
        }
    } else {
        RuleMessage {
            id: "intersectionType".into(),
            description: "Replace this intersection type with a type alias.".into(),
            help: String::new(),
        }
    }
}

fn node_text<'a>(ctx: &'a RuleContext<'_>, node: P<Node>) -> &'a str {
    let r = trim_node_range(ctx.source_file, node);
    &ctx.source_file.text()[r.pos as usize..r.end as usize]
}

fn is_null_type(t: P<Node>) -> bool {
    t.kind() == Kind::LiteralType && t.as_literal_type_node().literal.kind() == Kind::NullKeyword
}

fn is_nullable_type(node: P<Node>) -> bool {
    if node.kind() != Kind::UnionType {
        return false;
    }
    let mut count = 0usize;
    for &t in node.as_union_type_node().types().nodes() {
        let t = ast::skip_type_parentheses(t);
        if !is_null_type(t) && t.kind() != Kind::UndefinedKeyword {
            count += 1;
        }
    }
    count == 1
}

#[derive(Default)]
pub struct UseTypeAlias {
    usage: FxHashMap<String, Vec<P<Node>>>,
    usage_keys: Vec<String>,
}

impl Rule for UseTypeAlias {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(Kind::UnionType | Kind::IntersectionType | Kind::EndOfFile)
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::UnionType | Kind::IntersectionType) => {
                let mut ancestor = sonar::estree_parent(node);
                while let Some(anc) = ancestor {
                    if anc.kind() == Kind::TypeAliasDeclaration {
                        return;
                    }
                    ancestor = sonar::estree_parent(anc);
                }
                let types = if node.kind() == Kind::UnionType {
                    node.as_union_type_node().types().nodes()
                } else {
                    node.as_intersection_type_node().types().nodes()
                };
                if types.len() <= TYPE_THRESHOLD {
                    return;
                }
                if is_nullable_type(node) {
                    return;
                }
                let mut texts: Vec<&str> =
                    types.iter().map(|&t| node_text(ctx, ast::skip_type_parentheses(t))).collect();
                texts.sort_unstable();
                let key = texts.join("|");
                if let Some(occurrences) = self.usage.get_mut(&key) {
                    occurrences.push(node);
                } else {
                    self.usage_keys.push(key.clone());
                    self.usage.insert(key, vec![node]);
                }
            }
            Listener::Enter(Kind::EndOfFile) => {
                for key in &self.usage_keys {
                    let Some(nodes) = self.usage.get(key) else {
                        continue;
                    };
                    if nodes.len() > USAGE_THRESHOLD {
                        let first = nodes[0];
                        let rest = &nodes[1..];
                        let is_union = first.kind() == Kind::UnionType;
                        let secondary_locations: Vec<sonar::IssueLocation> = rest
                            .iter()
                            .map(|&occ| {
                                sonar::to_secondary_location(
                                    ctx.source_file,
                                    occ,
                                    "Following occurrence.",
                                )
                            })
                            .collect();
                        sonar::report_node(
                            ctx,
                            first,
                            build_message(is_union),
                            &secondary_locations,
                        );
                    }
                }
            }
            _ => {}
        }
    }
}
