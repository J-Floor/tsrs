//! Port of J-OS `packages/lint-typed/src/disables.test.ts` and `ownership.test.ts`.

use tsrs_lint::jos_runner::directives::{
    DisableIndex, Owner, Problem, TypedRules, owner_of, rules_of,
};
use tsrs_lint::jos_runner::position::Locator;

const RULE: &str = "must-use-result";
const FILE: &str = "/repo/file.tsx";
const UNUSED: &str = "unused-disable-directive";
const INVALID: &str = "invalid-disable-directive";
const ANY_COLUMN: u32 = 1;
const LATE_COLUMN: u32 = 40;

/// The typed rules these fixtures name. `no-console` is oxlint's, not typed.
fn typed() -> TypedRules {
    [RULE, "no-ignored-return", "no-throw"].map(String::from).into_iter().collect()
}

fn index_with(text: &str, typed: &TypedRules) -> DisableIndex {
    DisableIndex::new(FILE, text, &Locator::new(text), typed)
}

fn index(text: &str) -> DisableIndex {
    index_with(text, &typed())
}

/// Whether `rule` is disabled at line `line`, at the start of that line.
fn disabled_on(text: &str, line: u32, rule: &str) -> bool {
    index(text).is_disabled(line, ANY_COLUMN, rule)
}

fn problem(line: u32, column: u32, rule: &str, message: &str) -> Problem {
    Problem { line, column, rule: rule.into(), message: message.into() }
}

#[test]
fn next_line_covers_only_the_next_line() {
    let text = "// oxlint-disable-next-line must-use-result\nsave();\nsave();";
    assert!(disabled_on(text, 2, RULE));
    assert!(!disabled_on(text, 3, RULE));
}

#[test]
fn rule_names_split_on_commas_only() {
    let listed = "// oxlint-disable-next-line no-ignored-return, must-use-result\nsave();";
    let spaced = "// oxlint-disable-next-line no-ignored-return must-use-result\nsave();";
    assert!(disabled_on(listed, 2, RULE));
    assert!(!disabled_on(spaced, 2, RULE));
}

#[test]
fn disable_line_covers_its_own_line() {
    let text = "save(); // oxlint-disable-line must-use-result\nsave();";
    assert!(disabled_on(text, 1, RULE));
    assert!(!disabled_on(text, 2, RULE));
}

#[test]
fn block_disable_covers_until_enabled() {
    let text = "/* oxlint-disable must-use-result */\nsave();\n/* oxlint-enable must-use-result */\nsave();";
    assert!(disabled_on(text, 1, RULE));
    assert!(disabled_on(text, 2, RULE));
    assert!(!disabled_on(text, 4, RULE));
}

#[test]
fn bare_enable_ends_every_block_disable() {
    let text = "/* oxlint-disable must-use-result */\na();\n/* oxlint-enable */\nb();";
    assert!(disabled_on(text, 2, RULE));
    assert!(!disabled_on(text, 4, RULE));
}

#[test]
fn block_disable_does_not_reach_back() {
    let text = "save();\n/* oxlint-disable must-use-result */\nsave();";
    assert!(!disabled_on(text, 1, RULE));
    assert!(disabled_on(text, 3, RULE));
}

#[test]
fn eslint_comments_are_not_directives() {
    let text =
        "// oxlint-disable-next-line must-use-result\nsave();\n/* eslint-disable */\nsave();";
    assert!(disabled_on(text, 2, RULE));
    assert!(!disabled_on(text, 4, RULE));
}

#[test]
fn another_rules_directive_does_not_disable_this_one() {
    let text = "// oxlint-disable-next-line no-ignored-return\nsave();";
    assert!(!disabled_on(text, 2, RULE));
    assert!(disabled_on(text, 2, "no-ignored-return"));
}

#[test]
fn text_after_the_separator_is_the_reason() {
    let text =
        "// oxlint-disable-next-line no-ignored-return -- must-use-result is fine here\nsave();";
    assert!(!disabled_on(text, 2, RULE));
}

#[test]
fn a_prefixed_rule_name_does_not_match() {
    let text = "// oxlint-disable-next-line sonarjs/no-ignored-return\nsave();";
    assert!(!disabled_on(text, 2, "no-ignored-return"));
    assert_eq!(index(text).problems(), vec![]);
}

#[test]
fn line_comment_disable_is_a_finding() {
    let mut index = index("// oxlint-disable must-use-result\nsave();");
    assert!(!index.is_disabled(2, ANY_COLUMN, RULE));
    assert_eq!(
        index.problems(),
        vec![problem(
            1,
            1,
            INVALID,
            "oxlint-disable must be a block comment: write /* oxlint-disable <rules> */"
        )]
    );
}

