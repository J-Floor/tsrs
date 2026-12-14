//! Port of `jsdoc_type.go` for `unicorn-consistent-boolean-name`.
//!
//! Parses `JSDoc` type expressions and classifies them against target type names.

use rustc_hash::{FxHashMap, FxHashSet};

use super::BooleanState;
use super::jsdoc::{
    JS_CODE_POINT_RE, JS_ESCAPE_RE, JS_HAS_DOT_OR_EXP_RE, JS_HEX_PAIR_RE, JS_HEX_QUAD_RE,
    JS_IDENTIFIER_RE, JS_NUMERIC_HEX_RE, JS_NUMERIC_RE, JS_TOKEN_RE, JsAnnotation, JsMatch,
    JsType, is_js_primitive_name, is_js_reserved_name, is_js_space, is_js_unsupported,
    js_primitive_type,
};
use super::type_info::combine_boolean_states;

struct JsParseError;

fn closing_token(opening: &str) -> Option<&'static str> {
    match opening {
        "(" => Some(")"),
        "[" => Some("]"),
        "{" => Some("}"),
        "<" => Some(">"),
        _ => None,
    }
}

/// Reads a `JSDoc` type. Unsupported or malformed syntax returns `JsType::Unknown`.
pub(super) fn parse_jsdoc_type(text: &str) -> JsType {
    let trimmed = text.trim();
    if let Some(primitive) = js_primitive_type(trimmed) {
        return primitive;
    }
    if JS_IDENTIFIER_RE.is_match(trimmed) {
        if is_js_unsupported(trimmed) {
            return JsType::Unknown;
        }
        return JsType::Name(trimmed.to_owned());
    }

    let Some((tokens, line_breaks)) = tokenize_jsdoc_type(text) else {
        return JsType::Unknown;
    };

    let mut parens: FxHashMap<usize, usize> = FxHashMap::default();
    let mut openings: Vec<usize> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if closing_token(token).is_some() {
            openings.push(index);
            continue;
        }
        if !matches!(token.as_str(), ")" | "]" | "}" | ">") {
            continue;
        }
        let Some(opening) = openings.pop() else {
            return JsType::Unknown;
        };
        if closing_token(&tokens[opening]) != Some(token.as_str()) {
            return JsType::Unknown;
        }
        if tokens[opening] == "(" {
            parens.insert(opening, index);
        }
    }
    if !openings.is_empty() {
        return JsType::Unknown;
    }

    let mut parser = JsParser { tokens, line_breaks, parens, index: 0 };
    parser.parse_all()
}

/// Splits the type text into tokens, recording the token index of each line break.
fn tokenize_jsdoc_type(text: &str) -> Option<(Vec<String>, FxHashSet<usize>)> {
    let mut tokens = Vec::new();
    let mut line_breaks = FxHashSet::default();
    for m in JS_TOKEN_RE.find_iter(text) {
        let token = m.as_str();
        if is_quoted_token(token) && (token.len() == 1 || !has_valid_string_escapes(token)) {
            return None;
        }
        if let Some(&first) = token.as_bytes().first()
            && is_js_space(first)
        {
            if token.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
                line_breaks.insert(tokens.len());
            }
            continue;
        }
        tokens.push(token.to_owned());
    }
    Some((tokens, line_breaks))
}

fn is_quoted_token(token: &str) -> bool {
    matches!(token.as_bytes().first(), Some(b'"' | b'\''))
}

fn has_valid_string_escapes(token: &str) -> bool {
    for captures in JS_ESCAPE_RE.captures_iter(token) {
        let Some(full) = captures.get(0) else {
            continue;
        };
        let Some(escaped_m) = captures.get(1) else {
            continue;
        };
        let escaped = escaped_m.as_str();
        let start = full.start() + 1 + escaped.len();
        let following = if start < token.len() - 1 { &token[start..token.len() - 1] } else { "" };
        if escaped == "x" && !JS_HEX_PAIR_RE.is_match(following) {
            return false;
        }
        if escaped == "u" && !JS_HEX_QUAD_RE.is_match(following) {
            let Some(code_point) = JS_CODE_POINT_RE.captures(following).and_then(|c| c.get(1))
            else {
                return false;
            };
            let Ok(value) = u32::from_str_radix(code_point.as_str(), 16) else {
                return false;
            };
            if value > 0x10_FFFF {
                return false;
            }
        }
    }
    true
}

fn is_numeric_literal_token(token: &str) -> bool {
    if !JS_NUMERIC_RE.is_match(token) {
        return false;
    }
    !token.ends_with('n') || JS_NUMERIC_HEX_RE.is_match(token) || !JS_HAS_DOT_OR_EXP_RE.is_match(token)
}

