//! Port of `J-Floor/tsgolint`'s `internal/rules/boundaries_no_unknown_files/boundaries_no_unknown_files.go`.
//!
//! Reports a file that matches no file category and belongs to no element. Ignored files are not
//! reported.

use tsrs_ast::Node;
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::boundaries_shared::{Matcher, Options};
use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

const RULE_NAME: &str = "boundaries-no-unknown-files";
const MESSAGE: &str =
    "File does not match any file pattern and does not belong to any known element";

pub struct BoundariesNoUnknownFiles {
    matcher: Matcher,
}

impl BoundariesNoUnknownFiles {
    pub fn new(options: &Value) -> Result<Self, String> {
        let opts = Options::parse(options, RULE_NAME)?;
        let matcher = Matcher::compile(opts).map_err(|err| format!("{RULE_NAME}: {err}"))?;
        Ok(Self { matcher })
    }
}

impl Rule for BoundariesNoUnknownFiles {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        let rel = self.matcher.rel_path(context.source_file.file_name());
        let entity = self.matcher.describe_file(&rel);
        if entity.file.is_ignored || !entity.file.is_unknown || !entity.element.is_unknown {
            return;
        }
        let end = u32::try_from(context.source_file.text().len()).unwrap_or(u32::MAX);
        context.report_range(
            Range { pos: 0, end },
            RuleMessage { id: MESSAGE.into(), description: MESSAGE.into(), help: String::new() },
        );
    }

    fn listens_to(&self, _listener: Listener) -> bool {
        false
    }

    fn visit(&mut self, _listener: Listener, _node: P<Node>, _context: &mut RuleContext<'_>) {}
}
