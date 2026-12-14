//! Binary floating-point exactness helpers ported from `internal/sonar/numbers.go`.

use std::sync::OnceLock;

use regex::Regex;

fn decimal_literal_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^([0-9]*)(?:\.([0-9]*))?(?:e([+-]?[0-9]+))?$")
            .expect("valid decimal literal regex")
    })
}

/// Whether the decimal literal `raw` (source text) is exactly representable as a binary
/// floating-point value (`isExactlyRepresentableAsBinaryFraction`).
pub fn is_exactly_representable_as_binary_fraction(raw: &str) -> bool {
    let Some(caps) = decimal_literal_pattern().captures(raw) else {
        return false;
    };
    let integer_part = caps.get(1).map_or("", |m| m.as_str());
    let fractional_part = caps.get(2).map_or("", |m| m.as_str());
    let exponent_part = caps.get(3).map_or("", |m| m.as_str());

    let digits = format!("{integer_part}{fractional_part}");
    if digits.is_empty() {
        return false;
    }

    // Zero is always exact.
    if digits.bytes().all(|b| b == b'0') {
        return true;
    }

    // Parse exponent (clamped cleanly if astronomically huge).
    let frac_len = i128::try_from(fractional_part.len()).unwrap_or(i128::MAX);
    let exp_val = if exponent_part.is_empty() {
        0i128
    } else if let Ok(v) = exponent_part.parse::<i128>() {
        v
    } else {
        // Huge positive exponent => integer => exact; huge negative exponent => not exact.
        return !exponent_part.starts_with('-');
    };

    let exponent = exp_val.saturating_sub(frac_len);
    if exponent >= 0 {
        return true;
    }

    // denominator = 10^k with k = -exponent.
    // Reduced denominator is a power of 2 iff the numerator is divisible by 5^k.
    let k = exponent.unsigned_abs();
    let max_possible = (digits.len() as u128).saturating_mul(2).saturating_add(2);
    if k > max_possible {
        return false;
    }

    let mut num_digits: Vec<u8> = digits.bytes().map(|b| b - b'0').collect();
    for _ in 0..k {
        if !divide_decimal_by_5(&mut num_digits) {
            return false;
        }
    }
    true
}

/// Divides a big-endian base-10 digit slice by 5 in place. Returns `true` iff the remainder is 0.
fn divide_decimal_by_5(digits: &mut Vec<u8>) -> bool {
    let mut rem = 0u8;
    for d in digits.iter_mut() {
        let cur = rem * 10 + *d;
        *d = cur / 5;
        rem = cur % 5;
    }
    if rem != 0 {
        return false;
    }
    let first_nonzero = digits.iter().position(|&d| d != 0).unwrap_or(digits.len());
    if first_nonzero > 0 {
        digits.drain(..first_nonzero);
    }
    true
}

/// Whether `left_value / right_value`, both safe integers, is exactly representable as a binary
/// floating-point value (`isExactlyRepresentableIntegerDivision`).
pub fn is_exactly_representable_integer_division(left_value: f64, right_value: f64) -> bool {
    if !is_safe_integer(left_value) || !is_safe_integer(right_value) || right_value == 0.0 {
        return false;
    }
    let numerator = left_value.abs() as u64;
    let denominator = right_value.abs() as u64;
    let reduced_denominator = denominator / gcd_u64(numerator, denominator);
    reduced_denominator.is_power_of_two()
}

fn is_safe_integer(value: f64) -> bool {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0; // 2^53 - 1
    #[expect(clippy::float_cmp, reason = "exact JS Number.isSafeInteger check")]
    let is_int = value == value.trunc();
    value.is_finite() && is_int && value.abs() <= MAX_SAFE_INTEGER
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}