/// Recursive-descent reader of `parse-jsdoc-type.js`.
struct JsParser {
    tokens: Vec<String>,
    line_breaks: FxHashSet<usize>,
    parens: FxHashMap<usize, usize>,
    index: usize,
}

impl JsParser {
    fn at(&self, index: usize) -> &str {
        self.tokens.get(index).map_or("", String::as_str)
    }

    fn cur(&self) -> &str {
        self.at(self.index)
    }

    fn consume(&mut self, token: &str) -> bool {
        if self.cur() == token {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<(), JsParseError> {
        if self.consume(token) { Ok(()) } else { Err(JsParseError) }
    }

    fn parse_all(&mut self) -> JsType {
        match self.parse_optional() {
            Ok(typ) if self.index == self.tokens.len() => typ,
            _ => JsType::Unknown,
        }
    }

    fn parse_optional(&mut self) -> Result<JsType, JsParseError> {
        let typ = self.parse_union()?;
        if self.consume("=") { Ok(JsType::Optional(Box::new(typ))) } else { Ok(typ) }
    }

    fn parse_union(&mut self) -> Result<JsType, JsParseError> {
        self.consume("|");
        let mut elements = vec![self.parse_intersection()?];
        while self.consume("|") {
            elements.push(self.parse_intersection()?);
        }
        if elements.len() == 1 {
            Ok(elements.pop().expect("single element"))
        } else {
            Ok(JsType::Union(elements))
        }
    }

    fn parse_intersection(&mut self) -> Result<JsType, JsParseError> {
        self.consume("&");
        let mut elements = vec![self.parse_postfix()?];
        while self.consume("&") {
            elements.push(self.parse_postfix()?);
        }
        if elements.len() == 1 {
            Ok(elements.pop().expect("single element"))
        } else {
            Ok(JsType::Intersection(elements))
        }
    }

    fn parse_postfix(&mut self) -> Result<JsType, JsParseError> {
        let mut typ = if self.consume("?") {
            if matches!(self.cur(), "?" | "!") {
                return Err(JsParseError);
            }
            if matches!(self.cur(), "" | ")" | ">" | "]" | "}" | "," | ";" | "|" | "&") {
                JsType::Unknown
            } else {
                JsType::Nullable(Box::new(self.parse_postfix()?))
            }
        } else if self.consume("!") {
            if self.cur() == "!" {
                return Err(JsParseError);
            }
            self.parse_postfix()?
        } else if self.consume("...") {
            self.parse_postfix()?;
            JsType::NonPrimitive
        } else if self.consume("readonly") {
            let inner = self.parse_postfix()?;
            if !matches!(&inner, JsType::Name(name) if name == "Array" || name == "ReadonlyArray") {
                return Err(JsParseError);
            }
            inner
        } else {
            self.parse_primary()?
        };

        while self.cur() == "[" && self.at(self.index + 1) == "]" {
            self.index += 2;
            typ = JsType::Name("Array".to_owned());
        }
        if self.consume("?") {
            return Ok(JsType::Nullable(Box::new(typ)));
        }
        self.consume("!");
        Ok(typ)
    }

    fn parse_list(
        &mut self,
        opening: &str,
        closing: &str,
        mut member: impl FnMut(&mut Self) -> Result<(), JsParseError>,
    ) -> Result<(), JsParseError> {
        self.expect(opening)?;
        if self.consume(closing) {
            return Ok(());
        }
        loop {
            member(self)?;
            if self.consume(closing) {
                return Ok(());
            }
            self.expect(",")?;
            if self.consume(closing) {
                return Ok(());
            }
        }
    }

    fn parse_arrow_parameter(&mut self) -> Result<(), JsParseError> {
        self.consume("...");
        let token = self.cur();
        if !JS_IDENTIFIER_RE.is_match(token) || is_js_reserved_name(token) {
            return Err(JsParseError);
        }
        self.index += 1;
        self.consume("?");
        if self.consume(":") {
            self.parse_union()?;
        }
        Ok(())
    }

    fn parse_function_parameter(&mut self) -> Result<(), JsParseError> {
        if self.consume("this") {
            self.expect(":")?;
        }
        self.parse_optional()?;
        Ok(())
    }

    fn parse_tuple_member(&mut self) -> Result<(), JsParseError> {
        let mut name_index = self.index;
        if self.cur() == "..." {
            name_index += 1;
        }
        let colon_index = if self.at(name_index + 1) == "?" { name_index + 2 } else { name_index + 1 };
        if JS_IDENTIFIER_RE.is_match(self.at(name_index)) && self.at(colon_index) == ":" {
            self.index = colon_index + 1;
        }
        self.parse_optional()?;
        Ok(())
    }

    fn parse_record(&mut self) -> Result<JsType, JsParseError> {
        self.expect("{")?;
        if self.consume("}") {
            return Ok(JsType::Unknown);
        }

        let mut signatures = Vec::new();
        while !self.consume("}") {
            if self.cur() == "readonly"
                && !matches!(self.at(self.index + 1), ":" | "?" | "(" | "," | ";" | "}")
            {
                self.index += 1;
            }

            if self.cur() == "(" {
                self.parse_list("(", ")", Self::parse_arrow_parameter)?;
                self.expect(":")?;
                let ret = self.parse_union()?;
                signatures.push(JsType::Function(Box::new(ret)));
            } else if self.consume("[") {
                let token = self.at(self.index).to_owned();
                self.index += 1;
                if !JS_IDENTIFIER_RE.is_match(&token) {
                    return Err(JsParseError);
                }
                self.expect(":")?;
                self.parse_union()?;
                self.expect("]")?;
                self.expect(":")?;
                self.parse_union()?;
            } else {
                let key = self.at(self.index).to_owned();
                self.index += 1;
                if !JS_IDENTIFIER_RE.is_match(&key)
                    && !is_quoted_token(&key)
                    && !is_numeric_literal_token(&key)
                {
                    return Err(JsParseError);
                }
                self.consume("?");
                if self.cur() == "(" {
                    self.parse_list("(", ")", Self::parse_arrow_parameter)?;
                }
                if self.consume(":") {
                    self.parse_union()?;
                }
            }

            if !self.consume(",")
                && !self.consume(";")
                && self.cur() != "}"
                && !self.line_breaks.contains(&self.index)
            {
                return Err(JsParseError);
            }
        }

        match signatures.len() {
            0 => Ok(JsType::NonPrimitive),
            1 => Ok(signatures.pop().expect("single signature")),
            _ => Ok(JsType::Intersection(signatures)),
        }
    }

    fn parse_primary(&mut self) -> Result<JsType, JsParseError> {
        let token = self.cur();
        if token == "(" {
            if let Some(&closing) = self.parens.get(&self.index)
                && self.at(closing + 1) == "=>"
            {
                self.parse_list("(", ")", Self::parse_arrow_parameter)?;
                self.expect("=>")?;
                let ret = self.parse_union()?;
                return Ok(JsType::Function(Box::new(ret)));
            }
            self.index += 1;
            let typ = self.parse_optional()?;
            self.expect(")")?;
            return Ok(typ);
        }
        if token == "[" {
            self.parse_list("[", "]", Self::parse_tuple_member)?;
            return Ok(JsType::Name("Array".to_owned()));
        }
        if token == "{" {
            return self.parse_record();
        }
        if token == "function" && self.at(self.index + 1) == "(" {
            self.index += 1;
            self.parse_list("(", ")", Self::parse_function_parameter)?;
            let return_type =
                if self.consume(":") { self.parse_union()? } else { JsType::Unknown };
            return Ok(JsType::Function(Box::new(return_type)));
        }
        if token == "*" {
            self.index += 1;
            return Ok(JsType::Unknown);
        }
        if is_quoted_token(token) {
            self.index += 1;
            return Ok(JsType::Name("string".to_owned()));
        }
        if token == "-" || JS_NUMERIC_RE.is_match(token) {
            self.consume("-");
            let literal = self.cur().to_owned();
            self.index += 1;
            if !is_numeric_literal_token(&literal) {
                return Err(JsParseError);
            }
            if literal.ends_with('n') {
                return Ok(JsType::Name("bigint".to_owned()));
            }
            return Ok(JsType::Name("number".to_owned()));
        }
        self.parse_named_type()
    }

    fn parse_named_type(&mut self) -> Result<JsType, JsParseError> {
        let token = self.cur().to_owned();
        if !JS_IDENTIFIER_RE.is_match(&token) || is_js_unsupported(&token) {
            return Err(JsParseError);
        }
        let mut name = token;
        self.index += 1;
        while self.consume(".") {
            if self.cur() == "<" {
                break;
            }
            let next = self.cur().to_owned();
            if !JS_IDENTIFIER_RE.is_match(&next) {
                return Err(JsParseError);
            }
            name.push('.');
            name.push_str(&next);
            self.index += 1;
        }

        if self.cur() == "<" {
            if self.at(self.index + 1) == ">" || is_js_primitive_name(&name) {
                return Err(JsParseError);
            }
            self.parse_list("<", ">", |parser| {
                parser.parse_union()?;
                Ok(())
            })?;
            if name == "Object" {
                return Ok(JsType::NonPrimitive);
            }
        }

        if let Some(primitive) = js_primitive_type(&name) {
            return Ok(primitive);
        }
        Ok(JsType::Name(name))
    }
}

/// Mirrors the options of `getJSDocumentType` in `type-helpers.js`.
#[derive(Clone, Copy, Default)]
pub(super) struct JsTypeOptions<'a> {
    pub(super) targets: &'a [&'a str],
    pub(super) non_targets: &'a [&'a str],
    pub(super) treat_mixed_union_as_target: bool,
    pub(super) allow_nullish_in_mixed_union: bool,
    pub(super) is_target_function: bool,
}

