//! Subset of `jsx-ast-utils-x` 0.1.0 used by `SonarJS` helpers, ported from
//! `internal/sonar/jsx/jsx_ast_utils.go`.

use std::cmp::Ordering;
use std::fmt::{self, Write as _};

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::{P, jsnum};

use crate::rule::trim_node_range;
use crate::utils::is_str_white_space;

use super::super::{
    has_chain_expression_parent, is_assignment_expression, is_computed_member,
    is_destructuring_pattern, is_literal, is_logical_expression, is_member_expression, is_optional,
    is_sequence_expression, member_object, member_property, property_value, unparen,
};
use super::jsx::{children, opening_element};
use super::xhtml_entities::unescape_string_literal_text;

// ---------------------------------------------------------------------------
// JavaScript values
// ---------------------------------------------------------------------------

/// The JS type of a [`Value`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueType {
    Undefined,
    Null,
    Bool,
    Number,
    String,
    Array,
    Object,
    Function,
}

/// A JavaScript value as produced by the `jsx-ast-utils` extractors.
#[derive(Clone, Debug)]
pub struct Value {
    pub kind: ValueType,
    pub bool_val: bool,
    pub number: f64,
    /// The string for `ValueType::String`; the `String()` form of an opaque `Object`/`Function`
    /// (empty means default).
    pub str_val: String,
    /// Elements for `ValueType::Array`.
    pub items: Vec<Value>,
    /// Own keys for `ValueType::Object`.
    pub keys: Vec<String>,
    /// Builtin function/object name (`"Array"`, `"Object"`, `"Math"`, ...).
    name: &'static str,
}

impl Value {
    pub fn undefined() -> Self {
        Self {
            kind: ValueType::Undefined,
            bool_val: false,
            number: 0.0,
            str_val: String::new(),
            items: Vec::new(),
            keys: Vec::new(),
            name: "",
        }
    }

    pub fn null() -> Self {
        Self { kind: ValueType::Null, ..Self::undefined() }
    }

    pub fn bool(b: bool) -> Self {
        Self { kind: ValueType::Bool, bool_val: b, ..Self::undefined() }
    }

    pub fn number(f: f64) -> Self {
        Self { kind: ValueType::Number, number: f, ..Self::undefined() }
    }

    pub fn string(s: impl Into<String>) -> Self {
        Self { kind: ValueType::String, str_val: s.into(), ..Self::undefined() }
    }

    pub fn array(items: Vec<Self>) -> Self {
        Self { kind: ValueType::Array, items, ..Self::undefined() }
    }

    pub fn object(keys: Vec<String>) -> Self {
        Self { kind: ValueType::Object, keys, ..Self::undefined() }
    }

    pub fn opaque_object(repr: impl Into<String>) -> Self {
        Self { kind: ValueType::Object, str_val: repr.into(), ..Self::undefined() }
    }

    pub fn function() -> Self {
        Self { kind: ValueType::Function, ..Self::undefined() }
    }

    fn builtin_function(name: &'static str) -> Self {
        Self {
            kind: ValueType::Function,
            str_val: format!("function {name}() {{ [native code] }}"),
            name,
            ..Self::undefined()
        }
    }

    fn builtin_object(name: &'static str, str_val: &'static str) -> Self {
        Self { kind: ValueType::Object, str_val: str_val.to_owned(), name, ..Self::undefined() }
    }

    /// JS `typeof value === 'string'`.
    pub fn is_string(&self) -> bool {
        self.kind == ValueType::String
    }

    /// JS `Boolean(value)`.
    pub fn truthy(&self) -> bool {
        match self.kind {
            ValueType::Undefined | ValueType::Null => false,
            ValueType::Bool => self.bool_val,
            ValueType::Number => !(self.number == 0.0 || self.number.is_nan()),
            ValueType::String => !self.str_val.is_empty(),
            ValueType::Array | ValueType::Object | ValueType::Function => true,
        }
    }

    /// JS `String(value)`.
    pub fn to_js_string(&self) -> String {
        match self.kind {
            ValueType::Undefined => "undefined".to_owned(),
            ValueType::Null => "null".to_owned(),
            ValueType::Bool => if self.bool_val { "true" } else { "false" }.to_owned(),
            ValueType::Number => jsnum::Number(self.number).string(),
            ValueType::String => self.str_val.clone(),
            ValueType::Array => {
                let parts: Vec<String> = self.items.iter().map(join_string).collect();
                parts.join(",")
            }
            ValueType::Function => {
                if self.str_val.is_empty() {
                    "function".to_owned()
                } else {
                    self.str_val.clone()
                }
            }
            ValueType::Object => {
                if self.str_val.is_empty() {
                    "[object Object]".to_owned()
                } else {
                    self.str_val.clone()
                }
            }
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_js_string())
    }
}

/// What `Array.prototype.join` does with one element (`null` and `undefined` become `""`).
fn join_string(v: &Value) -> String {
    if matches!(v.kind, ValueType::Undefined | ValueType::Null) {
        return String::new();
    }
    v.to_js_string()
}

