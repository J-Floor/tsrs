use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_class_name() {
    let dir = minimal_fixture_dir();
    let default_opts = r#"{"format": "^\\$?[A-Z][a-zA-Z0-9]*$"}"#;
    let custom_opts = r#"{"format": "^[_A-Z][a-zA-Z0-9]*$"}"#;
    run_rule_tester(
        &dir,
        "class-name",
        &[
            ValidCase::ts(
                r"
class MyClass {}
var x = class y {};
interface MyInterface {}
",
            )
            .with_options(default_opts),
            ValidCase::ts(
                r"
class MyClass {}
class _MyClass {}
interface _MyInterface {}
",
            )
            .with_options(custom_opts),
            ValidCase::ts("interface $ZodCheckDef {}\nclass $ServiceProvider {}"),
        ],
        &[
            InvalidCase::ts("class my_class {}", vec![ExpectedError::at("renameClass", 1, 7)])
                .with_options(default_opts),
            InvalidCase::ts(
                "interface my_interface {}",
                vec![ExpectedError::at("renameClass", 1, 11)],
            )
            .with_options(default_opts),
            InvalidCase::ts(
                "interface $my_interface {}",
                vec![ExpectedError::at("renameClass", 1, 11)],
            ),
            InvalidCase::ts("class __MyClass {}", vec![ExpectedError::at("renameClass", 1, 7)])
                .with_options(custom_opts),
            InvalidCase::ts(
                "interface __MyInterface {}",
                vec![ExpectedError::at("renameClass", 1, 11)],
            )
            .with_options(custom_opts),
        ],
    );
}
