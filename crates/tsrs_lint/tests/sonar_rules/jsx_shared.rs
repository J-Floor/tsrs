//! Integration tests for `sonar_rules::shared::jsx`, ported from
//! `internal/sonar/jsx/{accessibility,jsx_ast_utils,jsx,table}_test.go`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use tsrs_ast::{Kind, Node};
use tsrs_compiler::{Context, ProgramOptions, new_compiler_host, new_program};
use tsrs_core::{P, Tristate};
use tsrs_lint::engine::Options;
use tsrs_lint::rule::{Listener, RuleContext, trim_node_range, visit_lint_nodes};
use tsrs_lint::sonar_rules::shared::jsx::{
    A11ySettings, ARIA_ROLES, Attribute, AttributeValueKind, HTML_TAG_NAMES, HiddenState,
    TableCell, Value, ValueType, XHTML_ENTITIES, attributes, children, compute_grid,
    concrete_roles, element_of, element_type, get_conditional_branch_root, get_element_type,
    get_element_type_with_settings, get_first_concrete_role, get_hidden_state,
    get_jsx_short_circuit_nodes, get_literal_prop_value, get_own_hidden_state, get_prop,
    get_prop_value, get_role, get_static_text, has_accessible_name, has_accessible_name_attribute,
    is_argument_of_rendering_call, is_html_element, is_jsx_element, is_jsx_element_named,
    is_jsx_empty_expression, is_jsx_expression_container, is_jsx_identifier_named,
    is_jsx_opening_element, is_presentation_table, jsx_text_value, literal_value, loose_equals,
    opening_element, parse_int, prop_name, property_key_identifier, some_rendered_jsx_descendant,
    strict_equals, to_int32, to_number, unescape_string_literal_text,
};
use tsrs_lint::sonar_rules::shared::{get_parent, is_logical_expression};
use tsrs_tsoptions::{self as tsoptions, ParseConfigHost};
use tsrs_vfs::{FS, bundled, vfstest};

// ---------------------------------------------------------------------------
// Harness (ported from harness_test.go)
// ---------------------------------------------------------------------------

struct ParseConfigHostImpl {
    fs: Arc<dyn FS>,
}

impl ParseConfigHost for ParseConfigHostImpl {
    fn fs(&self) -> &dyn FS {
        &*self.fs
    }
    #[expect(
        clippy::unnecessary_literal_bound,
        reason = "ParseConfigHost trait method returns &str"
    )]
    fn get_current_directory(&self) -> &str {
        "/"
    }
}

const OPENING_KINDS: &[Kind] = &[Kind::JsxOpeningElement, Kind::JsxSelfClosingElement];
const ELEMENT_KINDS: &[Kind] = &[Kind::JsxElement, Kind::JsxSelfClosingElement];

