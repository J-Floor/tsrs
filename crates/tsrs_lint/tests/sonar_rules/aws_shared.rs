//! Integration tests for `sonar_rules::shared::aws` (`cdk` and `merger`),
//! ported from `internal/sonar/aws/{cdk_test.go,merger_test.go,harness_test.go}`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use rustc_hash::FxHashMap;
use tsrs_ast::{Kind, Node};
use tsrs_compiler::{Context, ProgramOptions, new_compiler_host, new_program};
use tsrs_core::P;
use tsrs_lint::engine::{ConfigHost, Options};
use tsrs_lint::protocol::RuleMessage;
use tsrs_lint::rule::{Listener, Rule, RuleContext, trim_node_range, visit_lint_nodes};
use tsrs_lint::sonar_rules::shared::aws::{
    AwsCdkTemplate, Checker, Consumer, ConsumerEntry, FqnValues, PrimitiveValue, PrimitiveValues,
    RuleListeners, ValuesByType, check_arguments, get_literal_value, is_method_call,
    merge_listeners, merge_rules, merge_two_rules, new_consumer, normalize_fqn, static_template,
    template,
};
use tsrs_vfs::{FS, bundled, vfstest};

const LIB_IMPORT: &str = "import { Foo, Enum, En_um } from 'lib';\n";

fn msg_found() -> RuleMessage {
    RuleMessage { id: "found".to_owned(), description: "Found it!".to_owned(), help: String::new() }
}

fn msg_omitted() -> RuleMessage {
    RuleMessage { id: "omitted".to_owned(), description: String::new(), help: String::new() }
}

fn msg_invalid() -> RuleMessage {
    RuleMessage { id: "invalid".to_owned(), description: String::new(), help: String::new() }
}

fn msg_id(id: &str) -> RuleMessage {
    RuleMessage { id: id.to_owned(), description: String::new(), help: String::new() }
}

fn two() -> Vec<RuleMessage> {
    vec![msg_omitted(), msg_invalid()]
}

fn run_rule(code: &str, rule: &mut dyn Rule) -> Vec<String> {
    let files = [
        ("/file.ts", code),
        (
            "/tsconfig.json",
            r#"{"compilerOptions":{"noLib":true,"types":[],"strict":true,"target":"esnext","module":"commonjs"},"files":["file.ts"]}"#,
        ),
    ];
    let fs: Arc<dyn FS> = Arc::new(vfstest::from_map(files, false));
    let host =
        new_compiler_host("/", Arc::clone(&fs), &bundled::default_lib_path(), None, None, None);
    let config_host = ConfigHost::new(fs, "/".to_owned());
    let (parsed, errors) = tsrs_tsoptions::get_parsed_command_line_of_config_file(
        "/tsconfig.json",
        None,
        None,
        &config_host,
        None,
    );
    assert_eq!(errors.len(), 0, "unexpected tsconfig errors");
    let program = new_program(
        &Context::default(),
        ProgramOptions::new(P::new(parsed.expect("parsed tsconfig")), host),
    )
    .expect("program");
    program.bind_source_files();
    let ctx_token = Context::default();
    let mut checker = program.get_type_checker(&ctx_token);
    let file = program.get_source_file("/file.ts").expect("source file");

    let mut diagnostics = Vec::new();
    {
        let mut rule_ctx = RuleContext {
            source_file: file,
            program,
            checker: &mut checker,
            rule_name: "aws-helper-test",
            options: Options::default(),
            diagnostics: &mut diagnostics,
        };
        rule.initialize(&mut rule_ctx);
    }

    let mut listeners: FxHashMap<Listener, bool> = FxHashMap::default();
    visit_lint_nodes(file, &mut |listener, node| {
        let listens = *listeners.entry(listener).or_insert_with(|| rule.listens_to(listener));
        if listens {
            let mut rule_ctx = RuleContext {
                source_file: file,
                program,
                checker: &mut checker,
                rule_name: "aws-helper-test",
                options: Options::default(),
                diagnostics: &mut diagnostics,
            };
            rule.visit(listener, node, &mut rule_ctx);
        }
    });

    let source = file.text();
    diagnostics
        .into_iter()
        .map(|diag| {
            let range = diag.range.expect("diagnostic range");
            let pos = range.pos as usize;
            let end = range.end as usize;
            let line = 1 + source[..pos].bytes().filter(|&b| b == b'\n').count();
            format!("{}@{line}:{}", diag.message.id, &source[pos..end])
        })
        .collect()
}