/// JS `ToNumber(value)`.
pub fn to_number(v: &Value) -> f64 {
    match v.kind {
        ValueType::Undefined => f64::NAN,
        ValueType::Null => 0.0,
        ValueType::Bool => {
            if v.bool_val {
                1.0
            } else {
                0.0
            }
        }
        ValueType::Number => v.number,
        ValueType::String | ValueType::Array | ValueType::Object | ValueType::Function => {
            jsnum::from_string(&v.to_js_string()).0
        }
    }
}

/// JS `ToInt32(f)`.
pub fn to_int32(f: f64) -> i32 {
    jsnum::Number(f).to_int32()
}

fn is_primitive(v: &Value) -> bool {
    !matches!(v.kind, ValueType::Array | ValueType::Object | ValueType::Function)
}

/// JS `ToPrimitive` for the values here: an array, object or function becomes its `String()`.
fn to_primitive(v: &Value) -> Value {
    if is_primitive(v) {
        return v.clone();
    }
    Value::string(v.to_js_string())
}

/// JS strict equality `a === b`.
pub fn strict_equals(a: &Value, b: &Value) -> bool {
    if a.kind != b.kind {
        return false;
    }
    match a.kind {
        ValueType::Undefined | ValueType::Null => true,
        ValueType::Bool => a.bool_val == b.bool_val,
        ValueType::Number => {
            #[expect(clippy::float_cmp, reason = "exact JS === comparison on f64")]
            let eq = a.number == b.number;
            eq
        }
        ValueType::String => a.str_val == b.str_val,
        ValueType::Object | ValueType::Function => !a.name.is_empty() && a.name == b.name,
        ValueType::Array => false,
    }
}

/// JS abstract equality `a == b`.
pub fn loose_equals(a: &Value, b: &Value) -> bool {
    if a.kind == b.kind {
        return strict_equals(a, b);
    }
    if matches!(a.kind, ValueType::Undefined | ValueType::Null)
        && matches!(b.kind, ValueType::Undefined | ValueType::Null)
    {
        return true;
    }
    if matches!(a.kind, ValueType::Undefined | ValueType::Null)
        || matches!(b.kind, ValueType::Undefined | ValueType::Null)
    {
        return false;
    }
    if !is_primitive(a) && !is_primitive(b) {
        return false;
    }
    let pa = to_primitive(a);
    let pb = to_primitive(b);
    if pa.kind == ValueType::String && pb.kind == ValueType::String {
        return pa.str_val == pb.str_val;
    }
    #[expect(clippy::float_cmp, reason = "exact JS == comparison after ToNumber")]
    let eq = to_number(&pa) == to_number(&pb);
    eq
}

/// Abstract relational comparison `a < b`; `None` means `undefined` (a `NaN` is involved).
fn less_than(a: &Value, b: &Value) -> Option<bool> {
    let pa = to_primitive(a);
    let pb = to_primitive(b);
    if pa.kind == ValueType::String && pb.kind == ValueType::String {
        return Some(compare_utf16(&pa.str_val, &pb.str_val) == Ordering::Less);
    }
    let x = to_number(&pa);
    let y = to_number(&pb);
    if x.is_nan() || y.is_nan() {
        return None;
    }
    Some(x < y)
}

fn compare_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// JS `Number.parseInt(string)` (no radix): the decimal or `0x`-prefixed integer at the start of
/// the string, `NaN` when there is none.
pub fn parse_int(s: &str) -> f64 {
    let mut s = s.trim_start_matches(is_str_white_space);
    let mut sign = 1.0;
    if let Some(rest) = s.strip_prefix('-') {
        sign = -1.0;
        s = rest;
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest;
    }
    let radix = if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        s = rest;
        16u8
    } else {
        10u8
    };
    let bytes = s.as_bytes();
    let mut end = 0usize;
    while end < bytes.len() && digit_value(bytes[end]) < radix {
        end += 1;
    }
    if end == 0 {
        return f64::NAN;
    }
    let value = if radix == 10 {
        s[..end].parse::<f64>().unwrap_or(0.0)
    } else {
        let mut acc = 0.0f64;
        for &b in &bytes[..end] {
            acc = acc.mul_add(16.0, f64::from(digit_value(b)));
        }
        acc
    };
    sign * value
}

fn digit_value(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => 99,
    }
}

// ---------------------------------------------------------------------------
// Attributes
// ---------------------------------------------------------------------------

/// `ESTree` type of `JSXAttribute.value`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttributeValueKind {
    /// `value === null`: `<div hidden />`.
    Null,
    /// `ESTree` `Literal`: a string literal, or any literal of a synthetic attribute taken from a
    /// spread object.
    Literal,
    /// `JSXExpressionContainer`; its `node` is the unparenthesized expression, `None` for
    /// `JSXEmptyExpression`.
    Expression,
    /// `JSXElement` or `JSXFragment` used directly as the attribute value.
    Element,
}

/// `JSXAttribute.value`.
#[derive(Clone, Copy, Debug)]
pub struct AttributeValue {
    pub kind: AttributeValueKind,
    pub node: Option<P<Node>>,
}

/// A `JSXAttribute` as `jsx-ast-utils`'s `getProp` returns it.
#[derive(Clone, Copy, Debug)]
pub struct Attribute {
    /// The `JsxAttribute`, or, for an attribute found in an inline-object spread, the object
    /// literal member it was built from.
    pub node: P<Node>,
    pub value: AttributeValue,
}

