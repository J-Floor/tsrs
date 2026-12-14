use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_internal_api_use() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-internal-api-use",
        &[
            ValidCase::ts("import x = require('../node_modules/bar');"),
            ValidCase::ts("export { foo } from '../node_modules/bar';"),
            ValidCase::ts("export * from '../node_modules/bar';"),
            ValidCase::ts("import('../node_modules/bar');"),
            ValidCase::ts("require(`../node_modules/bar`);"),
            ValidCase::ts("require('./bar'); import foo from 'bar';"),
        ],
        &[
            InvalidCase::ts(
                "\nimport foo from 'bar';\n\n  import foo from '../node_modules/bar';\n\nimport { foo } from '../node_modules/bar';\n\n  require('../node_modules/bar');\n",
                vec![
                    ExpectedError::at("default", 4, 3),
                    ExpectedError::at("default", 6, 1),
                    ExpectedError::at("default", 8, 3),
                ],
            ),
            InvalidCase::ts(
                "import type { T } from '../node_modules/bar';\nimport '../node_modules/baz';",
                vec![ExpectedError::at("default", 1, 1), ExpectedError::at("default", 2, 1)],
            ),
            InvalidCase::ts(
                "require(('../node_modules/bar'));",
                vec![ExpectedError::at("default", 1, 1)],
            ),
        ],
    );
}
