//! Port of `SonarJS` rule `no-element-overwrite` (S4143) from
//! `internal/rules/no_element_overwrite`.

use rustc_hash::FxHashMap;
use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::equivalence::TokenCache;

const MESSAGE: &str =
    r#"Verify this is the index that was intended; "{{index}}" was already set on line {{line}}."#;

struct KeyWriteCollectionUsage {
    collection_node: P<Node>,
    index_or_key: String,
    node: P<Node>,
}

fn is_used(tokens: &mut TokenCache, value: P<Node>, expression: P<Node>) -> bool {
    let value_tokens: Vec<String> =
        tokens.tokens(value).iter().map(|t| t.value.clone()).collect();
    if value_tokens.is_empty() {
        return false;
    }
    let expression_tokens = tokens.tokens(expression);
    for (index, token) in expression_tokens.iter().enumerate() {
        if token.value == value_tokens[0] {
            let mut expr_idx = index;
            let mut val_idx = 0;
            while expr_idx < expression_tokens.len() && val_idx < value_tokens.len() {
                if expression_tokens[expr_idx].value != value_tokens[val_idx] {
                    break;
                }
                if val_idx == value_tokens.len() - 1 {
                    return true;
                }
                expr_idx += 1;
                val_idx += 1;
            }
        }
    }
    false
}

fn is_simple_assignment(node: P<Node>) -> bool {
    node.kind() == Kind::BinaryExpression
        && node.as_binary_expression().operator_token.kind() == Kind::EqualsToken
}

/// Returns the index/key string, or `None` when the node has no extractable key.
fn extract_index(node: P<Node>) -> Option<String> {
    if sonar::is_literal(node) {
        return match node.kind() {
            Kind::NumericLiteral => Some(jsnum::from_string(node.text()).string()),
            Kind::StringLiteral => Some(node.text().to_owned()),
            _ => None,
        };
    }
    if sonar::is_identifier(Some(node), &[]) {
        return Some(node.text().to_owned());
    }
    None
}

fn array_key_write_usage(
    tokens: &mut TokenCache,
    node: P<Node>,
) -> Option<KeyWriteCollectionUsage> {
    if is_simple_assignment(node) {
        let binary = node.as_binary_expression();
        let left = sonar::unparen(binary.left);
        if left.kind() == Kind::ElementAccessExpression {
            let right = sonar::unparen(binary.right());
            let collection_node = sonar::member_object(left)?;
            let index = extract_index(sonar::member_property(left)?)?;
            if !is_used(tokens, collection_node, right) {
                return Some(KeyWriteCollectionUsage {
                    collection_node,
                    index_or_key: index,
                    node,
                });
            }
        }
    }
    None
}

fn map_or_set_key_write_usage(node: P<Node>) -> Option<KeyWriteCollectionUsage> {
    // A call ending an optional chain is a ChainExpression in ESTree.
    if node.kind() == Kind::CallExpression
        && !sonar::has_chain_expression_parent(node)
        && node.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword)
        && let Some(property_access) = sonar::callee(node)
        && sonar::is_member_expression(property_access)
        // `(a?.b.set)(k, v)`: the ESTree callee is a ChainExpression, not a MemberExpression.
        && !sonar::has_chain_expression_parent(property_access)
        && let Some(property) = sonar::member_property(property_access)
        && sonar::is_identifier(Some(property), &[])
    {
        let method_name = property.text();
        let arguments = node.arguments();
        let add_method = method_name == "add" && arguments.len() == 1;
        let set_method = method_name == "set" && arguments.len() == 2;
        if add_method || set_method {
            let key = extract_index(sonar::unparen(arguments[0]))?;
            if !key.is_empty() {
                return Some(KeyWriteCollectionUsage {
                    collection_node: sonar::member_object(property_access)?,
                    index_or_key: key,
                    node,
                });
            }
        }
    }
    None
}

fn get_key_write_usage(
    tokens: &mut TokenCache,
    node: P<Node>,
) -> Option<KeyWriteCollectionUsage> {
    if node.kind() == Kind::ExpressionStatement
        && let Some(expr) = node.expression()
    {
        let expression = sonar::unparen(expr);
        if let Some(usage) = array_key_write_usage(tokens, expression) {
            return Some(usage);
        }
        return map_or_set_key_write_usage(expression);
    }
    None
}

fn check_statements(ctx: &mut RuleContext<'_>, tokens: &mut TokenCache, statements: &[P<Node>]) {
    let mut used_keys: FxHashMap<String, P<Node>> = FxHashMap::default();
    let mut collection: Option<P<Node>> = None;
    for &statement in statements {
        if let Some(key_write_usage) = get_key_write_usage(tokens, statement) {
            if let Some(prev_collection) = collection
                && !tokens.are_equivalent_default(
                    Some(key_write_usage.collection_node),
                    Some(prev_collection),
                )
            {
                used_keys.clear();
            }
            if let Some(&prev_node) = used_keys.get(&key_write_usage.index_or_key) {
                let secondary_locations = [sonar::to_secondary_location(
                    ctx.source_file,
                    prev_node,
                    "Original value",
                )];
                let (start_line, _) = sonar::get_line_and_column(
                    ctx.source_file,
                    trim_node_range(ctx.source_file, prev_node).pos,
                );
                let line_str = start_line.to_string();
                sonar::report_node(
                    ctx,
                    key_write_usage.node,
                    RuleMessage {
                        id: "verifyIntendedIndex".into(),
                        description: sonar::expand_message(
                            MESSAGE,
                            &[("index", &key_write_usage.index_or_key), ("line", &line_str)],
                        ),
                        help: String::new(),
                    },
                    &secondary_locations,
                );
            }
            collection = Some(key_write_usage.collection_node);
            used_keys.insert(key_write_usage.index_or_key, key_write_usage.node);
        } else {
            used_keys.clear();
        }
    }
}

#[derive(Default)]
pub struct NoElementOverwrite {
    tokens: Option<TokenCache>,
}

impl Rule for NoElementOverwrite {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        let mut tokens = TokenCache::new(ctx.source_file);
        let program_statements = sonar::get_program_statements(ctx.source_file);
        check_statements(ctx, &mut tokens, &program_statements);
        self.tokens = Some(tokens);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(Kind::CaseClause | Kind::DefaultClause | Kind::Block)
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let tokens = self.tokens.get_or_insert_with(|| TokenCache::new(ctx.source_file));
        match listener {
            Listener::Enter(Kind::CaseClause | Kind::DefaultClause) => {
                check_statements(ctx, tokens, node.statements());
            }
            Listener::Enter(Kind::Block) => {
                // The body of a class static block is an ESTree StaticBlock.
                if node.parent().is_some_and(|p| p.kind() == Kind::ClassStaticBlockDeclaration) {
                    return;
                }
                check_statements(ctx, tokens, node.as_block().statements.nodes());
            }
            _ => {}
        }
    }
}
