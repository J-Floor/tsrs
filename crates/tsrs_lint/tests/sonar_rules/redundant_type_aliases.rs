use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_redundant_type_aliases() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "redundant-type-aliases",
        &[
            ValidCase::ts("type Pair = [string, number];"),
            ValidCase::ts("type Maybe = string | undefined;"),
            ValidCase::ts("type Callback = () => void;"),
            ValidCase::ts("type Unresolved = WhoKnows;"),
            ValidCase::ts("type Generic<T> = T;"),
            ValidCase::ts("type StringArray = Array<string>;"),
        ],
        &[
            InvalidCase::ts(
                r"type Numbers        = number[];
type MaybeString    = string | undefined;
type pi             = 3.14;
type NoIdea         = WhoKnows;
type StringArray    = Array<string>;

type MyAny          = any;
//   ^^^^^
type MyBigInt       = bigint;
type MyBoolean      = boolean;
type MyNever        = never;
type MyNull         = null;
type MyNumber       = number;
type MyString       = string;
type MySymbol       = symbol;
type MyUndefined    = undefined;
type MyUnknown      = unknown;
type MyVoid         = void;
type MyPiAlias      = pi;
",
                vec![
                    ExpectedError::at("redundantTypeAlias", 7, 6),
                    ExpectedError::line("redundantTypeAlias", 9),
                    ExpectedError::line("redundantTypeAlias", 10),
                    ExpectedError::line("redundantTypeAlias", 11),
                    ExpectedError::line("redundantTypeAlias", 12),
                    ExpectedError::line("redundantTypeAlias", 13),
                    ExpectedError::line("redundantTypeAlias", 14),
                    ExpectedError::line("redundantTypeAlias", 15),
                    ExpectedError::line("redundantTypeAlias", 16),
                    ExpectedError::line("redundantTypeAlias", 17),
                    ExpectedError::line("redundantTypeAlias", 18),
                    ExpectedError::line("redundantTypeAlias", 19),
                ],
            ),
            InvalidCase::ts(
                "export type MyString = string;",
                vec![ExpectedError::at("redundantTypeAlias", 1, 13)],
            ),
            InvalidCase::ts(
                "type Parens = (string);",
                vec![ExpectedError::at("redundantTypeAlias", 1, 6)],
            ),
            InvalidCase::ts(
                "type Nothing = null; type Ref = Nothing;",
                vec![
                    ExpectedError::line("redundantTypeAlias", 1),
                    ExpectedError::line("redundantTypeAlias", 1),
                ],
            ),
        ],
    );
}
