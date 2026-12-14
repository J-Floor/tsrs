# Final Parity & Performance Benchmark: Full 118/118 J-OS + Sonar Rust Port (`tsrs-lint`) vs Go `J-Floor/tsgolint` (`jos-v7.0.2009-6`)

**Date:** 2026-12-14 (UTC)  
**Rust Repository:** `/home/devs/work/j-floor-tsrs` (branch `jos`, based on `oxc-project/tsrs` tag `v7.1.0-rc.4` @ `64069089a91403a21f5e40e246a00acb9f03ef57`)  
**Go Reference:** `J-Floor/tsgolint` pinned release `jos-v7.0.2009-6` (source `jos` branch @ `795e0b03befeb6f1be5a2d9227e1c3bf114b366d`)  
**Target Codebase:** `J-Floor/J-OS-showcase` (`acf4b4f730500b7db7b9117d67c90e6f29961924`), unmodified drop-in execution via `JOS_TSGOLINT=/home/devs/work/j-floor-tsrs/target/release/tsrs-lint`

---

## Executive Summary

- **Rule Registry Completeness:** **180 / 180 rules** match `J-Floor/tsgolint` 1:1 — **62** upstream stock rules + **32** custom J-OS rules (`jos_rules`) + **86** custom Sonar rules (`sonar_rules`) = **118 / 118 custom rules ported (100%)**.
- **Parity Proof (Live on `J-OS-showcase` with `-fix -fix-suggestions`):**
  - **`apps/web` (1,405 files, 8 config groups, 167 active rules):** **178 / 178 raw diagnostics** match Go 100.00% byte-for-byte on `(file_path, rule, range.{pos,end}, message.{id,description}, labeled_ranges, fixes, suggestions)`; end-to-end `bun packages/lint-typed/src/cli.ts apps/web` produces **0 findings (exit `0`)** identically on both Go and Rust.
  - **Full monorepo (14 packages, 2,057 files, 12 config groups, 169 active rules — plus 170-rule sweep adding `no-promise-reject` to exercise all 118/118 custom rules live):** **100.00% exact tuple parity across all 118/118 custom J-OS + Sonar rules** (**142 / 142** official-config custom diagnostics; **230 / 230** including all 88 `no-promise-reject` diagnostics, **0 diffs**). Across the 62 upstream stock rules, **88 / 89** match identically; the **1 single diff** (`packages/design-system/src/utils/partStyling.ts:14`, `no-generated-empty-object-type`) is an **intentional upstream `oxc-project/tsrs@v7.1.0-rc.4` false-positive fix** on generic mapped types (`!checker.is_generic_mapped_type(t)`), making J-OS's existing `tsgolint-disable-next-line` comment obsolete.
- **Performance (`hyperfine --warmup 1 --runs 5` + `/usr/bin/time -v`):**
  - **`apps/web` Headless (167 rules, 1,405 files):**
    - **All cores (30 vCPU):** `9.711 ± 1.105 s` → **`2.992 ± 0.141 s`** (**3.25× faster**, **2.50× less CPU-s**, **3.33× less RSS**: `3,040.8 MiB` → `912.2 MiB`).
    - **4 cores (CI, `taskset -c 0-3`):** `13.836 ± 0.308 s` → **`3.317 ± 0.154 s`** (**4.17× faster**, **6.09× less CPU-s**, **5.57× less peak RSS**: `3,395.1 MiB` → `609.6 MiB`).
  - **Full `J-OS-showcase` Monorepo (`bun run lint:typed`, 2,057 files, 169 rules, drop-in `JOS_TSGOLINT`):**
    - **All cores (30 vCPU):** `13.627 ± 1.155 s` → **`3.285 ± 0.254 s`** (**4.15× faster**, **3.00× less CPU-s**, **3.29× less peak RSS**: `3,130.5 MiB` → `952.1 MiB`).
    - **4 cores (CI, `taskset -c 0-3`):** `24.299 ± 2.218 s` → **`8.006 ± 0.766 s`** (**3.03× faster**, **3.48× less CPU-s**, **5.53× less Hyperfine RSS**: `3,701.8 MiB` → `669.0 MiB`; `/usr/bin/time -v`: `3,200.0 MiB` → `738.2 MiB`).
  - **Marginal Cost of All Custom J-OS + Sonar Rules in Rust (`apps/web`, 1,405 files):**
    - On 4-core CI, running all **115 custom rules** on top of the 52 J-OS stock rules (`jos-stock52` `3.464 ± 0.274 s` vs `full167` `3.453 ± 0.260 s`) adds **~0.0 s wall time (−0.3%, within noise)**, **`+0.76 CPU-s` (+8.2% CPU-s)**, and **`+5.0 MiB` peak RSS (+0.8%)**. On 30 cores, it adds **`+0.426 s` (+11.3% of full wall time)** and **`+5.75 CPU-s`**.
