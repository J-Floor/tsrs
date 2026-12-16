use std::collections::BTreeMap;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

const SSC_TSCONFIG: &str = r#"{
  "compilerOptions": {
    "allowJs": true,
    "checkJs": true,
    "noEmit": true,
    "strict": false,
    "lib": ["ESNext"]
  },
  "include": ["**/*"]
}"#;

fn pkg_files(subdir: &str, package_json: &str) -> BTreeMap<String, String> {
    BTreeMap::from([
        (format!("{subdir}/tsconfig.json"), SSC_TSCONFIG.to_owned()),
        (format!("{subdir}/package.json"), package_json.to_owned()),
    ])
}

#[test]
fn test_synchronous_suite_callback() {
    let dir = minimal_fixture_dir();
    let no_fw = pkg_files("ssc-root", "{}");
    let jest_globals = pkg_files("ssc-jest-globals", r#"{"dependencies":{"jest":"^29.0.0"}}"#);
    let mocha_globals = pkg_files("ssc-mocha-globals", r#"{"dependencies":{"mocha":"^10.0.0"}}"#);
    let cypress_globals =
        pkg_files("ssc-cypress-globals", r#"{"dependencies":{"cypress":"^13.0.0"}}"#);

    run_rule_tester(
        &dir,
        "synchronous-suite-callback",
        &[
            ValidCase::new(
                r"
import { describe, suite, context } from 'mocha';
describe('user service', () => {
  it('returns users', () => {});
});
suite('billing', function () {});
context('checkout', () => {});
          ",
                "ssc-root/service.test.ts",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
import { describe } from 'mocha';
describe('user service', function* () {});
          ",
                "ssc-root/service.test.ts",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
import { describe } from 'mocha';
describe('not implemented yet');
          ",
                "ssc-root/pending.test.ts",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
const mocha = require('mocha');
function register() {}
describe('user service', register);
describe('payments', getCallback());
describe('orders', cb);
          ",
                "ssc-root/reference.test.js",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
describe.skip('a', async () => {});
xdescribe('b', async () => {});
describe.skip.each([1])('c', async () => {});
xdescribe.each([1])('d', async () => {});
          ",
                "ssc-jest-globals/suite.test.js",
            )
            .with_extra_files(jest_globals.clone()),
            ValidCase::new(
                r"
context.skip('a', async () => {});
suite.skip('b', async () => {});
describe.skip('c', async () => {});
          ",
                "ssc-mocha-globals/suite.test.js",
            )
            .with_extra_files(mocha_globals.clone()),
            ValidCase::new(
                r"
import { describe } from 'vitest';
describe('user service', async () => {
  await loadConfig();
  it('returns users', () => {});
});
          ",
                "ssc-root/test.js",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
import { describe } from 'vitest';
const mocha = require('mocha');
describe('user service', async () => {
  await loadConfig();
  it('returns users', () => {});
});
          ",
                "ssc-root/mixed.test.ts",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
const mocha = require('mocha');
function describe(cb) {}
describe(async () => {});
          ",
                "ssc-root/local.test.js",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
describe('user service', async () => {});
          ",
                "ssc-root/test.js",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
import { describe } from 'mocha';
describe('user service', () => {
  it('returns users', async () => {
    await loadConfig();
  });
});
          ",
                "ssc-root/nested.test.ts",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::new(
                r"
import { describe } from 'mocha';
import { Template } from 'aws-cdk-lib/assertions';
describe('stack', () => {
  Template.fromStack(stack).hasResourceProperties('AWS::S3::Bucket', {});
});
          ",
                "ssc-root/aws-cdk.test.ts",
            )
            .with_extra_files(no_fw.clone()),
            ValidCase::ts(
                r"import { describe } from 'mocha';
function setup() { return 42; }
describe('suite', () => { setup(); });",
            ),
            ValidCase::ts(
                r"import { describe } from 'mocha';
async function setup() { await Promise.resolve(); }
describe('suite', () => { setup(); });",
            ),
            ValidCase::ts(
                r"import { describe } from 'mocha';
async function setup() {
  it('before', () => {});
  await Promise.resolve();
}
describe('suite', () => { setup(); });",
            ),
            ValidCase::ts(
                r"import { describe } from 'mocha';
async function setup() {
  await Promise.resolve();
  it('dropped', () => {});
}
const register = setup;
describe('suite', register);",
            ),
            ValidCase::ts(
                r"import { describe } from 'mocha';
function syncHelper() { return 42; }
describe('suite', () => syncHelper());",
            ),
            ValidCase::ts(
                r"import { describe } from 'mocha';
declare function asyncHelper(): Promise<void>;
describe('suite', () => { asyncHelper(); });",
            ),
        ],
        &[
            InvalidCase::new(
                r"import { describe } from '@jest/globals';
describe('user service', async () => {
  await setup();
});",
                "ssc-root/service.test.ts",
                vec![ExpectedError::id("asyncSuiteCallback")],
            )
            .with_extra_files(no_fw.clone()),
            InvalidCase::new(
                r"import { describe } from 'mocha';
describe('user service', async () => {
  it('returns users', () => {});
});",
                "ssc-root/service.test.ts",
                vec![
                    ExpectedError::id("removeAsync").with_suggestions(vec!["removeAsyncQuickFix"]),
                ],
            )
            .with_extra_files(no_fw),
            InvalidCase::new(
                r"describe('outer', () => {
  describe('inner', async () => {
    it('returns users', () => {});
  });
});",
                "ssc-mocha-globals/suite.test.js",
                vec![
                    ExpectedError::id("removeAsync").with_suggestions(vec!["removeAsyncQuickFix"]),
                ],
            )
            .with_extra_files(mocha_globals.clone()),
            InvalidCase::new(
                r"
describe('outer', async () => {
  await setup();
  describe('inner', async () => {
    await innerSetup();
  });
});
          ",
                "ssc-mocha-globals/suite.test.js",
                vec![
                    ExpectedError::id("asyncSuiteCallback"),
                    ExpectedError::id("asyncSuiteCallback"),
                ],
            )
            .with_extra_files(mocha_globals.clone()),
            InvalidCase::new(
                r"
describe('user service', async () => {
  const config = await loadConfig();
  it('returns users', () => {});
});
          ",
                "ssc-mocha-globals/suite.test.js",
                vec![ExpectedError::id("asyncSuiteCallback")],
            )
            .with_extra_files(mocha_globals.clone()),
            InvalidCase::new(
                r"
describe('user service', async () => {
  for await (const chunk of stream()) {}
  it('returns users', () => {});
});
          ",
                "ssc-mocha-globals/suite.test.js",
                vec![ExpectedError::id("asyncSuiteCallback")],
            )
            .with_extra_files(mocha_globals.clone()),
            InvalidCase::new(
                r"
describe.only('a', async () => { await a(); });
fdescribe('b', async () => { await b(); });
describe.each([1])('c', async () => { await c(); });
describe.only.each([1])('d', async () => { await d(); });
fdescribe.each([1])('e', async () => { await e(); });
          ",
                "ssc-jest-globals/suite.test.js",
                vec![
                    ExpectedError::id("asyncSuiteCallback"),
                    ExpectedError::id("asyncSuiteCallback"),
                    ExpectedError::id("asyncSuiteCallback"),
                    ExpectedError::id("asyncSuiteCallback"),
                    ExpectedError::id("asyncSuiteCallback"),
                ],
            )
            .with_extra_files(jest_globals),
            InvalidCase::new(
                r"
context('checkout', async () => { await a(); });
suite('billing', async function () { await b(); });
          ",
                "ssc-mocha-globals/suite.test.js",
                vec![
                    ExpectedError::id("asyncSuiteCallback"),
                    ExpectedError::id("asyncSuiteCallback"),
                ],
            )
            .with_extra_files(mocha_globals.clone()),
            InvalidCase::new(
                r"
describe('e2e', async () => { await a(); });
context('group', async () => { await b(); });
          ",
                "ssc-cypress-globals/suite.test.js",
                vec![
                    ExpectedError::id("asyncSuiteCallback"),
                    ExpectedError::id("asyncSuiteCallback"),
                ],
            )
            .with_extra_files(cypress_globals),
            InvalidCase::new(
                r"describe('user service', async () => {
  await loadConfig();
  it('returns users', () => {});
});",
                "ssc-mocha-globals/suite.test.js",
                vec![ExpectedError::id("asyncSuiteCallback")],
            )
            .with_extra_files(mocha_globals.clone()),
            InvalidCase::new(
                r"describe('svc', async () => {
  await loadConfig();
  if (cond) {
    it('a', () => {});
    describe('inner', () => {
      it('b', () => {});
    });
  }
});",
                "ssc-mocha-globals/suite.test.js",
                vec![ExpectedError::id("asyncSuiteCallback")],
            )
            .with_extra_files(mocha_globals.clone()),
            InvalidCase::new(
                r"describe('svc', async () => {
  for await (const chunk of stream()) {
    it('inside', () => {});
  }
  it('after', () => {});
});",
                "ssc-mocha-globals/suite.test.js",
                vec![ExpectedError::id("asyncSuiteCallback")],
            )
            .with_extra_files(mocha_globals.clone()),
            InvalidCase::new(
                r"describe('user service', async () => {
  it('returns users', () => {});
});",
                "ssc-mocha-globals/suite.test.js",
                vec![
                    ExpectedError::id("removeAsync").with_suggestions(vec!["removeAsyncQuickFix"]),
                ],
            )
            .with_extra_files(mocha_globals),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function register() {
  it('registered', () => {});
}
describe('suite', register);",
                vec![ExpectedError::id("removeAsync").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
const register = async () => {
  await Promise.resolve();
  it('dropped', () => {});
};
describe('suite', register);",
                vec![ExpectedError::id("asyncSuiteCallback")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function register() {
  await Promise.resolve();
  it('dropped', () => {});
}
describe('suite', register);",
                vec![ExpectedError::id("asyncSuiteCallback")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
const title = 'suite';
async function register() {
  await Promise.resolve();
  it('dropped', () => {});
}
describe(title, register);",
                vec![ExpectedError::id("asyncSuiteCallback")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped', () => {});
}
describe('suite', () => {
  testing();
});",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe, it } from 'mocha';
import { Stack } from 'aws-cdk-lib';
import { Bucket } from 'aws-cdk-lib/aws-s3';
import { Template } from 'aws-cdk-lib/assertions';

async function registerTests() {
  await Promise.resolve();
  it('dropped', () => {});
}

describe('stack', () => {
  const stack = new Stack();
  new Bucket(stack, 'Bucket', { bucketName: 'example-bucket' });
  Template.fromStack(stack).hasResourceProperties('AWS::S3::Bucket', {
    BucketName: 'example-bucket',
  });
  registerTests();
});",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function before() {
  await Promise.resolve();
  it('dropped', () => {});
}
describe('suite', () => {
  before();
});",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  const value = await Promise.resolve();
  it('dropped', () => {});
}
describe('suite', () => {
  testing();
});",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped', () => {});
}
describe('suite', async () => {
  testing();
});",
                vec![
                    ExpectedError::id("removeAsync").with_suggestions(vec!["removeAsyncQuickFix"]),
                    ExpectedError::id("asyncHelperCall"),
                ],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped in helper', () => {});
}
describe('suite', async () => {
  await testing();
});",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped in helper', () => {});
}
describe('suite', async () => {
  await testing();
  it('dropped in describe', () => {});
});",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped in helper', () => {});
}
describe('suite', async () => {
  await Promise.resolve();
  it('dropped in describe', () => {});
  testing();
});",
                vec![ExpectedError::id("asyncSuiteCallback"), ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped', () => {});
}
describe('suite', () => {
  testing();
});",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped', () => {});
}
describe('suite', () => testing());",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped', () => {});
}
describe('suite', async () => await testing());",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function testing() {
  await Promise.resolve();
  it('dropped in helper', () => {});
}
describe('suite', async () => {
  await testing();
  it('dropped in describe', () => {});
});",
                vec![ExpectedError::id("asyncHelperCall")],
            ),
            InvalidCase::ts(
                r"import { describe } from 'mocha';
async function helperA() {
  await Promise.resolve();
  it('dropped in helperA', () => {});
}
async function helperB() {
  await Promise.resolve();
  it('dropped in helperB', () => {});
}
describe('suite', async () => {
  await helperA();
  it('dropped after helperA', () => {});
  await helperB();
  it('dropped after helperB', () => {});
});",
                vec![ExpectedError::id("asyncHelperCall"), ExpectedError::id("asyncHelperCall")],
            ),
        ],
    );
}
