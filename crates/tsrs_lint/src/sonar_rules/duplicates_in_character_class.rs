//! Port of `SonarJS` rule `duplicates-in-character-class` (S5869) from
//! `internal/rules/duplicates_in_character_class`.

use rustc_hash::FxHashSet;
use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::regex::{
    self, FlagsData, NodeId, RegExpVisitor, RegexAst, RegexNodeKind, RegexRuleContext,
    SimplifiedRegexCharacterClass,
};

pub struct DuplicatesInCharacterClass;

impl Rule for DuplicatesInCharacterClass {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor =
                DuplicatesVisitor { re_ctx: &mut re_ctx, flags: FlagsData::default() };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct DuplicatesVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
    flags: FlagsData,
}

impl RegExpVisitor for DuplicatesVisitor<'_, '_, '_> {
    fn on_regexp_literal_enter(&mut self, ast: &RegexAst, _id: NodeId) {
        self.flags = ast.flags_data();
    }

    fn on_character_class_enter(&mut self, ast: &RegexAst, id: NodeId) {
        let RegexNodeKind::CharacterClass { elements, .. } = ast.kind(id) else {
            return;
        };
        let mut duplicates: Vec<NodeId> = Vec::new();
        let mut seen: FxHashSet<NodeId> = FxHashSet::default();
        let mut add_duplicate = |n: NodeId| {
            if seen.insert(n) {
                duplicates.push(n);
            }
        };

        let mut character_class = SimplifiedRegexCharacterClass::new(self.flags, ast, None);
        for &element in elements {
            let single = SimplifiedRegexCharacterClass::new(self.flags, ast, Some(element));
            let intersections = single.find_intersections(&character_class);
            if !intersections.is_empty() {
                for inter in intersections {
                    add_duplicate(inter);
                }
                add_duplicate(element);
            }
            character_class.add(ast, element);
        }

        if let Some((&primary, secondaries)) = duplicates.split_first() {
            let mut secondary_locations = Vec::new();
            for &sec in secondaries {
                if let Some(loc) =
                    regex::get_regexp_location(self.re_ctx.node, ast, sec, self.re_ctx.ctx, [0, 0])
                {
                    secondary_locations
                        .push(sonar::to_secondary_location_range(loc, "Additional duplicate"));
                }
            }
            self.re_ctx.report_regexp_node(
                RuleMessage {
                    id: "message".into(),
                    description: "Remove duplicates in this character class.".into(),
                    help: String::new(),
                },
                primary,
                Some(self.re_ctx.node),
                [0, 0],
                &secondary_locations,
            );
        }
    }
}