const JS_BOOLEAN_TARGETS: &[&str] = &["boolean"];
const JS_BOOLEAN_NON_TARGETS: &[&str] = &["Array", "ReadonlyArray", "Promise", "PromiseLike"];
pub(super) const JS_PROMISE_TARGETS: &[&str] = &["Promise", "PromiseLike"];

pub(super) fn is_js_primitive_classification_name(name: &str) -> bool {
    matches!(name, "boolean" | "string" | "number" | "bigint" | "symbol" | "void")
}

/// Flattens nested unions into a flat slice of references.
fn collect_union_members<'a>(typ: &'a JsType, out: &mut Vec<&'a JsType>) {
    if let JsType::Union(elements) = typ {
        for element in elements {
            collect_union_members(element, out);
        }
    } else {
        out.push(typ);
    }
}

/// Flattens nested intersections into a flat slice of references.
fn collect_intersection_members<'a>(typ: &'a JsType, out: &mut Vec<&'a JsType>) {
    if let JsType::Intersection(elements) = typ {
        for element in elements {
            collect_intersection_members(element, out);
        }
    } else {
        out.push(typ);
    }
}

/// Upstream `getJSDocumentTypeNodeType`: target, non-target, nullish, or unknown.
fn js_classify(typ: Option<&JsType>, opts: JsTypeOptions<'_>) -> JsMatch {
    let Some(typ) = typ else {
        return JsMatch::Unknown;
    };
    match typ {
        JsType::Nullable(element) | JsType::Optional(element) => {
            js_combine_union(&[js_classify(Some(element), opts), JsMatch::Nullish], opts)
        }
        JsType::Union(_) => {
            let mut members = Vec::new();
            collect_union_members(typ, &mut members);
            let classes: Vec<JsMatch> =
                members.into_iter().map(|m| js_classify(Some(m), opts)).collect();
            js_combine_union(&classes, opts)
        }
        JsType::Intersection(elements) => {
            let classes: Vec<JsMatch> =
                elements.iter().map(|e| js_classify(Some(e), opts)).collect();
            js_combine_intersection(&classes)
        }
        JsType::Nullish => JsMatch::Nullish,
        JsType::Function(_) => {
            if opts.is_target_function {
                JsMatch::Target
            } else {
                JsMatch::NonTarget
            }
        }
        JsType::Name(name) => {
            let name = name.as_str();
            if opts.targets.contains(&name) {
                JsMatch::Target
            } else if opts.non_targets.contains(&name) || is_js_primitive_classification_name(name)
            {
                JsMatch::NonTarget
            } else {
                JsMatch::Unknown
            }
        }
        JsType::NonPrimitive => JsMatch::NonTarget,
        JsType::Unknown => JsMatch::Unknown,
    }
}

