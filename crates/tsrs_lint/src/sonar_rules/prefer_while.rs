//! Port of `SonarJS` rule `prefer-while` (S1264) from `internal/rules/prefer_while`.

use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_replace_for_with_while_loop_message() -> RuleMessage {
    RuleMessage {
        id: "replaceForWithWhileLoop".into(),
        description: r#"Replace this "for" loop with a "while" loop."#.into(),
        help: String::new(),
    }
}

fn get_token_before_body(file: P<SourceFile>, for_loop: P<Node>) -> Option<Range> {
    let stmt = for_loop.as_for_statement();
    let condition = stmt.condition?;
    let body_start = trim_node_range(file, stmt.statement()).pos;
    let mut s = tsrs_scanner::get_scanner_for_source_file(
        file,
        condition.end().expect_source("condition end"),
    );
    let mut last = None;
    while s.token() != Kind::EndOfFile && s.token_start() < body_start {
        last = Some(Range { pos: s.token_start(), end: s.token_end() });
        s.scan();
    }
    last
}

fn get_fix(file: P<SourceFile>, for_loop: P<Node>) -> Vec<Fix> {
    let for_loop_range = trim_node_range(file, for_loop);
    let Some(closing_paren) = get_token_before_body(file, for_loop) else {
        return Vec::new();
    };
    let Some(condition) = for_loop.as_for_statement().condition else {
        return Vec::new();
    };
    let condition_range = trim_node_range(file, sonar::unparen(condition));
    let condition_text =
        &file.text()[condition_range.pos as usize..condition_range.end as usize];
    vec![Fix {
        range: Range { pos: for_loop_range.pos, end: closing_paren.end },
        text: format!("while ({condition_text})"),
    }]
}

#[derive(Default)]
pub struct PreferWhile;

impl Rule for PreferWhile {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::ForStatement))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let stmt = node.as_for_statement();
        if stmt.initializer.is_none() && stmt.incrementor.is_none() && stmt.condition.is_some() {
            let file = ctx.source_file;
            let for_range = trim_node_range(file, node);
            let for_keyword = Range { pos: for_range.pos, end: for_range.pos + 3 };
            sonar::report_range_with_fixes(
                ctx,
                for_keyword,
                build_replace_for_with_while_loop_message(),
                &[],
                || get_fix(file, node),
            );
        }
    }
}
