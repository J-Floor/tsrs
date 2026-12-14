//! Port of `J-Floor/tsgolint`'s `internal/rules/compat/compat_test.go`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

const JOS_POLYFILLS: &[&str] = &[
    "Object.hasOwn",
    "Object.groupBy",
    "Map.groupBy",
    "Promise.any",
    "Promise.try",
    "Promise.withResolvers",
    "Array.fromAsync",
    "structuredClone",
    "Array.at",
    "Array.findLast",
    "Array.findLastIndex",
    "Array.toReversed",
    "Array.toSorted",
    "Array.toSpliced",
    "Array.with",
    "String.at",
    "String.replaceAll",
    "String.isWellFormed",
    "String.toWellFormed",
];

fn options(chrome: i32, polyfills: &[&str]) -> String {
    let quoted: Vec<String> = polyfills.iter().map(|s| format!("\"{s}\"")).collect();
    format!(r#"{{"targets":{{"chrome":{chrome}}},"polyfills":[{}]}}"#, quoted.join(","))
}

#[test]
fn compat_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let jos_opts = options(76, JOS_POLYFILLS);

    let valid_case = |code: &str, opts: &str| ValidCase::new(code, "case.ts").with_options(opts);
    let invalid_case = |code: &str, opts: &str, reports: usize| {
        InvalidCase::new(code, "case.ts", vec![ExpectedError::id("notSupported"); reports])
            .with_options(opts)
    };
    let invalid_opts = |code: &str, opts: &str| {
        InvalidCase::new(code, "case.ts", vec![ExpectedError::id("invalidOptions")])
            .with_options(opts)
    };

    let valid = vec![
        valid_case(r#"Object.hasOwn({}, "a");"#, &jos_opts),
        valid_case("structuredClone({});", &jos_opts),
        valid_case("[].at(0);", &jos_opts),
        valid_case(r#"".replaceAll("a", "b");"#, &jos_opts),
        valid_case("async function f() { await Promise.any([]); }", &jos_opts),
        valid_case("Array.from([]);", &jos_opts),
        valid_case("const re = /(?<=a)b/;", &jos_opts),
        valid_case(r#"new RegExp("(?<=a)b");"#, &jos_opts),
        valid_case("new Intl.NumberFormat();", &jos_opts),
        valid_case(r#"new URL("https://example.com");"#, &jos_opts),
        valid_case("globalThis.crypto.randomUUID();", &jos_opts),
        valid_case("window.crypto.randomUUID();", &jos_opts),
        valid_case(r#"Intl["Segmenter"];"#, &jos_opts),
        valid_case("new (WeakRef as any)({});", &jos_opts),
        valid_case("document.body.replaceChildren();", &jos_opts),
        valid_case("AbortSignal.timeout(1);", &jos_opts),
        valid_case("document.startViewTransition(() => {});", &jos_opts),
        valid_case(r#"document.createElement("dialog").showModal();"#, &jos_opts),
        valid_case("Promise.reject(new Error());", &jos_opts),
        valid_case("if (Math.random()) { new WeakRef({}); }", &jos_opts),
        valid_case("class WeakRef {}\nnew WeakRef();", &jos_opts),
        valid_case("export class WeakRef {}", &jos_opts),
        valid_case(
            "import { WeakRef } from \"./case\";\nexport const w = new WeakRef({});",
            &jos_opts,
        ),
        valid_case(
            "const obj = { WeakRef: 1 };\nconst { WeakRef: W } = obj;\nnew WeakRef({});\nexport const u = W;",
            &jos_opts,
        ),
        valid_case(
            "const IntersectionObserver = \"test\";\nIntersectionObserver.trim();",
            &options(30, &[]),
        ),
        valid_case("new WeakRef({});", &options(76, &["WeakRef"])),
        valid_case("new Intl.Segmenter();", &options(76, &["es:all"])),
        valid_case("void new url();", &options(76, &[])),
        valid_case("void document.QuerySelector;", &options(76, &[])),
        valid_case(
            r#"navigator.permissions.query({ name: "local-network-access" }).then((s) => { s.addEventListener("change", () => {}); });"#,
            &options(52, &[]),
        ),
        valid_case(
            "const abortController = new AbortController();\nabortController.abort();",
            &options(70, &[]),
        ),
        valid_case(
            "const mutationObserver = new MutationObserver(() => {});\nmutationObserver.observe(document.body, { childList: true });",
            &options(52, &[]),
        ),
        valid_case(
            "const intersectionObserver = new IntersectionObserver(() => {});\nintersectionObserver.observe(document.body);",
            &options(70, &[]),
        ),
        valid_case(
            "import * as serviceWorker from './serviceWorker';\nserviceWorker.register(false);",
            &options(52, &[]),
        ),
        valid_case("function f(WeakRef: any) {}\nnew WeakRef({});", &jos_opts),
        valid_case("function WeakRef() {}\nnew WeakRef({});", &jos_opts),
        valid_case("const { a: WeakRef } = {} as any;\nnew WeakRef({});", &jos_opts),
        valid_case("const { WeakRef } = {} as any;\nnew WeakRef({});", &jos_opts),
        valid_case("const { WeakRef = 1 } = {} as any;\nnew WeakRef({});", &jos_opts),
        valid_case("const o = { WeakRef() {} };\nnew WeakRef({});", &jos_opts),
        valid_case("import WeakRef from \"x\";\nnew WeakRef({});", &jos_opts),
        valid_case("declare const WeakRef: any;\nnew WeakRef({});", &jos_opts),
        valid_case("function f({ WeakRef }: any) {}\nnew WeakRef({});", &jos_opts),
        valid_case("const { WeakRef: x = 1 } = {} as any;\nnew WeakRef({});", &jos_opts),
        valid_case("const o = { [WeakRef]: 1 };\nnew WeakRef({});", &jos_opts),
        valid_case("const { [WeakRef]: v } = {} as any;\nnew WeakRef({});", &jos_opts),
        valid_case("const o = { [WeakRef]() {} };\nnew WeakRef({});", &jos_opts),
        valid_case("const { [WeakRef]: v = 1 } = {} as any;\nnew WeakRef({});", &jos_opts),
        valid_case("class A extends WeakRef {}\nnew WeakRef({});", &jos_opts),
        valid_case(
            "new PaymentRequest(methodData, details, options);",
            r#"{"targets":{"chrome":"100.0"}}"#,
        ),
    ];

    let invalid = vec![
        invalid_case("new WeakRef({});", &jos_opts, 1),
        invalid_case("WeakRef;", &jos_opts, 1),
        invalid_case("window.WeakRef;", &jos_opts, 1),
        invalid_case("globalThis.WeakRef;", &jos_opts, 1),
        invalid_case("crypto.randomUUID();", &jos_opts, 1),
        invalid_case("(crypto).randomUUID();", &jos_opts, 1),
        invalid_case("new Intl.Segmenter();", &jos_opts, 1),
        invalid_case("new (WeakRef)({});", &jos_opts, 1),
        invalid_case("export const lazy = () => { return new WeakRef({}); };", &jos_opts, 1),
        invalid_case("new WeakRef;", &jos_opts, 1),
        invalid_case("new Intl.Segmenter();", &options(76, &[]), 1),
        invalid_case("new AnimationEvent", &options(40, &[]), 1),
        invalid_case("new ServiceWorker()", &options(31, &[]), 1),
        invalid_case("new IntersectionObserver(() => {}, {});", &options(49, &[]), 1),
        invalid_case("new PaymentRequest(methodData, details, options)", &options(57, &[]), 1),
        invalid_case("[1,2,3].flatMap(x => [x, x])", &options(68, &[]), 1),
        invalid_case("Object.fromEntries([])", &options(72, &[]), 1),
        invalid_case("'text'.replaceAll('x', 's')", &options(84, &[]), 1),
        invalid_case(
            r#"navigator.serviceWorker.register("/service_worker.js");"#,
            &options(39, &[]),
            1,
        ),
        invalid_case(
            "const abortController = new AbortController();\nabortController.abort();",
            &options(65, &[]),
            1,
        ),
        invalid_case(
            "const mutationObserver = new MutationObserver(() => {});\nmutationObserver.observe(document.body, { childList: true });",
            &options(25, &[]),
            1,
        ),
        invalid_case(
            "const intersectionObserver = new IntersectionObserver(() => {});\nintersectionObserver.observe(document.body);",
            &options(50, &[]),
            1,
        ),
        invalid_case(
            "navigator.permissions\n  .query({ name: 'local-network-access' })\n  .then((permissionStatus) => {\n    permissionStatus.addEventListener('change', () => {});\n  });",
            &options(41, &[]),
            1,
        ),
        invalid_case("void new WeakRef();", &jos_opts, 1),
        invalid_case("const { a: WeakRef = 1 } = {} as any;\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("const { ...WeakRef } = {} as any;\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("function f(WeakRef = 1) {}\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("function f(...WeakRef: any[]) {}\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("declare function WeakRef(): void;\nnew WeakRef({});", &jos_opts, 1),
        invalid_case(
            "declare module \"m\" { function WeakRef(): void; }\nnew WeakRef({});",
            &jos_opts,
            1,
        ),
        invalid_case("try {} catch (WeakRef) {}\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("const [WeakRef] = [] as any;\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("class A { [WeakRef]() {} }\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("class A extends (WeakRef as any) {}\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("const x = class WeakRef {};\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("import * as WeakRef from \"x\";\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("function f(a = WeakRef) {}\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("class A { [WeakRef] = 1 }\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("function f<WeakRef>() {}\nnew WeakRef({});", &jos_opts, 1),
        invalid_case("if (Math.random()) { const d = /(?<=a)b/; }", &options(60, &[]), 1),
        invalid_case(r#"if (Math.random()) { new RegExp("(?<=a)"); }"#, &options(60, &[]), 1),
        invalid_opts("new WeakRef({});", "{}"),
        invalid_opts("new WeakRef({});", r#"{"targets":{"firefox":80}}"#),
        invalid_opts("new WeakRef({});", r#"{"targets":{"chrome":"latest"}}"#),
        invalid_case(
            "new PaymentRequest(methodData, details, options);",
            r#"{"targets":{"chrome":"57.0"}}"#,
            1,
        ),
        invalid_case(
            "new PaymentRequest(methodData, details, options);",
            r#"{"targets":{"chrome":76.0}}"#,
            1,
        ),
    ];

    run_rule_tester(&fixture_dir, "compat", &valid, &invalid);
}
