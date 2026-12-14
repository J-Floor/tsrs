//! Unit/integration tests for `sonar_rules::shared::{regex, scslre}` (Batch 4).

use tsrs_lint::sonar_rules::shared::regex::{
    FlagsData, SimplifiedRegexCharacterClass, new_regexp_literal_source, parse_regexp_literal,
    tokenize_string,
};
use tsrs_lint::sonar_rules::shared::scslre::{self, AnalysisOptions, ReportType};

#[test]
fn test_regexpp_parse_and_new_regexp_literal_source() {
    assert_eq!(new_regexp_literal_source("", ""), Some("/(?:)/".to_owned()));
    assert_eq!(new_regexp_literal_source("a/b", "gi"), Some(r"/a\/b/gi".to_owned()));
    assert_eq!(new_regexp_literal_source("a", "ig"), Some("/a/gi".to_owned()));
    assert_eq!(new_regexp_literal_source("a", "uv"), None);
    assert_eq!(new_regexp_literal_source("a", "gg"), None);
    assert_eq!(new_regexp_literal_source("a", "z"), None);

    let ast = parse_regexp_literal(r"/(?<x>\w+)\k<x>/u").expect("valid regex");
    assert!(ast.flags_data().unicode);
    assert!(!ast.flags_data().ignore_case);
    assert!(parse_regexp_literal("/[unterminated/").is_err());
    assert!(parse_regexp_literal("/(?i-i:a)/").is_err());
    assert!(parse_regexp_literal("/(?i:a)/").is_ok());
    assert!(parse_regexp_literal("/[a&&b]/v").is_ok());
    assert!(parse_regexp_literal(r"/[\p{ASCII}--[0-9]]/v").is_ok());
}

#[test]
fn test_string_tokenizer_and_simplified_char_class() {
    let tokens = tokenize_string(r"a\nb\/c");
    assert!(tokens.len() >= 2);
    assert_eq!(tokens[0].value, "a");
    assert_eq!(tokens[0].range, [0, 1]);
    assert_eq!(tokens[1].value, "\n");
    assert_eq!(tokens[1].range, [1, 3]);

    let ast = parse_regexp_literal("/[a-z0-9a]/").expect("valid");
    let flags = FlagsData::default();
    let cc_id = ast.alternative_elements(ast.alternatives(ast.pattern).unwrap()[0])[0];
    let tsrs_lint::sonar_rules::shared::regex::RegexNodeKind::CharacterClass {
        elements: elems,
        ..
    } = ast.kind(cc_id)
    else {
        panic!("expected character class");
    };
    let mut cls = SimplifiedRegexCharacterClass::new(flags, &ast, None);
    cls.add(&ast, elems[0]);
    cls.add(&ast, elems[1]);
    let single = SimplifiedRegexCharacterClass::new(flags, &ast, Some(elems[2]));
    let inter = single.find_intersections(&cls);
    assert_eq!(inter, vec![elems[0]]);
}

#[test]
fn test_scslre_exponential_vs_polynomial_vs_safe() {
    let exp = parse_regexp_literal("/(a+)+$/").expect("valid");
    let res = scslre::analyse(&exp, AnalysisOptions::default()).expect("analyse");
    assert!(res.reports.iter().any(|r| r.exponential), "expected exponential report");

    let poly = parse_regexp_literal("/a+b/").expect("valid");
    let res = scslre::analyse(&poly, AnalysisOptions::default()).expect("analyse");
    assert!(!res.reports.is_empty());
    assert!(res.reports.iter().all(|r| !r.exponential));
    assert!(res.reports.iter().any(|r| r.report_type == ReportType::Move));

    let safe = parse_regexp_literal("/^a+b/").expect("valid");
    let res = scslre::analyse(&safe, AnalysisOptions::default()).expect("analyse");
    assert!(res.reports.is_empty(), "expected no reports for /^a+b/");

    let unicode_prop = parse_regexp_literal(r"/(\p{Letter}+)+$/u").expect("valid");
    let res = scslre::analyse(&unicode_prop, AnalysisOptions::default()).expect("analyse");
    assert!(res.reports.iter().any(|r| r.exponential));
}
