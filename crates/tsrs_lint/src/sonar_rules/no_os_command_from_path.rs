//! Port of `SonarJS` rule `no-os-command-from-path` (S4036) from
//! `internal/rules/no_os_command_from_path`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const SENSITIVE_METHODS: &[&str] =
    &["exec", "execSync", "spawn", "spawnSync", "execFile", "execFileSync"];
const REQUIRED_PATH_PREFIXES: &[&str] = &["./", ".\\", "..", "..\\", "/", "\\", "C:\\"];

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "issue".into(),
        description:
            r#"Make sure the "PATH" variable only contains fixed, unwriteable directories."#.into(),
        help: String::new(),
    }
}

fn find_sensitive_argument(
    ctx: &mut RuleContext<'_>,
    function_args: &[P<Node>],
) -> Option<P<Node>> {
    let &first_arg = function_args.first()?;
    let path_arg = sonar::unparen(first_arg);
    let literal = sonar::get_value_of_expression(ctx, path_arg, &sonar::is_literal, false)?;
    if !sonar::is_string_literal(literal) {
        return None;
    }
    let value = literal.text();
    if REQUIRED_PATH_PREFIXES.iter().any(|prefix| value.starts_with(prefix)) {
        return None;
    }
    Some(path_arg)
}

#[derive(Default)]
pub struct NoOsCommandFromPath;

impl Rule for NoOsCommandFromPath {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let Some(fqn) = sonar::get_fully_qualified_name(ctx, node) else {
            return;
        };
        if let Some(method) = fqn.strip_prefix("child_process.")
            && SENSITIVE_METHODS.contains(&method)
            && let Some(sensitive_arg) = find_sensitive_argument(ctx, node.arguments())
        {
            ctx.report_node(sensitive_arg, build_message());
        }
    }
}
