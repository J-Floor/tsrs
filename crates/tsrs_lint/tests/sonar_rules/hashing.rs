use crate::helpers::{ExpectedError, InvalidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_hashing() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "hashing",
        &[],
        &[InvalidCase::ts(
            r"const c = require('crypto');
c.createHash();
c.createHash(unknown);
c.createHash('sha512');
c.createNotHash('sha1');
   c.createHash('sha1'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
// ^^^^^^^^^^^^
c.createHash('SHA1'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('md2'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('md4'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('md5'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('md6'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('haval128'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('hmacmd5'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('dsa'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('ripemd'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('ripemd128'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('ripemd160'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
c.createHash('hmacripemd160'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}

const foo = require('crypto');
foo.createHash('sha1'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}

const createHash = require('crypto').createHash;
   createHash('sha1'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
// ^^^^^^^^^^
import * as crypto from 'crypto';
crypto.createHash('sha1'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}

const otpyrc = require('otpyrc');
otpyrc.createHash('sha1');

crypto.subtle.digest('SHA-512', data);
   crypto.subtle.digest('SHA-1', data); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
// ^^^^^^^^^^^^^^^^^^^^
notCrypto.subtle.digest('SHA-1', data);
crypto.notSubtle.digest('SHA-1', data);
crypto.subtle.notDigest('SHA-1', data);

// Truncated digest output — short identifier, cache key, ETag
crypto.createHash('sha1').update(x).digest('hex').slice(0, 8);
crypto.createHash('md5').update(url).digest('hex').substring(0, 4);
crypto.createHash('sha1').update(x).digest('hex').slice(-6);
crypto.createHash('md5').update(payload).digest().slice(0, 4);
crypto.createHash('sha1').update(p).digest('hex').toUpperCase().slice(0, 5);

const h1 = crypto.createHash('sha1').update(x).digest('hex');
h1.slice(0, 8);

const PREFIX = 8;
crypto.createHash('sha1').update(x).digest('hex').slice(0, PREFIX);
crypto.createHash('md5').update(x).digest('hex').substring(0, PREFIX);

const hConst = crypto.createHash('sha1').update(x).digest('hex');
hConst.slice(0, PREFIX);

const h2 = crypto.createHash('md5').update(x).digest('hex'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
useFully(h2);

crypto.createHash('sha1').update(x).digest('hex'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('md5').update(x).digest('hex').toString(); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}

// Mixed-use binding: one ref full, one sliced — full ref still sensitive
const h3 = crypto.createHash('md5').update(password).digest('hex'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
storeCredential(h3);
h3.slice(0, 8);

// No-op slices don't actually truncate
crypto.createHash('sha1').update(x).digest('hex').slice(); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('sha1').update(x).digest('hex').slice(0); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('md5').update(x).digest('hex').substring(0); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('sha1').update(x).digest('hex').slice(-0); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('sha1').update(x).digest('hex').slice(0, undefined); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('sha1').update(x).digest('hex').slice(0, Infinity); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('sha1').update(x).digest('hex').slice(undefined); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('sha1').update(x).digest('hex').slice('foo'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('md5').update(x).digest('hex').substring(0, undefined); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('md5').update(x).digest('hex').substring(-1); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('md5').update(x).digest('hex').substring('foo'); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
crypto.createHash('md5').update(x).digest('hex').substring(undefined); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}

// crypto.subtle.digest truncation — same idiom, async via await or .then
async function subtleTruncated() {
  const b1 = await crypto.subtle.digest('SHA-1', data);
  b1.slice(0, 4);

  const LEN = 4;
  (await crypto.subtle.digest('SHA-1', data)).slice(0, LEN);
  (await crypto.subtle.digest('SHA-1', data)).slice(0, 4);

  crypto.subtle.digest('SHA-1', data).then(buf => buf.slice(0, 4));
  crypto.subtle.digest('SHA-1', data).then(function (buf) { return buf.slice(0, 4); });

  const b2 = await crypto.subtle.digest('SHA-1', data); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
  sendFully(b2);

  crypto.subtle.digest('SHA-1', data).then(buf => sendFully(buf)); // Noncompliant {{Make sure this weak hash algorithm is not used in a sensitive context here.}}
}
",
            vec![
                ExpectedError::at("message", 6, 4).with_description(
                    "Make sure this weak hash algorithm is not used in a sensitive context here.",
                ),
                ExpectedError::line("message", 8),
                ExpectedError::line("message", 9),
                ExpectedError::line("message", 10),
                ExpectedError::line("message", 11),
                ExpectedError::line("message", 12),
                ExpectedError::line("message", 13),
                ExpectedError::line("message", 14),
                ExpectedError::line("message", 15),
                ExpectedError::line("message", 16),
                ExpectedError::line("message", 17),
                ExpectedError::line("message", 18),
                ExpectedError::line("message", 19),
                ExpectedError::line("message", 22),
                ExpectedError::at("message", 25, 4),
                ExpectedError::line("message", 28),
                ExpectedError::at("message", 34, 4),
                ExpectedError::line("message", 57),
                ExpectedError::line("message", 60),
                ExpectedError::line("message", 61),
                ExpectedError::line("message", 64),
                ExpectedError::line("message", 69),
                ExpectedError::line("message", 70),
                ExpectedError::line("message", 71),
                ExpectedError::line("message", 72),
                ExpectedError::line("message", 73),
                ExpectedError::line("message", 74),
                ExpectedError::line("message", 75),
                ExpectedError::line("message", 76),
                ExpectedError::line("message", 77),
                ExpectedError::line("message", 78),
                ExpectedError::line("message", 79),
                ExpectedError::line("message", 80),
                ExpectedError::line("message", 94),
                ExpectedError::line("message", 97),
            ],
        )],
    );
}