/// `propName(attribute)` for a `JsxAttribute` node.
pub fn prop_name(attribute: P<Node>) -> String {
    let name = attribute.as_jsx_attribute().name;
    if name.kind() == Kind::JsxNamespacedName {
        let ns = name.as_jsx_namespaced_name();
        return format!("{}:{}", ns.namespace.text(), ns.name.text());
    }
    name.text().to_owned()
}

fn attribute_value_of(initializer: Option<P<Node>>) -> AttributeValue {
    let Some(init) = initializer else {
        return AttributeValue { kind: AttributeValueKind::Null, node: None };
    };
    match init.kind() {
        Kind::StringLiteral => {
            AttributeValue { kind: AttributeValueKind::Literal, node: Some(init) }
        }
        Kind::JsxExpression => AttributeValue {
            kind: AttributeValueKind::Expression,
            node: init.as_jsx_expression().expression.map(unparen),
        },
        _ => AttributeValue { kind: AttributeValueKind::Element, node: Some(init) },
    }
}

/// `getProp(props, prop)` with default `ignoreCase: true`: `props` is the attribute list of an
/// opening element (`attributes(opening)`). `None` is JS `undefined`.
pub fn get_prop(props: &[P<Node>], prop: &str) -> Option<Attribute> {
    let prop_to_find = prop.to_uppercase();
    let is_key = prop_to_find == "KEY";
    for &attribute in props {
        if attribute.kind() == Kind::JsxSpreadAttribute {
            // If the props contain a spread prop, try to find the property in the object expression.
            let argument = unparen(attribute.as_jsx_spread_attribute().expression);
            if argument.kind() != Kind::ObjectLiteralExpression || is_key {
                continue;
            }
            for &property in argument.as_object_literal_expression().properties.nodes() {
                if let Some(key) = property_key_identifier(property)
                    && prop_to_find == key.text().to_uppercase()
                {
                    return Some(property_to_attribute(property));
                }
            }
            continue;
        }
        if prop_to_find == prop_name(attribute).to_uppercase() {
            return Some(Attribute {
                node: attribute,
                value: attribute_value_of(attribute.as_jsx_attribute().initializer),
            });
        }
    }
    None
}

/// `property.type === 'Property' && property.key.type === 'Identifier'`: the key `Identifier` of a
/// `PropertyAssignment`, shorthand property, method or accessor, also when computed (`[id]`).
pub fn property_key_identifier(property: P<Node>) -> Option<P<Node>> {
    if !matches!(
        property.kind(),
        Kind::PropertyAssignment
            | Kind::ShorthandPropertyAssignment
            | Kind::MethodDeclaration
            | Kind::GetAccessor
            | Kind::SetAccessor
    ) {
        return None;
    }
    let mut key = property.name()?;
    if key.kind() == Kind::ComputedPropertyName {
        key = unparen(key.expression()?);
    }
    (key.kind() == Kind::Identifier).then_some(key)
}

/// `propertyToJSXAttribute(node)`: a `Literal` value stays a `Literal`, any other value becomes a
/// `JSXExpressionContainer` around it.
fn property_to_attribute(property: P<Node>) -> Attribute {
    let value = property_value(property);
    if let Some(val) = value
        && is_literal(val)
    {
        return Attribute {
            node: property,
            value: AttributeValue { kind: AttributeValueKind::Literal, node: Some(val) },
        };
    }
    Attribute {
        node: property,
        value: AttributeValue { kind: AttributeValueKind::Expression, node: value },
    }
}

/// `elementType(node)` for a `JSXOpeningElement` (`JsxOpeningElement` or `JsxSelfClosingElement`):
/// `div`, `UX.Slider`, `UX:Slider`, `this.Component`.
pub fn element_type(node: P<Node>) -> String {
    tag_name_text(node.tag_name())
}

fn tag_name_text(name: P<Node>) -> String {
    match name.kind() {
        Kind::PropertyAccessExpression => {
            let prop = name.as_property_access_expression();
            format!("{}.{}", tag_name_text(prop.expression), prop.name.text())
        }
        Kind::JsxNamespacedName => {
            let ns = name.as_jsx_namespaced_name();
            format!("{}:{}", ns.namespace.text(), ns.name.text())
        }
        Kind::ThisKeyword => "this".to_owned(),
        _ => name.text().to_owned(),
    }
}

// ---------------------------------------------------------------------------
// ESTree view of a tsrs expression
// ---------------------------------------------------------------------------

/// An `ESTree` node derived from a `tsrs_ast::Node`: parentheses are dropped by callers
/// (`unparen`), `chain` wraps `n` in an `ESTree` `ChainExpression`, and `empty` is the
/// `JSXEmptyExpression` of an empty `{}` container.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Enode {
    pub(crate) n: Option<P<Node>>,
    pub(crate) chain: bool,
    pub(crate) empty: bool,
}