fn js_combine_union(classes: &[JsMatch], opts: JsTypeOptions<'_>) -> JsMatch {
    let mut kept = Vec::with_capacity(classes.len());
    for &class in classes {
        match class {
            JsMatch::Nullish if opts.allow_nullish_in_mixed_union => {}
            JsMatch::Nullish => kept.push(JsMatch::NonTarget),
            other => kept.push(other),
        }
    }
    if kept.is_empty() {
        return JsMatch::NonTarget;
    }
    if opts.treat_mixed_union_as_target {
        if kept.contains(&JsMatch::Target) {
            return JsMatch::Target;
        }
    } else if kept.iter().all(|&c| c == JsMatch::Target) {
        return JsMatch::Target;
    }
    if kept.iter().all(|&c| c == JsMatch::NonTarget) {
        return JsMatch::NonTarget;
    }
    JsMatch::Unknown
}

fn js_combine_intersection(classes: &[JsMatch]) -> JsMatch {
    let mut has_unknown = false;
    let mut has_target = false;
    for &class in classes {
        let normalized = if class == JsMatch::Nullish { JsMatch::NonTarget } else { class };
        match normalized {
            JsMatch::Unknown => has_unknown = true,
            JsMatch::Target => has_target = true,
            JsMatch::NonTarget | JsMatch::Nullish => {}
        }
    }
    if has_unknown {
        JsMatch::Unknown
    } else if has_target {
        JsMatch::Target
    } else {
        JsMatch::NonTarget
    }
}

