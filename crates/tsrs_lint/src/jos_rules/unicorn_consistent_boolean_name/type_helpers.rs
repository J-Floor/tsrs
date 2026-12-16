//! Port of `type_helpers.go` for `unicorn-consistent-boolean-name`.
//!
//! `JSDoc` half of `utils/type-helpers.js` and `utils/jsdoc-type.js`: the documented type of
//! an identifier (`jsdoc_declaration_annotation`), `has_jsdoc_type_reference`, and `JSDoc`
//! collection classification.

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, Node, Symbol};
use tsrs_core::P;

use super::Runner;
use super::checks::ExprKind;
use super::is_boolean::unwrap_type_script_expression;
use super::jsdoc::{
    JsAnnotation, JsMatch, has_native_type_assertion, tag_annotation, variable_owners,
};
use super::jsdoc_type::{JsTypeOptions, js_document_type};
use super::type_state::init_of;
use super::variables::DefKind;

const JSDOC_KIND_TARGETS: &[(ExprKind, &[&str])] = &[
    (
        ExprKind::Array,
        &[
            "Array",
            "ReadonlyArray",
            "Int8Array",
            "Uint8Array",
            "Uint8ClampedArray",
            "Int16Array",
            "Uint16Array",
            "Int32Array",
            "Uint32Array",
            "Float32Array",
            "Float64Array",
            "BigInt64Array",
            "BigUint64Array",
            "Float16Array",
        ],
    ),
    (ExprKind::Keyed, &["Map", "WeakMap", "URLSearchParams", "Headers", "FormData"]),
    (ExprKind::Set, &["Set"]),
    (ExprKind::WeakSet, &["WeakSet"]),
    (ExprKind::String, &["string"]),
    (ExprKind::Regexp, &["RegExp"]),
];

fn is_function_node_kind(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::FunctionDeclaration | Kind::FunctionExpression | Kind::ArrowFunction
    )
}

impl Runner<'_, '_> {
    /// Upstream `getJSDocumentTypeAnnotation` (`jsdoc-type.js`) for an identifier.
    /// A declaration reads its own tags; a reference follows its single definition.
    pub(super) fn jsdoc_declaration_annotation(
        &mut self,
        node: Option<P<Node>>,
    ) -> Option<JsAnnotation> {
        let node = node?;
        if node.kind() != Kind::Identifier {
            return None;
        }
        if let Some(parent) = node.parent() {
            if parent.kind() == Kind::VariableDeclaration && parent.name() == Some(node) {
                if parent.type_node().is_some() || has_native_type_assertion(init_of(parent)) {
                    return None;
                }
                let owners = variable_owners(parent);
                return tag_annotation(&self.documentation_tags(&owners), |tag| tag.name == "type");
            }
            if parent.kind() == Kind::Parameter && parent.name() == Some(node) {
                if parent.type_node().is_some() {
                    return None;
                }
                let annotation = self.parameter_annotation(parent)?;
                return annotation.typ.is_some().then_some(annotation);
            }
        }
        let variable = self.variable_of(node)?;
        if variable.defs.len() != 1 {
            return None;
        }
        let def_name = variable.defs[0].name?;
        if def_name == node {
            return None;
        }
        self.jsdoc_declaration_annotation(Some(def_name))
    }

    /// Upstream `hasJSDocumentTypeReference` (`type-helpers.js`).
    pub(super) fn has_jsdoc_type_reference(&mut self, node: Option<P<Node>>) -> bool {
        let mut visited = FxHashSet::default();
        self.has_jsdoc_type_reference_visited(node, &mut visited)
    }

    fn has_jsdoc_type_reference_visited(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let Some(node) = unwrap_type_script_expression(node) else {
            return false;
        };
        if node.kind() == Kind::Identifier {
            if self.jsdoc_declaration_annotation(Some(node)).is_some() {
                return true;
            }
            let Some(variable) = self.variable_of(node) else {
                return false;
            };
            if variable.defs.len() != 1 {
                return false;
            }
            let definition = variable.defs[0];
            let Some(decl_node) = definition.node else {
                return false;
            };
            if definition.kind != DefKind::Variable
                || decl_node.name() != definition.name
                || init_of(decl_node).is_none()
                || !visited.insert(variable.symbol)
            {
                return false;
            }
            return self.has_jsdoc_type_reference_visited(init_of(decl_node), visited);
        }
        if is_function_node_kind(node)
            || matches!(node.kind(), Kind::ClassDeclaration | Kind::ClassExpression)
        {
            return false;
        }
        let mut found = false;
        node.for_each_child(&mut |child| {
            if found || ast::is_type_node(child) {
                return false;
            }
            found = self.has_jsdoc_type_reference_visited(Some(child), visited);
            found
        });
        found
    }

    /// Classifies a documented identifier by its `JSDoc` type: the first collection kind whose
    /// names the documented type matches. Untyped or undocumented nodes return `ExprKind::None`.
    pub(super) fn jsdoc_kind_of(&mut self, node: P<Node>) -> ExprKind {
        let unwrapped = unwrap_type_script_expression(Some(node));
        let Some(annotation) = self.jsdoc_declaration_annotation(unwrapped) else {
            return ExprKind::None;
        };
        for &(kind, targets) in JSDOC_KIND_TARGETS {
            if js_document_type(&annotation, JsTypeOptions { targets, ..Default::default() })
                == JsMatch::Target
            {
                return kind;
            }
        }
        ExprKind::None
    }

    /// Reports whether a documented identifier's `JSDoc` type names one of `targets`.
    pub(super) fn jsdoc_matches(&mut self, node: P<Node>, targets: &[&str]) -> bool {
        let unwrapped = unwrap_type_script_expression(Some(node));
        let Some(annotation) = self.jsdoc_declaration_annotation(unwrapped) else {
            return false;
        };
        js_document_type(&annotation, JsTypeOptions { targets, ..Default::default() })
            == JsMatch::Target
    }
}
