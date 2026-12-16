//! Port of `internal/sonar/equivalence/equivalence.go`.

use rustc_hash::FxHashMap;
use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::Range;
use crate::rule::trim_node_range;
use crate::sonar_rules::shared as sonar;

/// An `ESLint` `AST.Token`: its `ESTree` token type, its value, and its UTF-8 byte range (end exclusive).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub token_type: &'static str,
    pub value: String,
    pub start: usize,
    pub end: usize,
}

impl Token {
    #[expect(clippy::cast_possible_truncation, reason = "source file offsets fit in u32")]
    pub fn range(&self) -> Range {
        Range { pos: self.start as u32, end: self.end as u32 }
    }
}

/// Default token comparator: same token value.
pub fn same_token_value(first: &Token, second: &Token) -> bool {
    first.value == second.value
}

/// Compares two AST nodes for `ESTree` equivalence using token sequences.
pub fn are_equivalent<F>(
    file: P<SourceFile>,
    first: Option<P<Node>>,
    second: Option<P<Node>>,
    mut token_comparator: F,
) -> bool
where
    F: FnMut(&Token, &Token) -> bool,
{
    let first = sonar::unparen_opt(first);
    let second = sonar::unparen_opt(second);
    let (Some(first), Some(second)) = (first, second) else {
        return first == second;
    };
    estree_type(first) == estree_type(second)
        && compare_tokens(
            &get_tokens(file, first),
            &get_tokens(file, second),
            &mut token_comparator,
        )
}

/// Compares two AST nodes using the default `same_token_value` comparator.
pub fn are_equivalent_default(
    file: P<SourceFile>,
    first: Option<P<Node>>,
    second: Option<P<Node>>,
) -> bool {
    are_equivalent(file, first, second, same_token_value)
}

/// Compares two lists of AST nodes for pairwise equivalence.
pub fn are_equivalent_lists<F>(
    file: P<SourceFile>,
    first: &[P<Node>],
    second: &[P<Node>],
    mut token_comparator: F,
) -> bool
where
    F: FnMut(&Token, &Token) -> bool,
{
    if first.len() != second.len() {
        return false;
    }
    for (a, b) in first.iter().zip(second.iter()) {
        if !are_equivalent(file, Some(*a), Some(*b), &mut token_comparator) {
            return false;
        }
    }
    true
}

/// Compares two lists of AST nodes using `same_token_value`.
pub fn are_equivalent_lists_default(
    file: P<SourceFile>,
    first: &[P<Node>],
    second: &[P<Node>],
) -> bool {
    are_equivalent_lists(file, first, second, same_token_value)
}

