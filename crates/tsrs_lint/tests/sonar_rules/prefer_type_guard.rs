use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_prefer_type_guard() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "prefer-type-guard",
        &[
            ValidCase::ts(
                "function isFish(animal: Animal): animal is Fish {\n  return (animal as Fish).swim !== undefined;\n}",
            ),
            ValidCase::ts(
                "function isFish(animal: Animal) {\n  return (animal as Fish).swim !== null;\n}",
            ),
            ValidCase::ts(
                "function isFish(animal: Animal) {\n  return (animal as any).swim != undefined;\n}",
            ),
            ValidCase::ts(
                "function isNotFish(animal: Animal) {\n  return !((animal as Fish).swim);\n}",
            ),
            ValidCase::ts("function isFish(animal: Animal) {\n  return !!(animal as Fish);\n}"),
            ValidCase::ts(
                "function isFish(animal: Animal, foo: String) {\n  return !!((animal as Fish).swim);\n}",
            ),
            ValidCase::ts("let typePredicate = (animal: Animal) => !!(animal as Fish).swim;"),
            ValidCase::ts(
                "let isFish = function (animal: Animal) { return (animal as Fish).swim !== undefined; }",
            ),
            ValidCase::ts("declare function isFishNoBody(): boolean"),
        ],
        &[
            InvalidCase::ts(
                "function isFish(animal: Animal) {\n  return (animal as Fish).swim !== undefined;\n}",
                vec![
                    ExpectedError::at("useTypePredicate", 1, 10)
                        .with_suggestions(vec!["suggestTypePredicate"]),
                ],
            ),
            InvalidCase::ts(
                "function isFish(animal: Animal) : boolean {\n  return (animal as Fish).swim !== undefined;\n}",
                vec![
                    ExpectedError::id("useTypePredicate")
                        .with_suggestions(vec!["suggestTypePredicate"]),
                ],
            ),
            InvalidCase::ts(
                "function isFish(animal: Animal) {\n  return undefined !== (animal as Fish).swim;\n}",
                vec![
                    ExpectedError::id("useTypePredicate")
                        .with_suggestions(vec!["suggestTypePredicate"]),
                ],
            ),
            InvalidCase::ts(
                "function isFish(animal: Animal) {\n  return (<Fish> animal).swim !== undefined;\n}",
                vec![
                    ExpectedError::id("useTypePredicate")
                        .with_suggestions(vec!["suggestTypePredicate"]),
                ],
            ),
            InvalidCase::ts(
                "function isFish(animal: Animal) {\n  return Boolean((animal as Fish).swim);\n}",
                vec![
                    ExpectedError::id("useTypePredicate")
                        .with_suggestions(vec!["suggestTypePredicate"]),
                ],
            ),
            InvalidCase::ts(
                "function isFish(animal: Animal) {\n  return !!((animal as Fish).swim);\n}",
                vec![
                    ExpectedError::id("useTypePredicate")
                        .with_suggestions(vec!["suggestTypePredicate"]),
                ],
            ),
            InvalidCase::ts(
                "class Animal {\n  swim?: Function;\n  isFish(): boolean {\n    return !!(this as Fish).swim;\n  }\n  isFishOK(): this is Fish {\n    return !!(this as Fish).swim;\n  }\n}",
                vec![
                    ExpectedError::at("useTypePredicate", 3, 3)
                        .with_suggestions(vec!["suggestTypePredicate"]),
                ],
            ),
            InvalidCase::ts(
                "class Farm {\n  isFish(animal: Animal) {\n    return !!((animal as Fish).swim);\n  }\n  isFishOK(animal: Animal): animal is Fish {\n    return !!((animal as Fish).swim);\n  }\n  get getIsFish(animal: Animal) {\n    return !!((animal as Fish).swim);\n  }\n}",
                vec![
                    ExpectedError::id("useTypePredicate")
                        .with_suggestions(vec!["suggestTypePredicate"]),
                ],
            ),
        ],
    );
}
