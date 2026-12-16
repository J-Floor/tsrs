//! Port of `SonarJS` rule `no-hardcoded-ip` (S1313) from `internal/rules/no_hardcoded_ip`.
//!
//! `is_ip` / `is_ipv4` / `is_ipv6` translate `IPv4Reg` and `IPv6Reg` from Node.js
//! `lib/internal/net.js` (v24.23.0, MIT License).

use std::sync::OnceLock;

use regex::Regex;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const ACCEPTED_IP_ADDRESSES: &[&str] =
    &["255.255.255.255", "::1", "::", "0:0:0:0:0:0:0:1", "0:0:0:0:0:0:0:0"];

const IP_V4_OCTETS: usize = 4;
const IP_V4_MAPPED_TO_V6_PREFIX: &str = "::ffff:0:";

const ACCEPTED_IP_V6_STARTS: &[&str] = &[
    // https://datatracker.ietf.org/doc/html/rfc3849
    "2001:db8:",
];

const ACCEPTED_IP_V4_STARTS: &[&str] = &[
    "127.",
    "0.",
    // avoid FP for OID http://www.oid-info.com/introduction.htm
    "2.5",
    // https://datatracker.ietf.org/doc/html/rfc5737
    "192.0.2.",
    "198.51.100.",
    "203.0.113.",
];

fn net_mask_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(^[^/]+)/\d{1,3}$").expect("valid netmask regex"))
}

fn octal_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^0[0-7]*$").expect("valid octal regex"))
}

fn hex_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^0[xX][0-9a-fA-F]+$").expect("valid hex regex"))
}

const V4_SEG: &str = r"(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9][0-9]|[0-9])";
const V6_SEG: &str = r"(?:[0-9a-fA-F]{1,4})";

fn ipv4_reg() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let pattern = format!(r"^(?:{V4_SEG}\.){{3}}{V4_SEG}$");
        Regex::new(&pattern).expect("valid IPv4 regex")
    })
}

fn ipv6_reg() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let v4_str = format!(r"(?:{V4_SEG}\.){{3}}{V4_SEG}");
        let pattern = format!(
            concat!(
                r"^(?:",
                r"(?:{v6}:){{7}}(?:{v6}|:)|",
                r"(?:{v6}:){{6}}(?:{v4}|:{v6}|:)|",
                r"(?:{v6}:){{5}}(?::{v4}|(?::{v6}){{1,2}}|:)|",
                r"(?:{v6}:){{4}}(?:(?::{v6}){{0,1}}:{v4}|(?::{v6}){{1,3}}|:)|",
                r"(?:{v6}:){{3}}(?:(?::{v6}){{0,2}}:{v4}|(?::{v6}){{1,4}}|:)|",
                r"(?:{v6}:){{2}}(?:(?::{v6}){{0,3}}:{v4}|(?::{v6}){{1,5}}|:)|",
                r"(?:{v6}:){{1}}(?:(?::{v6}){{0,4}}:{v4}|(?::{v6}){{1,6}}|:)|",
                r"(?::(?:(?::{v6}){{0,5}}:{v4}|(?::{v6}){{1,7}}|:))",
                r")(?:%[0-9a-zA-Z\-.:]{{1,}})?$",
            ),
            v4 = v4_str,
            v6 = V6_SEG,
        );
        Regex::new(&pattern).expect("valid IPv6 regex")
    })
}

fn is_ipv4(s: &str) -> bool {
    ipv4_reg().is_match(s)
}

fn is_ipv6(s: &str) -> bool {
    // IPv6 always contains ':'. Skip the regex for IPv4 and hostnames.
    if s.len() < 2 || !s.contains(':') {
        return false;
    }
    ipv6_reg().is_match(s)
}

/// Returns `4`, `6`, or `0`, matching Node's `net.isIP`.
fn is_ip(s: &str) -> u8 {
    if is_ipv4(s) {
        return 4;
    }
    if is_ipv6(s) {
        return 6;
    }
    0
}

fn build_check_ip_message(ip: &str) -> RuleMessage {
    RuleMessage {
        id: "checkIP".into(),
        description: format!("Make sure using a hardcoded IP address {ip} is safe here."),
        help: String::new(),
    }
}

/// `Number.parseInt(digits, radix)` on a string already validated as digits of `radix`, saturating
/// instead of losing precision.
fn parse_int_saturating(digits: &str, radix: i64) -> i64 {
    const LIMIT: i64 = 1i64 << 40;
    let mut n = 0i64;
    for ch in digits.bytes() {
        let d = match ch {
            b'0'..=b'9' => i64::from(ch - b'0'),
            b'a'..=b'f' => i64::from(ch - b'a') + 10,
            _ => i64::from(ch - b'A') + 10,
        };
        n = n * radix + d;
        if n > LIMIT {
            return LIMIT;
        }
    }
    n
}

fn is_ipv4_octal_or_hex(ip: &str) -> bool {
    let digits: Vec<&str> = ip.split('.').collect();
    if digits.len() != IP_V4_OCTETS {
        return false;
    }
    let mut decimal_digits = [0i64; IP_V4_OCTETS];
    for (slot, &digit) in decimal_digits.iter_mut().zip(&digits) {
        if octal_regex().is_match(digit) {
            *slot = parse_int_saturating(digit, 8);
        } else if hex_regex().is_match(digit) {
            *slot = parse_int_saturating(&digit[2..], 16);
        } else {
            return false;
        }
    }
    let converted_ip = format!(
        "{}.{}.{}.{}",
        decimal_digits[0], decimal_digits[1], decimal_digits[2], decimal_digits[3]
    );
    !is_exception(&converted_ip) && is_ip(&converted_ip) != 0
}

fn is_exception(ip: &str) -> bool {
    if ACCEPTED_IP_V6_STARTS.iter().any(|&prefix| ip.starts_with(prefix)) {
        return true;
    }
    for &prefix in ACCEPTED_IP_V4_STARTS {
        if ip.starts_with(prefix)
            || ip
                .strip_prefix(IP_V4_MAPPED_TO_V6_PREFIX)
                .is_some_and(|rest| rest.starts_with(prefix))
        {
            return true;
        }
    }
    ACCEPTED_IP_ADDRESSES.contains(&ip)
}

#[derive(Default)]
pub struct NoHardcodedIp;

impl Rule for NoHardcodedIp {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::StringLiteral))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let value = node.text();
        let ip = net_mask_regex()
            .captures(value)
            .and_then(|caps| caps.get(1))
            .map_or(value, |m| m.as_str());
        if (!is_exception(ip) && is_ip(ip) != 0) || is_ipv4_octal_or_hex(ip) {
            ctx.report_node(node, build_check_ip_message(value));
        }
    }
}
