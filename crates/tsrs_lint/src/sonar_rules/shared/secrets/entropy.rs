// SonarQube JavaScript Plugin
// Copyright (C) SonarSource Sàrl
// mailto:info AT sonarsource DOT com
//
// You can redistribute and/or modify this program under the terms of
// the Sonar Source-Available License Version 1, as published by SonarSource Sàrl.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.
// See the Sonar Source-Available License for more details.
//
// You should have received a copy of the Sonar Source-Available License
// along with this program; if not, see https://sonarsource.com/license/ssal/
//
// Rust translation of `internal/sonar/secrets/entropy.go` (ported from SonarJS
// `rules/helpers/entropy.ts` master @ 7d097df4).
//
// Notes:
//   - TS builds `Record<string, number>` and sums over `Object.values`, whose
//     order is array-index keys ("0".."9") ascending, then other keys in
//     first-occurrence order. Floating-point addition is not associative, so we
//     sum in the exact same order (digit table, then insertion-ordered `Vec`).
//   - `length` is the UTF-16 code unit count (`utf16_length`), matching JS
//     `str.length`: a supplementary-plane character counts 2 in the divisor but
//     1 in the occurrence table.
//   - Uses `v8_log` (V8's fdlibm `Math.log`) for bit-exact parity with Node.

//! Shannon entropy calculation ported from `internal/sonar/secrets/entropy.go`.

use std::collections::hash_map::Entry;

use rustc_hash::FxHashMap;

use super::super::utf16_length;
use super::v8log::v8_log;

/// Returns the Shannon entropy, in bits per character, of `s`.
/// The empty string has entropy `0.0`.
pub fn shannon_entropy(s: &str) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let length = utf16_length(s) as f64;
    // Insertion-ordered occurrence table; digits are summed first (JS array-index keys).
    let mut digits = [0usize; 10];
    let mut index: FxHashMap<char, usize> = FxHashMap::default();
    let mut counts: Vec<usize> = Vec::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            digits[usize::from(ch as u8 - b'0')] += 1;
            continue;
        }
        match index.entry(ch) {
            Entry::Occupied(entry) => {
                counts[*entry.get()] += 1;
            }
            Entry::Vacant(entry) => {
                let idx = counts.len();
                entry.insert(idx);
                counts.push(1);
            }
        }
    }
    let mut acc = 0.0_f64;
    let mut add = |count: usize| {
        let freq = (count as f64) / length;
        let e = -freq * v8_log(freq);
        acc += e;
    };
    for count in digits {
        if count > 0 {
            add(count);
        }
    }
    for count in counts {
        add(count);
    }
    acc / v8_log(2.0)
}
