use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_weak_cipher() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-weak-cipher",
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
        ],
        &[
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');

      crypto.createCipheriv("DES", key, iv);
            "#,
                vec![
                    ExpectedError::at("strongerCipher", 4, 29)
                        .with_description("Use a strong cipher algorithm."),
                ],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('node:crypto');

      crypto.createCipheriv("DES", key, iv);
            "#,
                vec![ExpectedError::id("strongerCipher")],
            ),
            InvalidCase::ts(
                r#"
      const crypto = require('crypto');

      crypto.createCipheriv("DES", key, iv);
      crypto.createCipheriv("DES-EDE", key, "");
      crypto.createCipheriv("DES-EDE3", key, "");
      crypto.createCipheriv("RC2", key, iv);
      crypto.createCipheriv("RC4", key, "");
      crypto.createCipheriv("BF", key, iv);
      crypto.createCipheriv("blowfish", key, iv);
            "#,
                vec![
                    ExpectedError::id("strongerCipher"),
                    ExpectedError::id("strongerCipher"),
                    ExpectedError::id("strongerCipher"),
                    ExpectedError::id("strongerCipher"),
                    ExpectedError::id("strongerCipher"),
                    ExpectedError::id("strongerCipher"),
                    ExpectedError::id("strongerCipher"),
                ],
            ),
        ],
    );
}