pub(crate) fn view_of(node: Option<P<Node>>) -> Enode {
    let Some(n) = node.map(unparen) else {
        return Enode { n: None, chain: false, empty: false };
    };
    // typescript-estree wraps `a?.b!` as ChainExpression > TSNonNullExpression > Member:
    // the chain wrapper is above the non-null assertions, not directly on the member.
    if n.kind() == Kind::NonNullExpression {
        let mut core = n.expression().map(unparen);
        while let Some(c) = core
            && c.kind() == Kind::NonNullExpression
        {
            core = c.expression().map(unparen);
        }
        let continues =
            n.parent().is_some_and(|p| ast::is_optional_chain(p) && p.expression() == Some(n));
        let chain = core.is_some_and(ast::is_optional_chain) && !continues;
        return Enode { n: Some(n), chain, empty: false };
    }
    let mut chain = has_chain_expression_parent(n);
    if chain && n.parent().is_some_and(|p| p.kind() == Kind::NonNullExpression) {
        chain = false; // the wrapper is above the non-null assertion (see above)
    }
    Enode { n: Some(n), chain, empty: false }
}

impl Enode {
    /// `node.type`; `""` for a node the extractor tables do not know.
    pub(crate) fn type_name(self) -> &'static str {
        if self.empty {
            return "JSXEmptyExpression";
        }
        if self.chain {
            return "ChainExpression";
        }
        let Some(n) = self.n else {
            return "";
        };
        match n.kind() {
            Kind::Identifier => "Identifier",
            Kind::PrivateIdentifier => "PrivateIdentifier",
            Kind::StringLiteral
            | Kind::NumericLiteral
            | Kind::BigIntLiteral
            | Kind::RegularExpressionLiteral
            | Kind::TrueKeyword
            | Kind::FalseKeyword
            | Kind::NullKeyword => "Literal",
            Kind::NoSubstitutionTemplateLiteral | Kind::TemplateExpression => "TemplateLiteral",
            Kind::TaggedTemplateExpression => "TaggedTemplateExpression",
            Kind::ArrowFunction => "ArrowFunctionExpression",
            Kind::FunctionExpression
            | Kind::MethodDeclaration
            | Kind::GetAccessor
            | Kind::SetAccessor => "FunctionExpression",
            Kind::ClassExpression => "ClassExpression",
            Kind::BinaryExpression => {
                if is_logical_expression(n) {
                    "LogicalExpression"
                } else if is_assignment_expression(n) {
                    "AssignmentExpression"
                } else if is_sequence_expression(n) {
                    "SequenceExpression"
                } else {
                    "BinaryExpression"
                }
            }
            Kind::PrefixUnaryExpression => {
                if matches!(
                    n.as_prefix_unary_expression().operator,
                    Kind::PlusPlusToken | Kind::MinusMinusToken
                ) {
                    "UpdateExpression"
                } else {
                    "UnaryExpression"
                }
            }
            Kind::PostfixUnaryExpression => "UpdateExpression",
            Kind::TypeOfExpression | Kind::VoidExpression | Kind::DeleteExpression => {
                "UnaryExpression"
            }
            Kind::AwaitExpression => "AwaitExpression",
            Kind::YieldExpression => "YieldExpression",
            Kind::PropertyAccessExpression | Kind::ElementAccessExpression => "MemberExpression",
            Kind::CallExpression => {
                if n.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    "ImportExpression"
                } else {
                    "CallExpression"
                }
            }
            Kind::NewExpression => "NewExpression",
            Kind::ObjectLiteralExpression => {
                if is_destructuring_pattern(n) {
                    "ObjectPattern"
                } else {
                    "ObjectExpression"
                }
            }
            Kind::ArrayLiteralExpression => {
                if is_destructuring_pattern(n) {
                    "ArrayPattern"
                } else {
                    "ArrayExpression"
                }
            }
            Kind::ConditionalExpression => "ConditionalExpression",
            Kind::ThisKeyword => "ThisExpression",
            Kind::SuperKeyword => "Super",
            Kind::AsExpression => "TSAsExpression",
            Kind::SatisfiesExpression => "TSSatisfiesExpression",
            Kind::TypeAssertionExpression => "TSTypeAssertion",
            Kind::NonNullExpression => "TSNonNullExpression",
            Kind::ExpressionWithTypeArguments => "TSInstantiationExpression",
            Kind::SpreadElement => "SpreadElement",
            Kind::JsxElement | Kind::JsxSelfClosingElement => "JSXElement",
            Kind::JsxFragment => "JSXFragment",
            Kind::JsxText => "JSXText",
            Kind::MetaProperty => "MetaProperty",
            _ => "",
        }
    }

    /// `ESTree` `node.expression` of a `TSAsExpression`, `TSSatisfiesExpression`,
    /// `TSNonNullExpression`, `TSTypeAssertion`, `TSInstantiationExpression`, or `ChainExpression`.
    fn expression_prop(self) -> Option<Self> {
        if self.empty {
            return None;
        }
        if self.chain {
            return Some(Self { n: self.n, chain: false, empty: false });
        }
        let n = self.n?;
        match n.kind() {
            Kind::AsExpression
            | Kind::SatisfiesExpression
            | Kind::NonNullExpression
            | Kind::TypeAssertionExpression
            | Kind::ExpressionWithTypeArguments => Some(view_of(n.expression())),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/// `getLiteralPropValue(attribute)`: the value of an attribute when it can be read as a literal
/// (strings, numbers, booleans, ...). `None` gives `undefined`.
pub fn get_literal_prop_value(attribute: Option<Attribute>) -> Value {
    let Some(attr) = attribute else {
        return Value::undefined();
    };
    match attr.value.kind {
        AttributeValueKind::Null => Value::bool(true),
        AttributeValueKind::Literal => attr.value.node.map_or_else(Value::null, extract_literal),
        AttributeValueKind::Expression => extract_literal_from_container(attr.value.node),
        AttributeValueKind::Element => {
            if let Some(node) = attr.value.node
                && node.kind() == Kind::JsxFragment
            {
                return extract_jsx_fragment(node);
            }
            Value::null()
        }
    }
}

/// `getPropValue(attribute)`: the value most closely associated with the intention of the JSX.
/// `None` gives `undefined`.
pub fn get_prop_value(attribute: Option<Attribute>) -> Value {
    let Some(attr) = attribute else {
        return Value::undefined();
    };
    match attr.value.kind {
        AttributeValueKind::Null => Value::bool(true),
        AttributeValueKind::Literal => attr.value.node.map_or_else(Value::null, extract_literal),
        AttributeValueKind::Expression => extract_from_container(attr.value.node),
        AttributeValueKind::Element => match attr.value.node {
            Some(node) if node.kind() == Kind::JsxFragment => extract_jsx_fragment(node),
            Some(node) => extract_jsx_element(node),
            None => Value::null(),
        },
    }
}

fn extract_from_container(expr: Option<P<Node>>) -> Value {
    let Some(expr) = expr else {
        return Value::null(); // JSXEmptyExpression is not in TYPES
    };
    extract_from(view_of(Some(expr)))
}

fn get_value(n: P<Node>) -> Value {
    extract_full(view_of(Some(n)))
}

fn extract_full(value: Enode) -> Value {
    let e = value.expression_prop().unwrap_or(value);
    extract_from(e)
}

fn extract_from(mut e: Enode) -> Value {
    let mut typ = e.type_name();
    // TypeScript NonNull Expression is wrapped & it would end up in the wrong extractor.
    if !e.chain
        && !e.empty
        && let Some(n) = e.n
        && is_member_expression(n)
        && member_object(n).is_some_and(|obj| obj.kind() == Kind::NonNullExpression)
    {
        typ = "TSNonNullExpression";
    }
    while typ == "TSAsExpression" {
        typ = e.type_name();
        if let Some(inner) = e.expression_prop() {
            e = inner;
        }
    }
    let Some(n) = e.n else {
        return Value::null();
    };
    match typ {
        "Identifier" => extract_identifier(n),
        "Literal" => extract_literal(n),
        "JSXElement" => extract_jsx_element(n),
        "JSXFragment" => extract_jsx_fragment(n),
        "JSXText" => Value::string(jsx_text_raw(n)),
        "TaggedTemplateExpression" => {
            extract_template_literal(n.as_tagged_template_expression().template)
        }
        "TemplateLiteral" => extract_template_literal(n),
        "ArrowFunctionExpression" | "FunctionExpression" => Value::function(),
        "LogicalExpression" => extract_logical(n),
        "MemberExpression" => extract_member(n),
        "ChainExpression" => extract_full(Enode { n: Some(n), chain: false, empty: false }),
        "CallExpression" => extract_call(n),
        "UnaryExpression" => extract_unary(n),
        "ThisExpression" => Value::string("this"),
        "ConditionalExpression" => {
            let c = n.as_conditional_expression();
            if get_value(c.condition).truthy() {
                get_value(c.when_true)
            } else {
                get_value(c.when_false)
            }
        }
        "BinaryExpression" => {
            let b = n.as_binary_expression();
            let left = get_value(b.left);
            let right = get_value(b.right());
            binary_operation(b.operator_token.kind(), &left, &right)
        }
        "ObjectExpression" => extract_object(n),
        "NewExpression" => Value::object(Vec::new()),
        "UpdateExpression" => extract_update(n),
        "ArrayExpression" => extract_array(n),
        "SpreadElement" => Value::undefined(),
        "SequenceExpression" => {
            let items = sequence_expressions(n).into_iter().map(get_value).collect();
            Value::array(items)
        }
        "TSNonNullExpression" => extract_non_null(e),
        "AssignmentExpression" => {
            let b = n.as_binary_expression();
            let op = tsrs_scanner::token_to_string(b.operator_token.kind());
            Value::string(format!(
                "{} {op} {}",
                get_value(b.left).to_js_string(),
                get_value(b.right()).to_js_string()
            ))
        }
        _ => Value::null(),
    }
}

fn extract_literal_from_container(expr: Option<P<Node>>) -> Value {
    let Some(expr) = expr else {
        return Value::null();
    };
    let e = view_of(Some(expr));
    let Some(n) = e.n else {
        return Value::null();
    };
    match e.type_name() {
        "Literal" => {
            let v = extract_literal(n);
            if v.kind == ValueType::Null {
                // Convention for attributes that have null explicitly defined (<div prop={null} /> -> "null").
                return Value::string("null");
            }
            v
        }
        "Identifier" => {
            if n.text() == "undefined" {
                Value::undefined()
            } else {
                Value::null()
            }
        }
        "TemplateLiteral" => extract_template_literal(n),
        "TaggedTemplateExpression" => {
            extract_template_literal(n.as_tagged_template_expression().template)
        }
        "AssignmentExpression" => extract_from(e),
        "UnaryExpression" => {
            let v = extract_unary(n);
            if v.kind == ValueType::Undefined { Value::null() } else { v }
        }
        "UpdateExpression" => {
            let v = extract_update(n);
            if v.kind == ValueType::Undefined { Value::null() } else { v }
        }
        "ArrayExpression" => {
            let array = extract_array(n);
            let items =
                array.items.into_iter().filter(|item| item.kind != ValueType::Null).collect();
            Value::array(items)
        }
        _ => Value::null(),
    }
}

// ---------------------------------------------------------------------------
// Extractors (src/values/**)
// ---------------------------------------------------------------------------

/// The `value` of an `ESTree` `Literal`.
pub fn literal_value(node: P<Node>) -> Value {
    match node.kind() {
        Kind::StringLiteral => {
            if node.parent().is_some_and(|p| p.kind() == Kind::JsxAttribute) {
                Value::string(unescape_string_literal_text(node.text()))
            } else {
                Value::string(node.text())
            }
        }
        Kind::NumericLiteral => Value::number(jsnum::from_string(node.text()).0),
        Kind::BigIntLiteral => {
            let text = node.text().trim_end_matches('n').replace('_', "");
            if let Some(bi) = jsnum::big::Int::set_string(&text, 0) {
                Value::number(bi.float64())
            } else {
                Value::number(f64::NAN)
            }
        }
        Kind::RegularExpressionLiteral => Value::opaque_object(node.text()),
        Kind::TrueKeyword => Value::bool(true),
        Kind::FalseKeyword => Value::bool(false),
        _ => Value::null(),
    }
}

/// `src/values/Literal.js`: the strings `"true"` and `"false"` (any case) become booleans.
fn extract_literal(node: P<Node>) -> Value {
    let v = literal_value(node);
    if v.kind == ValueType::String {
        if v.str_val.eq_ignore_ascii_case("true") {
            return Value::bool(true);
        }
        if v.str_val.eq_ignore_ascii_case("false") {
            return Value::bool(false);
        }
    }
    v
}

/// `expressions/Identifier.js`.
fn extract_identifier(node: P<Node>) -> Value {
    let name = node.text();
    match name {
        "Array" | "Date" | "Number" | "Object" | "String" => Value::builtin_function(name),
        "Infinity" => Value::number(f64::INFINITY),
        "Math" => Value::builtin_object("Math", "[object Math]"),
        "undefined" => Value::undefined(),
        _ => Value::string(name),
    }
}

pub(crate) fn jsx_text_raw(node: P<Node>) -> &'static str {
    let Some(source_file) = ast::get_source_file_of_node(node) else {
        return "";
    };
    let pos = node.pos().expect_source("jsx text pos") as usize;
    let end = node.end().expect_source("jsx text end") as usize;
    source_file.text().get(pos..end).unwrap_or("")
}

/// `value.openingElement.name.name`.
fn jsx_tag_identifier(tag: P<Node>) -> &'static str {
    match tag.kind() {
        Kind::PropertyAccessExpression => "undefined", // JSXMemberExpression has no `name`
        Kind::JsxNamespacedName => "[object Object]",  // `name` is the JSXIdentifier node
        Kind::ThisKeyword => "this",
        _ => tag.text(),
    }
}

