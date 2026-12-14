use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_unverified_certificate() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "unverified-certificate",
        &[
            ValidCase::ts(
                r"
    const https = require('https');

    var options = {
      hostname: 'self-signed.badssl.com',
      port: 443,
      path: '/',
      method: 'GET',
      secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
      rejectUnauthorized: true
    };

    var req = https.request(options, (res) => {
      console.log('statusCode:', res.statusCode);
      console.log('headers:', res.headers);

      res.on('data', (d) => {
        process.stdout.write(d);
      });
    });
          ",
            ),
            ValidCase::ts(
                r"
    const https = require('https');

    var options = {
      hostname: 'self-signed.badssl.com',
      port: 443,
      path: '/',
      method: 'GET',
      secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1
    };

    var req = https.request(options, (res) => {
      console.log('statusCode:', res.statusCode);
      console.log('headers:', res.headers);

      res.on('data', (d) => {
        process.stdout.write(d);
      });
    });
          ",
            ),
            ValidCase::ts(
                r"
      const https = require('https');
      var req = https.request();
          ",
            ),
            ValidCase::ts(
                r"
      const https = require('https');

      var options = getOptions();

      var req = https.request(options, (res) => {
        res.on('data', (d) => {
          process.stdout.write(d);
        });
      });
          ",
            ),
            ValidCase::ts(
                r"
      const request = require('request');

      var socket = request.get({
        url: 'https://self-signed.badssl.com',
        secureProtocol: 'TLSv1_2_method',
        rejectUnauthorized: true
      });
            ",
            ),
            ValidCase::ts(
                r"
      const request = require('request');

      var socket = request.get({
        url: 'https://self-signed.badssl.com',
        secureProtocol: 'TLSv1_2_method'
      });
            ",
            ),
            ValidCase::ts(
                r#"
      var options = {
        rejectUnauthorized: true
      };

      var socket = tls.connect(443, "self-signed.badssl.com", options, () => {});
            "#,
            ),
        ],
        &[
            InvalidCase::ts(
                r"
    const https = require('https');
    const constants = require('constants');

    var options = {
      hostname: 'self-signed.badssl.com',
      port: 443,
      path: '/',
      method: 'GET',
      secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
      rejectUnauthorized: false  // Noncompliant
    };

    var req = https.request(options, (res) => {
      res.on('data', (d) => {});
    }); // Noncompliant
          ",
                vec![
                    ExpectedError::at("message", 14, 15).with_description(
                        "Enable server certificate validation on this SSL/TLS connection.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r"
    const https = require('node:https');
    const constants = require('node:constants');

    var options = {
      hostname: 'self-signed.badssl.com',
      port: 443,
      path: '/',
      method: 'GET',
      secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
      rejectUnauthorized: false
    };

    var req = https.request(options, (res) => {
      res.on('data', (d) => {});
    });
          ",
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r"
      const request = require('request');

      var socket = request.get({
          url: 'https://self-signed.badssl.com',
          secureProtocol: 'TLSv1_2_method',
          rejectUnauthorized: false
      });
            ",
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r#"
      const tls = require('tls');

      var options = {
          rejectUnauthorized: false
      };
      var socket = tls.connect(443, "self-signed.badssl.com", options, () => {});
            "#,
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r#"
      const tls = require('node:tls');

      var options = {
          rejectUnauthorized: false
      };
      var socket = tls.connect(443, "self-signed.badssl.com", options, () => {});
            "#,
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                "const https = require('https');\n(https.request)({ rejectUnauthorized: false });",
                vec![ExpectedError::at("message", 2, 2)],
            ),
        ],
    );
}
