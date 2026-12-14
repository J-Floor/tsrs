//! Port of `SonarJS` rule `redundant-type-aliases` (S6564) from `internal/rules/redundant_type_aliases`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn is_common_node_type(type_annotation: P<Node>) -> bool {
    if type_annotation.kind() == Kind::LiteralType {
        return type_annotation.as_literal_type_node().literal.kind() == Kind::NullKeyword;
    }
    matches!(
        type_annotation.kind(),
        Kind::AnyKeyword
            | Kind::BigIntKeyword
            | Kind::BooleanKeyword
            | Kind::NeverKeyword
            | Kind::NumberKeyword
            | Kind::StringKeyword
            | Kind::SymbolKeyword
            | Kind::UndefinedKeyword
            | Kind::UnknownKeyword
            | Kind::VoidKeyword
    )
}

fn build_message(type_text: &str) -> RuleMessage {
    RuleMessage {
        id: "redundantTypeAlias".into(),
        description: format!(
            r#"Remove this redundant type alias and replace its occurrences with "{type_text}"."#
        ),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct RedundantTypeAliases;

impl Rule for RedundantTypeAliases {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::TypeAliasDeclaration))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let decl = node.as_type_alias_declaration();
        let Some(raw_type) = decl.type_() else {
            return;
        };
        let type_annotation = tsrs_ast::skip_type_parentheses(raw_type);
        if is_common_node_type(type_annotation) || sonar::is_type_alias(ctx, type_annotation) {
            let r = trim_node_range(ctx.source_file, type_annotation);
            let tpe = ctx.source_file.text()[r.pos as usize..r.end as usize].to_owned();
            ctx.report_node(decl.name(), build_message(&tpe));
        }
    }
}