/// `[value.children].flat().map(getValue).join('')`.
fn extract_children(nodes: &[P<Node>]) -> String {
    let mut sb = String::new();
    for &child in nodes {
        let v = match child.kind() {
            Kind::JsxText => Value::string(jsx_text_raw(child)),
            Kind::JsxElement | Kind::JsxSelfClosingElement => extract_jsx_element(child),
            Kind::JsxFragment => extract_jsx_fragment(child),
            Kind::JsxExpression => {
                let expr = child.as_jsx_expression();
                if expr.dot_dot_dot_token.is_some() {
                    Value::undefined() // JSXSpreadChild: the JS extractor throws
                } else {
                    extract_from_container(expr.expression)
                }
            }
            _ => Value::undefined(),
        };
        sb.push_str(&join_string(&v));
    }
    sb
}

/// `src/values/JSXElement.js`.
fn extract_jsx_element(node: P<Node>) -> Value {
    let tag = jsx_tag_identifier(opening_element(node).tag_name());
    if node.kind() == Kind::JsxSelfClosingElement {
        return Value::string(format!("<{tag} />"));
    }
    Value::string(format!("<{tag}>{}</{tag}>", extract_children(children(node))))
}

/// `src/values/JSXFragment.js`.
fn extract_jsx_fragment(node: P<Node>) -> Value {
    let kids = children(node);
    if kids.is_empty() {
        return Value::string("<></>");
    }
    Value::string(format!("<>{}</>", extract_children(kids)))
}

