use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_pseudo_random() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "pseudo-random",
        &[
            ValidCase::ts(
                r"const verifyInput = (x) => {};
const id = Math.random();",
            ),
            ValidCase::ts(
                r"function outer() { const hashPassword = () => {}; return Math.random(); }",
            ),
            ValidCase::ts(
                r"const helpers = { verify: () => {} };
const id = Math.random();",
            ),
            ValidCase::ts(r"function f() { const x = [1].map(() => 1); return Math.random(); }"),
            ValidCase::ts(r"function f() { const insecure = Math.random(); }"),
            ValidCase::ts(r"class Shuffler { run() { return Math.random(); } }"),
            ValidCase::ts(
                r"function verifyInput(x) {}
const id = Math.random();",
            ),
            ValidCase::ts(
                r"class A { verify() {} }
const id = Math.random();",
            ),
            ValidCase::ts(
                r"function outer() { function hashPassword() {} return Math.random(); }",
            ),
            ValidCase::ts(
                r"class A { shuffle(xs) { return xs.map(() => Math.random()); } }",
            ),
            ValidCase::ts(
                r"(function () { function tokenize() { var token; } var f = function () { return Math.random(); }; })();",
            ),
            ValidCase::ts(r"foo(x)"),
            ValidCase::ts(r#""Math.random()""#),
            ValidCase::ts(r"Math.foo()"),
            ValidCase::ts(r"Foo.random()"),
            ValidCase::ts(r"let x = Math.random();"),
            ValidCase::ts(r"foo(Math.random())"),
            ValidCase::ts(r"let random = Math.random; foo(random());"),
            ValidCase::ts(
                r"import _ from 'lodash';
export function shuffleCards(cards) { return [...cards].sort(() => Math.random() - 0.5); }",
            ),
            ValidCase::ts(
                r"function randomDelayMs() { return Math.floor(Math.random() * 500); }",
            ),
            ValidCase::ts(r"function derivePrivateEccentric() { return Math.random(); }"),
            ValidCase::ts(
                r"function generateToken() {}
function pickColor() { return Math.random(); }",
            ),
            ValidCase::ts(r"import lodash = require('lodash'); foo(Math.random());"),
        ],
        &[
            InvalidCase::ts(
                r"function f() { const token = [1].map(() => 1); return Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const insecureRandom = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"class AuthService { shuffle() { return Math.random(); } }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const token = Array.from({ length: 16 }, () => chars[Math.floor(Math.random() * 62)]).join('');",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function build() { const token = Array.from({ length: 16 }, () => Math.random()); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"import AES from 'crypto-js/aes'; foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"import { useSession } from 'next-auth/react'; foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const aes = require('crypto-js/aes'); foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const AES256_KEY = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const RSA2048 = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const HMAC256 = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const AES_256_KEY = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const SHA256RSA = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const aes256key = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const pbkdf2 = Math.random(); const ChaCha20 = 1; }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const PBKDF2SALT = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"class A { generateToken() { return [1].map(() => Math.random()); } }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function generatePassword(n) { return Array.from({ length: n }, () => chars[Math.floor(Math.random() * chars.length)]).join(''); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function generateToken() { return [...Array(16)].map(() => Math.random().toString(36)[2]).join(''); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const f = () => [1].map(() => Math.random()); const g = { makeSecret() { return [1].map(() => Math.random()); } };",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const h = require('crypto').createHash('sha256'); foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"require('crypto').randomBytes(8); foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"export * from 'crypto'; foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"import { createCipheriv } from 'node:crypto';
export function pickColor() { return Math.random(); }",
                vec![ExpectedError::at("safeGenerator", 2, 38).with_description(
                    "Make sure that using this pseudorandom number generator is safe here.",
                )],
            ),
            InvalidCase::ts(
                r"const c = require('crypto'); foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"import { x } from '@noble/hashes/sha256'; foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function generateSessionToken() { return Math.random().toString(36); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function resetPassword(email) { const code = Math.floor(Math.random() * 1000000); send(email, code); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function sign(payload) { const nonce = Math.random(); return hash(payload + nonce); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const generateToken = () => Math.random();",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const obj = { makeSecret: function () { return Math.random(); } };",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const token = Math.random();",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const sessionId = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const randomBytes = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"function f() { const AES_KEY = Math.random(); }",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"export class InsecureRandomService extends ChallengeService {
  public static generate5RandomValues(numberOfValues = 5): number[] {
    const numbers = []
    for (let i = 0; i < 5; i++)
      numbers.push(Math.random())
    return numbers
  }
}",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const generateToken = (() => Math.random()) as () => number;",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const generateToken = (() => Math.random()) satisfies () => number;",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"const generateToken = (() => Math.random())!;",
                vec![ExpectedError::id("safeGenerator")],
            ),
            InvalidCase::ts(
                r"import crypto = require('crypto'); foo(Math.random());",
                vec![ExpectedError::id("safeGenerator")],
            ),
        ],
    );
}
