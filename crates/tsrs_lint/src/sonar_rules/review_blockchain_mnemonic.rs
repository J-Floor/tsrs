//! Port of `SonarJS` rule `review-blockchain-mnemonic` (S7639) from
//! `internal/rules/review_blockchain_mnemonic`.

use rustc_hash::FxHashMap;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const BLOCKCHAIN_MODULES: &[&str] = &["ethers", "viem/accounts", "tronweb"];
const MNEMONIC_FUNCTIONS: &[&str] = &["fromPhrase", "mnemonicToAccount", "fromMnemonic"];

fn build_review_blockchain_seed_phrase_message() -> RuleMessage {
    RuleMessage {
        id: "reviewBlockchainSeedPhrase".into(),
        description: "Revoke and change this seed phrase, as it is compromised.".into(),
        help: String::new(),
    }
}

fn is_mnemonic_function(callee: P<Node>) -> bool {
    MNEMONIC_FUNCTIONS.iter().any(|&fn_name| {
        sonar::is_member_with_property(callee, &[fn_name])
            || sonar::is_identifier(Some(callee), &[fn_name])
    })
}

#[derive(Default)]
pub struct ReviewBlockchainMnemonic {
    is_blockchain_module_imported: bool,
    hardcoded_variables: FxHashMap<String, P<Node>>,
}

impl ReviewBlockchainMnemonic {
    fn is_hardcoded_string(&self, expr: P<Node>) -> bool {
        match expr.kind() {
            Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral => true,
            Kind::Identifier => self.hardcoded_variables.contains_key(expr.text()),
            _ => false,
        }
    }

    fn get_report_node(&self, expr: P<Node>) -> P<Node> {
        // If it's an identifier that references a hardcoded string, report the original declaration.
        if expr.kind() == Kind::Identifier
            && let Some(&init_node) = self.hardcoded_variables.get(expr.text())
        {
            return init_node;
        }
        expr
    }
}

impl Rule for ReviewBlockchainMnemonic {
    fn initialize(&mut self, _ctx: &mut RuleContext<'_>) {
        self.is_blockchain_module_imported = false;
        self.hardcoded_variables.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::ImportDeclaration | Kind::VariableDeclaration | Kind::CallExpression
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::ImportDeclaration) => {
                let source = node.as_import_declaration().module_specifier;
                if source.kind() == Kind::StringLiteral
                    && BLOCKCHAIN_MODULES.contains(&source.text())
                {
                    self.is_blockchain_module_imported = true;
                }
            }
            Listener::Enter(Kind::VariableDeclaration) => {
                if self.is_blockchain_module_imported
                    && let Some(name) = node.name()
                    && name.kind() == Kind::Identifier
                    && let Some(init) = sonar::init(node)
                    && matches!(
                        init.kind(),
                        Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral
                    )
                {
                    self.hardcoded_variables.insert(name.text().to_owned(), init);
                }
            }
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                if sonar::is_require_module(node, BLOCKCHAIN_MODULES) {
                    self.is_blockchain_module_imported = true;
                    return;
                }
                let arguments = node.arguments();
                if self.is_blockchain_module_imported
                    && sonar::callee(node).is_some_and(is_mnemonic_function)
                    && let Some(&first_arg) = arguments.first()
                {
                    let first = sonar::unparen(first_arg);
                    if first.kind() != Kind::SpreadElement && self.is_hardcoded_string(first) {
                        ctx.report_node(
                            self.get_report_node(first),
                            build_review_blockchain_seed_phrase_message(),
                        );
                    }
                }
            }
            _ => {}
        }
    }
}