/// `TemplateElement`'s `value.raw`: the source text between delimiters.
fn template_element_raw(node: P<Node>) -> &'static str {
    let Some(source_file) = ast::get_source_file_of_node(node) else {
        return "";
    };
    let r = trim_node_range(source_file, node);
    let start = r.pos as usize + 1;
    let mut end = (r.end as usize).saturating_sub(1);
    if matches!(node.kind(), Kind::TemplateHead | Kind::TemplateMiddle) {
        end = end.saturating_sub(1);
    }
    if start > end {
        return "";
    }
    source_file.text().get(start..end).unwrap_or("")
}

/// `expressions/TemplateLiteral.js`: quasis and expressions in source order, expressions rendered
/// as `{name}` / `{Type}`.
fn extract_template_literal(template: P<Node>) -> Value {
    if template.kind() == Kind::NoSubstitutionTemplateLiteral {
        return Value::string(template_element_raw(template));
    }
    let te = template.as_template_expression();
    let mut sb = String::new();
    sb.push_str(template_element_raw(te.head));
    for &span in te.template_spans.nodes() {
        let s = span.as_template_span();
        let e = view_of(Some(s.expression));
        let typ = e.type_name();
        if typ == "Identifier" {
            if let Some(id) = e.n {
                let name = id.text();
                if name == "undefined" {
                    sb.push_str(name);
                } else {
                    let _ = write!(sb, "{{{name}}}");
                }
            }
        } else if typ.contains("Expression") {
            let _ = write!(sb, "{{{typ}}}");
        }
        sb.push_str(template_element_raw(s.literal));
    }
    Value::string(sb)
}