#[test]
fn bare_line_enable_is_oxlints() {
    let mut index = index("/* oxlint-disable must-use-result */\n// oxlint-enable\nsave();");
    assert!(index.is_disabled(3, ANY_COLUMN, RULE));
    assert_eq!(index.problems(), vec![]);
}

#[test]
fn bare_line_enable_after_oxlint_disable_is_ignored() {
    let index =
        index("// oxlint-disable no-console -- r\nconsole.log(1);\n// oxlint-enable\nsave();");
    assert_eq!(index.problems(), vec![]);
}

#[test]
fn mixed_block_enable_is_a_form_finding() {
    let index = index(
        "/* oxlint-disable must-use-result */\n/* oxlint-enable no-console, no-throw */\nsave();",
    );
    let forms: Vec<Problem> = index.problems().into_iter().filter(|p| p.rule == INVALID).collect();
    assert_eq!(forms.len(), 1);
    assert_eq!(forms[0].message, "name typed rules and oxlint rules in separate comments");
}

#[test]
fn bare_block_enable_after_oxlint_disable_gives_no_problem() {
    let index = index(
        "/* oxlint-disable no-console -- r */\nconsole.log(1);\n/* oxlint-enable */\nsave();",
    );
    assert_eq!(index.problems(), vec![]);
}

#[test]
fn enable_next_line_and_enable_line_are_not_directives() {
    let text = "/* oxlint-disable must-use-result */\n// oxlint-enable-next-line must-use-result\nsave();\n// oxlint-enable-line must-use-result";
    assert!(disabled_on(text, 3, RULE));
    assert!(disabled_on(text, 4, RULE));
}

#[test]
fn block_next_line_counts_from_the_comment_end() {
    let text = "/* oxlint-disable-next-line\n  must-use-result -- reason */\nsave();";
    assert!(!disabled_on(text, 2, RULE));
    assert!(disabled_on(text, 3, RULE));
}

#[test]
fn block_disable_line_spanning_lines_applies_nothing() {
    let text = "save(); /* oxlint-disable-line\n  must-use-result */\nsave();";
    assert!(!disabled_on(text, 1, RULE));
    assert!(!disabled_on(text, 2, RULE));
}

#[test]
fn multi_line_block_list_names_several_rules() {
    let text = "/* oxlint-disable\n  no-ignored-return,\n  must-use-result */\nsave();";
    assert!(disabled_on(text, 4, RULE));
}

#[test]
fn directives_inside_literals_are_not_comments() {
    for text in [
        "const note = \"// oxlint-disable-next-line must-use-result\";\nsave();",
        "const note = '/* oxlint-disable must-use-result */';\nsave();",
        "const note = `// oxlint-disable-next-line must-use-result`;\nsave();",
        "const note = `${ `x` } // oxlint-disable-next-line must-use-result`;\nsave();",
        "const pattern = /\\/\\/ oxlint-disable-next-line must-use-result/;\nsave();",
    ] {
        assert!(!disabled_on(text, 2, RULE), "{text}");
    }
}

#[test]
fn comment_after_an_interpolation_is_read() {
    let text = "const note = `${ 1 }`; // oxlint-disable-line must-use-result\nsave();";
    assert!(disabled_on(text, 1, RULE));
}

#[test]
fn jsx_apostrophe_does_not_hide_the_next_directive() {
    let text = "const view = <p>Don't</p>;\n// oxlint-disable-next-line must-use-result\nsave();";
    assert!(disabled_on(text, 3, RULE));
}

#[test]
fn line_after_multibyte_text() {
    let text = "const label = 'é';\n// oxlint-disable-next-line must-use-result\nsave();";
    assert!(disabled_on(text, 3, RULE));
}

#[test]
fn block_columns_on_the_same_line() {
    let text = "save(); /* oxlint-disable must-use-result */ save();";
    assert!(!index(text).is_disabled(1, ANY_COLUMN, RULE));
    assert!(index(text).is_disabled(1, LATE_COLUMN, RULE));
}

#[test]
fn three_dashes_are_not_the_separator() {
    let text = "// oxlint-disable-next-line sonarjs/x --- must-use-result\nsave();";
    assert!(!disabled_on(text, 2, RULE));
}

#[test]
fn unused_next_line_is_reported() {
    let mut index = index("// oxlint-disable-next-line must-use-result -- reason\nsave();");
    index.is_disabled(2, ANY_COLUMN, "solid-reactivity");
    assert_eq!(
        index.problems(),
        vec![problem(
            1,
            1,
            UNUSED,
            "oxlint-disable-next-line must-use-result suppresses nothing; remove it"
        )]
    );
}

