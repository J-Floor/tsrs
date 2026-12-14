use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_weak_keys() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-weak-keys",
        &[
            ValidCase::ts(
                r"
        crypto.generateKeyPair('rsa', {
          modulusLength: 2048,  // Compliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
         }, callback);
      ",
            ),
            ValidCase::ts(
                r"
        // adding coverage
        crypto.generateKeyPair('ed25519', {  // unrelated algorithm
          modulusLength: 1,  // Compliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
         }, callback);

         crypto.generateKeyPair('ed25519'); // missing options
         crypto.generateKeyPair('ed25519', options()); // options not an ObjectExpression
         crypto.generateKeyPair(alg(), {}); // algorithm not Literal
      ",
            ),
            ValidCase::ts(
                r"
        const alg = 'ed25519';
        crypto.generateKeyPair(alg, {  // alg not literal
          modulusLength: 1,  // Compliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
         }, callback);
      ",
            ),
            ValidCase::ts(
                r"
        crypto.generateKeyPair('dsa', {
          divisorLength: 224,  // Compliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
         }, callback);
      ",
            ),
            ValidCase::ts(
                r"
        crypto.generateKeyPair('ec', {
          namedCurve: 'secp224k1',
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
        }, callback); // compliant
      ",
            ),
        ],
        &[
            InvalidCase::ts(
                r"
        var { privateKey, publicKey } = crypto.generateKeyPairSync('rsa', {
          modulusLength: 1024,  // Noncompliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
        }); // Noncompliant: 1024 bits is too short for a RSA key pair
      ",
                vec![
                    ExpectedError::at("modulusLength", 3, 11).with_description(
                        "Use a modulus length of at least 2048 bits for rsa cipher algorithm.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r"
        const alg = 'rsa';
        var { privateKey, publicKey } = crypto.generateKeyPairSync(alg, {
          modulusLength: 1024,  // Noncompliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
        }); // Noncompliant: 1024 bits is too short for a RSA key pair
      ",
                vec![
                    ExpectedError::at("modulusLength", 4, 11).with_description(
                        "Use a modulus length of at least 2048 bits for rsa cipher algorithm.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r"
        var options = {
          modulusLength: 1024,  // Noncompliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
        };

        var { privateKey, publicKey } = crypto.generateKeyPairSync('rsa', options); // Noncompliant
      ",
                vec![
                    ExpectedError::at("modulusLength", 3, 11).with_description(
                        "Use a modulus length of at least 2048 bits for rsa cipher algorithm.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r"
        var { privateKey, publicKey } = crypto.generateKeyPairSync('dsa', {
          modulusLength: 1024,  // Noncompliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
        }); // Noncompliant: 1024 bits is too short for a RSA key pair
      ",
                vec![
                    ExpectedError::at("modulusLength", 3, 11).with_description(
                        "Use a modulus length of at least 2048 bits for dsa cipher algorithm.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r"
       crypto.generateKeyPair('dsa', {
          modulusLength: 2048,  // Compliant
          divisorLength: 112, // Noncompliant
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
        }, callback); // Noncompliant
      ",
                vec![
                    ExpectedError::at("divisorLength", 4, 11).with_description(
                        "Use a divisor length of at least 224 bits for dsa cipher algorithm.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r"
        const crypto = require('crypto');
        crypto.generateKeyPair('ec', {
          namedCurve: 'secp112r2',
          publicKeyEncoding:  { type: 'spki', format: 'pem' },
          privateKeyEncoding: { type: 'pkcs8', format: 'pem' }
        }, callback); // Noncompliant: secp112r2 curve doesn't provide enough security
      ",
                vec![
                    ExpectedError::at("strongerCurve", 4, 11).with_description(
                        "secp112r2 doesn't provide enough security. Use a stronger curve.",
                    ),
                ],
            ),
        ],
    );
}