fn compare_tokens<F>(first_tokens: &[Token], second_tokens: &[Token], cmp: &mut F) -> bool
where
    F: FnMut(&Token, &Token) -> bool,
{
    if first_tokens.len() != second_tokens.len() {
        return false;
    }
    for (a, b) in first_tokens.iter().zip(second_tokens.iter()) {
        if !cmp(a, b) {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct NodeType {
    kind: Kind,
    variant: u8,
}

fn estree_type(node: P<Node>) -> NodeType {
    if sonar::has_chain_expression_parent(node) {
        return NodeType { kind: node.kind(), variant: 3 };
    }
    match node.kind() {
        Kind::StringLiteral
        | Kind::NumericLiteral
        | Kind::BigIntLiteral
        | Kind::RegularExpressionLiteral
        | Kind::TrueKeyword
        | Kind::FalseKeyword
        | Kind::NullKeyword => NodeType { kind: Kind::StringLiteral, variant: 0 },
        Kind::VariableStatement => NodeType { kind: Kind::VariableDeclarationList, variant: 0 },
        Kind::NoSubstitutionTemplateLiteral => {
            NodeType { kind: Kind::TemplateExpression, variant: 0 }
        }
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor => {
            if node.parent().is_some_and(|p| p.kind() == Kind::ObjectLiteralExpression) {
                NodeType { kind: node.kind(), variant: 1 }
            } else {
                NodeType { kind: node.kind(), variant: 0 }
            }
        }
        Kind::ObjectLiteralExpression | Kind::ArrayLiteralExpression => {
            if sonar::is_destructuring_pattern(node) {
                NodeType { kind: node.kind(), variant: 2 }
            } else {
                NodeType { kind: node.kind(), variant: 0 }
            }
        }
        kind => NodeType { kind, variant: 0 },
    }
}

/// `ESLint` `sourceCode.getTokens(node)` approximation matching `@typescript-eslint/typescript-estree`.
#[expect(clippy::cast_possible_truncation, reason = "source file byte offsets fit in u32")]
pub fn get_tokens(file: P<SourceFile>, node: P<Node>) -> Vec<Token> {
    let node = sonar::unparen(node);
    let (mut start, end) = node_range(file, node);
    let text = file.text();
    let specials = collect_specials(file, node);

    let mut tokens = Vec::new();
    let mut s = tsrs_scanner::get_scanner_for_source_file(file, start as u32);
    let mut next = 0usize;

    loop {
        let token_start = if s.token() == Kind::EndOfFile { end } else { s.token_start() as usize };
        while next < specials.len() && specials[next].start < start {
            next += 1;
        }
        if next < specials.len()
            && specials[next].start < end
            && specials[next].start <= token_start
        {
            let span = specials[next];
            tokens.push(Token {
                token_type: span.token_type,
                value: text[span.start..span.end].to_owned(),
                start: span.start,
                end: span.end,
            });
            start = span.end;
            next += 1;
            s.reset_pos(span.end as u32);
            s.scan();
            continue;
        }
        if s.token() == Kind::EndOfFile || token_start >= end {
            break;
        }
        if s.token() == Kind::LessThanLessThanToken {
            tokens.push(Token {
                token_type: "Punctuator",
                value: "<".to_owned(),
                start: token_start,
                end: token_start + 1,
            });
            start = token_start + 1;
            s.reset_pos(start as u32);
            s.scan();
            continue;
        }
        if s.token() == Kind::LessThanSlashToken {
            tokens.push(Token {
                token_type: "Punctuator",
                value: "<".to_owned(),
                start: token_start,
                end: token_start + 1,
            });
            tokens.push(Token {
                token_type: "Punctuator",
                value: "/".to_owned(),
                start: token_start + 1,
                end: token_start + 2,
            });
            start = token_start + 2;
            s.scan();
            continue;
        }
        let tok_end = s.token_end() as usize;
        let raw_val = &text[token_start..tok_end];
        let value = if s.token() == Kind::PrivateIdentifier {
            raw_val.strip_prefix('#').unwrap_or(raw_val).to_owned()
        } else {
            raw_val.to_owned()
        };
        tokens.push(Token {
            token_type: token_type(s.token()),
            value,
            start: token_start,
            end: tok_end,
        });
        start = tok_end;
        s.scan();
    }

    tokens
}

fn node_range(file: P<SourceFile>, node: P<Node>) -> (usize, usize) {
    if node.kind() == Kind::JsxText {
        let pos = node.pos().expect_source("parsed jsx text") as usize;
        let end = node.end().expect_source("parsed jsx text") as usize;
        return (pos, end);
    }
    let r = trim_node_range(file, node);
    (r.pos as usize, r.end as usize)
}

fn token_type(kind: Kind) -> &'static str {
    match kind {
        Kind::Identifier => "Identifier",
        Kind::PrivateIdentifier => "PrivateIdentifier",
        Kind::StringLiteral => "String",
        Kind::NumericLiteral | Kind::BigIntLiteral => "Numeric",
        Kind::TrueKeyword | Kind::FalseKeyword => "Boolean",
        Kind::NullKeyword => "Null",
        Kind::RegularExpressionLiteral => "RegularExpression",
        Kind::NoSubstitutionTemplateLiteral
        | Kind::TemplateHead
        | Kind::TemplateMiddle
        | Kind::TemplateTail => "Template",
        k if (Kind::FIRST_RESERVED_WORD..=Kind::LAST_FUTURE_RESERVED_WORD).contains(&k) => {
            "Keyword"
        }
        k if (Kind::FIRST_KEYWORD..=Kind::LAST_KEYWORD).contains(&k) => "Identifier",
        _ => "Punctuator",
    }
}

#[derive(Clone, Copy)]
struct Special {
    start: usize,
    end: usize,
    token_type: &'static str,
}

fn collect_specials(file: P<SourceFile>, node: P<Node>) -> Vec<Special> {
    let mut specials = Vec::new();
    collect_specials_visit(file, node, &mut specials);
    specials.sort_by_key(|sp| sp.start);
    specials
}

fn collect_specials_visit(file: P<SourceFile>, n: P<Node>, specials: &mut Vec<Special>) {
    let mut add = |target: P<Node>, tt: &'static str| {
        let (start, end) = node_range(file, target);
        specials.push(Special { start, end, token_type: tt });
    };

    match n.kind() {
        Kind::RegularExpressionLiteral
        | Kind::NoSubstitutionTemplateLiteral
        | Kind::TemplateHead
        | Kind::TemplateMiddle
        | Kind::TemplateTail => {
            add(n, token_type(n.kind()));
        }
        Kind::JsxText => {
            add(n, "JSXText");
        }
        Kind::BinaryExpression => {
            let operator = n.as_binary_expression().operator_token;
            if matches!(
                operator.kind(),
                Kind::LessThanLessThanToken
                    | Kind::GreaterThanGreaterThanToken
                    | Kind::GreaterThanGreaterThanGreaterThanToken
                    | Kind::GreaterThanEqualsToken
                    | Kind::GreaterThanGreaterThanEqualsToken
                    | Kind::GreaterThanGreaterThanGreaterThanEqualsToken
            ) {
                add(operator, "Punctuator");
            }
        }
        Kind::Identifier => {
            if is_jsx_name(n) {
                add(n, "JSXIdentifier");
            } else if n.parent().is_some_and(|p| p.kind() == Kind::JsxNamespacedName) {
                add(n, "Identifier");
            } else {
                let kind = tsrs_scanner::get_identifier_token(n.text());
                if (Kind::FIRST_RESERVED_WORD..=Kind::LAST_FUTURE_RESERVED_WORD).contains(&kind) {
                    add(n, "Identifier");
                }
            }
        }
        Kind::StringLiteral => {
            if let Some(parent) = n.parent()
                && parent.kind() == Kind::JsxAttribute
                && parent.as_jsx_attribute().initializer == Some(n)
            {
                add(n, "JSXText");
            }
        }
        Kind::Parameter => {
            if let Some(name) = n.name()
                && name.kind() == Kind::ThisKeyword
            {
                add(name, "Identifier");
            }
        }
        _ => {}
    }

    n.for_each_child(&mut |child| {
        collect_specials_visit(file, child, specials);
        false
    });
}

fn is_jsx_name(identifier: P<Node>) -> bool {
    if let Some(parent) = identifier.parent()
        && parent.kind() == Kind::PropertyAccessExpression
    {
        let mut ancestor = Some(parent);
        while let Some(anc) = ancestor {
            if matches!(
                anc.kind(),
                Kind::JsxElement | Kind::JsxSelfClosingElement | Kind::JsxFragment
            ) {
                return true;
            }
            ancestor = anc.parent();
        }
    }
    let mut top = identifier;
    while let Some(parent) = top.parent() {
        if parent.kind() == Kind::PropertyAccessExpression {
            top = parent;
        } else {
            break;
        }
    }
    let Some(parent) = top.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::JsxOpeningElement | Kind::JsxSelfClosingElement | Kind::JsxClosingElement => {
            parent.tag_name() == top
        }
        Kind::JsxAttribute => top == identifier && parent.name() == Some(identifier),
        _ => false,
    }
}

