//! Group reference extraction from replacement string literals,
//! ported from `internal/sonar/regex/group.go`.

use std::sync::LazyLock;

use tsrs_ast::Node;
use tsrs_core::P;

use crate::sonar_rules::shared as sonar;

/// A `$1` or `$<name>` reference in a replacement string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupReference {
    pub raw: String,
    pub value: String,
}

static GROUP_REFERENCE_REGEX: LazyLock<::regex::Regex> = LazyLock::new(|| {
    ::regex::Regex::new(r"\$(\d+)|\$<([a-zA-Z]\w*)>").expect("valid group reference regex")
});

/// Extracts `$1` and `$<name>` references from a string literal, in order.
pub fn extract_references(node: P<Node>) -> Vec<GroupReference> {
    let mut references = Vec::new();
    if sonar::is_string_literal(node) {
        let text = node.text();
        for caps in GROUP_REFERENCE_REGEX.captures_iter(text) {
            let raw = caps[0].to_owned();
            let value = caps
                .get(1)
                .or_else(|| caps.get(2))
                .map_or_else(String::new, |m| m.as_str().to_owned());
            references.push(GroupReference { raw, value });
        }
    }
    references
}
