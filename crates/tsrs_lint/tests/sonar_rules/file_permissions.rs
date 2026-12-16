use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_file_permissions() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "file-permissions",
        &[
            ValidCase::ts(
                r#"
    const fs = require('fs');

    // Octal
    fs.chmodSync("/tmp/fs", 0o0770);
    fs.chmodSync("/tmp/fs", 0o770);
    fs.chmodSync("/tmp/fs", 0o70);
    fs.chmodSync("/tmp/fs", 0o0);

    fs.chmodSync("/tmp/fs", "0770");
    fs.chmodSync("/tmp/fs", "770");
    fs.chmodSync("/tmp/fs", "70");
    fs.chmodSync("/tmp/fs", "0");
    fs.chmodSync("/tmp/fs", "00770");
    fs.chmodSync("/tmp/fs", "00");

    // fs.constants
    fs.chmodSync("/tmp/fs", fs.constants.S_IRUSR);
    fs.chmodSync("/tmp/fs", fs.constants.S_IWUSR);
    fs.chmodSync("/tmp/fs", fs.constants.S_IXUSR);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRWXU);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRGRP);
    fs.chmodSync("/tmp/fs", fs.constants.S_IWGRP);
    fs.chmodSync("/tmp/fs", fs.constants.S_IXGRP);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRWXG);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRWXU | fs.constants.S_IRWXG);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRGRP | fs.constants.S_IRUSR);

    // Decimal
    fs.chmodSync("/tmp/fs", 32);
    fs.chmodSync("/tmp/fs", 256);

    // Variable
    let doChmod = (mode: any) => fs.chmodSync("/tmp/fs", mode);
  "#,
            ),
            ValidCase::ts(
                r#"
    process = require('process');

    // Octal
    process.umask(0o777);
    process.umask(0o007);
    process.umask(0o07);
    process.umask(0o7);

    // String
    process.umask("0777");
    process.umask("0007");
    process.umask("007");
    process.umask("07");
    process.umask("7");

    // Decimal
    process.umask(7);
    process.umask(511);

    // Variable
    let updateUmask = (mode: any) => process.umask(mode);
    "#,
            ),
            ValidCase::ts(
                r#"
    // fs.constants
    fs.chmodSync("/tmp/fs", fs.constants.S_IRUSR);
    fs.chmodSync("/tmp/fs", fs.constants.S_IWUSR);
    fs.chmodSync("/tmp/fs", fs.constants.S_IXUSR);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRWXU);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRGRP);
    fs.chmodSync("/tmp/fs", fs.constants.S_IWGRP);
    fs.chmodSync("/tmp/fs", fs.constants.S_IXGRP);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRWXG);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRWXU | fs.constants.S_IRWXG);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRGRP | fs.constants.S_IRUSR);

    // coverage
    fs.chmodSync("/tmp/fs", fs.constants.S_IRGRP | 0o700);
    fs.chmodSync("/tmp/fs", fs.constants.S_IRGRP | foo());
    fs.chmodSync("/tmp/fs", fs.constants.S_IRGRP & fs.constants.S_IRUSR);
    fs.chmodSync("/tmp/fs", foo());
    fs.chmodSync("/tmp/fs", fs.bla);
    fs.chmodSync("/tmp/fs", /rwx/);
    "#,
            ),
            ValidCase::ts(
                r#"
      const x = y;
      const y = x;
      fs.chmodSync("/tmp/fs", x);
    "#,
            ),
            ValidCase::ts("fs.chmodSync('/tmp/fs', 0770);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', 0x1F8);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', 0O770);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', 0b111000000);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', 0n);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', 0);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', true);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', (0o770));"),
            ValidCase::ts(
                "fs.chmodSync('/tmp/fs', fs.constants.S_IRWXU | (fs.constants.S_IRWXG));",
            ),
            ValidCase::ts("fs?.chmodSync('/tmp/fs', fs.constants.S_IRUSR);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', fs?.constants.S_IROTH);"),
            ValidCase::ts("(fs?.chmodSync)('/tmp/fs', 0o777);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', ...args);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', fs.constants.S_IROTH || 0);"),
            ValidCase::ts("import('fs').then(m => m.chmodSync('/tmp/fs', 0o770));"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', `777`);"),
            ValidCase::ts("process.umask();"),
            ValidCase::ts("const process = require('process'); process.umask(0o777 | 0o7);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', 0x4);"),
            ValidCase::ts("fs.chmodSync('/tmp/fs', 0b100);"),
        ],
        &[
            InvalidCase::ts(
                r#"
      const fs = require('fs');
      // Octal
      fs.chmodSync("/tmp/fs", 0o0777);"#,
                vec![
                    ExpectedError::at("safePermission", 4, 31)
                        .with_description("Make sure this permission is safe."),
                ],
            ),
            InvalidCase::ts(
                r#"
      const fs = require('node:fs');
      // Octal
      fs.chmodSync("/tmp/fs", 0o0777);"#,
                vec![ExpectedError::id("safePermission")],
            ),
            InvalidCase::ts(
                r#"
      const fs = require('fs');

      fs.chmod("/tmp/fs", 0o0777);
      fs.chmodSync("/tmp/fs", 0o0777);
      fs.fchmod("/tmp/fs", 0o0777);
      fs.fchmodSync("/tmp/fs", 0o0777);
      fs.lchmod("/tmp/fs", 0o0777);
      fs.lchmodSync("/tmp/fs", 0o0777);"#,
                vec![ExpectedError::id("safePermission"); 6],
            ),
            InvalidCase::ts(
                r#"
      const fsPromises = require('fs').promises;

      fsPromises.chmod("/tmp/fs", 0o0777);
      fsPromises.chmodSync("/tmp/fs", 0o0777);
      fsPromises.fchmod("/tmp/fs", 0o0777);
      fsPromises.fchmodSync("/tmp/fs", 0o0777);
      fsPromises.lchmod("/tmp/fs", 0o0777);
      fsPromises.lchmodSync("/tmp/fs", 0o0777);"#,
                vec![ExpectedError::id("safePermission"); 6],
            ),
            InvalidCase::ts(
                r#"
      const fs = require('fs');

      fs.chmodSync("/tmp/fs", 0o0777);
      fs.chmodSync("/tmp/fs", 0o0551);
      fs.chmodSync("/tmp/fs", 0o0007);
      fs.chmodSync("/tmp/fs", 0o007);
      fs.chmodSync("/tmp/fs", 0o07);
      fs.chmodSync("/tmp/fs", 0o7);
  "#,
                vec![ExpectedError::id("safePermission"); 6],
            ),
            InvalidCase::ts(
                r#"
    const fs = require('fs');

    fs.chmodSync("/tmp/fs", "777");
    fs.chmodSync("/tmp/fs", "551");
    fs.chmodSync("/tmp/fs", "007");
    fs.chmodSync("/tmp/fs", "07");
    fs.chmodSync("/tmp/fs", "7");
    fs.chmodSync("/tmp/fs", "00777");
    fs.chmodSync("/tmp/fs", "00007");
    fs.chmodSync("/tmp/fs", "0007");
    fs.chmodSync("/tmp/fs", "007");
    fs.chmodSync("/tmp/fs", "07");
    "#,
                vec![ExpectedError::id("safePermission"); 10],
            ),
            InvalidCase::ts(
                r#"
    const fs = require('fs');

    fs.chmodSync("/tmp/fs", 4);
    fs.chmodSync("/tmp/fs", 260);
  "#,
                vec![ExpectedError::id("safePermission"); 2],
            ),
            InvalidCase::ts(
                r"
         // FileHandler
        async function fileHandler() {
          let filehandle;
          try {
            filehandle = fsPromises.open('/tmp/fsPromises', 'r');
            // Sensitive function
            filehandle.chmod(0o777);
          } finally {
            if (filehandle !== undefined)
              filehandle.close();
          }
        }
     ",
                vec![ExpectedError::at("safePermission", 8, 30)],
            ),
            InvalidCase::ts(
                r"
    var process = require('process');

    // Octal
    process.umask(0o000);
    ",
                vec![ExpectedError::at("safePermission", 5, 19)],
            ),
            InvalidCase::ts(
                r#"
    var process = require('process');

    // Octal
    process.umask(0o000);
    process.umask(0o022);
    process.umask(0o22);
    process.umask(0o2);

    // String
    process.umask("0000");
    process.umask("0022");
    process.umask("022");
    process.umask("02");
    process.umask("0");
    process.umask("2");

    // Decimal
    process.umask(0);
    process.umask(18);
    "#,
                vec![ExpectedError::id("safePermission"); 12],
            ),
            InvalidCase::ts(
                r#"
      fs.chmodSync("/tmp/fs", fs.constants.S_IROTH);
      fs.chmodSync("/tmp/fs", fs.constants.S_IWOTH);
      fs.chmodSync("/tmp/fs", fs.constants.S_IXOTH);
      fs.chmodSync("/tmp/fs", fs.constants.S_IRWXO);
      fs.chmodSync("/tmp/fs", fs.constants.S_IRWXU | fs.constants.S_IRWXG | fs.constants.S_IRWXO);
      fs.chmodSync("/tmp/fs", fs.constants.S_IROTH | fs.constants.S_IRGRP | fs.constants.S_IRUSR);
      "#,
                vec![ExpectedError::id("safePermission"); 6],
            ),
            InvalidCase::ts(
                r#"
      const mode = fs.constants.S_IROTH;
      fs.chmodSync("/tmp/fs", mode);
      fs.chmodSync("/tmp/fs", fs.constants.S_IRWXU | mode);
      "#,
                vec![ExpectedError::id("safePermission"); 2],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', 0777);",
                vec![ExpectedError::at("safePermission", 1, 25)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', (0o777));",
                vec![ExpectedError::at("safePermission", 1, 26)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', 0o770 | 0o007);",
                vec![ExpectedError::at("safePermission", 1, 25)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', 4.0);",
                vec![ExpectedError::at("safePermission", 1, 25)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', 1_0);",
                vec![ExpectedError::at("safePermission", 1, 25)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', ' 07');",
                vec![ExpectedError::at("safePermission", 1, 25)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', 'x');\nfs.chmodSync('/tmp/fs', '-1');",
                vec![ExpectedError::at("safePermission", 2, 25)],
            ),
            InvalidCase::ts(
                "fs?.chmodSync('/tmp/fs', 0o777);",
                vec![ExpectedError::at("safePermission", 1, 26)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', fs.constants['S_IROTH']);\nfs.chmodSync('/tmp/fs', fs.constants.NOPE);",
                vec![ExpectedError::at("safePermission", 2, 25)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', fs.constants.toString);\nfs.chmodSync('/tmp/fs', fs.constants.toString | fs.constants.S_IRUSR);",
                vec![ExpectedError::at("safePermission", 1, 25)],
            ),
            InvalidCase::ts(
                "fs['chmodSync']('/tmp/fs', 0o777);\nfs[chmodSync]('/tmp/fs', 0o777);",
                vec![ExpectedError::at("safePermission", 2, 26)],
            ),
            InvalidCase::ts(
                "fs.chmodSync('/tmp/fs', fs.constants.S_IROTH | 0xFFFFFFFF00);\nfs.chmodSync(0o7);",
                vec![ExpectedError::at("safePermission", 2, 14)],
            ),
        ],
    );
}
