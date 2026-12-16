use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_nested_template_literals() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-nested-template-literals",
        &[
            ValidCase::ts("let nestedMessage = `${count} ${color}`;"),
            ValidCase::ts("let message = `I have ${color ? nestedMessage : count} apples`;"),
            ValidCase::ts(
                "let message = `I have \n${color ? `${count} ${color}` : count} \napples`;",
            ),
        ],
        &[
            InvalidCase::ts(
                "let message = `I have ${color ? `${x ? `indeed 0` : count} ${color}` : count} apples`;",
                vec![
                    ExpectedError::at("nestedTemplateLiterals", 1, 33),
                    ExpectedError::at("nestedTemplateLiterals", 1, 40),
                ],
            ),
            InvalidCase::ts(
                "let message = `I have ${color ? `${count} ${color}` : count} apples`;",
                vec![ExpectedError::at("nestedTemplateLiterals", 1, 33)],
            ),
            InvalidCase::ts(
                "let message = `I have ${color ? `${x ? `indeed ${0}` : count} ${color}` : count} apples`;",
                vec![
                    ExpectedError::at("nestedTemplateLiterals", 1, 33),
                    ExpectedError::at("nestedTemplateLiterals", 1, 40),
                ],
            ),
            InvalidCase::ts(
                "function tag(strings, ...keys) {console.log(strings[2]);}\nlet message1 = tag`I have ${color ? `${count} ${color}` : count} apples`;\nlet message2 = tag`I have ${color ? tag`${count} ${color}` : count} apples`;",
                vec![
                    ExpectedError::at("nestedTemplateLiterals", 2, 37),
                    ExpectedError::at("nestedTemplateLiterals", 3, 40),
                ],
            ),
            InvalidCase::ts(
                "let message = `I have ${color ? `${count} ${color}` : `this is ${count}`} apples`;",
                vec![
                    ExpectedError::at("nestedTemplateLiterals", 1, 33),
                    ExpectedError::at("nestedTemplateLiterals", 1, 55),
                ],
            ),
            InvalidCase::ts(
                "let message = `I have ${`${count} ${color}`} ${`this is ${count}`} apples`;",
                vec![
                    ExpectedError::at("nestedTemplateLiterals", 1, 25),
                    ExpectedError::at("nestedTemplateLiterals", 1, 48),
                ],
            ),
            InvalidCase::ts(
                "let message = `I have \n${color ? `${count} ${color}` : count} apples`;",
                vec![ExpectedError::id("nestedTemplateLiterals")],
            ),
        ],
    );
}