fn found_rule() -> AwsCdkTemplate {
    static_template(vec![ConsumerEntry::new(
        "aws-cdk-lib.aws_module.Class",
        new_consumer(|ctx, node| {
            ctx.report_node(node, msg_found());
        }),
    )])
}

fn lib_rule(checker: Checker) -> AwsCdkTemplate {
    static_template(vec![ConsumerEntry::new("lib.Foo", new_consumer(checker.consumer()))])
}

#[test]
fn test_aws_cdk_template() {
    let valid = [
        "new Class()",
        "new cdk.Class()",
        "new cdk.aws_module.Class()",
        r"
const { Class } = require('aws-cdk-lib/aws-module');
function b() {
  const Class = {};
  new Class();
}",
        r"
import { Class } from 'aws-cdk-lib/aws-module';
function b() {
  const Class = {};
  new Class();
}",
        r"
import { default as cdk } from 'aws-cdk-lib';
new cdk.aws_module.Class(...args);
      ",
    ];
    for code in valid {
        let mut rule = found_rule();
        assert_eq!(run_rule(code, &mut rule), Vec::<String>::new(), "valid case:\n{code}");
    }

    let invalid_first = r"
const { Class } = require('aws-cdk-lib/aws-module');
new Class();
      ";
    let mut rule = found_rule();
    assert_eq!(run_rule(invalid_first, &mut rule), vec!["found@3:new Class()"]);

    let invalid = [
        r"
const { Class: foo } = require('aws-cdk-lib/aws-module');
new foo();
      ",
        r"
const { Class: foo } = require('aws-cdk-lib/aws-module');
const bar = foo;
new bar();
      ",
        r"
const { Class } = require('aws-cdk-lib').aws_module;
new Class();
      ",
        r"
const foo = require('aws-cdk-lib').aws_module?.Class;
new foo();
      ",
        r"
const foo = require('aws-cdk-lib').aws_module!.Class;
new foo();
      ",
        r"
const foo = require('aws-cdk-lib').aws_module.Class;
new foo();
      ",
        r"
const foo = require('aws-cdk-lib')['aws_module']['Class'];
new foo();
      ",
        r"
const { Class: foo } = require('aws-cdk-lib').aws_module;
new foo();
      ",
        r"
const { aws_module: cdk } = require('aws-cdk-lib');
new cdk.Class();
      ",
        r"
const { aws_module: cdk } = require('aws-cdk-lib');
const foo = cdk?.Class;
new foo();
      ",
        r"
const { aws_module } = require('aws-cdk-lib');
new aws_module.Class();
      ",
        r"
const cdk = require('aws-cdk-lib');
new cdk.aws_module.Class();
      ",
        r"
import { Class } from 'aws-cdk-lib/aws-module';
new Class();
      ",
        r"
import { Class as foo } from 'aws-cdk-lib/aws-module';
new foo();
      ",
        r"
import { aws_module } from 'aws-cdk-lib';
new aws_module.Class();
      ",
        r"
import { aws_module as foo } from 'aws-cdk-lib';
new foo.Class();
      ",
        r"
import cdk from 'aws-cdk-lib';
new cdk.aws_module.Class();
      ",
        r"
import cdk from 'aws-cdk-lib';
new cdk.aws_module!.Class();
      ",
        r"
import cdk = require('aws-cdk-lib');
new cdk.aws_module.Class();
      ",
        r"
import cdk = require('aws-cdk-lib');
import module = cdk.aws_module;
new module.Class();
      ",
        r"
import { default as cdk } from 'aws-cdk-lib';
new cdk.aws_module.Class();
      ",
    ];
    for (idx, code) in invalid.iter().enumerate() {
        let mut rule = found_rule();
        let got = run_rule(code, &mut rule);
        assert_eq!(got.len(), 1, "invalid case {idx}: got {got:?}\n{code}");
    }
}

