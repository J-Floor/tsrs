use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_collection_size_mischeck() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-collection-size-mischeck",
        &[
            ValidCase::ts(
                r"
const arr: number[] = [];
if (arr.length < 1) {}
if (arr.length > 0) {}
if (arr.length >= 1) {}
",
            ),
            ValidCase::ts(
                r"
const obj = { length: -4, size: -5 };
if (obj.size >= 0) {}
if (obj.length < 0) {}
",
            ),
            ValidCase::ts("declare const xs: string[] | undefined; if (xs?.length < 0) {}"),
            ValidCase::ts("declare const xs: string[]; if (xs.length < 0n) {}"),
        ],
        &[
            InvalidCase::ts(
                "declare const collection: Map<string, string>;\nif (collection.size < 0) {}",
                vec![
                    ExpectedError::at("fixCollectionSizeCheck", 2, 5)
                        .with_suggestions(vec!["suggestFixedSizeCheck"]),
                ],
            ),
            InvalidCase::ts(
                "declare const collection: string[];\nif (collection.length < 0) {}",
                vec![
                    ExpectedError::at("fixCollectionSizeCheck", 2, 5)
                        .with_suggestions(vec!["suggestFixedSizeCheck"]),
                ],
            ),
            InvalidCase::ts(
                "declare const collection: string[];\nif (collection.length >= 0) {}",
                vec![
                    ExpectedError::at("fixCollectionSizeCheck", 2, 5)
                        .with_suggestions(vec!["suggestFixedSizeCheck"]),
                ],
            ),
            InvalidCase::ts(
                "const set = new Set();\nif (set.size < 0) {}",
                vec![
                    ExpectedError::at("fixCollectionSizeCheck", 2, 5)
                        .with_suggestions(vec!["suggestFixedSizeCheck"]),
                ],
            ),
        ],
    );
}