fn extract_logical(n: P<Node>) -> Value {
    let b = n.as_binary_expression();
    let left = get_value(b.left);
    let right = get_value(b.right());
    match b.operator_token.kind() {
        Kind::AmpersandAmpersandToken => {
            if left.truthy() {
                right
            } else {
                left
            }
        }
        Kind::QuestionQuestionToken => {
            if matches!(left.kind, ValueType::Undefined | ValueType::Null) { right } else { left }
        }
        _ => {
            if left.truthy() {
                left
            } else {
                right
            }
        }
    }
}

fn extract_member(n: P<Node>) -> Value {
    let sep = if is_optional(n) { "?." } else { "." };
    let obj = member_object(n).map_or_else(String::new, |o| get_value(o).to_js_string());
    let prop = member_property(n).map_or_else(String::new, |p| get_value(p).to_js_string());
    Value::string(format!("{obj}{sep}{prop}"))
}

fn extract_call(n: P<Node>) -> Value {
    let args: Vec<String> =
        n.arguments().iter().copied().map(|arg| join_string(&get_value(arg))).collect();
    let optional = if is_optional(n) { "?." } else { "" };
    let callee_str = n.expression().map_or_else(String::new, |e| get_value(e).to_js_string());
    Value::string(format!("{callee_str}{optional}({})", args.join(", ")))
}

fn extract_unary(n: P<Node>) -> Value {
    match n.kind() {
        Kind::PrefixUnaryExpression => {
            let p = n.as_prefix_unary_expression();
            match p.operator {
                Kind::MinusToken => Value::number(-to_number(&get_value(p.operand))),
                Kind::PlusToken => Value::number(to_number(&get_value(p.operand))),
                Kind::ExclamationToken => Value::bool(!get_value(p.operand).truthy()),
                Kind::TildeToken => {
                    Value::number(f64::from(!to_int32(to_number(&get_value(p.operand)))))
                }
                _ => Value::undefined(),
            }
        }
        Kind::DeleteExpression => Value::bool(true),
        _ => Value::undefined(),
    }
}

fn extract_update(n: P<Node>) -> Value {
    let (op, operand, prefix) = if n.kind() == Kind::PrefixUnaryExpression {
        let p = n.as_prefix_unary_expression();
        (p.operator, p.operand, true)
    } else {
        let p = n.as_postfix_unary_expression();
        (p.operator, p.operand, false)
    };
    let val = to_number(&get_value(operand));
    let delta = if op == Kind::MinusMinusToken { -1.0 } else { 1.0 };
    if prefix { Value::number(val + delta) } else { Value::number(val) }
}

fn extract_array(n: P<Node>) -> Value {
    let elements = n.as_array_literal_expression().elements.nodes();
    let mut items = Vec::with_capacity(elements.len());
    for &element in elements {
        if element.kind() == Kind::OmittedExpression {
            items.push(Value::undefined());
        } else {
            items.push(get_value(element));
        }
    }
    Value::array(items)
}

fn extract_object(n: P<Node>) -> Value {
    let mut keys: Vec<String> = Vec::new();
    let add = |keys: &mut Vec<String>, key: String| {
        if !keys.contains(&key) {
            keys.push(key);
        }
    };
    for &property in n.as_object_literal_expression().properties.nodes() {
        if property.kind() == Kind::SpreadAssignment {
            let argument = unparen(property.as_spread_assignment().expression);
            if argument.kind() == Kind::ObjectLiteralExpression {
                for key in extract_object(argument).keys {
                    add(&mut keys, key);
                }
            }
            continue;
        }
        if !matches!(
            property.kind(),
            Kind::PropertyAssignment
                | Kind::ShorthandPropertyAssignment
                | Kind::MethodDeclaration
                | Kind::GetAccessor
                | Kind::SetAccessor
        ) {
            continue;
        }
        let Some(mut key) = property.name() else {
            continue;
        };
        if key.kind() == Kind::ComputedPropertyName {
            let Some(expr) = key.expression() else {
                continue;
            };
            key = expr;
        }
        add(&mut keys, get_value(key).to_js_string());
    }
    Value::object(keys)
}

/// `ESTree` `SequenceExpression.expressions`: a left operand that is itself an unparenthesized
/// comma expression is flattened (`typescript-estree`).
fn sequence_expressions(n: P<Node>) -> Vec<P<Node>> {
    let b = n.as_binary_expression();
    let mut out =
        if is_sequence_expression(b.left) { sequence_expressions(b.left) } else { vec![b.left] };
    out.push(b.right());
    out
}

