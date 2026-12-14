use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_encryption_secure_mode() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "encryption-secure-mode",
        &[
            ValidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      var iv8 = Buffer.from(crypto.randomBytes(8));
      const nonce = crypto.randomBytes(12);
      crypto.createCipheriv("AES-128-CFB", key, iv);

      crypto.createCipheriv("AES-128-CFB8", key, iv);
      crypto.createCipheriv("AES-128-CTR", key, iv);
      crypto.createCipheriv("id-aes128-GCM", key, iv);
      crypto.createCipheriv("AES-128-OCB", key, nonce, {
        authTagLength: 16
      });
      crypto.createCipheriv("AES-128-OFB", key, iv);
      crypto.createCipheriv("aes128-wrap", key, iv8); // Alias of id-aes128-wrap
      crypto.createCipheriv("id-aes128-CCM", key, nonce, {
        authTagLength: 16
      });
      crypto.createCipheriv("id-aes128-wrap", key, iv8);
      crypto.createCipheriv("AES-192-CFB", key, iv);

      crypto.createCipheriv("RC4", key, "");
      crypto.createCipheriv("RC4-40", key, "");
      crypto.createCipheriv("RC4-HMAC-MD5", key, "");
      crypto.createCipheriv("SEED-CFB", key, iv);
            "#,
            ),
            ValidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      let algorithm = "AES-128-CBC";
      if (x) {
        algorithm = "other";
      }
      crypto.createCipheriv(algorithm, key, iv);
            "#,
            ),
            ValidCase::ts(
                r"
      const crypto = require('crypto');
      crypto.createCipheriv();
            ",
            ),
            ValidCase::ts(
                r"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      crypto.createCipheriv();
            ",
            ),
            ValidCase::ts(
                r"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv(42, key, iv);
            ",
            ),
            ValidCase::ts(r#"import("crypto");"#),
        ],
        &[
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("AES-128-CBC", key, iv);
            "#,
                vec![
                    ExpectedError::at("useSecureMode", 5, 29)
                        .with_description("Use a secure mode and padding scheme."),
                ],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('node:crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("AES-128-CBC", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      const algorithm = "AES-128-CBC";
      crypto.createCipheriv(algorithm, key, iv);
            "#,
                vec![ExpectedError::at("useSecureMode", 6, 29)],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("AES-128-CBC-HMAC-SHA1", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("AES-128-CBC-HMAC-SHA256", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      crypto.createCipheriv("AES-128-ECB", key, "");
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("AES128", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("aes128", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      crypto.createCipheriv("AES-192-ECB", key, "");
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      crypto.createCipheriv("AES192", key, "");
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("AES-192-CBC", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("aes192", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("AES256", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("BF", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("blowfish", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("CAMELLIA128", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("CAMELLIA192", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("CAMELLIA256", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("CAST", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("DES", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("DES-EDE", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("DES-EDE3", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("DES3", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("DESX", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("RC2", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("RC2-40", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("RC2-64", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("RC2-128", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');
      var key = crypto.randomBytes(16);
      var iv = Buffer.from(crypto.randomBytes(16));
      crypto.createCipheriv("SEED", key, iv);
            "#,
                vec![ExpectedError::id("useSecureMode")],
            ),
            InvalidCase::ts(
                r#"const crypto = require('crypto'); crypto.createCipheriv(("AES-128-CBC"), null, null);"#,
                vec![ExpectedError::at("useSecureMode", 1, 58)],
            ),
            InvalidCase::ts(
                r#"const crypto = require('crypto'); crypto?.createCipheriv("AES-128-CBC", null, null);"#,
                vec![ExpectedError::at("useSecureMode", 1, 58)],
            ),
        ],
    );
}