- **Upstream Merge Footprint:** Only **3 existing upstream files modified** (`crates/tsrs_lint/src/{cli.rs,lib.rs,registry.rs}`, **+23 / −4 lines** total), **0 edits** to any upstream stock rule, engine, payload, protocol, or `Cargo.toml`.
- **Quality Gates:** `cargo clippy -j 8 -p tsrs_lint --all-targets -- -D warnings` (**0 warnings**); `cargo test -p tsrs_lint -j 8` (**367 / 367 passed, 0 failed, 0 ignored**: 145 integration incl. `all_imported_rule_baselines_match`, 56 `jos_rules`, 166 `sonar_rules`).

---

## 1. Environment, Tooling & Binaries

### Hardware & OS
| Property | Value |
|---|---|
| Host | `devops-vps` (VM 414) |
| OS / Kernel | Ubuntu 24.04.5 LTS (Noble Numbat), `Linux 6.8.0-155-generic x86_64` |
| CPU | AMD Ryzen 9 9955HX 16-Core Processor (`x86_64`) |
| Visible vCPUs | 30 vCPUs (1 socket, 30 cores, 1 thread/core, `0-29`) |
| RAM / Swap | 35 GiB RAM / 8.0 GiB swap |

### Tools & Binaries
| Component | Exact Version / Path | Size | SHA-256 |
|---|---|---:|---|
| Go `J-Floor/tsgolint` | `jos-v7.0.2009-6` (`.cache/tsgolint/.../tsgolint`) | 28,307,618 B (27.0 MiB) | `4b3f85b8e3942040cc4bb6d3bef5340d4fb8189a217aac6760e5d8f6afbd3f0a` |
| Rust `tsrs-lint` (release) | `/home/devs/work/j-floor-tsrs/target/release/tsrs-lint` (`opt-level=3`, `lto="fat"`, `codegen-units=1`, `strip="symbols"`) | 22,085,064 B (21.1 MiB) | `c1afd6f85553379dae895f5b5cf447dfd427a2c2f07c9727a6d3d64e0f27020a` |
| `rustc` / `cargo` | `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1` | — | — |
| `hyperfine` | `2.0.0` (`/home/devs/work/bench-tsrs-jos/tools/bin/hyperfine`) | — | — |
| `bun` | `1.4.5` (`/home/devs/work/bench-tsrs-jos/tools/bin/bun`) | — | — |
| `node` | `v24.22.0` | — | — |

### Host Conditions During Benchmark Suites
All benchmark suites ran sequentially inside VM 414's box-wide concurrency guard (`heavy-run`), with `hyperfine --shell=default --warmup 1 --runs 5` and separate `/usr/bin/time -v` captures:

| Suite | UTC Start Timestamp | Load Average (1m / 5m / 15m) |
|---|---|---|
| **Suite A** (`apps/web` headless, Go vs Rust) | `2026-12-14 22:41:26 UTC` | `10.62, 20.18, 36.13` |
| **Suite B** (Full monorepo `bun run lint:typed`, Go vs Rust) | `2026-12-14 22:44:52 UTC` | `17.23, 19.65, 32.80` |
| **Suite C** (`apps/web` headless, Rust stock vs full) | `2026-12-14 22:50:40 UTC` | `23.22, 20.68, 28.89` |

