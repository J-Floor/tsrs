//! Port of `SonarJS` rule `concise-regex` (S6353) from `internal/rules/concise_regex`.

use std::sync::LazyLock;

use tsrs_ast::Node;
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, CharacterSetKind, FlagsData, NodeId, RegExpVisitor, RegexAst, RegexNodeKind,
    RegexRuleContext,
};

static RE_ZERO_ONE: LazyLock<::regex::Regex> =
    LazyLock::new(|| ::regex::Regex::new(r"\{0,1\}\??$").expect("valid regex"));
static RE_ZERO_ZERO: LazyLock<::regex::Regex> =
    LazyLock::new(|| ::regex::Regex::new(r"\{0,0\}\??$").expect("valid regex"));
static RE_ZERO: LazyLock<::regex::Regex> =
    LazyLock::new(|| ::regex::Regex::new(r"\{0\}\??$").expect("valid regex"));
static RE_ONE_ONE: LazyLock<::regex::Regex> =
    LazyLock::new(|| ::regex::Regex::new(r"\{1,1\}\??$").expect("valid regex"));
static RE_ONE: LazyLock<::regex::Regex> =
    LazyLock::new(|| ::regex::Regex::new(r"\{1\}\??$").expect("valid regex"));
static RE_ZERO_OPEN: LazyLock<::regex::Regex> =
    LazyLock::new(|| ::regex::Regex::new(r"\{0,\}\??$").expect("valid regex"));
static RE_ONE_OPEN: LazyLock<::regex::Regex> =
    LazyLock::new(|| ::regex::Regex::new(r"\{1,\}\??$").expect("valid regex"));
static RE_SAME_BOUNDS: LazyLock<::regex::Regex> =
    LazyLock::new(|| ::regex::Regex::new(r"\{(\d+),(\d+)\}\??$").expect("valid regex"));

pub struct ConciseRegex;

impl Rule for ConciseRegex {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = ConciseRegexVisitor { re_ctx: &mut re_ctx, flags: None };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct ConciseRegexVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
    flags: Option<FlagsData>,
}

