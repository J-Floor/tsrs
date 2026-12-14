use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_unverified_hostname() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "unverified-hostname",
        &[
            ValidCase::ts(
                r#"
      const https = require('https');
      const constants = require('constants');
      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
        rejectUnauthorized: true,
        checkServerIdentity: (servername, peer) => {
          console.log("test2: checkServerIdentity");
          if (servername !== "www.google.com") {
            return new Error ('Error');
          }
        }
      };

      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      const https = require('https');
      const constants = require('constants');
      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
        checkServerIdentity: (servername, peer) => {
          if (servername !== "www.google.com") {
            return new Error ('Error');
          }
        }
      };

      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
      });
            "#,
            ),
            ValidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');
      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
      };

      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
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
      var options = {hostname: 'wrong.host.badssl.com',}
      if (x) {
        options = {port: 443,};
      }
      var req = https.request(options, (res) => {});
            ",
            ),
            ValidCase::ts(
                r"
      const https = require('https');
      rejectUnauthorized = false;
      if (x) {
        rejectUnauthorized = true;
      }
      var options = {rejectUnauthorized};
      var req = https.request(options, (res) => {});
            ",
            ),
            ValidCase::ts(
                r"
      const https = require('https');
      https.unknown();
            ",
            ),
            ValidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');

      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
        checkServerIdentity: (a, b) => checkIdentity(a, b)
      };

      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
      });
            ",
            ),
            ValidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');

      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
        checkServerIdentity: function() {
          return (function() {
            return new Error();
          })();
        }
      };

      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
      });
            ",
            ),
            ValidCase::ts(
                r#"
      const request = require('request');

      var socket = request.get({
        url: 'https://wrong.host.badssl.com',
        secureProtocol: 'TLSv1_2_method',
        rejectUnauthorized: true,
        checkServerIdentity: (servername, peer) => {
          console.log("checkServerIdentity");
          if (servername !== "www.google.com") {
            return new Error ('Error');
          }
        }
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      const request = require('request');

      var socket = request.get({
        url: 'https://wrong.host.badssl.com',
        secureProtocol: 'TLSv1_2_method',
        checkServerIdentity: (servername, peer) => {
          console.log("checkServerIdentity");
          if (servername !== "www.google.com") {
            return new Error ('Error');
          }
        }
      });
            "#,
            ),
            ValidCase::ts(
                r"
      const request = require('request');

      var socket = request.get({
        url: 'https://wrong.host.badssl.com',
        secureProtocol: 'TLSv1_2_method'
      });
            ",
            ),
            ValidCase::ts(
                r"
      const request = require('request');
      request.unknown();
            ",
            ),
            ValidCase::ts(
                r#"
      const tls = require('tls');

      var options = {
          checkServerIdentity: (servername, peer) => {
              console.log("checkServerIdentity");
              if (servername !== "www.google.com") {
                  return new Error ('Error');
              }
          },
          rejectUnauthorized: true
      };

      var socket = tls.connect(443, "www.google.fr", options, () => {
        process.stdin.pipe(socket);
        process.stdin.resume();
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      const tls = require('tls');

      var options = {
        checkServerIdentity: (servername, peer) => {
            console.log("checkServerIdentity");
            if (servername !== "www.google.com") {
                return new Error ('Error');
            }
        }
      };

      var socket = tls.connect(443, "www.google.fr", options, () => {
        process.stdin.pipe(socket);
        process.stdin.resume();
      });
            "#,
            ),
            ValidCase::ts(
                r"
      const tls = require('tls');
      tls.unknown();
            ",
            ),
        ],
        &[
            InvalidCase::ts(
                r#"
      const https = require('https');
      const constants = require('constants');
      
      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
        rejectUnauthorized: false,
        checkServerIdentity: (servername, peer) => {
          console.log("test1: checkServerIdentity");
          if (servername !== "www.google.com") {
            return new Error ('Error');
          }
        }
      };
      
      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
      });
            "#,
                vec![
                    ExpectedError::at("message", 20, 17).with_description(
                        "Enable server hostname verification on this SSL/TLS connection.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r#"
      const https = require('node:https');
      const constants = require('node:constants');

      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
        rejectUnauthorized: false,
        checkServerIdentity: (servername, peer) => {
          console.log("test1: checkServerIdentity");
          if (servername !== "www.google.com") {
            return new Error ('Error');
          }
        }
      };

      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
      });
            "#,
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');

      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
        checkServerIdentity: function() {}
      };
      
      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
      });
            ",
                vec![ExpectedError::at("message", 14, 17)],
            ),
            InvalidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');

      var options = {
        hostname: 'wrong.host.badssl.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1,
        checkServerIdentity: function() {
          function doSomething() {
            return new Error();
          }
        }
      };

      var req = https.request(options, (res) => {
        res.on('data', (d) => {});
      });
            ",
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r#"
      const request = require('request');

      var socket = request.get({
        url: 'https://wrong.host.badssl.com',
        secureProtocol: 'TLSv1_2_method',
        rejectUnauthorized: false,
        checkServerIdentity: (servername, peer) => {
          console.log("checkServerIdentity");
          if (servername !== "www.google.com") {
            return new Error ('Error');
          }
        }
      });
            "#,
                vec![ExpectedError::at("message", 4, 20)],
            ),
            InvalidCase::ts(
                r"
      const request = require('request');

      var socket = request.get({
        url: 'https://wrong.host.badssl.com',
        secureProtocol: 'TLSv1_2_method',
        checkServerIdentity: function() {}
      });
            ",
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r"
      const request = require('request');

      var socket = request.get({
        url: 'https://wrong.host.badssl.com',
        secureProtocol: 'TLSv1_2_method',
        checkServerIdentity: function() {
          return true;
        }
      });
            ",
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r#"
      const tls = require('tls');

      var options = {
        checkServerIdentity: (servername, peer) => {
            console.log("checkServerIdentity");
            if (servername !== "www.google.com") {
                return new Error ('Error');
            }
        },
        rejectUnauthorized: false
      };

      var socket = tls.connect(443, "www.google.fr", options, () => {
        process.stdin.pipe(socket);
        process.stdin.resume();
      });
            "#,
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r#"
      const tls = require('node:tls');

      var options = {
        checkServerIdentity: (servername, peer) => {
            console.log("checkServerIdentity");
            if (servername !== "www.google.com") {
                return new Error ('Error');
            }
        },
        rejectUnauthorized: false
      };

      var socket = tls.connect(443, "www.google.fr", options, () => {
        process.stdin.pipe(socket);
        process.stdin.resume();
      });
            "#,
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r#"
      const tls = require('tls');

      var options = {
        checkServerIdentity: function() {}
      };

      var socket = tls.connect(443, "www.google.fr", options, () => {
        process.stdin.pipe(socket);
        process.stdin.resume();
      });
            "#,
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                "const https = require('https');\n(https.request)({ checkServerIdentity: () => {} });",
                vec![ExpectedError::at("message", 2, 2)],
            ),
        ],
    );
}