*(Note: VM 414 is a shared 30-vCPU engineering box; moderate background load during Suite C all-cores explains the slightly higher variance on 30-core `baseline62`. The 4-core `taskset -c 0-3` and CPU-second measurements are tightly consistent across all suites.)*

---

## 2. Benchmark Results

### Suite A — `apps/web` Headless (1,405 files, 8 config groups, 167 rules = 52 stock + 115 custom)

Both binaries receive the exact same V2 JSON headless payload on stdin (`<binary> headless < payload_web_full.json > /dev/null`).

| Backend | Wall Time — All Cores (mean ± sd) | Wall Time — 4 Cores (mean ± sd) | CPU-s (All / 4c) | Peak RSS `/usr/bin/time -v` (All / 4c) | Hyperfine Mean RSS (All / 4c) | Raw Diagnostics / Parity |
|---|---:|---:|---:|---:|---:|---|
| **Go** `jos-v7.0.2009-6` | **9.711 ± 1.105 s** `[8.134..10.785]` | **13.836 ± 0.308 s** `[13.308..14.100]` | 49.65 s / 54.07 s | **2,927.2 MiB** (2.86 GiB) / **3,395.1 MiB** (3.32 GiB) | 3,040.8 ± 276.9 MiB / 3,243.9 ± 237.6 MiB | **178** (exit `0`) |
| **Rust** `tsrs-lint` (release) | **2.992 ± 0.141 s** `[2.835..3.148]` | **3.317 ± 0.154 s** `[3.160..3.533]` | 19.87 s / 8.87 s | **931.8 MiB** (0.91 GiB) / **609.6 MiB** (0.60 GiB) | 912.2 ± 6.9 MiB / 606.6 ± 8.9 MiB | **178** (exit `0`, **100% 1:1 parity**) |
| **Speedup / Reduction (Go → Rust)** | **3.25× faster** (−6.719 s, −69.2%) | **4.17× faster** (−10.519 s, −76.0%) | **2.50× / 6.09× less** | **3.14× / 5.57× less RAM** | **3.33× / 5.35× less RAM** | **0 diffs** |

---

### Suite B — Full `J-OS-showcase` Monorepo End-to-End (`bun run lint:typed`, 14 packages, 2,057 files, 12 config groups, 169 active rules = 52 stock + 117 custom)

Zero files modified in `J-OS-showcase`. Rust is injected drop-in via `JOS_TSGOLINT=/home/devs/work/j-floor-tsrs/target/release/tsrs-lint bun run lint:typed`.

| Backend | Wall Time — All Cores (mean ± sd) | Wall Time — 4 Cores (mean ± sd) | CPU-s (All / 4c) | Peak RSS `/usr/bin/time -v` (All / 4c) | Hyperfine Mean RSS (All / 4c) | End-to-End Findings / Raw Diags |
|---|---:|---:|---:|---:|---:|---|
| **Go** `jos-v7.0.2009-6` | **13.627 ± 1.155 s** `[12.861..15.659]` | **24.299 ± 2.218 s** `[21.294..26.105]` | 58.28 s / 82.36 s | **3,130.5 MiB** (3.06 GiB) / **3,200.0 MiB** (3.13 GiB) | 3,130.3 ± 310.5 MiB / 3,701.8 ± 256.9 MiB | **0 findings** (exit `0`) / 231 raw |
| **Rust** `tsrs-lint` (release) | **3.285 ± 0.254 s** `[3.007..3.559]` | **8.006 ± 0.766 s** `[6.747..8.638]` | 19.43 s / 23.64 s | **952.1 MiB** (0.93 GiB) / **738.2 MiB** (0.72 GiB) | 1,145.6 ± 18.5 MiB / 669.0 ± 10.5 MiB | **1 unused-directive** (exit `1`)* / 230 raw |
| **Speedup / Reduction (Go → Rust)** | **4.15× faster** (−10.342 s, −75.9%) | **3.03× faster** (−16.293 s, −67.1%) | **3.00× / 3.48× less** | **3.29× / 4.33× less RAM** | **2.73× / 5.53× less RAM** | **142/142 custom (100%)**, 88/89 stock* |

