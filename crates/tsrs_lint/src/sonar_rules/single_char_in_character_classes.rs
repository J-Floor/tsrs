//! Port of `SonarJS` rule `single-char-in-character-classes` (S6397) from
//! `internal/rules/single_char_in_character_classes`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, NodeId, RegExpVisitor, RegexAst, RegexNodeKind, RegexRuleContext,
};

const EXCEPTION_META_CHARACTERS: &str = r"[{(.?+*$^\\";

pub struct SingleCharInCharacterClasses;

impl Rule for SingleCharInCharacterClasses {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = SingleCharVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct SingleCharVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl RegExpVisitor for SingleCharVisitor<'_, '_, '_> {
    fn on_character_class_enter(&mut self, ast: &RegexAst, id: NodeId) {
        let RegexNodeKind::CharacterClass { negate, elements, .. } = ast.kind(id) else {
            return;
        };
        if !negate && has_single_forbidden_character(ast, elements) {
            self.re_ctx.report_regexp_node(
                RuleMessage {
                    id: "issue".into(),
                    description: "Replace this character class by the character itself.".into(),
                    help: String::new(),
                },
                id,
                None,
                [0, 0],
                &[],
            );
        }
    }
}

fn has_single_forbidden_character(ast: &RegexAst, elems: &[NodeId]) -> bool {
    if elems.len() != 1 {
        return false;
    }
    match ast.kind(elems[0]) {
        RegexNodeKind::Character { .. } | RegexNodeKind::CharacterSet { .. } => {
            !EXCEPTION_META_CHARACTERS.contains(ast.raw(elems[0]))
        }
        _ => false,
    }
}
