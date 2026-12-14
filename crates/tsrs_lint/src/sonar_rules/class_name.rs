//! Port of `SonarJS` rule `class-name` (S101) from `internal/rules/class_name`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const DEFAULT_FORMAT: &str = r"^\$?[A-Z][a-zA-Z0-9]*$";

fn build_rename_class_message(symbol_type: &str, symbol: &str, format: &str) -> RuleMessage {
    RuleMessage {
        id: "renameClass".into(),
        description: format!(
            r#"Rename {symbol_type} "{symbol}" to match the regular expression {format}."#
        ),
        help: String::new(),
    }
}

pub struct ClassName {
    format: String,
    compiled: Option<regress::Regex>,
}

impl ClassName {
    pub fn new(options: &Value) -> Self {
        let mut format = DEFAULT_FORMAT.to_owned();
        let obj = match options {
            Value::Array(items) => items.first().and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            }),
            Value::Object(map) => Some(map),
            _ => None,
        };
        if let Some(map) = obj
            && let Some(Value::String(f)) = map.get("format")
        {
            format.clone_from(f);
        }
        Self { format, compiled: None }
    }

    fn match_name(&mut self, name: &str) -> bool {
        let re = self.compiled.get_or_insert_with(|| {
            regress::Regex::new(&self.format)
                .unwrap_or_else(|err| panic!("class-name: invalid format {:?}: {err}", self.format))
        });
        re.find(name).is_some()
    }

    fn check_name(
        &mut self,
        ctx: &mut RuleContext<'_>,
        name_node: Option<P<Node>>,
        declaration_type: &str,
    ) {
        let Some(name_node) = name_node else {
            return;
        };
        let name = name_node.text();
        if !self.match_name(name) {
            ctx.report_node(
                name_node,
                build_rename_class_message(declaration_type, name, &self.format),
            );
        }
    }
}

impl Rule for ClassName {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::ClassDeclaration | Kind::InterfaceDeclaration))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::ClassDeclaration) => {
                self.check_name(ctx, node.name(), "class");
            }
            Listener::Enter(Kind::InterfaceDeclaration) => {
                self.check_name(ctx, node.name(), "interface");
            }
            _ => {}
        }
    }
}