*\*The single finding on Rust (`packages/design-system/src/utils/partStyling.ts:13:2  unused-tsgolint-directive`) is caused by upstream `oxc-project/tsrs@v7.1.0-rc.4`'s intentional false-positive fix in stock rule `no-generated-empty-object-type`; see Section 3.*

---

### Suite C — Exact Cost of Custom J-OS + Sonar Rules in Rust (`apps/web`, 1,405 files, headless)

Comparing stock-only payloads (`jos-stock52`: 52 J-OS stock rules with J-OS options; `baseline62`: all 62 upstream `BASELINE_RULES` from the initial benchmark) against the full J-OS payload (`full167`: 52 stock + 115 custom rules) on the exact same 1,405 `apps/web` files using `target/release/tsrs-lint headless`:

| Configuration (Rust `tsrs-lint`) | Rules | Wall Time — All Cores (mean ± sd) | Wall Time — 4 Cores (mean ± sd) | CPU-s (All / 4c) | Peak RSS `/usr/bin/time -v` (All / 4c) | Hyperfine Mean RSS (All / 4c) |
|---|---:|---:|---:|---:|---:|---:|
| **`jos-stock52`** (J-OS stock typed rules only) | 52 | **3.348 ± 0.430 s** `[2.879..4.039]` | **3.464 ± 0.274 s** `[3.072..3.675]` | 18.32 s / 8.51 s | **882.1 MiB** / **604.6 MiB** | 876.3 ± 12.0 MiB / 587.6 ± 10.4 MiB |
| **`baseline62`** (all 62 stock `BASELINE_RULES`) | 62 | **4.217 ± 0.829 s** `[2.972..5.230]` | **3.271 ± 0.391 s** `[2.695..3.728]` | 18.89 s / 7.51 s | **894.2 MiB** / **604.9 MiB** | 886.5 ± 23.4 MiB / 597.3 ± 7.9 MiB |
| **`full167`** (52 stock + 115 custom J-OS/Sonar) | 167 | **3.774 ± 0.511 s** `[3.283..4.530]` | **3.453 ± 0.260 s** `[2.995..3.607]` | 24.07 s / 9.27 s | **931.8 MiB** / **609.6 MiB** | 921.9 ± 20.1 MiB / 610.7 ± 6.3 MiB |
| **Delta: `full167 − jos-stock52` (unconfounded 115-rule cost)** | +115 | **+0.426 s** (+11.3% of full) | **−0.011 s** (−0.3%, noise) | **+5.75 s / +0.76 s** | **+49.7 MiB / +5.0 MiB** | **+45.6 MiB / +23.1 MiB** |
| **Delta: `full167 − baseline62`** | +105 | **−0.443 s** (−11.8%) | **+0.182 s** (+5.3%) | **+5.17 s / +1.76 s** | **+37.6 MiB / +4.7 MiB** | **+35.4 MiB / +13.4 MiB** |

**Key takeaway:** In Rust on 4-core CI, all **115 custom J-OS + Sonar rules** add **<0.2 s wall time**, **+0.76 CPU-s (+8.2% of total CPU)**, and **+5.0 MiB peak RSS (+0.8%)** over the TypeScript program build and stock rules — keeping the entire 167-rule `apps/web` lint at **~3.3–3.5 s and ~0.60 GiB RAM** (down from **13.8 s and 3.32 GiB RAM** in Go).

---

## 3. Full 118/118 Go vs Rust Parity Verification

