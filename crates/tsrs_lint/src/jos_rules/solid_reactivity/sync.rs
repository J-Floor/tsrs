//! Sync callbacks, the regular expressions of the upstream rule, and the
//! parenthesis lookup of `ESLint`'s function head location.
//!
//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_reactivity/sync.go`.

use std::sync::LazyLock;

use regex::Regex;
use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_checker::Checker;
use tsrs_core::P;

use super::ReactivityState;
use super::esview::{es_parent, es_type, is_async_function, is_function_node};
use super::tracking::{
    call_arguments, callee_of, is_plain_property_access, object_of, property_name,
};
use crate::jos_rules::shared::solid_shared;

pub(super) static INITIAL_PREFIX_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:initial|default|static[A-Z])").expect("valid regex"));
pub(super) static LOWER_CASE_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z]").expect("valid regex"));
pub(super) static USE_OR_CREATE_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:use|create)[A-Z]").expect("valid regex"));
pub(super) static SYNC_ARRAY_METHODS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:forEach|map|flatMap|reduce|reduceRight|find|findIndex|filter|every|some)$")
        .expect("valid regex")
});
pub(super) static ON_KEY_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^on[a-z]+$").expect("valid regex"));

/// An `ESTree` statement type, which ends a stale-capture walk.
pub(super) fn statement_suffix(typ: &str) -> bool {
    typ.ends_with("Statement")
}

impl ReactivityState {
    /// Marks the functions a call runs synchronously: they keep the enclosing
    /// scope, so their reads count as the enclosing function's.
    pub(super) fn check_for_sync_callbacks(&mut self, node: P<Node>, checker: &mut Checker) {
        let args = call_arguments(node);
        let callee = callee_of(node);
        if args.len() == 1 && is_function_node(args[0]) && !is_async_function(args[0]) {
            if callee.kind() == Kind::Identifier
                && self.idx.match_import(callee, &["batch", "produce", "flush"], callee.text())
            {
                // These Solid APIs take callbacks that run in the current scope.
                self.sync_callbacks.insert(args[0]);
            } else if is_plain_property_access(callee)
                && object_of(callee).kind() != Kind::ObjectLiteralExpression
                && SYNC_ARRAY_METHODS.is_match(property_name(callee))
            {
                // Common array methods, or likely array methods, take synchronous callbacks.
                self.sync_callbacks.insert(args[0]);
            }
        }
        // Array.from(iterable, mapFn) calls mapFn synchronously (#250).
        if is_plain_property_access(callee)
            && object_of(callee).kind() == Kind::Identifier
            && object_of(callee).text() == "Array"
            && property_name(callee) == "from"
            && args.len() > 1
            && is_function_node(args[1])
            && !is_async_function(args[1])
        {
            self.sync_callbacks.insert(args[1]);
        }
        if callee.kind() == Kind::Identifier {
            let parent = es_parent(node);
            if self.idx.match_import(
                callee,
                &["createSignal", "createStore", "createOptimistic", "createOptimisticStore"],
                callee.text(),
            ) && es_type(parent) == "VariableDeclarator"
                && let Some(parent) = parent
            {
                // Allow reactive reads in a state setter when the scope is tracked:
                // const [state, setState] = createStore(...); setState(() => ({ ...state.x }));
                if let Some(setter) = self.idx.nth_destructured_variable(checker, parent.name(), 1)
                {
                    for &ref_ in self.idx.refs_of(setter) {
                        if ref_.read
                            && let Some(ref_parent) = es_parent(ref_.identifier)
                            && es_type(Some(ref_parent)) == "CallExpression"
                        {
                            for arg in call_arguments(ref_parent) {
                                if is_function_node(arg) && !is_async_function(arg) {
                                    self.sync_callbacks.insert(arg);
                                }
                            }
                        }
                    }
                }
            } else if self.idx.match_import(
                callee,
                &["mapArray", "indexArray", "repeat"],
                callee.text(),
            ) && args.len() > 1
                && is_function_node(args[1])
            {
                self.sync_callbacks.insert(args[1]);
            }
        }
        // IIFEs
        if is_function_node(callee) {
            self.sync_callbacks.insert(callee);
        }
    }
}

/// `ESLint`'s `getOpeningParenOfParams`: the position of the `(` that opens a
/// function's parameters, after its type parameters or name.
pub(super) fn open_paren_of_params(file: P<SourceFile>, fn_node: P<Node>) -> u32 {
    let mut from = solid_shared::range(file, fn_node).pos;
    let tp = fn_node.type_parameters();
    if let Some(&last_tp) = tp.last() {
        from = last_tp.end().expect_source("lint nodes are parsed source nodes");
    } else if let Some(name) = fn_node.name() {
        from = name.end().expect_source("lint nodes are parsed source nodes");
    }
    let bytes = file.text().as_bytes();
    for (i, &b) in bytes.iter().enumerate().skip(from as usize) {
        if b == b'(' {
            return i as u32;
        }
    }
    from
}