fn collect(
    code: &str,
    kinds: &[Kind],
    mut visit: impl FnMut(&mut RuleContext<'_>, P<Node>) -> Option<String>,
) -> Vec<String> {
    let files = [
        ("/file.tsx", code),
        (
            "/tsconfig.json",
            r#"{"compilerOptions":{"jsx":"preserve","target":"esnext","strict":true,"noLib":true,"types":[]},"files":["file.tsx"]}"#,
        ),
    ];
    let fs: Arc<dyn FS> =
        Arc::new(bundled::wrap_fs(Arc::new(vfstest::from_map(files.iter().copied(), false))));
    let host = new_compiler_host("/", Arc::clone(&fs), &bundled::lib_path(), None, None, None);
    let config_host = ParseConfigHostImpl { fs };
    let (parsed, errors) = tsoptions::get_parsed_command_line_of_config_file(
        "/tsconfig.json",
        None,
        None,
        &config_host,
        None,
    );
    assert!(errors.is_empty(), "tsconfig parse errors: {errors:?}");
    let mut opts = ProgramOptions::new(P::new(parsed.expect("parsed config")), host);
    opts.single_threaded = Tristate::True;
    let program = new_program(&Context::default(), opts).expect("program creation");
    program.bind_source_files();
    let ctx = Context::default();
    let mut checker = program.get_type_checker(&ctx);
    let file = program.get_source_file("/file.tsx").expect("file.tsx in program");
    let mut diagnostics = Vec::new();
    let mut results = Vec::new();
    visit_lint_nodes(file, &mut |listener, node| {
        if let Listener::Enter(kind) = listener
            && kinds.contains(&kind)
        {
            let mut rule_ctx = RuleContext {
                source_file: file,
                program,
                checker: &mut checker,
                rule_name: "sonar-jsx-helper-test",
                options: Options::default(),
                diagnostics: &mut diagnostics,
            };
            if let Some(res) = visit(&mut rule_ctx, node) {
                results.push(res);
            }
        }
    });
    results
}

fn statement_elements(
    code: &str,
    mut visit: impl FnMut(&mut RuleContext<'_>, P<Node>) -> String,
) -> Vec<String> {
    collect(code, OPENING_KINDS, |ctx, opening| {
        let element = element_of(opening);
        if element.parent().is_none_or(|p| p.kind() != Kind::ExpressionStatement) {
            return None;
        }
        Some(visit(ctx, opening))
    })
}

fn visit_tags(
    code: &str,
    name: &str,
    mut visit: impl FnMut(&mut RuleContext<'_>, P<Node>) -> String,
) -> Vec<String> {
    collect(code, OPENING_KINDS, |ctx, opening| {
        if element_type(opening) != name {
            return None;
        }
        Some(visit(ctx, opening))
    })
}

fn visit_elements(
    code: &str,
    visit: impl FnMut(&mut RuleContext<'_>, P<Node>) -> Option<String>,
) -> Vec<String> {
    collect(code, ELEMENT_KINDS, visit)
}

fn node_text(ctx: &RuleContext<'_>, node: Option<P<Node>>) -> String {
    let Some(node) = node else {
        return "<nil>".to_owned();
    };
    let r = trim_node_range(ctx.source_file, node);
    ctx.source_file.text()[r.pos as usize..r.end as usize].to_owned()
}

fn assert_results(got: &[String], want: &[&str]) {
    let got_refs: Vec<&str> = got.iter().map(String::as_str).collect();
    assert_eq!(got_refs, want);
}

fn repr(v: &Value) -> String {
    match v.kind {
        ValueType::String => format!("{:?}", v.str_val),
        ValueType::Array => {
            let parts: Vec<String> = v.items.iter().map(repr).collect();
            format!("[{}]", parts.join(","))
        }
        ValueType::Object => {
            if v.str_val.is_empty() {
                format!("{{{}}}", v.keys.join(","))
            } else {
                format!("object({})", v.str_val)
            }
        }
        ValueType::Function => "function".to_owned(),
        ValueType::Undefined | ValueType::Null | ValueType::Bool | ValueType::Number => {
            v.to_js_string()
        }
    }
}

fn repeat_lines(lines: &[&str]) -> String {
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn foo_values(cases: &[(&str, &str)], get: fn(Option<Attribute>) -> Value) {
    let lines: Vec<String> = cases.iter().map(|&(code, _)| format!("{code};")).collect();
    let code = format!("{}\n", lines.join("\n"));
    let got =
        statement_elements(&code, |_ctx, opening| repr(&get(get_prop(attributes(opening), "foo"))));
    assert_eq!(got.len(), cases.len(), "got {} results {got:?}, want {}", got.len(), cases.len());
    for (idx, &(src, want)) in cases.iter().enumerate() {
        assert_eq!(got[idx], want, "{src}: got {}, want {want}", got[idx]);
    }
}

// ---------------------------------------------------------------------------
// accessibility_test.go
// ---------------------------------------------------------------------------

#[test]
fn test_get_first_concrete_role() {
    let cases = [
        ("  unknown WIDGET SEPARATOR  ", Some("separator")),
        ("separator presentation", Some("separator")),
        ("presentation separator", Some("presentation")),
        ("range slider separator", Some("slider")),
        ("none separator", Some("none")),
        ("", None),
        ("unknown widget", None),
        ("doc-abstract", Some("doc-abstract")),
        ("graphics-document", Some("graphics-document")),
        ("command", None),
        ("\u{00A0}button\u{2003}", Some("button")),
    ];
    for &(input, want) in &cases {
        let got = get_first_concrete_role(input);
        assert_eq!(got.as_deref(), want, "get_first_concrete_role({input:?})");
    }
    assert_eq!(ARIA_ROLES.len(), 139);
    assert_eq!(concrete_roles().len(), 127);
}

#[test]
fn test_get_role() {
    let code = repeat_lines(&[
        r#"<div role="LISTBOX" />;"#,
        r#"<div role={"OPTION"} />;"#,
        "<div />;",
        "<div role={role} />;",
        "<div role />;",
        r#"<div role="true" />;"#,
        "<div role={`Tab`} />;",
    ]);
    let got = statement_elements(&code, |_ctx, opening| match get_role(opening) {
        Some(role) => format!("{role:?} true"),
        None => r#""" false"#.to_owned(),
    });
    assert_results(
        &got,
        &[
            r#""listbox" true"#,
            r#""option" true"#,
            r#""" false"#,
            r#""" false"#,
            r#""" false"#,
            r#""" false"#,
            r#""tab" true"#,
        ],
    );
}

#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "JS template literal test fixture contains ${name}"
)]
#[test]
fn test_has_accessible_name_attribute() {
    let cases = [
        (r#"<img alt="Description" />"#, "alt", true),
        (r#"<div aria-label={"Description"} />"#, "aria-label", true),
        ("<div aria-labelledby={labelId} />", "aria-labelledby", true),
        ("<div aria-label={`Description for ${name}`} />", "aria-label", true),
        ("<div />", "aria-label", false),
        (r#"<div aria-label="   " />"#, "aria-label", false),
        ("<div aria-label={null} />", "aria-label", false),
        ("<div aria-label={undefined} />", "aria-label", false),
        ("<div aria-label={``} />", "aria-label", false),
        ("<div aria-label />", "aria-label", false),
        ("<div aria-label={`  `} />", "aria-label", false),
        (r#"<div aria-label={"  "} />"#, "aria-label", false),
        (r#"<div {...{ "aria-label": "x" }} />"#, "aria-label", false),
        (r#"<div {...{ ariaLabel: "x" }} />"#, "ariaLabel", true),
        (r#"<div aria-label={a ? "x" : "y"} />"#, "aria-label", true),
        ("<div aria-label={-1} />", "aria-label", false),
    ];
    for &(code, name, want) in &cases {
        let got = statement_elements(&format!("{code};\n"), |_ctx, opening| {
            has_accessible_name_attribute(attributes(opening), name).to_string()
        });
        assert_eq!(got, vec![want.to_string()], "{code}");
    }
}

#[test]
fn test_is_presentation_table() {
    let cases = [
        (r#"<table role="presentation" />"#, true),
        (r#"<table role="none" />"#, true),
        (r#"<table role="NONE" />"#, true),
        (r#"<table role={"presentation"} />"#, true),
        ("<table role={`none`} />", true),
        (r#"<table role={["none"]} />"#, true),
        (r#"<table role={["none", null]} />"#, true),
        (r#"<Table role="none" />"#, true),
        (r#"<table {...{ role: "none" }} />"#, true),
        (r#"<table role="grid" />"#, false),
        ("<table />", false),
        ("<table role />", false),
        ("<table role={x} />", false),
        ("<table role={undefined} />", false),
        (r#"<div role="presentation" />"#, false),
        (r#"<table role="none presentation" />"#, false),
        (r#"<table role={["none", "x"]} />"#, false),
    ];
    for &(code, want) in &cases {
        let got = statement_elements(&format!("{code};\n"), |_ctx, opening| {
            is_presentation_table(opening).to_string()
        });
        assert_eq!(got, vec![want.to_string()], "{code}");
    }
}

#[test]
fn test_get_element_type() {
    let code = repeat_lines(&[
        "<div />;",
        "<Foo.Bar />;",
        r#"<Box as="table" />;"#,
        r#"<Box as="TABLE" />;"#,
        "<Box as={x} />;",
        r#"<Heading as="h1" />;"#,
        "<MyTable />;",
    ]);
    let run = |settings: &A11ySettings| {
        statement_elements(&code, |_ctx, opening| get_element_type_with_settings(opening, settings))
    };
    assert_results(
        &statement_elements(&code, |_ctx, opening| get_element_type(opening)),
        &["div", "Foo.Bar", "Box", "Box", "Box", "Heading", "MyTable"],
    );
    assert_results(
        &run(&A11ySettings { polymorphic_prop_name: "as".to_owned(), ..A11ySettings::default() }),
        &["div", "Foo.Bar", "table", "TABLE", "Box", "h1", "MyTable"],
    );
    assert_results(
        &run(&A11ySettings {
            polymorphic_prop_name: "as".to_owned(),
            polymorphic_allow_list: Some(vec!["Box".to_owned()]),
            components: None,
        }),
        &["div", "Foo.Bar", "table", "TABLE", "Box", "Heading", "MyTable"],
    );
    assert_results(
        &run(&A11ySettings {
            polymorphic_prop_name: "as".to_owned(),
            polymorphic_allow_list: Some(Vec::new()),
            components: None,
        }),
        &["div", "Foo.Bar", "Box", "Box", "Box", "Heading", "MyTable"],
    );
    assert_results(
        &run(&A11ySettings {
            polymorphic_prop_name: String::new(),
            polymorphic_allow_list: None,
            components: Some(BTreeMap::from([
                ("MyTable".to_owned(), "table".to_owned()),
                ("Box".to_owned(), "div".to_owned()),
            ])),
        }),
        &["div", "Foo.Bar", "div", "div", "div", "Heading", "table"],
    );
    assert_results(
        &run(&A11ySettings {
            polymorphic_prop_name: "as".to_owned(),
            polymorphic_allow_list: None,
            components: Some(BTreeMap::from([("table".to_owned(), "grid".to_owned())])),
        }),
        &["div", "Foo.Bar", "grid", "TABLE", "Box", "h1", "MyTable"],
    );
}

#[test]
fn test_get_hidden_state() {
    let cases = [
        (r#"<div aria-hidden="true"><a /></div>;"#, HiddenState::Hidden),
        (r#"<div aria-hidden="TRUE"><a /></div>;"#, HiddenState::Hidden),
        ("<div aria-hidden><a /></div>;", HiddenState::Hidden),
        ("<div aria-hidden={true}><a /></div>;", HiddenState::Hidden),
        ("<div aria-hidden={false}><a /></div>;", HiddenState::Visible),
        (r#"<div aria-hidden="false"><a /></div>;"#, HiddenState::Visible),
        ("<div aria-hidden={x}><a /></div>;", HiddenState::Unknown),
        ("<div hidden><a /></div>;", HiddenState::Hidden),
        (r#"<div hidden="false"><a /></div>;"#, HiddenState::Hidden),
        ("<div hidden={false}><a /></div>;", HiddenState::Visible),
        ("<div hidden={0}><a /></div>;", HiddenState::Visible),
        ("<div hidden={x}><a /></div>;", HiddenState::Unknown),
        ("<div style={{ display: 'none' }}><a /></div>;", HiddenState::Hidden),
        ("<div style={{ display: ' NONE ' }}><a /></div>;", HiddenState::Hidden),
        ("<div style={{ display: 'block' }}><a /></div>;", HiddenState::Visible),
        ("<div style={x}><a /></div>;", HiddenState::Visible),
        (r#"<div style="display: none"><a /></div>;"#, HiddenState::Visible),
        (r#"<div aria-hidden="true"><span><p><a /></p></span></div>;"#, HiddenState::Hidden),
        (
            r#"<div aria-hidden="true"><span aria-hidden={x}><a /></span></div>;"#,
            HiddenState::Hidden,
        ),
        ("<div aria-hidden={x}><span><a /></span></div>;", HiddenState::Unknown),
        ("<div aria-hidden={x}><span hidden><a /></span></div>;", HiddenState::Hidden),
        ("<div><a /></div>;", HiddenState::Visible),
        (r#"<a aria-hidden="true" />;"#, HiddenState::Hidden),
        ("<a hidden />;", HiddenState::Hidden),
        (r#"<div aria-hidden="true"><a href="x" /></div>;"#, HiddenState::Hidden),
        (r#"<div title={<b aria-hidden="true"><a /></b>}><a /></div>;"#, HiddenState::Visible),
        (r#"<div aria-hidden="true" title={<a />} />;"#, HiddenState::Hidden),
        (r#"<div aria-hidden="true">{items.map(i => <a />)}</div>;"#, HiddenState::Hidden),
        ("<div {...{ hidden: true }}><a /></div>;", HiddenState::Hidden),
        ("<div {...props}><a /></div>;", HiddenState::Visible),
    ];
    for &(code, want) in &cases {
        let got = visit_tags(&format!("{code}\n"), "a", |ctx, opening| {
            get_hidden_state(opening, ctx).as_str().to_owned()
        });
        assert_eq!(got.last().map(String::as_str), Some(want.as_str()), "{code}: got {got:?}");
    }
    let resolved_code = "const h = true;\nconst s = { display: 'none' };\n<div hidden={h}><a /></div>;\n<div style={s}><a /></div>;\n";
    let got = visit_tags(resolved_code, "a", |ctx, opening| {
        get_hidden_state(opening, ctx).as_str().to_owned()
    });
    assert_results(&got, &["hidden", "hidden"]);
}

#[test]
fn test_get_own_hidden_state() {
    let code = repeat_lines(&[
        r#"<div aria-hidden="true" />;"#,
        "<div aria-hidden={x} />;",
        "<div />;",
        r#"<div style={{display: "none"}} />;"#,
        "<div hidden aria-hidden={x} />;",
    ]);
    let got = statement_elements(&code, |ctx, opening| {
        get_own_hidden_state(attributes(opening), ctx).as_str().to_owned()
    });
    assert_results(&got, &["hidden", "unknown", "visible", "hidden", "hidden"]);
}

#[test]
fn test_has_accessible_name() {
    let cases = [
        (r#"<svg aria-label="x"><circle /></svg>"#, true),
        (r#"<svg aria-labelledby="x"></svg>"#, true),
        ("<svg><title>Chart</title></svg>", true),
        ("<svg><circle /><title>Chart</title></svg>", true),
        ("<svg><title>  </title></svg>", false),
        ("<svg><title></title></svg>", false),
        ("<svg><title>{name}</title></svg>", true),
        ("<svg><title>{undefined}</title></svg>", false),
        (r#"<svg><title>{""}</title></svg>"#, false),
        ("<svg><title>{/* c */}</title></svg>", false),
        ("<svg><title>&nbsp;x</title></svg>", true),
        ("<svg><g><title>Chart</title></g></svg>", false),
        ("<svg><Title>Chart</Title></svg>", false),
        ("<svg />", false),
        ("<svg></svg>", false),
    ];
    for &(code, want) in &cases {
        let got = visit_tags(&format!("{code};\n"), "svg", |_ctx, opening| {
            has_accessible_name(opening).to_string()
        });
        assert_eq!(got, vec![want.to_string()], "{code}");
    }
}

// ---------------------------------------------------------------------------
// jsx_ast_utils_test.go
// ---------------------------------------------------------------------------

#[test]
fn test_get_literal_prop_value() {
    foo_values(
        &[
            ("<div foo />", "true"),
            (r#"<div foo="bar" />"#, r#""bar""#),
            (r#"<div foo={"bar"} />"#, r#""bar""#),
            ("<div foo={1} />", "1"),
            (r#"<div foo="true" />"#, "true"),
            (r#"<div foo="TrUE" />"#, "true"),
            (r#"<div foo="false" />"#, "false"),
            (r#"<div foo="FaLsE" />"#, "false"),
            ("<div foo={null} />", r#""null""#),
            ("<div foo={<bar />} />", "null"),
            ("<div foo={bar} />", "null"),
            ("<div foo={undefined} />", "undefined"),
            ("<div foo={abc?.def} />", "null"),
            ("<div foo={`bar ${baz}`} />", r#""bar {baz}""#),
            ("<div foo={`bar ${undefined}`} />", r#""bar undefined""#),
            ("<div foo={noop`bar ${baz}`} />", r#""bar {baz}""#),
            ("<div foo={noop`bar ${undefined}`} />", r#""bar undefined""#),
            (r#"<div foo={ () => { return "bar"; }} />"#, "null"),
            (r#"<div foo={ function() { return "bar"; } } />"#, "null"),
            ("<div foo={bar && baz} />", "null"),
            ("<div foo={bar || baz} />", "null"),
            ("<div foo={bar.baz} />", "null"),
            ("<div foo={bar()} />", "null"),
            ("<div foo={-42} />", "-42"),
            ("<div foo={+42} />", "42"),
            ("<div foo={!bar} />", "false"),
            ("<div foo={~bar} />", "-1"),
            ("<div foo={delete x} />", "true"),
            ("<div foo={void x} />", "null"),
            ("<div foo={typeof x} />", "null"),
            ("<div foo={this} />", "null"),
            ("<div foo={bar ? baz : bam} />", "null"),
            (r#"<div foo={1 == "1"} />"#, "null"),
            (r#"<div foo={ { bar: "baz" } } />"#, "null"),
            ("<div foo={new Bar()} />", "null"),
            (r#"<div foo={["bar", 42, null]} />"#, r#"["bar",42]"#),
            ("<div foo={[]} />", "[]"),
            ("<div foo={import.meta.env.whyIsThisNotOnProcess} />", "null"),
            ("<div foo={bar!} />", "null"),
            ("<div foo={(bar!)!} />", "null"),
            ("<div foo={bar as any} />", "null"),
            ("<a foo={this.props.href!}>Download</a>", "null"),
        ],
        get_literal_prop_value,
    );
}

#[test]
fn test_get_literal_prop_value_nan() {
    let cases = [
        "<div foo={-bar} />",
        "<div foo={+bar} />",
        "<div foo={++bar} />",
        "<div foo={--bar} />",
        "<div foo={bar++} />",
        "<div foo={bar--} />",
    ];
    for &c in &cases {
        let got = statement_elements(&format!("{c};\n"), |_ctx, opening| {
            let v = get_literal_prop_value(get_prop(attributes(opening), "foo"));
            if v.kind == ValueType::Number && v.number.is_nan() {
                "NaN".to_owned()
            } else {
                repr(&v)
            }
        });
        assert_results(&got, &["NaN"]);
    }
}

#[test]
fn test_get_prop_value() {
    foo_values(
        &[
            ("<div foo />", "true"),
            (r#"<div foo="bar" />"#, r#""bar""#),
            (r#"<div foo={"bar"} />"#, r#""bar""#),
            ("<div foo={1} />", "1"),
            (r#"<div foo="true" />"#, "true"),
            (r#"<div foo="false" />"#, "false"),
            ("<div foo={<bar />} />", r#""<bar />""#),
            ("<div foo={<bar><baz />foo</bar>} />", r#""<bar><baz />foo</bar>""#),
            ("<div foo={<></>} />", r#""<></>""#),
            ("<div foo={<><div />abc</>} />", r#""<><div />abc</>""#),
            ("<div foo={bar} />", r#""bar""#),
            ("<div foo={undefined} />", "undefined"),
            ("<div foo={String} />", "function"),
            ("<div foo={Array} />", "function"),
            ("<div foo={Date} />", "function"),
            ("<div foo={Infinity} />", "Infinity"),
            ("<div foo={Math} />", "object([object Math])"),
            ("<div foo={Number} />", "function"),
            ("<div foo={Object} />", "function"),
            ("<div foo={`bar ${baz}`} />", r#""bar {baz}""#),
            ("<div foo={`bar ${undefined}`} />", r#""bar undefined""#),
            ("<div foo={`bar ${baz()}`} />", r#""bar {CallExpression}""#),
            ("<div foo={`bar ${<baz />}`} />", r#""bar ""#),
            ("<div foo={noop`bar ${baz}`} />", r#""bar {baz}""#),
            ("<div foo={noop`bar ${undefined}`} />", r#""bar undefined""#),
            ("<div foo={noop`bar ${baz()}`} />", r#""bar {CallExpression}""#),
            ("<div foo={noop`bar ${<baz />}`} />", r#""bar ""#),
            (r#"<div foo={ () => { return "bar"; }} />"#, "function"),
            (r#"<div foo={ function() { return "bar"; } } />"#, "function"),
            ("<div foo={bar && baz} />", r#""baz""#),
            ("<div foo={undefined && undefined} />", "undefined"),
            ("<div foo={bar || baz} />", r#""bar""#),
            ("<div foo={undefined || baz} />", r#""baz""#),
            ("<div foo={undefined || undefined} />", "undefined"),
            ("<div foo={bar ?? baz} />", r#""bar""#),
            ("<div foo={undefined ?? baz} />", r#""baz""#),
            ("<div foo={undefined ?? undefined} />", "undefined"),
            ("<div foo={null ?? undefined} />", "undefined"),
            ("<div foo={undefined ?? null} />", "null"),
            ("<div foo={null ?? null} />", "null"),
            ("<div foo={bar.baz} />", r#""bar.baz""#),
            ("<div foo={bar?.baz} />", r#""bar?.baz""#),
            ("<div foo={bar.baz?.(quux)} />", r#""bar.baz?.(quux)""#),
            ("<div foo={bar()} />", r#""bar()""#),
            ("<div foo={bar.call()} />", r#""bar.call()""#),
            ("<div foo={-42} />", "-42"),
            ("<div foo={+42} />", "42"),
            ("<div foo={!bar} />", "false"),
            ("<div foo={~bar} />", "-1"),
            ("<div foo={delete x} />", "true"),
            ("<div foo={void x} />", "undefined"),
            ("<div foo={typeof x} />", "undefined"),
            ("<div foo={this} />", r#""this""#),
            ("<div foo={bar ? baz : bam} />", r#""baz""#),
            ("<div foo={undefined ? baz : bam} />", r#""bam""#),
            ("<div foo={(1 > 2) ? baz : bam} />", r#""bam""#),
            (r#"<div foo={1 == "1"} />"#, "true"),
            ("<div foo={1 == bar} />", "false"),
            (r#"<div foo={1 != "2"} />"#, "true"),
            (r#"<div foo={1 != "1"} />"#, "false"),
            ("<div foo={1 === 1} />", "true"),
            (r#"<div foo={1 === "1"} />"#, "false"),
            (r#"<div foo={1 !== "1"} />"#, "true"),
            ("<div foo={1 !== 1} />", "false"),
            ("<div foo={1 < 2} />", "true"),
            ("<div foo={1 < 0} />", "false"),
            ("<div foo={1 > 0} />", "true"),
            ("<div foo={1 > 2} />", "false"),
            ("<div foo={1 <= 1} />", "true"),
            ("<div foo={1 <= 0} />", "false"),
            ("<div foo={1 >= 1} />", "true"),
            ("<div foo={1 >= 2} />", "false"),
            ("<div foo={1 << 2} />", "4"),
            ("<div foo={1 >> 2} />", "0"),
            ("<div foo={2 >>> 1} />", "1"),
            ("<div foo={1 + 1} />", "2"),
            ("<div foo={1 - 1} />", "0"),
            ("<div foo={10 * 10} />", "100"),
            ("<div foo={10 / 2} />", "5"),
            ("<div foo={10 % 3} />", "1"),
            ("<div foo={10 | 1} />", "11"),
            ("<div foo={10 ^ 1} />", "11"),
            ("<div foo={10 & 1} />", "0"),
            ("<div foo={foo in bar} />", "false"),
            ("<div foo={{} instanceof Object} />", "true"),
            (r#"<div foo={"bar" instanceof Baz} />"#, "false"),
            (r#"<div foo={ { bar: "baz" } } />"#, "{bar}"),
            (
                r#"<div foo={{bar: "baz", ...{baz: "bar", foo: {...{bar: "meh"}}}}} />"#,
                "{bar,baz,foo}",
            ),
            ("<div foo={{ pathname: manageRoute, state: {...data}}} />", "{pathname,state}"),
            ("<div foo={new Bar()} />", "{}"),
            (r#"<div foo={["bar", 42, , null]} />"#, r#"["bar",42,undefined,null]"#),
            ("<div foo={[...this.props.params, bar]} />", r#"[undefined,"bar"]"#),
            ("<div foo={[]} />", "[]"),
            ("<div foo={foo = bar} />", r#""foo = bar""#),
            ("<div foo={foo += bar} />", r#""foo += bar""#),
            ("<div foo={bar!} />", r#""bar!""#),
            ("<div foo={(bar!)!} />", r#""bar!!""#),
            ("<div foo={bar as any} />", r#""bar""#),
            ("<div foo={bar!.bar} />", r#""bar!.bar""#),
            ("<div foo={bar()!.bar} />", r#""bar()!.bar""#),
            ("<div foo={bar!.bar!} />", r#""bar!.bar!""#),
            ("<div foo={bar.bar!} />", r#""bar.bar!""#),
            ("<div foo={bar.bar.bar!} />", r#""bar.bar.bar!""#),
            ("<div foo={bar!.bar.bar!} />", r#""bar!.bar.bar!""#),
            ("<div foo={(bar!.bar)!} />", r#""bar!.bar!""#),
            ("<div foo={(bar as Bar).baz!} />", r#""bar.baz!""#),
            ("<div foo={(bar.bar)!} />", r#""bar.bar!""#),
            ("<div foo={(bar!.bar.bar!)!} />", r#""bar!.bar.bar!!""#),
            ("<a foo={this.props.href!}>Download</a>", r#""this.props.href!""#),
            ("<Link foo={data![0].url} />", r#""data![0].url""#),
            ("<img foo={images?.footer as string} />", r#""images?.footer""#),
        ],
        get_prop_value,
    );
}

#[test]
fn test_get_prop_value_nested_fragments() {
    let code = "<Hello\n  role=\"checkbox\"\n  foo={<>\n    <div>Hello</div>\n    <>\n      <div>There</div>\n    </>\n  </>}\n/>;\n";
    let got = statement_elements(code, |_ctx, opening| {
        get_prop_value(get_prop(attributes(opening), "foo")).to_js_string()
    });
    assert_results(
        &got,
        &["<>\n    <div>Hello</div>\n    <>\n      <div>There</div>\n    </>\n  </>"],
    );
}

#[test]
fn test_element_type() {
    let code = repeat_lines(&[
        "<div />;",
        "<Slider />;",
        "<UX.Slider />;",
        "<UX:Slider />;",
        "<UX.Slider.Blue.Light />;",
        "<this.Component />;",
        "<>foo</>;",
        "<Hello\n  role=\"checkbox\"\n  frag={\n    <>\n      <div>Hello</div>\n      <>\n        <div>There</div>\n      </>\n    </>\n  }\n/>;",
    ]);
    let got = collect(&code, OPENING_KINDS, |_ctx, opening| {
        if element_of(opening).parent().is_none_or(|p| p.kind() != Kind::ExpressionStatement) {
            return None;
        }
        Some(element_type(opening))
    });
    assert_results(
        &got,
        &[
            "div",
            "Slider",
            "UX.Slider",
            "UX:Slider",
            "UX.Slider.Blue.Light",
            "this.Component",
            "Hello",
        ],
    );
}

#[test]
fn test_get_prop() {
    let cases = [
        ("<div />", "id", "none"),
        (r#"<div id="foo" />"#, "id", "id"),
        (r#"<div {...{ id: "foo" }} />"#, "ID", "id=literal:foo"),
        ("<div {...{ id }} />", "id", "id=expression:id"),
        ("<div {...{ key }} />", "key", "none"),
        ("<div {...props} />", "id", "none"),
        ("<div {...{ ...props }} />", "id", "none"),
        (r#"<div ID="foo" />"#, "id", "ID"),
        (r#"<div {...{ id: "foo" }} />"#, "id", "id=literal:foo"),
        (r#"<div {...{ 'id': "foo" }} />"#, "id", "none"),
        (r#"<div {...{ [id]: "foo" }} />"#, "id", "id=literal:foo"),
        ("<div {...{ id() {} }} />", "id", "id=expression:id() {}"),
        (r#"<div a="1" {...{ id: 5 }} id="x" />"#, "id", "id=literal:5"),
        ("<div aria-hidden />", "aria-hidden", "aria-hidden=null"),
        (r#"<div xlink:href="x" />"#, "xlink:href", "xlink:href"),
        ("<div a={<b />} />", "a", "a=expression:<b />"),
        ("<div a=<b /> />", "a", "a=element"),
    ];
    for &(code, prop, want) in &cases {
        let got = statement_elements(&format!("{code};\n"), |ctx, opening| {
            let Some(attr) = get_prop(attributes(opening), prop) else {
                return "none".to_owned();
            };
            let name = if attr.node.kind() == Kind::JsxAttribute {
                prop_name(attr.node)
            } else {
                property_key_identifier(attr.node).expect("key identifier").text().to_owned()
            };
            match attr.value.kind {
                AttributeValueKind::Null => {
                    if want == format!("{name}=null") {
                        want.to_owned()
                    } else {
                        name
                    }
                }
                AttributeValueKind::Literal => {
                    if attr.node.kind() == Kind::JsxAttribute {
                        name
                    } else {
                        let val = attr
                            .value
                            .node
                            .map_or_else(String::new, |n| literal_value(n).to_js_string());
                        format!("{name}=literal:{val}")
                    }
                }
                AttributeValueKind::Expression => {
                    format!("{name}=expression:{}", node_text(ctx, attr.value.node))
                }
                AttributeValueKind::Element => format!("{name}=element"),
            }
        });
        assert_eq!(got, vec![want.to_owned()], "{code}");
    }
}

#[test]
fn test_unescape_string_literal_text() {
    let cases = [
        ("a &amp; b", "a & b"),
        ("&lt;&gt;&quot;", r#"<>""#),
        ("&#65;&#x42;&#X43;", "AB&#X43;"),
        ("&nbsp;", "\u{00A0}"),
        ("&unknown;", "&unknown;"),
        ("&#1114112;", "&#1114112;"),
        ("&#99999999999999;", "&#99999999999999;"),
        ("&amp", "&amp"),
        ("&amp;amp;", "&amp;"),
        ("no entity", "no entity"),
        ("&euro;&hearts;", "\u{20AC}\u{2665}"),
        ("&#0;", "\0"),
        ("&constructor;", "&constructor;"),
    ];
    for &(input, want) in &cases {
        assert_eq!(unescape_string_literal_text(input), want, "input={input:?}");
    }
    assert_eq!(XHTML_ENTITIES.len(), 253);
}

#[test]
fn test_jsx_attribute_string_entities_are_decoded() {
    let code = repeat_lines(&[
        r#"<div foo="a &amp; b" />;"#,
        r#"<div foo={"a &amp; b"} />;"#,
        "<div foo='&#x41;&lt;' />;",
        r#"<div {...{ foo: "&amp;" }} />;"#,
    ]);
    let got = statement_elements(&code, |_ctx, opening| {
        repr(&get_literal_prop_value(get_prop(attributes(opening), "foo")))
    });
    assert_results(&got, &[r#""a & b""#, r#""a &amp; b""#, r#""A<""#, r#""&amp;""#]);
}

#[test]
fn test_parse_int() {
    let cases = [
        ("2", "2"),
        (" 3", "3"),
        ("4abc", "4"),
        ("abc", "NaN"),
        ("", "NaN"),
        ("-5", "-5"),
        ("+6", "6"),
        ("0x10", "16"),
        ("0XfF", "255"),
        ("0x", "NaN"),
        ("1.9", "1"),
        ("1e3", "1"),
        ("null", "NaN"),
        ("true", "NaN"),
        ("\u{00A0}7", "7"),
        ("99999999999999999999", "100000000000000000000"),
        ("-0", "0"),
        ("undefined", "NaN"),
    ];
    for &(input, want) in &cases {
        let got = parse_int(input);
        let s = if got.is_nan() { "NaN".to_owned() } else { Value::number(got).to_js_string() };
        assert_eq!(s, want, "parse_int({input:?})");
    }
}

#[test]
fn test_value_model() {
    let strs = [
        ("undefined", Value::undefined()),
        ("null", Value::null()),
        ("true", Value::bool(true)),
        ("NaN", Value::number(f64::NAN)),
        ("0", Value::number(-0.0)),
        ("1e+21", Value::number(1e21)),
        ("1,2", Value::array(vec![Value::number(1.0), Value::number(2.0)])),
        (",a,", Value::array(vec![Value::null(), Value::string("a"), Value::undefined()])),
        ("", Value::array(Vec::new())),
        ("[object Object]", Value::object(Vec::new())),
        ("function", Value::function()),
    ];
    for (want, v) in &strs {
        assert_eq!(&v.to_js_string(), want);
    }

    let truthy_cases = [
        (Value::undefined(), false),
        (Value::null(), false),
        (Value::string(""), false),
        (Value::string("false"), true),
        (Value::number(0.0), false),
        (Value::number(f64::NAN), false),
        (Value::number(-1.0), true),
        (Value::array(Vec::new()), true),
        (Value::object(Vec::new()), true),
    ];
    for (v, want) in &truthy_cases {
        assert_eq!(v.truthy(), *want, "truthy({})", repr(v));
    }

    assert!(loose_equals(&Value::number(1.0), &Value::string("1")));
    assert!(!loose_equals(&Value::null(), &Value::number(0.0)));
    assert!(loose_equals(&Value::null(), &Value::undefined()));
    assert!(loose_equals(&Value::array(vec![Value::number(1.0)]), &Value::number(1.0)));
    assert!(!strict_equals(&Value::number(1.0), &Value::string("1")));

    assert_eq!(Value::number(to_number(&Value::string(" 12 "))).to_js_string(), "12");
    assert_eq!(to_int32(4_294_967_297.0), 1);
    assert_eq!(to_int32(-1.5), -1);
}

#[test]
fn test_review_fixes() {
    foo_values(
        &[
            ("<div {...{ foo() {} }} />", "function"),
            ("<div {...{ get foo() { return 1; } }} />", "function"),
            ("<div foo={a && b<string>} />", r#""b""#),
            ("<div foo={a?.b!} />", r#""a?.b""#),
            ("<div foo={a?.b!!} />", r#""a?.b""#),
            ("<div foo={Math === Math} />", "true"),
            ("<div foo={Math === Object} />", "false"),
            ("<div foo={Math == {}} />", "false"),
        ],
        get_prop_value,
    );
    let got = statement_elements("<div {...{ foo() {} }} />;\n", |_ctx, opening| {
        get_prop_value(get_prop(attributes(opening), "foo")).truthy().to_string()
    });
    assert_results(&got, &["true"]);
}

// ---------------------------------------------------------------------------
// jsx_test.go
// ---------------------------------------------------------------------------

#[test]
fn test_some_rendered_jsx_descendant() {
    let cases = [
        // valid
        ("<Container renderTarget={() => <Target />} />", false),
        ("<Container><Widget renderTarget={() => <Target />} /></Container>", false),
        ("<Container>{() => <Target />}</Container>", false),
        ("<Container>{items.forEach(item => <Target key={item} />)}</Container>", false),
        ("<Container>{items['map'](item => <Target key={item} />)}</Container>", false),
        ("<Container><Boundary><Target /></Boundary></Container>", false),
        // invalid
        ("<Container><Target /></Container>", true),
        ("<Container><><Target /></></Container>", true),
        ("<Container>{condition && <Target />}</Container>", true),
        ("<Container>{condition ? <Target /> : null}</Container>", true),
        (r#"<Container>{[<Target key="target" />]}</Container>"#, true),
        ("<Container>{items.map(item => <Target key={item} />)}</Container>", true),
        (
            "<Container>{items.flatMap(item => { if (item) return <Target key={item} />; return []; })}</Container>",
            true,
        ),
        ("<Container>{(<Target /> as JSX.Element)}</Container>", true),
        // Go-only
        ("<Container>{items?.map(item => <Target key={item} />)}</Container>", true),
        ("<Container>{(items?.map)(item => <Target key={item} />)}</Container>", false),
        ("<Container>{a || <Target />}</Container>", true),
        ("<Container>{a ?? <Target />}</Container>", true),
        ("<Container>{cond && cond2 && <Target />}</Container>", true),
        ("<Container>{a && b}{[null, , <Target />]}</Container>", true),
        (
            "<Container>{items.map(function (item) { switch (item) { case 1: return <Target />; } })}</Container>",
            true,
        ),
        ("<Container>{items.map(item => (<Target />))}</Container>", true),
        ("<Container>{items.map(item => item ? <Target /> : <Other />)}</Container>", true),
        ("<Container title={<Target />} />", false),
        ("<Container>{/* c */}{...x}</Container>", false),
    ];
    for &(code, want) in &cases {
        let got = visit_elements(&format!("{code};\n"), |_ctx, element| {
            if !is_jsx_element_named(element, &["Container"]) {
                return None;
            }
            let found = some_rendered_jsx_descendant(
                element,
                |d| is_jsx_element_named(d, &["Target"]),
                |d| is_jsx_element_named(d, &["Boundary"]),
            );
            Some(found.to_string())
        });
        assert_eq!(got, vec![want.to_string()], "{code}");
    }
}

#[test]
fn test_get_conditional_branch_root() {
    let cases = [
        ("const x = cond ? <A /> : <B />;", "ConditionalExpression"),
        ("const x = cond ? <B /> : <A />;", "ConditionalExpression"),
        ("const x = cond ? (<A />) : null;", "ConditionalExpression"),
        ("const x = cond && <A />;", "BinaryExpression"),
        ("const x = cond || <A />;", "BinaryExpression"),
        ("const x = cond ?? <A />;", "BinaryExpression"),
        ("const x = <A /> && cond;", "none"),
        ("function f() { if (c) return <A />; }", "IfStatement"),
        ("function f() { if (c) { return <B />; } else return <A />; }", "IfStatement"),
        (
            "function f() { switch (x) { case 1: return <A />; default: return <B />; } }",
            "SwitchStatement",
        ),
        (
            "function f() { switch (x) { case 1: case 2: return <B />; default: return <A />; } }",
            "SwitchStatement",
        ),
        ("const x = [<A />];", "none"),
        ("const x = f(<A />);", "none"),
        ("const x = cond ? f(<A />) : null;", "ConditionalExpression"),
    ];
    for &(code, want) in &cases {
        let got = visit_elements(&format!("{code}\n"), |_ctx, element| {
            if !is_jsx_element_named(element, &["A"]) {
                return None;
            }
            let mut node = element;
            loop {
                let Some(parent) = get_parent(node) else {
                    return Some("none".to_owned());
                };
                if let Some(root) = get_conditional_branch_root(parent, node) {
                    return Some(format!("{:?}", root.kind()));
                }
                if matches!(parent.kind(), Kind::ArrowFunction | Kind::FunctionDeclaration) {
                    return Some("none".to_owned());
                }
                node = parent;
            }
        });
        assert_eq!(got, vec![want.to_owned()], "{code}");
    }
}

#[test]
fn test_is_argument_of_rendering_call() {
    let code = repeat_lines(&[
        "items.map(i => 1);",
        "items.flatMap(function (i) { return 1; });",
        "items.forEach(i => 1);",
        "items?.map(i => 1);",
        "(items?.map)(i => 1);",
        "items['map'](i => 1);",
        "foo(i => 1);",
        "items.map((i => 1));",
        "x = () => 1;",
        "items.map(a, i => 1);",
        "items.map(a => 1, 2);",
        "items.map?.(i => 1);",
        "items.#map(i => 1);",
        "foo(map(i => 1));",
    ]);
    let got = collect(&code, &[Kind::ArrowFunction, Kind::FunctionExpression], |_ctx, node| {
        Some(is_argument_of_rendering_call(node).to_string())
    });
    assert_results(
        &got,
        &[
            "true", "true", "false", "true", "false", "false", "false", "true", "false", "true",
            "true", "true", "false", "false",
        ],
    );
}

#[test]
fn test_get_static_text() {
    let code = repeat_lines(&[
        "<a foo />;",
        r#"<a foo="a" />;"#,
        r#"<a foo={"a"} />;"#,
        "<a foo={1} />;",
        "<a foo={undefined} />;",
        "<a foo={} />;",
        "<a foo={x} />;",
        "<a foo={`a`} />;",
        "<a foo={`a${b}`} />;",
        "<a foo=<b /> />;",
        "<a foo={true} />;",
        "<a foo={null} />;",
        r#"<a foo="&amp;" />;"#,
        "<a foo={<b />} />;",
        r#"<a foo={(("a"))} />;"#,
        "<a foo={{}} />;",
        "<a {...{ foo: 7 }} />;",
        r#"<a {...{ foo: "a" }} />;"#,
        "<a foo=<></> />;",
    ]);
    let got = statement_elements(&code, |_ctx, opening| {
        let attribute = get_prop(attributes(opening), "foo").expect("foo prop");
        match get_static_text(attribute.value) {
            Some(text) => format!("{text:?}"),
            None => "undefined".to_owned(),
        }
    });
    assert_results(
        &got,
        &[
            r#""""#,
            r#""a""#,
            r#""a""#,
            r#""1""#,
            r#""""#,
            r#""""#,
            "undefined",
            r#""a""#,
            "undefined",
            r#""""#,
            r#""""#,
            r#""""#,
            r#""&""#,
            "undefined",
            r#""a""#,
            "undefined",
            r#""""#,
            r#""a""#,
            r#""""#,
        ],
    );
}

#[test]
fn test_get_jsx_short_circuit_nodes() {
    let code = repeat_lines(&[
        "<p>{a && b && c}</p>;",
        "<p>{a && (b || c)}</p>;",
        "<p>{a ? b : c && d}</p>;",
        "x = a && b;",
        "<p>{(a && b) as X}</p>;",
        "<p>{a || b}</p>;",
        "<p>{a && (b ? c : d)}</p>;",
    ]);
    let got = collect(&code, &[Kind::BinaryExpression], |ctx, node| {
        if !is_logical_expression(node) {
            return None;
        }
        let Some(nodes) = get_jsx_short_circuit_nodes(node) else {
            return Some("null".to_owned());
        };
        let texts: Vec<String> = nodes.into_iter().map(|n| node_text(ctx, Some(n))).collect();
        Some(format!("[{}]", texts.join("|")))
    });
    assert_results(
        &got,
        &[
            "[a && b|a && b && c]",
            "null",
            "null",
            "null",
            "null",
            "null",
            "[a && b]",
            "[a || b]",
            "null",
        ],
    );
}

#[test]
fn test_is_jsx_identifier_named() {
    let code = repeat_lines(&["<a />;", "<a.b />;", "<a:b />;", "<Foo />;", "<this />;", "<></>;"]);
    let got = statement_elements(&code, |_ctx, opening| {
        let name = opening.tag_name();
        format!(
            "{} {} {} {}",
            is_jsx_identifier_named(Some(name), &[]),
            is_jsx_identifier_named(Some(name), &["a", "b"]),
            is_jsx_element_named(element_of(opening), &["Foo"]),
            is_jsx_identifier_named(None, &[]),
        )
    });
    assert_results(
        &got,
        &[
            "true true false false",
            "false false false false",
            "false false false false",
            "true false true false",
            "false false false false",
        ],
    );
}

#[test]
fn test_jsx_adapters() {
    let code = "<div a=\"1\" {...b}>\n  text {/* c */}{x}{...y}<i /></div>;\n<br />;\n";
    let got = collect(code, ELEMENT_KINDS, |_ctx, element| {
        if element.parent().is_none_or(|p| p.kind() != Kind::ExpressionStatement) {
            return None;
        }
        let opening = opening_element(element);
        let mut parts = vec![format!(
            "{} {} {} {}",
            is_jsx_element(element),
            is_jsx_opening_element(opening),
            attributes(opening).len(),
            element_of(opening) == element,
        )];
        for &child in children(element) {
            if child.kind() == Kind::JsxText {
                parts.push(format!("text{:?}", jsx_text_value(child)));
            } else if is_jsx_empty_expression(child) {
                parts.push("empty".to_owned());
            } else if is_jsx_expression_container(child) {
                parts.push("container".to_owned());
            } else if child.kind() == Kind::JsxExpression {
                parts.push("spread".to_owned());
            } else {
                parts.push("element".to_owned());
            }
        }
        Some(parts.join(" "))
    });
    assert_results(
        &got,
        &[r#"true true 2 true text"\n  text " empty container spread element"#, "true true 0 true"],
    );
}

// ---------------------------------------------------------------------------
// table_test.go
// ---------------------------------------------------------------------------

fn render_grid(grid: &[Vec<TableCell>], with_ids: bool) -> String {
    let mut rows = Vec::with_capacity(grid.len());
    for row in grid {
        let mut sb = String::new();
        for cell in row {
            sb.push(if cell.is_header { 'H' } else { 'd' });
            if let Some(id) = &cell.id {
                let _ = write!(sb, "#{id}");
            }
            if let Some(headers) = &cell.headers {
                let _ = write!(sb, "[{}]", headers.join(","));
            }
            if with_ids {
                let _ = write!(sb, "@{}", cell.internal_node_id);
            }
        }
        rows.push(sb);
    }
    rows.join("/")
}

#[test]
fn test_compute_grid() {
    let thousand_d = "d".repeat(1000);
    let cases: &[(&str, &str, bool)] = &[
        ("<table><tr><th /><th /></tr><tr><td /><td /></tr></table>", "HH/dd", false),
        (
            "<table><thead><tr><th /></tr></thead><tbody><tr><td /></tr></tbody><tfoot><tr><td /></tr></tfoot></table>",
            "H/d/d",
            false,
        ),
        (r#"<table><tr><td colSpan="2" /></tr></table>"#, "dd", false),
        (
            r#"<table><tr><td colspan="2" /><td /></tr><tr><td /><td /><td /></tr></table>"#,
            "ddd/ddd",
            false,
        ),
        (r#"<table><tr><th rowSpan="2" /><td /></tr><tr><td /></tr></table>"#, "Hd/Hd", false),
        (r#"<table><tr><td colSpan="3000" /></tr></table>"#, &thousand_d, false),
        (r#"<table><tr><td colSpan="0" /></tr></table>"#, "d", false),
        (r#"<table><tr><td colSpan="-4" /></tr></table>"#, "d", false),
        (r#"<table><tr><td colSpan="x" /></tr></table>"#, "null", false),
        ("<table><tr><td colSpan /></tr></table>", "null", false),
        (r#"<table><tr><td rowSpan="x" /></tr></table>"#, "null", false),
        ("<table><tr><td colSpan={2} /></tr></table>", "dd", false),
        ("<table><tr><td colSpan={n} /></tr></table>", "null", false),
        (r#"<table><tr><td rowSpan="2" /></tr></table>"#, "d", false),
        (r#"<table><tr><th rowSpan="0" /></tr></table>"#, "", false),
        ("<table><tr /></table>", "", false),
        ("<table></table>", "", false),
        ("<table>{rows}</table>", "null", false),
        ("<table><Foo /></table>", "null", false),
        ("<table><tr><td />{x}</tr></table>", "null", false),
        ("<table><tr><td />text</tr></table>", "d", false),
        ("<table><tr>{/* c */}<td />{}</tr></table>", "d", false),
        ("<table>{/* c */}<tr><td /></tr></table>", "d", false),
        ("<table><><tr><td /></tr></></table>", "d", false),
        ("<table><caption /><colgroup /><tr><td /></tr></table>", "d", false),
        ("<table><div><tr><td /></tr></div></table>", "", false),
        ("<table><Tr><Td /></Tr></table>", "null", false),
        ("<table><Tr><td /></Tr></table>", "d", false),
        ("<table><table><tr><td /></tr></table><tr><th /></tr></table>", "H", false),
        (r#"<table><tr><th id="a" /><td headers=" a  b " /></tr></table>"#, "H#ad[,a,b,]", false),
        (
            r#"<table><tr><th id /><td id={x} /><td id={null} /><td id="TRUE" /></tr></table>"#,
            "H#trued#nulld#nulld#true",
            false,
        ),
        (
            r#"<table><tr><td headers="" /><td headers="false" /><td headers="a" /><td headers={x} /></tr></table>"#,
            "ddd[a]d",
            false,
        ),
        (
            "<table><tbody><tr><td /><td /></tr></tbody><tbody><tr><td /><td /></tr></tbody></table>",
            "d@0d@1/d@0d@1",
            true,
        ),
        ("<table><tr><td /><td /></tr><tr><td /></tr></table>", "dd/d", false),
        ("<table><tr><td {...{ colSpan: 2 }} /></tr></table>", "dd", false),
        ("<table><tr><td {...props} /></tr></table>", "d", false),
        ("<table><tr><td><table><tr><td /><td /></tr></table></td></tr></table>", "d", false),
        ("<table><tr><th /></tr>{/* c */}</table>", "H", false),
        (r#"<table><tr><td colSpan="2" rowSpan="2" /></tr><tr /></table>"#, "dd/dd", false),
    ];
    for &(code, want, with_ids) in cases {
        let got = collect(&format!("{code};\n"), &[Kind::JsxElement], |_ctx, element| {
            if element.parent().is_none_or(|p| p.kind() != Kind::ExpressionStatement) {
                return None;
            }
            let Some(grid) = compute_grid(element) else {
                return Some("null".to_owned());
            };
            Some(render_grid(&grid, with_ids))
        });
        assert_eq!(got, vec![want.to_owned()], "{code}");
    }
}

#[test]
fn test_is_html_element() {
    let code = repeat_lines(&[
        "<div />;",
        "<Div />;",
        "<a.b />;",
        "<svg:rect />;",
        "<custom-el />;",
        "<table />;",
        "<this />;",
        "<search />;",
        "<acronym></acronym>;",
    ]);
    let got = collect(&code, ELEMENT_KINDS, |_ctx, element| {
        if element.parent().is_none_or(|p| p.kind() != Kind::ExpressionStatement) {
            return None;
        }
        Some(is_html_element(element).to_string())
    });
    assert_results(
        &got,
        &["true", "false", "false", "false", "false", "true", "false", "true", "true"],
    );
    assert_eq!(HTML_TAG_NAMES.len(), 149);
}