All parity runs executed both binaries with `headless -fix -fix-suggestions` and compared the exact normalized diagnostic multiset on every field:
`(file_path, rule, range.{pos,end}, message.{id,description}, labeled_ranges, fixes, suggestions)`.

### Summary Table
| Sweep | Files | Active Rules | Go Raw Diags | Rust Raw Diags | Custom Rule Diffs | Stock Rule Diffs |
|---|---:|---:|---:|---:|---:|---:|
| **`apps/web` official config** | 1,405 | 167 (52 stock + 115 custom) | 178 | 178 | **0 / 101** | **0 / 77** |
| **Full monorepo official config** | 2,057 | 169 (52 stock + 117 custom) | 231 | 230 | **0 / 142** | **1 / 89*** |
| **Full monorepo + `no-promise-reject` (all 118/118 custom active)** | 2,057 | 170 (52 stock + 118 custom) | 319 | 318 | **0 / 230** | **1 / 89*** |

### Per-Rule Raw Diagnostic Counts (Full Monorepo Official Config + `no-promise-reject` Sweep, 2,057 Files)
| Rule | Category | Go (`jos-v7.0.2009-6`) | Rust (`tsrs-lint`) | Exact Tuple Match |
|---|---|---:|---:|---|
| `gated-endpoints` | J-OS | 2 | 2 | 100% (0 diffs) |
| `no-clear-text-protocols` | Sonar | 3 | 3 | 100% (0 diffs) |
| `no-collect-in-mutation` | J-OS | 6 | 6 | 100% (0 diffs) |
| `no-deprecated` | Stock | 74 | 74 | 100% (0 diffs) |
| `no-domain-decisions` | J-OS | 13 | 13 | 100% (0 diffs) |
| `no-generated-empty-object-type` | Stock | 1 | 0 | **1 diff (upstream TS 7.1 FP fix — see below)** |
| `no-hardcoded-ip` | Sonar | 8 | 8 | 100% (0 diffs) |
| `no-implied-eval` | Stock | 1 | 1 | 100% (0 diffs) |
| `no-os-command-from-path` | Sonar | 10 | 10 | 100% (0 diffs) |
| `no-promise-reject` *(118th custom rule sweep)* | J-OS | 88 | 88 | 100% (0 diffs) |
| `no-throw` | J-OS | 9 | 9 | 100% (0 diffs) |
| `no-trivial-assertions` | Sonar | 1 | 1 | 100% (0 diffs) |
| `no-try` | J-OS | 4 | 4 | 100% (0 diffs) |
| `no-unnecessary-condition` | Stock | 6 | 6 | 100% (0 diffs) |
| `no-unnecessary-type-assertion` | Stock | 1 | 1 | 100% (0 diffs) |
| `no-unnecessary-type-parameters` | Stock | 2 | 2 | 100% (0 diffs) |
| `no-unsafe-assignment` | Stock | 1 | 1 | 100% (0 diffs) |
| `prefer-nullish-coalescing` | Stock | 4 | 4 | 100% (0 diffs) |
| `prefer-promise-reject-errors` | Stock | 1 | 1 | 100% (0 diffs) |
| `regex-complexity` | Sonar | 2 | 2 | 100% (0 diffs) |
| `solid-reactivity` | J-OS | 71 | 71 | 100% (0 diffs) |
| `super-linear-regex` | Sonar | 4 | 4 | 100% (0 diffs) |
| `unbound-method` | Stock | 2 | 2 | 100% (0 diffs) |
| `unicorn-consistent-boolean-name` | J-OS | 3 | 3 | 100% (0 diffs) |
| `unicorn-name-replacements` | J-OS | 2 | 2 | 100% (0 diffs) |
| *All other 145 active rules* | Stock / J-OS / Sonar | 0 | 0 | 100% (0 diffs) |

