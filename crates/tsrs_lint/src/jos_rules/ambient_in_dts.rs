//! Port of `J-Floor/tsgolint`'s `internal/rules/ambient_in_dts/ambient_in_dts.go`.
//!
//! `declare global` and `declare module "x"` change types in files that never import them.
//! Keeping them in `*.d.ts` files lets the convex lint task hash `src`'s `.d.ts` files and skip
//! the rest of `src`.

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MOVE_TO_DTS_MESSAGE: &str = "Move this ambient declaration to a .d.ts file: the convex lint task in turbo.json hashes src/**/*.d.ts and no other src file.";

#[derive(Default)]
pub struct AmbientInDts {
    skip: bool,
}

impl Rule for AmbientInDts {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        self.skip = context.source_file.file_name().ends_with(".d.ts");
    }

    fn listens_to(&self, listener: Listener) -> bool {
        !self.skip && listener == Listener::Enter(Kind::ModuleDeclaration)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if self.skip || listener != Listener::Enter(Kind::ModuleDeclaration) {
            return;
        }
        let name = node.as_module_declaration().name();
        if ast::is_global_scope_augmentation(node) || name.kind() == Kind::StringLiteral {
            context.report_node(
                node,
                RuleMessage {
                    id: "moveToDts".into(),
                    description: MOVE_TO_DTS_MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}