#[test]
fn test_check_arguments() {
    let tls_valid = || {
        Some(ValuesByType {
            primitives: Some(PrimitiveValues {
                valid: vec![PrimitiveValue::from("TLS_1_2")],
                ..Default::default()
            }),
            ..Default::default()
        })
    };

    let cases: Vec<(&str, &str, Checker, Vec<&str>)> = vec![
        (
            "missing argument reports the callee",
            "new Foo();",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["omitted@2:Foo"],
        ),
        (
            "missing argument is fine without needsProps",
            "new Foo();",
            check_arguments(two(), false, &["policy"], tls_valid()),
            vec![],
        ),
        (
            "undefined argument",
            "new Foo(1, 2, undefined);",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["omitted@2:Foo"],
        ),
        (
            "missing property reports the argument",
            "new Foo(1, 2, {});",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["omitted@2:{}"],
        ),
        (
            "valid value",
            "new Foo(1, 2, { policy: 'TLS_1_2' });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec![],
        ),
        (
            "invalid value reports the property value",
            "new Foo(1, 2, { policy: 'TLS_1_0' });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["invalid@2:'TLS_1_0'"],
        ),
        (
            "value through a variable reports the use",
            "const p = 'TLS_1_0';\nnew Foo(1, 2, { policy: p });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["invalid@3:p"],
        ),
        (
            "object through a variable reports the argument",
            "const o = { policy: 'TLS_1_0' };\nnew Foo(1, 2, o);",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["invalid@3:o"],
        ),
        (
            "shorthand property",
            "const policy = 'TLS_1_0';\nnew Foo(1, 2, { policy });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["invalid@3:policy"],
        ),
        (
            "undefined property value",
            "new Foo(1, 2, { policy: undefined });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["omitted@2:undefined"],
        ),
        (
            "empty array value counts as undefined",
            "new Foo(1, 2, { policy: [] });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["omitted@2:[]"],
        ),
        (
            "unresolved value is skipped",
            "new Foo(1, 2, { policy: unknownThing });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec![],
        ),
        (
            "unresolved argument is skipped",
            "new Foo(1, 2, unknownThing);",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec![],
        ),
        (
            "unresolved member chain is skipped",
            "new Foo(1, 2, { policy: unknownThing.a.b });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec![],
        ),
        (
            "one message serves both cases",
            "new Foo(1, 2, { policy: 'x' });",
            check_arguments(vec![msg_found()], true, &["policy"], tls_valid()),
            vec!["found@2:'x'"],
        ),
        (
            "position",
            "new Foo({ policy: 'x' });",
            check_arguments(two(), true, &["policy"], tls_valid()).with_position(0),
            vec!["invalid@2:'x'"],
        ),
        (
            "nested path",
            "new Foo(1, 2, { a: { b: 'x' } });",
            check_arguments(two(), true, &["a", "b"], tls_valid()),
            vec!["invalid@2:'x'"],
        ),
        (
            "nested path missing inner property",
            "new Foo(1, 2, { a: {} });",
            check_arguments(two(), true, &["a", "b"], tls_valid()),
            vec!["omitted@2:{}"],
        ),
        (
            "array of objects",
            "new Foo(1, 2, [{ b: 'TLS_1_2' }, { b: 'x' }]);",
            check_arguments(two(), true, &["b"], tls_valid()),
            vec!["invalid@2:'x'"],
        ),
        (
            "nested array of objects",
            "new Foo(1, 2, { a: [{ b: 'x' }, { b: 'TLS_1_2' }] });",
            check_arguments(two(), true, &["a", "b"], tls_valid()),
            vec!["invalid@2:'x'"],
        ),
        (
            "unresolved spread is skipped",
            "new Foo(1, 2, { ...unknownThing });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec![],
        ),
        (
            "invalid list",
            "new Foo(1, 2, { n: 80 });",
            check_arguments(
                two(),
                false,
                &["n"],
                Some(ValuesByType {
                    primitives: Some(PrimitiveValues {
                        invalid: vec![PrimitiveValue::from(80), PrimitiveValue::from(8080)],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec!["invalid@2:80"],
        ),
        (
            "invalid list without match",
            "new Foo(1, 2, { n: 443 });",
            check_arguments(
                two(),
                false,
                &["n"],
                Some(ValuesByType {
                    primitives: Some(PrimitiveValues {
                        invalid: vec![PrimitiveValue::from(80), PrimitiveValue::from(8080)],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec![],
        ),
        (
            "booleans and null",
            "new Foo(1, 2, { a: true, b: null });",
            check_arguments(
                two(),
                false,
                &["a"],
                Some(ValuesByType {
                    primitives: Some(PrimitiveValues {
                        invalid: vec![PrimitiveValue::from(true)],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec!["invalid@2:true"],
        ),
        (
            "case insensitive match",
            "new Foo(1, 2, { policy: 'tls_1_2' });",
            check_arguments(
                two(),
                true,
                &["policy"],
                Some(ValuesByType {
                    primitives: Some(PrimitiveValues {
                        valid: vec![PrimitiveValue::from("TLS_1_2")],
                        case_insensitive: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec![],
        ),
        (
            "case sensitive mismatch",
            "new Foo(1, 2, { policy: 'tls_1_2' });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["invalid@2:'tls_1_2'"],
        ),
        (
            "regex literal matches nothing",
            "new Foo(1, 2, { policy: /x/ });",
            check_arguments(two(), true, &["policy"], tls_valid()),
            vec!["invalid@2:/x/"],
        ),
        (
            "fqn invalid",
            "new Foo(1, 2, { e: Enum.BAD });",
            check_arguments(
                two(),
                true,
                &["e"],
                Some(ValuesByType {
                    fqns: Some(FqnValues {
                        invalid: vec!["lib.Enum.BAD".to_owned()],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec!["invalid@2:Enum.BAD"],
        ),
        (
            "fqn invalid, not listed",
            "new Foo(1, 2, { e: Enum.GOOD });",
            check_arguments(
                two(),
                true,
                &["e"],
                Some(ValuesByType {
                    fqns: Some(FqnValues {
                        invalid: vec!["lib.Enum.BAD".to_owned()],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec![],
        ),
        (
            "fqn valid list, dashes normalised",
            "new Foo(1, 2, { e: En_um.BAD });",
            check_arguments(
                two(),
                true,
                &["e"],
                Some(ValuesByType {
                    fqns: Some(FqnValues {
                        valid: vec!["lib.En-um.GOOD".to_owned()],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec!["invalid@2:En_um.BAD"],
        ),
        (
            "fqn valid list matches, dashes normalised",
            "new Foo(1, 2, { e: En_um.GOOD });",
            check_arguments(
                two(),
                true,
                &["e"],
                Some(ValuesByType {
                    fqns: Some(FqnValues {
                        valid: vec!["lib.En-um.GOOD".to_owned()],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec![],
        ),
        (
            "fqn valid list, value without name",
            "new Foo(1, 2, { e: 'x' });",
            check_arguments(
                two(),
                true,
                &["e"],
                Some(ValuesByType {
                    fqns: Some(FqnValues {
                        valid: vec!["lib.Enum.GOOD".to_owned()],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            ),
            vec!["invalid@2:'x'"],
        ),
        (
            "custom checker",
            "new Foo(1, 2, { e: 'x' });",
            check_arguments(
                two(),
                true,
                &["e"],
                Some(ValuesByType {
                    custom_checker: Some(Box::new(|_, node| node.kind() == Kind::StringLiteral)),
                    ..Default::default()
                }),
            ),
            vec!["invalid@2:'x'"],
        ),
        (
            "nil values only checks presence",
            "new Foo(1, 2, { e: 'x' });",
            check_arguments(two(), true, &["e"], None),
            vec![],
        ),
    ];

    for (name, code, checker, want) in cases {
        let mut rule = lib_rule(checker);
        let full_code = format!("{LIB_IMPORT}{code}");
        let got = run_rule(&full_code, &mut rule);
        let want: Vec<String> = want.into_iter().map(str::to_owned).collect();
        assert_eq!(got, want, "case `{name}` failed");
    }
}

#[test]
fn test_check_arguments_silent() {
    let returned: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let returned_cb = Rc::clone(&returned);
    let checker = check_arguments(
        two(),
        true,
        &["policy"],
        Some(ValuesByType {
            primitives: Some(PrimitiveValues {
                valid: vec![PrimitiveValue::from("TLS_1_2")],
                ..Default::default()
            }),
            ..Default::default()
        }),
    )
    .with_silent();

    let mut rule = static_template(vec![ConsumerEntry::new(
        "lib.Foo",
        new_consumer(move |ctx, node| {
            let entry = if let Some(result) = checker.check(ctx, node) {
                let range = trim_node_range(ctx.source_file, result);
                ctx.source_file.text()[range.pos as usize..range.end as usize].to_owned()
            } else {
                "<nil>".to_owned()
            };
            returned_cb.borrow_mut().push(entry);
        }),
    )]);

    let code = format!(
        "{LIB_IMPORT}new Foo();\nnew Foo(1, 2, {{ policy: 'TLS_1_2' }});\nnew Foo(1, 2, {{ policy: 'x' }});\nnew Foo(1, 2, {{}});"
    );
    assert_eq!(run_rule(&code, &mut rule), Vec::<String>::new());
    assert_eq!(*returned.borrow(), vec!["Foo", "<nil>", "'x'", "{}"]);
}

#[test]
fn test_template_call_expressions() {
    let make_rule = |mut consumer: Consumer| {
        consumer.call_expression = Some(Box::new(|ctx, node, fqn| {
            ctx.report_node(node, msg_id(fqn));
        }));
        static_template(vec![ConsumerEntry::new("a-b.Foo", consumer)])
    };
    let header = "import * as ab from 'a-b';\n";
    let cases: Vec<(&str, Consumer, &str, Vec<&str>)> = vec![
        (
            "call needs the exact name",
            Consumer::default(),
            "ab.Foo();\nab.Foo.bar();\nab.Other();",
            vec!["a_b.Foo@2:ab.Foo()"],
        ),
        (
            "function name",
            Consumer { function_name: Some("create".to_owned()), ..Default::default() },
            "ab.Foo.create();\nab.Foo();\nab.Foo.other();",
            vec!["a_b.Foo.create@2:ab.Foo.create()"],
        ),
        (
            "methods",
            Consumer {
                methods: Some(vec!["x".to_owned(), "y".to_owned()]),
                ..Default::default()
            },
            "ab.Foo();\nab.Foo.x();\nab.Foo.x.y();\nab.Foo.z();",
            vec!["a_b.Foo@2:ab.Foo()", "a_b.Foo.x@3:ab.Foo.x()", "a_b.Foo.x.y@4:ab.Foo.x.y()"],
        ),
        ("spread arguments are skipped", Consumer::default(), "ab.Foo(...args);", vec![]),
        ("dynamic import is skipped", Consumer::default(), "import('a-b');", vec![]),
        ("unresolved callee is skipped", Consumer::default(), "unknownThing();", vec![]),
    ];

    for (name, consumer, code, want) in cases {
        let mut rule = make_rule(consumer);
        let full_code = format!("{header}{code}");
        let got = run_rule(&full_code, &mut rule);
        let want: Vec<String> = want.into_iter().map(str::to_owned).collect();
        assert_eq!(got, want, "case `{name}` failed");
    }
}

#[test]
fn test_template_new_and_call() {
    let mut rule = static_template(vec![
        ConsumerEntry::new(
            "lib.Foo",
            Consumer {
                new_expression: Some(Box::new(|ctx, node| {
                    ctx.report_node(node, msg_id("new1"));
                })),
                call_expression: Some(Box::new(|ctx, node, _| {
                    ctx.report_node(node, msg_id("call1"));
                })),
                ..Default::default()
            },
        ),
        ConsumerEntry::new(
            "lib.Foo",
            new_consumer(|ctx, node| {
                ctx.report_node(node, msg_id("new2"));
            }),
        ),
    ]);
    let code = format!("{LIB_IMPORT}new Foo();\nFoo();");
    let got = run_rule(&code, &mut rule);
    assert_eq!(got, vec!["new1@2:new Foo()", "new2@2:new Foo()", "call1@3:Foo()"]);
}

#[test]
fn test_template_factory() {
    let runs = Rc::new(RefCell::new(0usize));
    let runs_cb = Rc::clone(&runs);
    let mut rule = template(move |_ctx| {
        *runs_cb.borrow_mut() += 1;
        vec![ConsumerEntry::new(
            "lib.Foo",
            new_consumer(|ctx, node| {
                ctx.report_node(node, msg_found());
            }),
        )]
    });
    let code = format!("{LIB_IMPORT}new Foo();\nnew Foo();");
    assert_eq!(run_rule(&code, &mut rule), vec!["found@2:new Foo()", "found@3:new Foo()"]);
    assert_eq!(*runs.borrow(), 1, "factory should run once per file");
}

#[test]
fn test_get_literal_value() {
    let mut listeners = RuleListeners::new();
    listeners.insert(Listener::Enter(Kind::NewExpression), |ctx, node| {
        let arg = node.arguments()[0];
        if let Some(literal) = get_literal_value(ctx, arg) {
            ctx.report_node(literal, msg_found());
        }
    });
    let code = "const a = 'one';\nconst b = a;\nlet c = 1;\nc = 2;\nconst d = d;\n\
                new X('lit');\nnew X(b);\nnew X(c);\nnew X(d);\nnew X(('paren'));\nnew X({});\nnew X(unknownThing);";
    assert_eq!(
        run_rule(code, &mut listeners),
        vec!["found@6:'lit'", "found@1:'one'", "found@10:'paren'"]
    );
}

#[test]
fn test_normalize_fqn() {
    assert_eq!(normalize_fqn("aws-cdk-lib.aws_sns-x.Topic"), "aws_cdk_lib.aws_sns_x.Topic");
    assert_eq!(normalize_fqn(""), "");
}

#[test]
fn test_is_method_call() {
    let with_a = Consumer { methods: Some(vec!["a".to_owned()]), ..Default::default() };
    assert!(is_method_call(&with_a, "x.a.a", "x"));
    assert!(!is_method_call(&with_a, "xy.a", "x"));
    let plain = Consumer::default();
    assert!(is_method_call(&plain, "x", "x"));
    assert!(!is_method_call(&plain, "x.a", "x"));
}

#[test]
fn test_new_expression_reaches_call_expression() {
    let mut rule = static_template(vec![ConsumerEntry::new(
        "lib.Foo",
        Consumer {
            function_name: Some("add".to_owned()),
            call_expression: Some(Box::new(|ctx, node, fqn| {
                ctx.report_node(node, msg_id(fqn));
            })),
            new_expression: Some(Box::new(|ctx, node| {
                ctx.report_node(node, msg_id("new"));
            })),
            ..Default::default()
        },
    )]);
    let code = format!("{LIB_IMPORT}new Foo();\nnew Foo.add();\nFoo.add();\nnew Foo.other();");
    let got = run_rule(&code, &mut rule);
    assert_eq!(got, vec!["new@2:new Foo()", "lib.Foo.add@3:new Foo.add()", "lib.Foo.add@4:Foo.add()"]);
}

#[test]
fn test_call_consumer() {
    let checker = check_arguments(
        two(),
        true,
        &["p"],
        Some(ValuesByType {
            primitives: Some(PrimitiveValues {
                valid: vec![PrimitiveValue::from("ok")],
                ..Default::default()
            }),
            ..Default::default()
        }),
    )
    .with_position(0);
    let mut rule = static_template(vec![ConsumerEntry::new(
        "lib.Foo",
        Consumer {
            function_name: Some("make".to_owned()),
            call_expression: Some(checker.call_consumer()),
            ..Default::default()
        },
    )]);
    let code = format!("{LIB_IMPORT}Foo.make({{ p: 'bad' }});\nFoo.make({{ p: 'ok' }});");
    assert_eq!(run_rule(&code, &mut rule), vec!["invalid@2:'bad'"]);
}

// ---- Merger tests (ported from merger_test.go) ----

fn recorder(log: &Rc<RefCell<Vec<String>>>, name: &'static str, kinds: &[Kind]) -> RuleListeners {
    let mut listeners = RuleListeners::new();
    for &kind in kinds {
        let log_cb = Rc::clone(log);
        listeners.insert(Listener::Enter(kind), move |_ctx, node| {
            log_cb.borrow_mut().push(format!("{name}:{:?}", node.kind()));
        });
    }
    listeners
}

#[test]
fn test_merge_rules() {
    let log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let mut merged = merge_rules(vec![
        Box::new(recorder(&log, "a", &[Kind::NewExpression, Kind::CallExpression])),
        Box::new(recorder(&log, "b", &[Kind::NewExpression])),
        Box::new(recorder(&log, "c", &[Kind::NewExpression, Kind::Identifier])),
    ]);
    assert_eq!(merged.len(), 3);
    assert!(!merged.is_empty());

    run_rule("new Foo();\nbar();", &mut merged);

    let entries = log.borrow();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in &*entries {
        *count.entry(entry.as_str()).or_default() += 1;
    }
    assert_eq!(count.get("a:NewExpression").copied().unwrap_or(0), 1, "{entries:?}");
    assert_eq!(count.get("b:NewExpression").copied().unwrap_or(0), 1, "{entries:?}");
    assert_eq!(count.get("c:NewExpression").copied().unwrap_or(0), 1, "{entries:?}");
    assert_eq!(count.get("a:CallExpression").copied().unwrap_or(0), 1, "{entries:?}");
    assert_eq!(count.get("b:CallExpression").copied().unwrap_or(0), 0, "{entries:?}");
    assert_eq!(count.get("c:Identifier").copied().unwrap_or(0), 2, "{entries:?}");

    let order: Vec<&str> = entries
        .iter()
        .map(String::as_str)
        .filter(|&e| matches!(e, "a:NewExpression" | "b:NewExpression" | "c:NewExpression"))
        .collect();
    assert_eq!(order, vec!["a:NewExpression", "b:NewExpression", "c:NewExpression"]);
}

#[test]
fn test_merge_listeners() {
    let empty = merge_listeners([]);
    assert!(empty.is_empty());

    let calls = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let mut set1 = RuleListeners::new();
    let calls1 = Rc::clone(&calls);
    set1.insert(Listener::Enter(Kind::Identifier), move |_, _| {
        calls1.borrow_mut().push("first");
    });

    let mut single_merged = merge_listeners([set1, RuleListeners::new()]);
    assert_eq!(single_merged.len(), 1);
    run_rule("foo;", &mut single_merged);
    assert_eq!(*calls.borrow(), vec!["first"]);

    calls.borrow_mut().clear();
    let mut a = RuleListeners::new();
    let ca = Rc::clone(&calls);
    a.insert(Listener::Enter(Kind::Identifier), move |_, _| ca.borrow_mut().push("a"));
    let mut b = RuleListeners::new();
    let cb = Rc::clone(&calls);
    b.insert(Listener::Enter(Kind::Identifier), move |_, _| cb.borrow_mut().push("b"));
    let mut both = merge_listeners([a, b]);
    assert_eq!(both.len(), 1);
    run_rule("foo;", &mut both);
    assert_eq!(*calls.borrow(), vec!["a", "b"]);
}

struct InitRecorder {
    seen: Rc<RefCell<Vec<String>>>,
}

impl Rule for InitRecorder {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        self.seen.borrow_mut().push(context.rule_name.to_owned());
    }

    fn listens_to(&self, _listener: Listener) -> bool {
        false
    }

    fn visit(&mut self, _listener: Listener, _node: P<Node>, _context: &mut RuleContext<'_>) {}
}

#[test]
fn test_merge_rules_initializes_all_subrules() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut merged = merge_two_rules(
        InitRecorder { seen: Rc::clone(&seen) },
        InitRecorder { seen: Rc::clone(&seen) },
    );
    run_rule("export {};", &mut merged);
    assert_eq!(*seen.borrow(), vec!["aws-helper-test", "aws-helper-test"]);
}

#[test]
fn test_merge_rules_with_template() {
    let mut library = RuleListeners::new();
    library.insert(Listener::Enter(Kind::NewExpression), |ctx, node| {
        ctx.report_node(node, msg_id("library"));
    });
    let mut merged = merge_two_rules(library, found_rule());
    let got = run_rule("import { Class } from 'aws-cdk-lib/aws-module';\nnew Class();", &mut merged);
    assert_eq!(got, vec!["library@2:new Class()", "found@2:new Class()"]);
}
