use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_publicly_writable_directories() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "publicly-writable-directories",
        &[
            ValidCase::ts(
                r#"
      const tmp = require('tmp');
      const tmp_promise = require('tmp-promise');

      let tmpFile = tmp.fileSync();
      tmp.file(function _tempFileCreated(err, path, fd, cleanupCallback) {});

      const tmpDir = tmp.dirSync();
      tmp.dir(function _tempDirCreated(err, path, cleanupCallback) {});


      (async () => {
        const {fd, path, cleanup} = await tmp_promise.file();
      })();

      tmp_promise.file().then(o => {});


      tmpFile = "/home/foo/tmp/f";
      tmpFile = "C:\Foo\Temp";
      tmpDir = process.other.TMP;
      tmpDir = something.env.TMP;
      tmpDir = process.env.other;
      "#,
            ),
            ValidCase::ts("(process?.env).TMPDIR;"),
            ValidCase::ts(r#"process.env["TMP"]; process.env[tmp];"#),
        ],
        &[
            InvalidCase::ts(
                r#"
      tmpDir = process.env.TMPDIR;
      tmpFile = "/tmp/f";
      "#,
                vec![
                    ExpectedError::at("safeDirectory", 2, 16).with_description(
                        "Make sure publicly writable directories are used safely here.",
                    ),
                    ExpectedError::at("safeDirectory", 3, 17),
                ],
            ),
            InvalidCase::ts(
                r#"
      tmpDir = process.env.TMP;
      tmpDir = process.env.TEMPDIR;
      tmpDir = process.env.TEMP;

      tmpFile = "/var/tmp/f";
      tmpFile = "/usr/tmp/f";
      tmpFile = "/dev/shm/f";
      tmpFile = "/dev/mqueue/f";
      tmpFile = "/run/lock/f";
      tmpFile = "/var/run/lock/f";
      tmpFile = "/Library/Caches/f";
      tmpFile = "/Users/Shared/f";
      tmpFile = "/private/tmp/f";
      tmpFile = "/private/var/tmp/f";
      tmpFile = "C:\Windows\Temp";
      tmpFile = "D:\Windows\Temp";
      tmpFile = "C:\Temp";
      tmpFile = "C:\TEMP";
      tmpFile = "C:\TMP";
      "#,
                vec![ExpectedError::id("safeDirectory"); 18],
            ),
            InvalidCase::ts(
                "tmpDir = process.env[TMP];",
                vec![ExpectedError::at("safeDirectory", 1, 10)],
            ),
            InvalidCase::ts(
                "tmpDir = process?.env.TMP;",
                vec![ExpectedError::at("safeDirectory", 1, 10)],
            ),
        ],
    );
}