/// `expressions/TSNonNullExpression.js`.
fn extract_non_null(value: Enode) -> Value {
    if value.chain {
        return extract_full(Enode { n: value.n, chain: false, empty: false });
    }
    let Some(n) = value.n else {
        return Value::string("");
    };
    match value.type_name() {
        "Identifier" => return Value::string(n.text()),
        "Literal" => return literal_value(n),
        "TSAsExpression" => return extract_non_null(view_of(n.expression())),
        "CallExpression" => return extract_call(n),
        "ThisExpression" => return Value::string("this"),
        "TSNonNullExpression" => {
            return Value::string(format!(
                "{}!",
                extract_non_null(view_of(n.expression())).to_js_string()
            ));
        }
        "MemberExpression" => {
            let obj = member_object(n)
                .map_or_else(String::new, |o| extract_non_null(view_of(Some(o))).to_js_string());
            let prop = member_property(n)
                .map_or_else(String::new, |p| extract_non_null(view_of(Some(p))).to_js_string());
            let optional = is_optional(n);
            let computed = is_computed_member(n);
            let text = match (computed, optional) {
                (true, true) => format!("{obj}?.[{prop}]"),
                (true, false) => format!("{obj}[{prop}]"),
                (false, true) => format!("{obj}?.{prop}"),
                (false, false) => format!("{obj}.{prop}"),
            };
            return Value::string(text);
        }
        _ => {}
    }
    // Try to fail silently if specs for TSNonNullExpression change.
    if let Some(mut expression) = value.expression_prop() {
        loop {
            if expression.type_name() == "Identifier"
                && let Some(id) = expression.n
            {
                return Value::string(id.text());
            }
            let Some(next) = expression.expression_prop() else {
                break;
            };
            expression = next;
        }
    }
    Value::string("")
}

/// `expressions/BinaryExpression.js`.
fn binary_operation(op: Kind, l: &Value, r: &Value) -> Value {
    match op {
        Kind::EqualsEqualsToken => Value::bool(loose_equals(l, r)),
        Kind::ExclamationEqualsToken => Value::bool(!loose_equals(l, r)),
        Kind::EqualsEqualsEqualsToken => Value::bool(strict_equals(l, r)),
        Kind::ExclamationEqualsEqualsToken => Value::bool(!strict_equals(l, r)),
        Kind::LessThanToken => Value::bool(less_than(l, r).unwrap_or(false)),
        Kind::GreaterThanToken => Value::bool(less_than(r, l).unwrap_or(false)),
        Kind::LessThanEqualsToken => Value::bool(less_than(r, l) == Some(false)),
        Kind::GreaterThanEqualsToken => Value::bool(less_than(l, r) == Some(false)),
        Kind::LessThanLessThanToken => {
            Value::number(jsnum::Number(to_number(l)).left_shift(jsnum::Number(to_number(r))).0)
        }
        Kind::GreaterThanGreaterThanToken => Value::number(
            jsnum::Number(to_number(l)).signed_right_shift(jsnum::Number(to_number(r))).0,
        ),
        Kind::GreaterThanGreaterThanGreaterThanToken => Value::number(
            jsnum::Number(to_number(l)).unsigned_right_shift(jsnum::Number(to_number(r))).0,
        ),
        Kind::PlusToken => {
            let pl = to_primitive(l);
            let pr = to_primitive(r);
            if pl.kind == ValueType::String || pr.kind == ValueType::String {
                return Value::string(format!("{}{}", pl.to_js_string(), pr.to_js_string()));
            }
            Value::number(to_number(&pl) + to_number(&pr))
        }
        Kind::MinusToken => Value::number(to_number(l) - to_number(r)),
        Kind::AsteriskToken => Value::number(to_number(l) * to_number(r)),
        Kind::SlashToken => Value::number(to_number(l) / to_number(r)),
        Kind::PercentToken => Value::number(to_number(l) % to_number(r)),
        Kind::BarToken => {
            Value::number(jsnum::Number(to_number(l)).bitwise_or(jsnum::Number(to_number(r))).0)
        }
        Kind::CaretToken => {
            Value::number(jsnum::Number(to_number(l)).bitwise_xor(jsnum::Number(to_number(r))).0)
        }
        Kind::AmpersandToken => {
            Value::number(jsnum::Number(to_number(l)).bitwise_and(jsnum::Number(to_number(r))).0)
        }
        Kind::InKeyword => {
            let key = to_primitive(l).to_js_string();
            match r.kind {
                ValueType::Object => Value::bool(r.keys.contains(&key)),
                ValueType::Array => {
                    if let Ok(index) = key.parse::<usize>()
                        && index < r.items.len()
                    {
                        return Value::bool(true);
                    }
                    Value::bool(key == "length")
                }
                _ => Value::bool(false),
            }
        }
        Kind::InstanceOfKeyword => {
            if r.kind != ValueType::Function {
                return Value::bool(false);
            }
            match r.name {
                "Array" => Value::bool(l.kind == ValueType::Array),
                "Object" => Value::bool(!is_primitive(l)),
                _ => Value::bool(false),
            }
        }
        _ => Value::undefined(),
    }
}