/// Upstream `getJSDocumentType`: an optional annotation also admits nullish.
pub(super) fn js_document_type(annotation: &JsAnnotation, opts: JsTypeOptions<'_>) -> JsMatch {
    let class = js_classify(annotation.typ.as_ref(), opts);
    if annotation.optional {
        js_combine_union(&[class, JsMatch::Nullish], opts)
    } else {
        class
    }
}

/// Upstream `getTypeBooleanState` for a documented type.
fn js_type_boolean_state(
    typ: Option<&JsType>,
    allow_nullish: bool,
    function_types_are_boolean: bool,
) -> BooleanState {
    let Some(typ) = typ else {
        return BooleanState::Unknown;
    };
    match typ {
        JsType::Union(_) => {
            let mut members = Vec::new();
            collect_union_members(typ, &mut members);
            let mut states = Vec::with_capacity(members.len());
            for member in members {
                if allow_nullish && matches!(member, JsType::Nullish) {
                    continue;
                }
                states.push(js_type_boolean_state(
                    Some(member),
                    allow_nullish,
                    function_types_are_boolean,
                ));
            }
            combine_boolean_states(&states)
        }
        JsType::Intersection(_) => {
            let mut members = Vec::new();
            collect_intersection_members(typ, &mut members);
            let mut states = Vec::new();
            for member in members {
                if !matches!(member, JsType::NonPrimitive) {
                    states.push(js_type_boolean_state(
                        Some(member),
                        allow_nullish,
                        function_types_are_boolean,
                    ));
                }
            }
            if states.is_empty() {
                return BooleanState::NonBoolean;
            }
            combine_boolean_states(&states)
        }
        JsType::Nullable(element) | JsType::Optional(element) => {
            if allow_nullish {
                js_type_boolean_state(Some(element), allow_nullish, function_types_are_boolean)
            } else {
                BooleanState::Unknown
            }
        }
        JsType::Function(return_type) => {
            if function_types_are_boolean {
                js_type_boolean_state(Some(return_type), allow_nullish, false)
            } else {
                BooleanState::NonBoolean
            }
        }
        _ => {
            let opts = JsTypeOptions {
                targets: JS_BOOLEAN_TARGETS,
                non_targets: JS_BOOLEAN_NON_TARGETS,
                ..Default::default()
            };
            match js_classify(Some(typ), opts) {
                JsMatch::Target => BooleanState::Boolean,
                JsMatch::NonTarget => BooleanState::NonBoolean,
                JsMatch::Nullish | JsMatch::Unknown => BooleanState::Unknown,
            }
        }
    }
}

/// Upstream `getJSDocumentBooleanState`.
pub(super) fn js_boolean_state(
    annotation: &JsAnnotation,
    allow_nullish: bool,
    function_types_are_boolean: bool,
) -> BooleanState {
    if annotation.optional && !allow_nullish {
        return BooleanState::Unknown;
    }
    js_type_boolean_state(annotation.typ.as_ref(), allow_nullish, function_types_are_boolean)
}

/// Upstream `getJSDocumentCallableReturnType`: the return of a function, or of every callable member.
pub(super) fn js_callable_return_type(typ: &JsType) -> Option<JsType> {
    match typ {
        JsType::Function(return_type) => Some((**return_type).clone()),
        JsType::Union(elements) => {
            if elements.is_empty() {
                return None;
            }
            let mut returns = Vec::with_capacity(elements.len());
            for member in elements {
                returns.push(js_callable_return_type(member)?);
            }
            Some(JsType::Union(returns))
        }
        JsType::Intersection(_) => {
            let mut flattened = Vec::new();
            collect_intersection_members(typ, &mut flattened);
            let members: Vec<&JsType> =
                flattened.into_iter().filter(|m| !matches!(m, JsType::NonPrimitive)).collect();
            if members.is_empty() {
                return None;
            }
            let mut returns = Vec::with_capacity(members.len());
            for member in members {
                returns.push(js_callable_return_type(member)?);
            }
            Some(JsType::Union(returns))
        }
        _ => None,
    }
}
