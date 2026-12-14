//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_shared/`.
//!
//! Shared helpers for the `solid-*` rules ported from `eslint-plugin-solid`.

use std::sync::LazyLock;

use regex::Regex;
use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::{Fix, Range};
use crate::rule::trim_node_range;

/// Solid major version, as `eslint-plugin-solid` reads it from `settings.solid.version`.
/// `0` means no version was specified.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct SolidVersion(pub i32);

impl SolidVersion {
    pub fn parse(value: Option<&Value>) -> Result<Self, String> {
        let Some(value) = value else {
            return Ok(Self(0));
        };
        match value {
            Value::Null => Ok(Self(0)),
            Value::Integer(n) => {
                if *n > 0 {
                    Ok(Self(i32::try_from(*n).unwrap_or(i32::MAX)))
                } else {
                    Ok(Self(0))
                }
            }
            Value::Number(f) => {
                if (*f - f.trunc()).abs() == 0.0 && *f > 0.0 && *f <= f64::from(i32::MAX) {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "f is checked to be integral and in (0, i32::MAX]"
                    )]
                    let major = *f as i32;
                    Ok(Self(major))
                } else {
                    Ok(Self(0))
                }
            }
            Value::String(text) => {
                let digits_len = text.bytes().take_while(u8::is_ascii_digit).count();
                let digits = &text[..digits_len];
                if let Ok(major) = digits.parse::<i32>()
                    && major > 0
                {
                    Ok(Self(major))
                } else {
                    Ok(Self(0))
                }
            }
            _ => Err("solidVersion must be a number or string".into()),
        }
    }
}

/// Skips `ParenthesizedExpression`, which `ESTree` does not have.
pub fn unparen(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

/// Parent as `ESTree` sees it: parentheses are skipped.
pub fn es_parent(node: P<Node>) -> Option<P<Node>> {
    let mut parent = node.parent();
    while let Some(p) = parent {
        if p.kind() != Kind::ParenthesizedExpression {
            return Some(p);
        }
        parent = p.parent();
    }
    None
}

/// Node's text range without leading trivia.
pub fn range(file: P<SourceFile>, node: P<Node>) -> Range {
    trim_node_range(file, node)
}

/// Node's source text without leading trivia.
pub fn text(file: P<SourceFile>, node: P<Node>) -> &'static str {
    let r = range(file, node);
    &file.text()[r.pos as usize..r.end as usize]
}

/// The three `ESTree` `JSXElement` and `JSXFragment` shapes.
pub fn is_jsx_element(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::JsxElement | Kind::JsxSelfClosingElement | Kind::JsxFragment)
}

/// Nodes `ESTree` treats as functions (methods, accessors, and constructors included).
pub fn is_function_like(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::ArrowFunction
            | Kind::FunctionExpression
            | Kind::FunctionDeclaration
            | Kind::MethodDeclaration
            | Kind::Constructor
            | Kind::GetAccessor
            | Kind::SetAccessor
    )
}

/// `getFunctionName` from `eslint-plugin-solid`: the name of a named function,
/// or of the variable a function is assigned to.
pub fn function_name(fn_node: P<Node>) -> Option<&'static str> {
    if matches!(fn_node.kind(), Kind::FunctionDeclaration | Kind::FunctionExpression)
        && let Some(name) = fn_node.name()
    {
        return Some(name.text());
    }
    let parent = es_parent(fn_node)?;
    if parent.kind() == Kind::VariableDeclaration
        && let Some(name) = parent.name()
        && name.kind() == Kind::Identifier
    {
        return Some(name.text());
    }
    None
}

/// Source edit replacing `[start, end)` with `text`.
#[derive(Clone, Debug)]
pub struct Edit {
    pub start: u32,
    pub end: u32,
    pub text: String,
}

