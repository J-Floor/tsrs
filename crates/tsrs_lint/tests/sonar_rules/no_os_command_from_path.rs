use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

const CB_FIXTURE: &str = r#"const cp = require('child_process');
cp.exec('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//      ^^^^^^^^^^
cp.execSync('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//          ^^^^^^^^^^
cp.spawn('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//       ^^^^^^^^^^
cp.spawnSync('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//           ^^^^^^^^^^
cp.execFile('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//          ^^^^^^^^^^
cp.execFileSync('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//              ^^^^^^^^^^

const { exec, execSync, spawn, spawnSync, execFile, execFileSync } = require('child_process');
exec('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//   ^^^^^^^^^^
execSync('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//       ^^^^^^^^^^
spawn('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//    ^^^^^^^^^^
spawnSync('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//        ^^^^^^^^^^
execFile('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//       ^^^^^^^^^^
execFileSync('file.exe');  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//           ^^^^^^^^^^

const command = 'file.exe';
exec(command);  // Noncompliant {{Make sure the "PATH" variable only contains fixed, unwriteable directories.}}
//   ^^^^^^^

cp.exec('./usr/bin/file.exe');
cp.execSync('.\\usr\\bin\\file.exe');
cp.spawn('../usr/bin/file.exe');
cp.spawnSync('..\\usr\\bin\\file.exe');
cp.execFile('/usr/bin/file.exe');
cp.execFileSync('\\usr\\bin\\file.exe');
cp.exec('C:\\usr\\bin\\file.exe');
cp.exec();
cp.exec(12);

const someObject = {
    exec: () => {}
};
someObject.exec('file.exe');

function someFunctionWithScope() {
    function exec() {}
    exec();
}
someFunctionWithScope();

const cleanCommand = './file.exe';
exec(cleanCommand);
"#;

#[test]
fn test_no_os_command_from_path() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-os-command-from-path",
        &[ValidCase::ts("const cp = require('child_process');\ncp.exec(`file.exe`);\n")],
        &[
            InvalidCase::ts(
                CB_FIXTURE,
                vec![
                    ExpectedError::at("issue", 2, 9).with_description(
                        r#"Make sure the "PATH" variable only contains fixed, unwriteable directories."#,
                    ),
                    ExpectedError::at("issue", 4, 13),
                    ExpectedError::at("issue", 6, 10),
                    ExpectedError::at("issue", 8, 14),
                    ExpectedError::at("issue", 10, 13),
                    ExpectedError::at("issue", 12, 17),
                    ExpectedError::at("issue", 16, 6),
                    ExpectedError::at("issue", 18, 10),
                    ExpectedError::at("issue", 20, 7),
                    ExpectedError::at("issue", 22, 11),
                    ExpectedError::at("issue", 24, 10),
                    ExpectedError::at("issue", 26, 14),
                    ExpectedError::at("issue", 30, 6),
                ],
            ),
            InvalidCase::ts(
                "const cp = require('child_process');\ncp?.exec('file.exe');\n",
                vec![ExpectedError::at("issue", 2, 10)],
            ),
            InvalidCase::ts(
                "const cp = require('child_process');\ncp.exec(('file.exe'));\n",
                vec![ExpectedError::at("issue", 2, 10)],
            ),
        ],
    );
}