### Root Cause of the Single Stock-Rule Diff (`no-generated-empty-object-type`)
- **Location:** `packages/design-system/src/utils/partStyling.ts:14` (`range: {pos: 677, end: 694}`):
  ```ts
  type PartClasses<Part extends string> = {
      [Name in Part as PartClassKey<Name>]?: string;
  };
  export type WithPartClasses<Part extends string> = {
      // tsgolint-disable-next-line no-generated-empty-object-type -- generic: `{}` only while `Part` is unresolved; every use names its parts
      classOverride?: PartClasses<Part> | undefined;
  };
  ```
- **Cause:** Upstream `oxc-project/tsrs@v7.1.0-rc.4` (`crates/tsrs_lint/src/rules/no_generated_empty_object_type.rs:21-23`, unmodified by this port) explicitly added `&& !checker.is_generic_mapped_type(t)` to stop false-positive reports on uninstantiated generic mapped types. The older pinned Go binary (`jos-v7.0.2009-6`, based on TS 7.0) lacked this fix and falsely flagged `PartClasses<Part>`, forcing `J-OS-showcase` to suppress it with a `tsgolint-disable-next-line` comment. When switching `J-OS-showcase` to `tsrs-lint`, removing that single now-unnecessary disable comment restores `0` findings (`exit 0`).

---

## 4. Build, Clippy, Tests & Upstream Diff Footprint

### Verification Results
- **Clippy:** `cargo clippy -j 8 -p tsrs_lint --all-targets -- -D warnings` → **0 warnings / 0 errors** (under workspace `pedantic`, `nursery`, `perf`, `disallowed_types`, `iter_over_hash_type`, `allow_attributes` deny policy).
- **Test Suite:** `cargo test -p tsrs_lint -j 8` → **367 passed, 0 failed, 0 ignored**:
  - `tests/integration/main.rs`: **145 / 145 passed** (including `baselines::all_imported_rule_baselines_match` across all 62 upstream rules)
  - `tests/jos_rules/main.rs`: **56 / 56 passed**
  - `tests/sonar_rules/main.rs`: **166 / 166 passed**
- **Release Binary:** `cargo build --release -j 8 -p tsrs_lint --bin tsrs-lint` → `target/release/tsrs-lint` (**21.1 MiB** stripped vs **27.0 MiB** Go binary).

### Hot-Path Optimizations Applied During Finalization
Profiling with `tsrs-lint headless --debug timings` on `apps/web` revealed three redundant `type_to_string_exported` / `type_to_type_node` hot paths on large Convex/Solid object types:
1. `jos_rules/unicorn_consistent_boolean_name/{type_info.rs,is_boolean.rs}`: guarded `type_to_string_exported` behind `TypeFlags::BooleanLike` (saving ~4 CPU-s on non-boolean object types).
2. `sonar_rules/function_return_type.rs`: early-returned when `return_statements.len() <= 1` and guarded `type_to_type_node`/`is_typed_array` behind `TypeFlags::Object` (`1.91 s` → `<0.25 s` CPU-s).
3. `sonar_rules/no_ignored_return.rs`: guarded `type_to_string_exported` behind `TypeFlags::NumberLike | TypeFlags::StringLike` (`0.96 s` → `<0.25 s` CPU-s).

### Upstream Diff Footprint (`git diff --diff-filter=M --stat 6406908..HEAD`)
Only **3 existing upstream files** were modified across the entire `oxc-project/tsrs` repository:
```text
 crates/tsrs_lint/src/cli.rs      | 15 +++++++++++----
 crates/tsrs_lint/src/lib.rs      |  3 +++
 crates/tsrs_lint/src/registry.rs |  9 +++++++++
 3 files changed, 23 insertions(+), 4 deletions(-)
```
All 118 custom rules, 15 shared helper modules, headless Go-flag compatibility (`headless.rs`), and integration tests live in isolated new files (`crates/tsrs_lint/src/{headless.rs,jos_rules/**,sonar_rules/**}` and `crates/tsrs_lint/tests/{jos_rules/**,sonar_rules/**,fixtures/**}` — 110,185 Rust LOC across custom rules and tests, zero edits to any upstream stock rule or compiler crate).