/// Merges non-overlapping edits into one `Fix` covering their combined span.
pub fn merge_edits(file: P<SourceFile>, mut edits: Vec<Edit>) -> Fix {
    edits.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.end.cmp(&b.end)));
    let start = edits[0].start;
    let mut end = edits[0].end;
    for edit in &edits {
        if edit.end > end {
            end = edit.end;
        }
    }
    let source = file.text();
    let mut out = String::new();
    let mut cursor = start as usize;
    for edit in &edits {
        let edit_start = edit.start as usize;
        if cursor <= edit_start {
            out.push_str(&source[cursor..edit_start]);
        }
        out.push_str(&edit.text);
        cursor = edit.end as usize;
    }
    let end_usize = end as usize;
    if cursor <= end_usize {
        out.push_str(&source[cursor..end_usize]);
    }
    Fix { text: out, range: Range { pos: start, end } }
}

/// `getStringIfConstant` from `eslint-utils` for literal/template/`+` forms.
pub fn static_string(node: P<Node>) -> Option<String> {
    let node = skip_static_wrappers(node);
    match node.kind() {
        Kind::StringLiteral => {
            if node.parent().is_some_and(|p| p.kind() == Kind::JsxAttribute) {
                Some(unescape_attribute(node.text()))
            } else {
                Some(node.text().to_owned())
            }
        }
        Kind::NumericLiteral => Some(format_number(node.text())),
        Kind::NoSubstitutionTemplateLiteral => Some(node.text().to_owned()),
        Kind::TrueKeyword => Some("true".to_owned()),
        Kind::FalseKeyword => Some("false".to_owned()),
        Kind::NullKeyword => Some("null".to_owned()),
        Kind::TemplateExpression => {
            let template = node.as_template_expression();
            let mut out = String::from(template.head.text());
            for &span in template.template_spans.nodes() {
                let ts = span.as_template_span();
                let value = static_string(ts.expression)?;
                out.push_str(&value);
                out.push_str(ts.literal.text());
            }
            Some(out)
        }
        Kind::BinaryExpression => {
            let binary = node.as_binary_expression();
            if binary.operator_token.kind() != Kind::PlusToken {
                return None;
            }
            let left = static_string(binary.left)?;
            let right = static_string(binary.right())?;
            if is_stringish(binary.left) || is_stringish(binary.right()) {
                return Some(format!("{left}{right}"));
            }
            if !is_numeric(binary.left) || !is_numeric(binary.right()) {
                return None;
            }
            let a: f64 = left.parse().ok()?;
            let b: f64 = right.parse().ok()?;
            Some(format_f64(a + b))
        }
        _ => None,
    }
}

fn skip_static_wrappers(mut node: P<Node>) -> P<Node> {
    loop {
        match node.kind() {
            Kind::ParenthesizedExpression => {
                node = node.as_parenthesized_expression().expression();
            }
            Kind::AsExpression => {
                node = node.as_as_expression().expression;
            }
            Kind::SatisfiesExpression => {
                node = node.as_satisfies_expression().expression;
            }
            Kind::NonNullExpression => {
                node = node.as_non_null_expression().expression();
            }
            _ => return node,
        }
    }
}

fn format_f64(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    format!("{value}")
}

fn format_number(text: &str) -> String {
    text.parse::<f64>().map_or_else(|_| text.to_owned(), format_f64)
}

fn is_numeric(node: P<Node>) -> bool {
    let node = skip_static_wrappers(node);
    match node.kind() {
        Kind::NumericLiteral => true,
        Kind::BinaryExpression => {
            let binary = node.as_binary_expression();
            binary.operator_token.kind() == Kind::PlusToken
                && is_numeric(binary.left)
                && is_numeric(binary.right())
        }
        _ => false,
    }
}

fn is_stringish(node: P<Node>) -> bool {
    let node = skip_static_wrappers(node);
    match node.kind() {
        Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral | Kind::TemplateExpression => {
            true
        }
        Kind::BinaryExpression => {
            let binary = node.as_binary_expression();
            is_stringish(binary.left) || is_stringish(binary.right())
        }
        _ => false,
    }
}