/// Memoizes `get_tokens` per node for rules that compare many nodes pairwise.
pub struct TokenCache {
    file: P<SourceFile>,
    tokens: FxHashMap<P<Node>, Vec<Token>>,
}

impl TokenCache {
    pub fn new(file: P<SourceFile>) -> Self {
        Self { file, tokens: FxHashMap::default() }
    }

    pub fn tokens(&mut self, node: P<Node>) -> &[Token] {
        let node = sonar::unparen(node);
        let file = self.file;
        self.tokens.entry(node).or_insert_with(|| get_tokens(file, node))
    }

    pub fn are_equivalent<F>(
        &mut self,
        first: Option<P<Node>>,
        second: Option<P<Node>>,
        mut token_comparator: F,
    ) -> bool
    where
        F: FnMut(&Token, &Token) -> bool,
    {
        let first = sonar::unparen_opt(first);
        let second = sonar::unparen_opt(second);
        let (Some(first), Some(second)) = (first, second) else {
            return first == second;
        };
        if estree_type(first) != estree_type(second) {
            return false;
        }
        let file = self.file;
        self.tokens.entry(first).or_insert_with(|| get_tokens(file, first));
        self.tokens.entry(second).or_insert_with(|| get_tokens(file, second));
        let first_tokens = &self.tokens[&first];
        let second_tokens = &self.tokens[&second];
        compare_tokens(first_tokens, second_tokens, &mut token_comparator)
    }

    pub fn are_equivalent_default(
        &mut self,
        first: Option<P<Node>>,
        second: Option<P<Node>>,
    ) -> bool {
        self.are_equivalent(first, second, same_token_value)
    }

    pub fn are_equivalent_lists<F>(
        &mut self,
        first: &[P<Node>],
        second: &[P<Node>],
        mut token_comparator: F,
    ) -> bool
    where
        F: FnMut(&Token, &Token) -> bool,
    {
        if first.len() != second.len() {
            return false;
        }
        for (a, b) in first.iter().zip(second.iter()) {
            if !self.are_equivalent(Some(*a), Some(*b), &mut token_comparator) {
                return false;
            }
        }
        true
    }

    pub fn are_equivalent_lists_default(&mut self, first: &[P<Node>], second: &[P<Node>]) -> bool {
        self.are_equivalent_lists(first, second, same_token_value)
    }

    /// 1-based line number of a byte offset.
    pub fn line(&self, offset: usize) -> usize {
        line_of(self.file, offset)
    }
}

/// 1-based `ESLint` `loc.line` of a byte offset.
pub fn line_of(file: P<SourceFile>, offset: usize) -> usize {
    let line_starts = tsrs_scanner::get_ecma_line_starts(&*file);
    line_starts.partition_point(|&start| (start as usize) <= offset)
}
