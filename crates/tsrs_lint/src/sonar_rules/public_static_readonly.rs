//! Port of `SonarJS` rule `public-static-readonly` (S1444) from
//! `internal/rules/public_static_readonly`.

use tsrs_ast::{Kind, ModifierFlags, Node};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: "Make this public static property readonly.".into(),
        help: String::new(),
    }
}

fn build_fix_message() -> RuleMessage {
    RuleMessage {
        id: "fix".into(),
        description: r#"Add "readonly" keyword"#.into(),
        help: String::new(),
    }
}

fn is_ts_file_name(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ts") || ext.eq_ignore_ascii_case("tsx"))
}

#[derive(Default)]
pub struct PublicStaticReadonly {
    enabled: bool,
}

impl Rule for PublicStaticReadonly {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        self.enabled = is_ts_file_name(context.source_file.file_name());
    }

    fn listens_to(&self, listener: Listener) -> bool {
        self.enabled && matches!(listener, Listener::Enter(Kind::PropertyDeclaration))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let flags = node.modifier_flags();
        if flags.intersects(
            ModifierFlags::Readonly
                | ModifierFlags::Accessor
                | ModifierFlags::Private
                | ModifierFlags::Protected,
        ) || !flags.intersects(ModifierFlags::Static)
        {
            return;
        }
        let Some(mut key) = node.name() else {
            return;
        };
        if key.kind() == Kind::ComputedPropertyName {
            key = sonar::unparen(key.as_computed_property_name().expression);
        }
        let file = ctx.source_file;
        ctx.report_node_with_suggestions(key, build_message(), || {
            let mut fixes = Vec::new();
            let mut start = node.pos().expect_source("property pos");
            if let Some(modifiers) = node.modifiers() {
                for &m in modifiers.nodes() {
                    if m.kind() != Kind::Decorator {
                        start = m.pos().expect_source("modifier pos");
                        break;
                    }
                }
            }
            let node_end = node.end().expect_source("property end");
            let mut s = tsrs_scanner::get_scanner_for_source_file(file, start);
            while s.token() != Kind::EndOfFile && s.token_start() < node_end {
                let tok_start = s.token_start() as usize;
                let tok_end = s.token_end() as usize;
                if &file.text()[tok_start..tok_end] == "static" {
                    let end = s.token_end();
                    fixes.push(Fix {
                        range: Range { pos: end, end },
                        text: " readonly".to_owned(),
                    });
                    break;
                }
                s.scan();
            }
            vec![Suggestion { message: build_fix_message(), fixes }]
        });
    }
}