static CHARACTER_REFERENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&(?:#\d+|#x[\da-fA-F]+|[0-9a-zA-Z]+);").expect("valid regex"));

fn unescape_attribute(text: &str) -> String {
    CHARACTER_REFERENCE
        .replace_all(text, |caps: &regex::Captures<'_>| {
            let reference = &caps[0];
            let item = &reference[1..reference.len() - 1];
            if let Some(rest) = item.strip_prefix('#') {
                let (digits, base) =
                    rest.strip_prefix('x').map_or((rest, 10), |hex| (hex, 16));
                if let Ok(code_point) = u64::from_str_radix(digits, base)
                    && code_point <= 0x0010_FFFF
                {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "code_point is checked <= 0x10FFFF"
                    )]
                    let ch = char::from_u32(code_point as u32).unwrap_or('\u{FFFD}');
                    return ch.to_string();
                }
                return reference.to_owned();
            }
            xhtml_entity(item).unwrap_or(reference).to_owned()
        })
        .into_owned()
}

/// Calls `visit` on `root` and every descendant in source order.
pub fn walk(root: P<Node>, visit: &mut impl FnMut(P<Node>)) {
    visit(root);
    root.for_each_child(&mut |child| {
        walk(child, visit);
        false
    });
}

fn xhtml_entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "Aacute" => "\u{00c1}",
        "aacute" => "\u{00e1}",
        "Acirc" => "\u{00c2}",
        "acirc" => "\u{00e2}",
        "acute" => "\u{00b4}",
        "AElig" => "\u{00c6}",
        "aelig" => "\u{00e6}",
        "Agrave" => "\u{00c0}",
        "agrave" => "\u{00e0}",
        "alefsym" => "\u{2135}",
        "Alpha" => "\u{0391}",
        "alpha" => "\u{03b1}",
        "amp" => "&",
        "and" => "\u{2227}",
        "ang" => "\u{2220}",
        "apos" => "'",
        "Aring" => "\u{00c5}",
        "aring" => "\u{00e5}",
        "asymp" => "\u{2248}",
        "Atilde" => "\u{00c3}",
        "atilde" => "\u{00e3}",
        "Auml" => "\u{00c4}",
        "auml" => "\u{00e4}",
        "bdquo" => "\u{201e}",
        "Beta" => "\u{0392}",
        "beta" => "\u{03b2}",
        "brvbar" => "\u{00a6}",
        "bull" => "\u{2022}",
        "cap" => "\u{2229}",
        "Ccedil" => "\u{00c7}",
        "ccedil" => "\u{00e7}",
        "cedil" => "\u{00b8}",
        "cent" => "\u{00a2}",
        "Chi" => "\u{03a7}",
        "chi" => "\u{03c7}",
        "circ" => "\u{02c6}",
        "clubs" => "\u{2663}",
        "cong" => "\u{2245}",
        "copy" => "\u{00a9}",
        "crarr" => "\u{21b5}",
        "cup" => "\u{222a}",
        "curren" => "\u{00a4}",
        "dagger" => "\u{2020}",
        "Dagger" => "\u{2021}",
        "darr" => "\u{2193}",
        "dArr" => "\u{21d3}",
        "deg" => "\u{00b0}",
        "Delta" => "\u{0394}",
        "delta" => "\u{03b4}",
        "diams" => "\u{2666}",
        "divide" => "\u{00f7}",
        "Eacute" => "\u{00c9}",
        "eacute" => "\u{00e9}",
        "Ecirc" => "\u{00ca}",
        "ecirc" => "\u{00ea}",
        "Egrave" => "\u{00c8}",
        "egrave" => "\u{00e8}",
        "empty" => "\u{2205}",
        "emsp" => "\u{2003}",
        "ensp" => "\u{2002}",
        "Epsilon" => "\u{0395}",
        "epsilon" => "\u{03b5}",
        "equiv" => "\u{2261}",
        "Eta" => "\u{0397}",
        "eta" => "\u{03b7}",
        "ETH" => "\u{00d0}",
        "eth" => "\u{00f0}",
        "Euml" => "\u{00cb}",
        "euml" => "\u{00eb}",
        "euro" => "\u{20ac}",
        "exist" => "\u{2203}",
        "fnof" => "\u{0192}",
        "forall" => "\u{2200}",
        "frac12" => "\u{00bd}",
        "frac14" => "\u{00bc}",
        "frac34" => "\u{00be}",
        "frasl" => "\u{2044}",
        "Gamma" => "\u{0393}",
        "gamma" => "\u{03b3}",
        "ge" => "\u{2265}",
        "gt" => ">",
        "harr" => "\u{2194}",
        "hArr" => "\u{21d4}",
        "hearts" => "\u{2665}",
        "hellip" => "\u{2026}",
        "Iacute" => "\u{00cd}",
        "iacute" => "\u{00ed}",
        "Icirc" => "\u{00ce}",
        "icirc" => "\u{00ee}",
        "iexcl" => "\u{00a1}",
        "Igrave" => "\u{00cc}",
        "igrave" => "\u{00ec}",
        "image" => "\u{2111}",
        "infin" => "\u{221e}",
        "int" => "\u{222b}",
        "Iota" => "\u{0399}",
        "iota" => "\u{03b9}",
        "iquest" => "\u{00bf}",
        "isin" => "\u{2208}",
        "Iuml" => "\u{00cf}",
        "iuml" => "\u{00ef}",
        "Kappa" => "\u{039a}",
        "kappa" => "\u{03ba}",
        "Lambda" => "\u{039b}",
        "lambda" => "\u{03bb}",
        "lang" => "\u{2329}",
        "laquo" => "\u{00ab}",
        "larr" => "\u{2190}",
        "lArr" => "\u{21d0}",
        "lceil" => "\u{2308}",
        "ldquo" => "\u{201c}",
        "le" => "\u{2264}",
        "lfloor" => "\u{230a}",
        "lowast" => "\u{2217}",
        "loz" => "\u{25ca}",
        "lrm" => "\u{200e}",
        "lsaquo" => "\u{2039}",
        "lsquo" => "\u{2018}",
        "lt" => "<",
        "macr" => "\u{00af}",
        "mdash" => "\u{2014}",
        "micro" => "\u{00b5}",
        "middot" => "\u{00b7}",
        "minus" => "\u{2212}",
        "Mu" => "\u{039c}",
        "mu" => "\u{03bc}",
        "nabla" => "\u{2207}",
        "nbsp" => "\u{00a0}",
        "ndash" => "\u{2013}",
        "ne" => "\u{2260}",
        "ni" => "\u{220b}",
        "not" => "\u{00ac}",
        "notin" => "\u{2209}",
        "nsub" => "\u{2284}",
        "Ntilde" => "\u{00d1}",
        "ntilde" => "\u{00f1}",
        "Nu" => "\u{039d}",
        "nu" => "\u{03bd}",
        "Oacute" => "\u{00d3}",
        "oacute" => "\u{00f3}",
        "Ocirc" => "\u{00d4}",
        "ocirc" => "\u{00f4}",
        "OElig" => "\u{0152}",
        "oelig" => "\u{0153}",
        "Ograve" => "\u{00d2}",
        "ograve" => "\u{00f2}",
        "oline" => "\u{203e}",
        "Omega" => "\u{03a9}",
        "omega" => "\u{03c9}",
        "Omicron" => "\u{039f}",
        "omicron" => "\u{03bf}",
        "oplus" => "\u{2295}",
        "or" => "\u{2228}",
        "ordf" => "\u{00aa}",
        "ordm" => "\u{00ba}",
        "Oslash" => "\u{00d8}",
        "oslash" => "\u{00f8}",
        "Otilde" => "\u{00d5}",
        "otilde" => "\u{00f5}",
        "otimes" => "\u{2297}",
        "Ouml" => "\u{00d6}",
        "ouml" => "\u{00f6}",
        "para" => "\u{00b6}",
        "part" => "\u{2202}",
        "permil" => "\u{2030}",
        "perp" => "\u{22a5}",
        "Phi" => "\u{03a6}",
        "phi" => "\u{03c6}",
        "Pi" => "\u{03a0}",
        "pi" => "\u{03c0}",
        "piv" => "\u{03d6}",
        "plusmn" => "\u{00b1}",
        "pound" => "\u{00a3}",
        "prime" => "\u{2032}",
        "Prime" => "\u{2033}",
        "prod" => "\u{220f}",
        "prop" => "\u{221d}",
        "Psi" => "\u{03a8}",
        "psi" => "\u{03c8}",
        "quot" => "\"",
        "radic" => "\u{221a}",
        "rang" => "\u{232a}",
        "raquo" => "\u{00bb}",
        "rarr" => "\u{2192}",
        "rArr" => "\u{21d2}",
        "rceil" => "\u{2309}",
        "rdquo" => "\u{201d}",
        "real" => "\u{211c}",
        "reg" => "\u{00ae}",
        "rfloor" => "\u{230b}",
        "Rho" => "\u{03a1}",
        "rho" => "\u{03c1}",
        "rlm" => "\u{200f}",
        "rsaquo" => "\u{203a}",
        "rsquo" => "\u{2019}",
        "sbquo" => "\u{201a}",
        "Scaron" => "\u{0160}",
        "scaron" => "\u{0161}",
        "sdot" => "\u{22c5}",
        "sect" => "\u{00a7}",
        "shy" => "\u{00ad}",
        "Sigma" => "\u{03a3}",
        "sigma" => "\u{03c3}",
        "sigmaf" => "\u{03c2}",
        "sim" => "\u{223c}",
        "spades" => "\u{2660}",
        "sub" => "\u{2282}",
        "sube" => "\u{2286}",
        "sum" => "\u{2211}",
        "sup" => "\u{2283}",
        "sup1" => "\u{00b9}",
        "sup2" => "\u{00b2}",
        "sup3" => "\u{00b3}",
        "supe" => "\u{2287}",
        "szlig" => "\u{00df}",
        "Tau" => "\u{03a4}",
        "tau" => "\u{03c4}",
        "there4" => "\u{2234}",
        "Theta" => "\u{0398}",
        "theta" => "\u{03b8}",
        "thetasym" => "\u{03d1}",
        "thinsp" => "\u{2009}",
        "THORN" => "\u{00de}",
        "thorn" => "\u{00fe}",
        "tilde" => "\u{02dc}",
        "times" => "\u{00d7}",
        "trade" => "\u{2122}",
        "Uacute" => "\u{00da}",
        "uacute" => "\u{00fa}",
        "uarr" => "\u{2191}",
        "uArr" => "\u{21d1}",
        "Ucirc" => "\u{00db}",
        "ucirc" => "\u{00fb}",
        "Ugrave" => "\u{00d9}",
        "ugrave" => "\u{00f9}",
        "uml" => "\u{00a8}",
        "upsih" => "\u{03d2}",
        "Upsilon" => "\u{03a5}",
        "upsilon" => "\u{03c5}",
        "Uuml" => "\u{00dc}",
        "uuml" => "\u{00fc}",
        "weierp" => "\u{2118}",
        "Xi" => "\u{039e}",
        "xi" => "\u{03be}",
        "Yacute" => "\u{00dd}",
        "yacute" => "\u{00fd}",
        "yen" => "\u{00a5}",
        "yuml" => "\u{00ff}",
        "Yuml" => "\u{0178}",
        "Zeta" => "\u{0396}",
        "zeta" => "\u{03b6}",
        "zwj" => "\u{200d}",
        "zwnj" => "\u{200c}",
        _ => return None,
    })
}