#[test]
fn used_next_line_is_not_reported() {
    let mut index = index("// oxlint-disable-next-line must-use-result\nsave();");
    index.is_disabled(2, ANY_COLUMN, RULE);
    assert_eq!(index.problems(), vec![]);
}

#[test]
fn unused_block_disable_is_reported_an_enable_never() {
    let index =
        index("/* oxlint-disable must-use-result -- reason */\nsave();\n/* oxlint-enable */");
    let messages: Vec<String> = index.problems().into_iter().map(|p| p.message).collect();
    assert_eq!(messages, vec!["oxlint-disable must-use-result suppresses nothing; remove it"]);
}

#[test]
fn used_block_disable_is_not_reported() {
    let mut index = index("/* oxlint-disable must-use-result */\nsave();\n/* oxlint-enable */");
    index.is_disabled(2, ANY_COLUMN, RULE);
    assert_eq!(index.problems(), vec![]);
}

#[test]
fn line_disable_for_another_line_is_reported() {
    let mut index = index("save(); // oxlint-disable-line must-use-result\nsave();");
    index.is_disabled(2, ANY_COLUMN, RULE);
    let lines: Vec<u32> = index.problems().into_iter().map(|p| p.line).collect();
    assert_eq!(lines, vec![1]);
}

#[test]
fn directive_naming_no_typed_rule_is_oxlints() {
    let mut index = index("// oxlint-disable-next-line no-console -- r\nsave();");
    assert!(!index.is_disabled(2, ANY_COLUMN, RULE));
    assert_eq!(index.problems(), vec![]);
}

#[test]
fn typed_and_oxlint_rules_together_is_a_form_problem() {
    let typed: TypedRules = std::iter::once("no-throw".to_owned()).collect();
    let mut index =
        index_with("// oxlint-disable-next-line no-throw, no-console -- r\nsave();", &typed);
    assert!(!index.is_disabled(2, ANY_COLUMN, "no-throw"));
    assert_eq!(
        index.problems(),
        vec![problem(1, 1, INVALID, "name typed rules and oxlint rules in separate comments")]
    );
}

#[test]
fn disable_naming_no_rule_is_a_form_problem() {
    let mut index = index("// oxlint-disable-next-line -- r\nsave();");
    assert!(!index.is_disabled(2, ANY_COLUMN, RULE));
    assert_eq!(index.problems(), vec![problem(1, 1, INVALID, "name the rules this disables")]);
}

#[test]
fn many_lookups_from_one_parse() {
    let mut index = index("// oxlint-disable-next-line must-use-result\nsave();\nsave();");
    assert!(index.is_disabled(2, ANY_COLUMN, RULE));
    assert!(!index.is_disabled(3, ANY_COLUMN, RULE));
}

#[test]
fn file_without_the_prefix_has_no_directives() {
    let mut index = index("save();\n// eslint-disable-next-line\nsave();");
    assert!(!index.is_disabled(3, ANY_COLUMN, RULE));
    assert_eq!(index.problems(), vec![]);
}

#[test]
fn directive_keyword_must_end_the_word() {
    let text = "// oxlint-disable-next-lineX must-use-result -- no\nsave();\n/* oxlint-disablex must-use-result */\nsave();";
    assert!(!disabled_on(text, 2, RULE));
    assert!(!disabled_on(text, 4, RULE));
    assert_eq!(index(text).problems(), vec![]);
}

#[test]
fn rules_of_reads_the_list_before_the_reason() {
    assert_eq!(rules_of(" foo -- why"), vec!["foo"]);
    assert_eq!(rules_of(" foo ---- why"), vec!["foo"]);
    assert_eq!(rules_of(" foo, bar,  -- why"), vec!["foo", "bar"]);
    assert_eq!(rules_of(" -- why"), Vec::<String>::new());
    assert_eq!(rules_of(" foo --"), vec!["foo"]);
    assert_eq!(rules_of(" foo--bar"), vec!["foo--bar"]);
}

#[test]
fn owner_of_names_typed_oxlint_or_mixed() {
    let typed: TypedRules = ["no-throw", "must-use-result"].map(String::from).into_iter().collect();
    assert_eq!(owner_of(&["no-throw".into()], &typed), Owner::Typed);
    assert_eq!(owner_of(&["no-debugger".into()], &typed), Owner::Oxlint);
    assert_eq!(owner_of(&["no-throw".into(), "no-debugger".into()], &typed), Owner::Mixed);
}
