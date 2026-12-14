//! Port of `J-Floor/tsgolint`'s `internal/rules/restricted_syntax_fixtures` corpus tests
//! for `no-backend-id-access`, `no-cast-to-object`, `no-data-morph-attribute`,
//! `no-inline-style`, and `no-promise-reject`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct Hit {
    family: &'static str,
    line: usize,
    column: usize,
}

struct CorpusCase {
    file_name: &'static str,
    code: &'static str,
    hits: &'static [Hit],
}

const INLINE_STYLE: &str = "inlineStyle";
const CAST_TO_OBJECT: &str = "castToObject";
const NO_TRY: &str = "noTry";
const NO_THROW: &str = "noThrow";
const NO_PROMISE_REJECT: &str = "noPromiseReject";
const DATA_MORPH: &str = "dataMorph";
const BACKEND_ID: &str = "backendId";

const CORPUS: &[CorpusCase] = &[
    CorpusCase { file_name: "case.tsx", code: "const a: any = {};", hits: &[] },
    CorpusCase { file_name: "case.tsx", code: "const b: any = {};", hits: &[] },
    CorpusCase { file_name: "case.tsx", code: "const c: any = {};", hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e1 = <div style="color: red" />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 24 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e2 = <div style={(a)} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 32 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e3 = <div style={(a) as any} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 31 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e4 = <div style={{ color: "red" } as const} />;"#,
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 31 },
            Hit { family: INLINE_STYLE, line: 1, column: 33 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e5 = <div style={{ "--x": "1", "color": "red" }} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 45 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e6 = <div style={{ [`--${a}`]: 1 }} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e7 = <div style={{ [`${a}`]: 1 }} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 33 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e8 = <div style={{ ["--x"]: 1 }} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 33 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e9 = <div style={{ [a]: 1 }} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 33 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e10 = <div style={{ 0: "1" }} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 34 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e11 = <div style={{ "--x": "1" }} />;"#,
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e12 = <div style={{ color: a }} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 34 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e13 = <div style={{ ...a, "--y": 1 }} />;"#,
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e14 = <div style={{ get x() { return 1; } }} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 34 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e15 = <div style={{ m() { return 1; } }} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 34 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e16 = <div style={a ? { "--x": "1" } : undefined} />;"#,
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e17 = <div style={a ? "red" : undefined} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 36 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e18 = <div style={a ? b : c} />;",
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 36 },
            Hit { family: INLINE_STYLE, line: 1, column: 40 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e19 = <div style={a ? a.b : null} />;",
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 36 },
            Hit { family: INLINE_STYLE, line: 1, column: 42 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e20 = <div style={a ? a?.b : undefined} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e21 = <div style={a ? f() : undefined} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 36 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e22 = <div style={a ? f?.() : undefined} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e23 = <div style={a ? import("x") : undefined} />;"#,
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e24 = <div style={a ? new X() : undefined} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e25 = <div style={a ? `x` : undefined} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 36 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e26 = <div style={a ? (b) : undefined} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 37 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e27 = <div style={a ? undefined : b} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 48 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e28 = <div style={a && b} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 37 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e29 = <div style={a && "x" && c} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 44 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e30 = <div style={a || undefined} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e31 = <div style={a ?? b} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 37 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e32 = <div style={a && {}} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e33 = <div style={a && (b.c)} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 38 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e34 = <div style={a = b} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 32 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e36 = <div style={makeStyle({ color: "red" })} />;"#,
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 32 },
            Hit { family: INLINE_STYLE, line: 1, column: 44 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e37 = <div style={{ outer: { inner: 1 } }} />;",
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 34 },
            Hit { family: INLINE_STYLE, line: 1, column: 43 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e38 = <div style={{ "--a": { color: "red" } }} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 43 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e39 = <div style={`--x`} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 32 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e40 = <div style={(a ? { "--x": 1 } : b)} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 52 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e41 = <div style:color="red" />;"#,
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e42 = <div attr:data-morph-x="1" />;"#,
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e43 = <div data-morph-x="1" />;"#,
        hits: &[Hit { family: DATA_MORPH, line: 1, column: 25 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e44 = <div data-morph-x={a} />;",
        hits: &[Hit { family: DATA_MORPH, line: 1, column: 25 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e45 = <div data-other="1" />;"#,
        hits: &[],
    },
    CorpusCase { file_name: "case.tsx", code: "export const e46 = <div style />;", hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e47 = <div style={a ? b.c : undefined} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 36 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e48 = <div style={a ? `t${b}` : undefined} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 36 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e49 = <div style={a ? -1 : undefined} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e50 = <div style={a ? this : undefined} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const k1 = a as object;",
        hits: &[Hit { family: CAST_TO_OBJECT, line: 1, column: 24 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const k2 = a as (object);",
        hits: &[Hit { family: CAST_TO_OBJECT, line: 1, column: 25 }],
    },
    CorpusCase { file_name: "case.tsx", code: "export const k3 = a as object[];", hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const k4 = a as unknown as object;",
        hits: &[Hit { family: CAST_TO_OBJECT, line: 1, column: 35 }],
    },
    CorpusCase { file_name: "case.tsx", code: "export const k5 = a satisfies object;", hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const k6 = a as object | null;",
        hits: &[],
    },
    CorpusCase { file_name: "case.tsx", code: "export const k7 = a as Object;", hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const k8 = a as Record<string, object>;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const k9 = a as (object | null);",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "try { a(); } catch { }",
        hits: &[Hit { family: NO_TRY, line: 1, column: 1 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "try { a(); } finally { }",
        hits: &[Hit { family: NO_TRY, line: 1, column: 1 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"throw new Error("x");"#,
        hits: &[Hit { family: NO_THROW, line: 1, column: 1 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"/* c */ throw new Error("y");"#,
        hits: &[Hit { family: NO_THROW, line: 1, column: 9 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const t1 = () => { throw 1; };",
        hits: &[Hit { family: NO_THROW, line: 1, column: 27 }],
    },
    CorpusCase { file_name: "case.tsx", code: r#"const s1 = "try { }";"#, hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"Promise.reject(new Error("x"));"#,
        hits: &[Hit { family: NO_PROMISE_REJECT, line: 1, column: 1 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "(Promise).reject(a);",
        hits: &[Hit { family: NO_PROMISE_REJECT, line: 1, column: 1 }],
    },
    CorpusCase { file_name: "case.tsx", code: r#"Promise["reject"](a);"#, hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "Promise[reject](a);",
        hits: &[Hit { family: NO_PROMISE_REJECT, line: 1, column: 1 }],
    },
    CorpusCase { file_name: "case.tsx", code: "Promise.resolve(a);", hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "Promise?.reject(a);",
        hits: &[Hit { family: NO_PROMISE_REJECT, line: 1, column: 1 }],
    },
    CorpusCase { file_name: "case.tsx", code: "Promise.reject.call(null, a);", hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const i1 = a._id;",
        hits: &[Hit { family: BACKEND_ID, line: 1, column: 19 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const i2 = a?._id;",
        hits: &[Hit { family: BACKEND_ID, line: 1, column: 19 }],
    },
    CorpusCase { file_name: "case.tsx", code: r#"export const i3 = a["_id"];"#, hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const i4 = a[_id];",
        hits: &[Hit { family: BACKEND_ID, line: 1, column: 19 }],
    },
    CorpusCase { file_name: "case.tsx", code: "export const i5 = a._idx;", hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const i6 = (a)._id;",
        hits: &[Hit { family: BACKEND_ID, line: 1, column: 19 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "a._id = 1;",
        hits: &[Hit { family: BACKEND_ID, line: 1, column: 1 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const i7 = a!._id;",
        hits: &[Hit { family: BACKEND_ID, line: 1, column: 19 }],
    },
    CorpusCase { file_name: "case.tsx", code: "export const i8 = { _id: 1 };", hits: &[] },
    CorpusCase { file_name: "case.tsx", code: r#"export const i9 = this?.["x"];"#, hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e51 = <div style={a ? { color: "x" } : b} />;"#,
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 38 },
            Hit { family: INLINE_STYLE, line: 1, column: 53 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e52 = <div style={{ color: "x" } || b} />;"#,
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 34 },
            Hit { family: INLINE_STYLE, line: 1, column: 50 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e53 = <div style={a && { color: "x" }} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 39 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e54 = <div style={{ "color": "x", "--z": 1 } as CSSProperties} />;"#,
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 32 },
            Hit { family: INLINE_STYLE, line: 1, column: 34 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: r#"export const e55 = <div style={makeStyle({ "--q": 1 })} />;"#,
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 32 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e56 = <div style={a ? b : (c)} />;",
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 36 },
            Hit { family: INLINE_STYLE, line: 1, column: 41 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e57 = <div style={a ? undefined : undefined} />;",
        hits: &[],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e58 = <div style={true} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 32 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e59 = <div style={a ? true : false} />;",
        hits: &[
            Hit { family: INLINE_STYLE, line: 1, column: 36 },
            Hit { family: INLINE_STYLE, line: 1, column: 43 },
        ],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e60 = <div style={(a)?.b} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 32 }],
    },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const i10 = a?.b._id;",
        hits: &[Hit { family: BACKEND_ID, line: 1, column: 20 }],
    },
    CorpusCase { file_name: "case.tsx", code: r#"export const i11 = a["_id"]?.x;"#, hits: &[] },
    CorpusCase {
        file_name: "case.tsx",
        code: "export const e62 = <div style={a.b?.c} />;",
        hits: &[Hit { family: INLINE_STYLE, line: 1, column: 32 }],
    },
    CorpusCase { file_name: "case.ts", code: "const a: any = {};", hits: &[] },
    CorpusCase { file_name: "case.ts", code: "export const k5 = <object>a;", hits: &[] },
    CorpusCase { file_name: "case.ts", code: "export const k6 = <object>(a);", hits: &[] },
    CorpusCase {
        file_name: "case.ts",
        code: "class K { #_id = 1; m() { return this.#_id; } }\nexport const k = K;",
        hits: &[Hit { family: BACKEND_ID, line: 1, column: 34 }],
    },
];

fn run_family(rule_name: &str, family: &'static str) {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let mut valid = Vec::new();
    let mut invalid = Vec::new();
    for c in CORPUS {
        let matching: Vec<ExpectedError> = c
            .hits
            .iter()
            .filter(|h| h.family == family)
            .map(|h| ExpectedError::at(h.family, h.line, h.column))
            .collect();
        if matching.is_empty() {
            valid.push(ValidCase::new(c.code, c.file_name));
        } else {
            invalid.push(InvalidCase::new(c.code, c.file_name, matching));
        }
    }
    run_rule_tester(&fixture_dir, rule_name, &valid, &invalid);
}

#[test]
fn no_backend_id_access_matches_go_corpus() {
    run_family("no-backend-id-access", BACKEND_ID);
}

#[test]
fn no_cast_to_object_matches_go_corpus() {
    run_family("no-cast-to-object", CAST_TO_OBJECT);
}

#[test]
fn no_data_morph_attribute_matches_go_corpus() {
    run_family("no-data-morph-attribute", DATA_MORPH);
}

#[test]
fn no_inline_style_matches_go_corpus() {
    run_family("no-inline-style", INLINE_STYLE);
}

#[test]
fn no_promise_reject_matches_go_corpus() {
    run_family("no-promise-reject", NO_PROMISE_REJECT);
}
