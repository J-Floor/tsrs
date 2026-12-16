//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_validate_jsx_nesting/solid_validate_jsx_nesting_test.go`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

fn valid(code: &str) -> ValidCase {
    ValidCase::new(code, "react.tsx")
}

fn invalid(code: &str, ids: &[&'static str]) -> InvalidCase {
    InvalidCase::new(code, "react.tsx", ids.iter().copied().map(ExpectedError::id).collect())
}

#[test]
fn solid_validate_jsx_nesting_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid_cases = vec![
        valid("let el = <div><p>Hello world!</p></div>;"),
        valid("let el = <p><span>Hello world!</span></p>;"),
        valid("let el = <p>Hello <em>world</em>!</p>;"),
        valid("let el = <p>one<br />two</p>;"),
        valid("let el = <table><tbody><tr><td>1</td></tr></tbody></table>;"),
        valid("let el = <ul><li>one</li><li>two</li></ul>;"),
        valid("let el = <select><option>one</option></select>;"),
        valid("let el = <h1><div>Hello world!</div></h1>;"),
        valid("let el = <div><figcaption>Hello world!</figcaption></div>;"),
        valid("let el = <ul><figcaption>Hello world!</figcaption></ul>;"),
        valid("let el = <div><summary>Hello world!</summary></div>;"),
        valid("let el = <html><body><figcaption>Caption</figcaption></body></html>;"),
        valid("let el = <body><dd>Definition</dd></body>;"),
        valid("let el = <body><dt>Term</dt></body>;"),
        valid("let el = <body><summary>More</summary></body>;"),
        valid("let el = <body><area shape=\"rect\" coords=\"0,0,1,1\" href=\"/\" /></body>;"),
        valid("let el = <html><head><basefont /></head></html>;"),
        valid("let el = <table><script>{\"1\"}</script></table>;"),
        valid("let el = <table><style>{\"td{}\"}</style></table>;"),
        valid(
            "let el = <table><tbody><tr><td><figcaption>Caption</figcaption></td></tr></tbody></table>;",
        ),
        valid("let el = <table><tbody><tr><th><dd>Definition</dd></th></tr></tbody></table>;"),
        valid("let el = <table><tbody><tr><template /></tr></tbody></table>;"),
        valid("let el = <table><tbody><script>{\"1\"}</script></tbody></table>;"),
        valid("let el = <table><thead><template /></thead></table>;"),
        valid("let el = <table><tfoot><template /></tfoot></table>;"),
        valid("let el = <table><colgroup><template /></colgroup></table>;"),
        valid("let el = <table><caption><figcaption>Caption</figcaption></caption></table>;"),
        valid("let el = <math><mi>x</mi><mo>=</mo><mn>1</mn></math>;"),
        valid("let el = <math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>;"),
        valid("let el = <math><semantics><mi>x</mi></semantics></math>;"),
        valid("let el = <svg><a href=\"/\"><path d=\"\" /></a></svg>;"),
        valid("let el = <svg><tr /></svg>;"),
        valid("let el = <svg><a href=\"/one\"><a href=\"/two\" /></a></svg>;"),
        valid("let el = <svg><title><b>Hello world!</b></title></svg>;"),
        valid("let el = <svg><font><a href=\"/one\"><a href=\"/two\" /></a></font></svg>;"),
        valid(
            "let el = <math><annotation-xml><a href=\"/one\"><a href=\"/two\" /></a></annotation-xml></math>;",
        ),
        valid("let el = <svg><title>one<br />two</title></svg>;"),
        valid("let el = <optgroup label=\"Group\"><br /></optgroup>;"),
        valid("let el = <foreignObject><figcaption>Caption</figcaption></foreignObject>;"),
        valid("let el = <math><clipPath /></math>;"),
        valid("let el = <math><title><a href=\"/one\"><a href=\"/two\" /></a></title></math>;"),
        valid("let el = <svg><mi><a href=\"/one\"><a href=\"/two\" /></a></mi></svg>;"),
        valid(
            "let el = <svg><math><mi><a href=\"/one\"><a href=\"/two\" /></a></mi></math></svg>;",
        ),
        valid("let el = <svg><g><math><title><b>Hello world!</b></title></math></g></svg>;"),
        valid(
            "let el = <math><svg><title><a href=\"/one\"><a href=\"/two\" /></a></title></svg></math>;",
        ),
        valid("let el = <math>{ok && <svg><title><b>Hello world!</b></title></svg>}</math>;"),
        valid("let el = <math><mi><mglyph><caption /></mglyph></mi></math>;"),
        valid("let el = <math><mtext><malignmark><caption /></malignmark></mtext></math>;"),
        valid(
            "let el = <figure><a href=\"/x\"><img src=\"a.png\" /><figcaption>Caption</figcaption></a></figure>;",
        ),
        valid("let el = <figure><div><figcaption>Caption</figcaption></div></figure>;"),
        valid("let el = <details><div><summary>More</summary></div></details>;"),
        valid("let el = <div><area shape=\"rect\" coords=\"0,0,1,1\" href=\"/\" /></div>;"),
        valid("let el = <dl><div><dt>term</dt><dd>definition</dd></div></dl>;"),
        valid(
            "let el = <my-figure><img src=\"a.png\" /><figcaption>Caption</figcaption></my-figure>;",
        ),
        valid("let el = <p><my-widget>Hello world!</my-widget></p>;"),
        valid("let el = <h1><span><h2>Hello world!</h2></span></h1>;"),
        valid("let el = <math><mi>x</mi></math>;"),
        valid("let el = <math><msqrt><mn>2</mn></msqrt></math>;"),
        valid("let el = <svg><text>Hello world!</text></svg>;"),
        valid("let el = <svg><foreignObject><div>Hello world!</div></foreignObject></svg>;"),
        valid("let el = <my-widget><div>Hello world!</div></my-widget>;"),
        valid("let el = <p><Foo /></p>;"),
        valid("let el = <Foo><hr /></Foo>;"),
        valid("let el = <p><Foo.Bar /></p>;"),
        valid("let el = <Dynamic component={tag}><hr /></Dynamic>;"),
        valid("let el = <p><Show when={condition}><hr /></Show></p>;"),
        valid("let el = <table>{items.map((item) => <div>{item}</div>)}</table>;"),
        valid("let el = <p fallback={<hr />}>Hello world!</p>;"),
        valid("let el = <><p>Hello world!</p><hr /></>;"),
        valid("let el = <hr />;"),
    ];

    let invalid_cases = vec![
        invalid("let el = <head><div /></head>;", &["invalidNesting"]),
        invalid("let el = <body><tr /></body>;", &["invalidNesting"]),
        invalid("let el = <p><div>Hello world!</div></p>;", &["invalidNesting"]),
        invalid("let el = <p><hr /></p>;", &["invalidNesting"]),
        invalid("let el = <p>Hello <p>world</p>!</p>;", &["invalidNesting"]),
        invalid("let el = <table><div>Hello world!</div></table>;", &["invalidNesting"]),
        invalid("let el = <tr><div>Hello world!</div></tr>;", &["invalidNesting"]),
        invalid(
            "let el = <table><tbody><tr><td><tr /></td></tr></tbody></table>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <a href=\"/one\"><a href=\"/two\">Hello world!</a></a>;",
            &["invalidNesting"],
        ),
        invalid("let el = <button><button>Hello world!</button></button>;", &["invalidNesting"]),
        invalid("let el = <form><form>Hello world!</form></form>;", &["invalidNesting"]),
        invalid("let el = <svg><div>Hello world!</div></svg>;", &["invalidNesting"]),
        invalid(
            "let el = <svg><foreignObject><p><div>Hello world!</div></p></foreignObject></svg>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <math><mi><a href=\"/one\"><a href=\"/two\">x</a></a></mi></math>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <svg><foreignobject><a href=\"/one\"><a href=\"/two\" /></a></foreignobject></svg>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <math><annotation-xml Encoding=\"text/html\"><a href=\"/one\"><a href=\"/two\" /></a></annotation-xml></math>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <math><mi><span><mglyph><caption /></mglyph></span></mi></math>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <svg><g><p><a href=\"/one\"><a href=\"/two\" /></a></p></g></svg>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <svg><font color=\"red\"><a href=\"/one\"><a href=\"/two\" /></a></font></svg>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <math><annotation-xml encoding=\"text/html\"><a href=\"/one\"><a href=\"/two\" /></a></annotation-xml></math>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <math><svg><title><b>Hello world!</b></title></svg></math>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <svg><math><title><a href=\"/one\"><a href=\"/two\" /></a></title></math></svg>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <svg>{ok && <math><mi><a href=\"/one\"><a href=\"/two\" /></a></mi></math>}</svg>;",
            &["invalidNesting"],
        ),
        invalid(
            "let el = <math><annotation-xml><svg><title><a href=\"/one\"><a href=\"/two\" /></a></title></svg></annotation-xml></math>;",
            &["invalidNesting"],
        ),
        invalid("let el = <table><thead><th>1</th></thead></table>;", &["invalidNesting"]),
        invalid("let el = <table><col /></table>;", &["invalidNesting"]),
        invalid("let el = <div><tr><td>1</td></tr></div>;", &["invalidNesting"]),
        invalid("let el = <ul><li>one<li>two</li></li></ul>;", &["invalidNesting"]),
        invalid("let el = <h1><h2>Hello world!</h2></h1>;", &["invalidNesting"]),
        invalid("let el = <textarea><div>Hello world!</div></textarea>;", &["invalidNesting"]),
        invalid("let el = <x-row><td>1</td></x-row>;", &["invalidNesting"]),
        invalid("let el = <p>{<hr />}</p>;", &["invalidNestingInserted"]),
        invalid("let el = <p>{condition && <hr />}</p>;", &["invalidNestingInserted"]),
        invalid(
            "let el = <p>{condition ? <hr /> : <div />}</p>;",
            &["invalidNestingInserted", "invalidNestingInserted"],
        ),
        invalid("let el = <p>{[<hr />]}</p>;", &["invalidNestingInserted"]),
        invalid("let el = <p children={<hr />} />;", &["invalidNestingInserted"]),
        invalid("let el = <p><div><p><hr /></p></div></p>;", &["invalidNesting", "invalidNesting"]),
        invalid("let el = <p><div /><div /></p>;", &["invalidNesting", "invalidNesting"]),
        // Beyond upstream: the parser reads a font with color, and an
        // annotation-xml with encoding text/html, as HTML, so these reports are real.
        invalid("let el = <svg><font color=\"red\"><td /></font></svg>;", &["invalidNesting"]),
        invalid(
            "let el = <math><annotation-xml encoding=\"text/html\"><tr /></annotation-xml></math>;",
            &["invalidNesting"],
        ),
    ];

    run_rule_tester(&fixture_dir, "solid-validate-jsx-nesting", &valid_cases, &invalid_cases);
}