impl ConciseRegexVisitor<'_, '_, '_> {
    fn report(&mut self, node: NodeId, message: String) {
        self.re_ctx.report_regexp_node(
            RuleMessage { id: "message".into(), description: message, help: String::new() },
            node,
            None,
            [0, 0],
            &[],
        );
    }

    fn check_bulky_any_character_class(&mut self, ast: &RegexAst, id: NodeId) {
        let RegexNodeKind::CharacterClass { negate, elements, .. } = ast.kind(id) else {
            return;
        };
        if *negate || elements.len() != 2 {
            return;
        }
        let mut has_lower_w = false;
        let mut has_upper_w = false;
        let mut has_lower_d = false;
        let mut has_upper_d = false;
        let mut has_lower_s = false;
        let mut has_upper_s = false;
        for &el in elements {
            if let RegexNodeKind::CharacterSet { kind, negate: cs_neg, .. } = ast.kind(el) {
                match kind {
                    CharacterSetKind::Word => {
                        if *cs_neg {
                            has_upper_w = true;
                        } else {
                            has_lower_w = true;
                        }
                    }
                    CharacterSetKind::Digit => {
                        if *cs_neg {
                            has_upper_d = true;
                        } else {
                            has_lower_d = true;
                        }
                    }
                    CharacterSetKind::Space => {
                        if *cs_neg {
                            has_upper_s = true;
                        } else {
                            has_lower_s = true;
                        }
                    }
                    CharacterSetKind::Any | CharacterSetKind::Property => {}
                }
            }
        }
        let is_bulky = (has_lower_w && has_upper_w)
            || (has_lower_d && has_upper_d)
            || (has_lower_s && has_upper_s && self.flags.is_some_and(|f| f.dot_all));
        if is_bulky {
            self.report(
                id,
                format!("Use concise character class syntax '.' instead of '{}'.", ast.raw(id)),
            );
        }
    }

    fn check_bulky_numeric_character_class(&mut self, ast: &RegexAst, id: NodeId) {
        let RegexNodeKind::CharacterClass { negate, elements, .. } = ast.kind(id) else {
            return;
        };
        if elements.len() == 1 && is_range(ast, elements[0], "0-9") {
            let expected = if *negate { r"\D" } else { r"\d" };
            let actual = ast.raw(id);
            self.report(
                id,
                format!("Use concise character class syntax '{expected}' instead of '{actual}'."),
            );
        }
    }

    fn check_bulky_alphanumeric_character_class(&mut self, ast: &RegexAst, id: NodeId) {
        let RegexNodeKind::CharacterClass { negate, elements, .. } = ast.kind(id) else {
            return;
        };
        if elements.len() != 4 {
            return;
        }
        let (mut has_digit, mut has_lower, mut has_upper, mut has_underscore) =
            (false, false, false, false);
        for &el in elements {
            has_digit = has_digit || is_range(ast, el, "0-9");
            has_lower = has_lower || is_range(ast, el, "a-z");
            has_upper = has_upper || is_range(ast, el, "A-Z");
            if matches!(ast.kind(el), RegexNodeKind::Character { .. }) && ast.raw(el) == "_" {
                has_underscore = true;
            }
        }
        if has_digit && has_lower && has_upper && has_underscore {
            let expected = if *negate { r"\W" } else { r"\w" };
            let actual = ast.raw(id);
            self.report(
                id,
                format!("Use concise character class syntax '{expected}' instead of '{actual}'."),
            );
        }
    }

    fn check_bulky_quantifier(&mut self, ast: &RegexAst, id: NodeId) {
        let RegexNodeKind::Quantifier { min, element, .. } = *ast.kind(id) else {
            return;
        };
        let raw = ast.raw(id);
        let mut message = String::new();
        let mut bulky: Option<(String, String)> = None;

        if RE_ZERO_ONE.is_match(raw) {
            bulky = Some(("?".to_owned(), "{0,1}".to_owned()));
        } else if RE_ZERO_ZERO.is_match(raw) {
            message = format!("Remove redundant {}{{0,0}}.", ast.raw(element));
        } else if RE_ZERO.is_match(raw) {
            message = format!("Remove redundant {}{{0}}.", ast.raw(element));
        } else if RE_ONE_ONE.is_match(raw) {
            "Remove redundant quantifier {1,1}.".clone_into(&mut message);
        } else if RE_ONE.is_match(raw) {
            "Remove redundant quantifier {1}.".clone_into(&mut message);
        } else if RE_ZERO_OPEN.is_match(raw) {
            bulky = Some(("*".to_owned(), "{0,}".to_owned()));
        } else if RE_ONE_OPEN.is_match(raw) {
            bulky = Some(("+".to_owned(), "{1,}".to_owned()));
        } else if let Some(caps) = RE_SAME_BOUNDS.captures(raw)
            && caps.get(1).map(|m| m.as_str()) == caps.get(2).map(|m| m.as_str())
        {
            let min_s = jsnum::Number(min).string();
            bulky = Some((format!("{{{min_s}}}"), format!("{{{min_s},{min_s}}}")));
        }

        if let Some((concise, verbose)) = bulky {
            message = format!("Use concise quantifier syntax '{concise}' instead of '{verbose}'.");
        }
        if !message.is_empty() {
            self.report(id, message);
        }
    }
}

impl RegExpVisitor for ConciseRegexVisitor<'_, '_, '_> {
    fn on_regexp_literal_enter(&mut self, ast: &RegexAst, _id: NodeId) {
        self.flags = Some(ast.flags_data());
    }

    fn on_character_class_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_bulky_any_character_class(ast, id);
        self.check_bulky_numeric_character_class(ast, id);
        self.check_bulky_alphanumeric_character_class(ast, id);
    }

    fn on_quantifier_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_bulky_quantifier(ast, id);
    }
}

fn is_range(ast: &RegexAst, element: NodeId, raw: &str) -> bool {
    matches!(ast.kind(element), RegexNodeKind::CharacterClassRange { .. })
        && ast.raw(element) == raw
}
