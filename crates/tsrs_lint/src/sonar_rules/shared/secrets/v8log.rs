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
// Port of V8's `v8::base::ieee754::log` (src/base/ieee754.cc, v8/v8 tag
// 13.6.233.10, the V8 of Node 24; unchanged in Node 22 and 26), which
// implements JavaScript's `Math.log`. Standard `libm` / `f64::ln` differs
// from V8 by 1 ULP for ~6.7% of rational inputs, which can flip an entropy
// threshold comparison, so `shannon_entropy` uses this port.
//
// Third-party code. V8 license: BSD-3-Clause, Copyright 2016 the V8 project
// authors. Adapted from fdlibm, whose notice follows verbatim:
//
//   ====================================================
//   Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//
//   Developed at SunSoft, a Sun Microsystems, Inc. business.
//   Permission to use, copy, modify, and distribute this
//   software is freely granted, provided that this notice
//   is preserved.
//   ====================================================
//
//   The original source code covered by the above license above has been
//   modified significantly by Google Inc.
//   Copyright 2016 the V8 project authors. All rights reserved.

//! Port of `V8`'s `ieee754::log` (`Math.log`) from `internal/sonar/secrets/v8log.go`.

/// Computes `Math.log(x)` bit-identically to `V8`.
#[expect(
    clippy::suboptimal_flops,
    reason = "V8 fdlibm log requires separate IEEE-754 multiply and add rounding without FMA contraction."
)]
pub fn v8_log(mut x: f64) -> f64 {
    const LN2_HI: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000); // 6.93147180369123816490e-01
    const LN2_LO: f64 = f64::from_bits(0x3dea_39ef_3579_3c76); // 1.90821492927058770002e-10
    const TWO54: f64 = f64::from_bits(0x4350_0000_0000_0000); // 1.80143985094819840000e+16
    const LG1: f64 = f64::from_bits(0x3fe5_5555_5555_5593); // 6.666666666666735130e-01
    const LG2: f64 = f64::from_bits(0x3fd9_9999_9997_fa04); // 3.999999999940941908e-01
    const LG3: f64 = f64::from_bits(0x3fd2_4924_9422_9359); // 2.857142874366239149e-01
    const LG4: f64 = f64::from_bits(0x3fcc_71c5_1d8e_78af); // 2.222219843214978396e-01
    const LG5: f64 = f64::from_bits(0x3fc7_4664_96cb_03de); // 1.818357216161805012e-01
    const LG6: f64 = f64::from_bits(0x3fc3_9a09_d078_c69f); // 1.531383769920937332e-01
    const LG7: f64 = f64::from_bits(0x3fc2_f112_df3e_5244); // 1.479819860511658591e-01
    const THIRD: f64 = f64::from_bits(0x3fd5_5555_5555_5555); // 0.33333333333333333

    let bits = x.to_bits();
    let mut hx = (bits >> 32) as i32;
    let lx = bits as u32;

    let mut k: i32 = 0;
    if hx < 0x0010_0000 {
        // x < 2**-1022
        if (((hx as u32) & 0x7FFF_FFFF) | lx) == 0 {
            return f64::NEG_INFINITY; // log(+-0) = -inf
        }
        if hx < 0 {
            return f64::NAN; // log(-#) = NaN
        }
        k -= 54;
        x *= TWO54; // subnormal number, scale up x
        hx = (x.to_bits() >> 32) as i32;
    }
    if hx >= 0x7FF0_0000 {
        return x + x;
    }
    k += (hx >> 20) - 1023;
    hx &= 0x000F_FFFF;
    let mut i = (hx + 0x0009_5F64) & 0x0010_0000;
    // normalize x or x/2
    let new_hi = u64::from((hx | (i ^ 0x3FF0_0000)) as u32);
    let low = u64::from(x.to_bits() as u32);
    x = f64::from_bits((new_hi << 32) | low);
    k += i >> 20;
    let f = x - 1.0;
    if (0x000F_FFFF & (2 + hx)) < 3 {
        // -2**-20 <= f < 2**-20
        if f == 0.0 {
            if k == 0 {
                return 0.0;
            }
            let dk = k as f64;
            return dk * LN2_HI + dk * LN2_LO;
        }
        let r = f * f * (0.5 - THIRD * f);
        if k == 0 {
            return f - r;
        }
        let dk = k as f64;
        return dk * LN2_HI - ((r - dk * LN2_LO) - f);
    }
    let s = f / (2.0 + f);
    let dk = k as f64;
    let z = s * s;
    i = hx - 0x0006_147A;
    let w = z * z;
    let j = 0x0006_B851_i32 - hx;
    let t1 = w * (LG2 + w * (LG4 + w * LG6));
    let t2 = z * (LG1 + w * (LG3 + w * (LG5 + w * LG7)));
    i |= j;
    let r = t2 + t1;
    if i > 0 {
        let hfsq = 0.5 * f * f;
        if k == 0 {
            return f - (hfsq - s * (hfsq + r));
        }
        return dk * LN2_HI - ((hfsq - (s * (hfsq + r) + dk * LN2_LO)) - f);
    }
    if k == 0 {
        return f - s * (f - r);
    }
    dk * LN2_HI - ((s * (f - r) - dk * LN2_LO) - f)
}
