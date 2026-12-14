# J-Floor/tsgolint -> Rust `tsrs_lint` Port Manifest

Source reference: `J-Floor/tsgolint` (`jos` branch @ `795e0b03befeb6f1be5a2d9227e1c3bf114b366d`), read-only at `/home/devs/work/bench-tsrs-jos/repos/jos-tsgolint`.
Target crate: `oxc-project/tsrs` (`v7.1.0-rc.4`), `crates/tsrs_lint` (branch `jos`).

## Executive Totals

- **Stock upstream rules (already in `tsrs_lint` `BASELINE_RULES`):** 62
- **Custom J-OS rules (`jos_rules.go` -> `src/jos_rules/`):** 32 / 32 DONE (10 TypeChecker, 22 AST-only, 23,621 Go LOC -> 30,644 Rust src LOC + 9,957 test LOC)
- **Custom Sonar rules (`sonar_rules.go` -> `src/sonar_rules/`):** 86 / 86 DONE (20 TypeChecker, 66 AST-only, 23,798 Go LOC -> 47,894 Rust src LOC + 21,690 test LOC)
- **Total custom rules ported:** **118 / 118 (100% DONE)** (30 TypeChecker, 88 AST-only, 180 / 180 total registered rules matching `J-Floor/tsgolint` 1:1)
- **Stage 1 (`41e7672`):** 3 rules (`must-use-result`, `no-throw`, `no-try`) + headless compat + manifest
- **Wave 1 Batch 1 (`e065a65`):** 15 J-OS Core, Syntax, Boundaries & Compat rules + 3 shared helpers (`estree_shape`, `boundaries_shared`, `thin_view_scope`)
- **Wave 1 Batch 2 (`9657cb0`):** 14 J-OS Solid & Unicorn rules + 2 shared helpers (`solid_shared`, `unicorn_shared`)
- **Wave 1 Batch 3 (`f6fe71f`):** 22 Sonar Core/Typed Rules A + 17-module Sonar core shared foundation (`sonar_rules/shared/`)
- **Wave 2 Batch 4 (`e6ecd6d`):** 15 Sonar Regex & SCSLRE rules + 2 shared helpers (`sonar_rules/shared/{regex,scslre}`)
- **Wave 2 Batch 5 (`fb910ca`):** 25 Sonar Security, Secrets, AWS & JSX Accessibility rules + 3 shared helpers (`sonar_rules/shared/{secrets,aws,jsx}`)
- **Wave 2 Batch 6 (`3b1e8e1`):** 24 Sonar Testing, Equivalence & Core Rules B + 4 shared helpers (`sonar_rules/shared/{testing,testinglibrary,equivalence,calltodeclaration}`)
- **Verification & Benchmarks:** `cargo clippy -p tsrs_lint --all-targets -- -D warnings` (0 warnings), `cargo test -p tsrs_lint` (367/367 passed: 145 integration + 56 `jos_rules` + 166 `sonar_rules`), full 118/118 live Go vs Rust parity proof + Hyperfine/RSS benchmarks in `BENCHMARK_FINAL.md`

## Shared Helper Packages & Ownership

Each shared helper module is owned by **exactly one batch** so parallel subagents never conflict on shared helper files.

| Helper | Go Path | Non-test Go Files | Go LOC | Owning Batch |
|---|---|---:|---:|---|
| `boundaries_shared` | `internal/rules/boundaries_shared` | 5 | 1,062 | Batch 1 |
| `estree_shape` | `internal/rules/estree_shape` | 1 | 73 | Batch 1 |
| `thin_view_scope` | `internal/rules/thin_view_scope` | 1 | 92 | Batch 1 |
| `solid_shared` | `internal/rules/solid_shared` | 3 | 564 | Batch 2 |
| `unicorn_shared` | `internal/rules/unicorn_shared` | 8 | 881 | Batch 2 |
| `sonar (core root)` | `internal/sonar` | 17 | 4,733 | Batch 3 |
| `sonar/regex` | `internal/sonar/regex` | 14 | 5,419 | Batch 4 |
| `sonar/scslre` | `internal/sonar/scslre` | 12 | 9,348 | Batch 4 |
| `sonar/secrets` | `internal/sonar/secrets` | 3 | 497 | Batch 5 |
| `sonar/aws` | `internal/sonar/aws` | 2 | 735 | Batch 5 |
| `sonar/jsx` | `internal/sonar/jsx` | 7 | 3,289 | Batch 5 |
| `sonar/testing` | `internal/sonar/testing` | 22 | 4,009 | Batch 6 |
| `sonar/testinglibrary` | `internal/sonar/testinglibrary` | 1 | 141 | Batch 6 |
| `sonar/equivalence` | `internal/sonar/equivalence` | 2 | 574 | Batch 6 |
| `sonar/calltodeclaration` | `internal/sonar/calltodeclaration` | 1 | 293 | Batch 6 |

## Parallel Batch Plan (118 / 118 Rules — ALL DONE)

| Batch | Status / Commit | Rules | TypeChecker | AST-only | Rule Go LOC | Owned Shared Helpers |
|---|---|---:|---:|---:|---:|---|
| **Stage 1: Foundation & Vertical Slice** | DONE (`41e7672`) | 3 | 1 | 2 | 879 | `headless.rs` compat |
| **Batch 1: J-OS Core, Syntax, Boundaries & Compat** | DONE (`e065a65`) | 15 | 1 | 14 | 9,023 | `jos_rules/shared/{estree_shape,boundaries_shared,thin_view_scope}` |
| **Batch 2: J-OS Solid & Unicorn** | DONE (`9657cb0`) | 14 | 8 | 6 | 13,719 | `jos_rules/shared/{solid_shared,unicorn_shared}` |
| **Batch 3: Sonar Core Shared Foundation + Core/Typed Rules A** | DONE (`f6fe71f`) | 22 | 12 | 10 | 5,900 | `sonar_rules/shared/{ast,ancestor,scope,module,type,location,numbers,collection,dependencies,reaching_definitions,type_origin}` |
| **Batch 4: Sonar Regex & SCSLRE** | DONE (`e6ecd6d`) | 15 | 1 | 14 | 2,265 | `sonar_rules/shared/{regex,scslre}` |
| **Batch 5: Sonar Security, Secrets, AWS & JSX Accessibility** | DONE (`fb910ca`) | 25 | 3 | 22 | 8,088 | `sonar_rules/shared/{secrets,aws,jsx}` |
| **Batch 6: Sonar Testing, Equivalence & Core Rules B** | DONE (`3b1e8e1`) | 24 | 4 | 20 | 7,545 | `sonar_rules/shared/{testing,testinglibrary,equivalence,calltodeclaration}` |
| **Total** | **118 / 118 DONE** | **118** | **30** | **88** | **47,419** | **15 shared helper packages** |

### Parallelization & Merge-Hygiene Rules for Worker Subagents

1. **Zero edits to upstream stock rules** (`crates/tsrs_lint/src/rules/*`, `engine.rs`, `payload.rs`, `protocol.rs`).
2. **J-OS rules** live under `crates/tsrs_lint/src/jos_rules/<rule_name>.rs`, registered in `crates/tsrs_lint/src/jos_rules/mod.rs`.
3. **Sonar rules** live under `crates/tsrs_lint/src/sonar_rules/<rule_name>.rs`, registered in `crates/tsrs_lint/src/sonar_rules/mod.rs`.
4. **Tests** live under `crates/tsrs_lint/tests/jos_rules/<rule_name>.rs` and `crates/tsrs_lint/tests/sonar_rules/<rule_name>.rs` using the in-process `RuleTester` in `crates/tsrs_lint/tests/jos_rules/helpers.rs` (note: `[lib] test = false` in upstream `Cargo.toml`, so tests go in `tests/` integration targets to keep `Cargo.toml` unmodified).
5. **Wave 1** (Batches 1, 2, 3) runs fully in parallel. Once Batch 3 merges `sonar_rules/shared/` core, **Wave 2** (Batches 4, 5, 6) runs fully in parallel.
6. **Workspace Clippy constraints (`Cargo.toml` denies `pedantic`, `nursery`, `perf`, `disallowed_types`, `iter_over_hash_type`, `allow_attributes`):**
   - Always use `rustc_hash::{FxHashMap, FxHashSet}` (never `std::collections::HashMap`/`HashSet`).
   - Use `BTreeMap`/`BTreeSet` or `Vec` whenever you need to iterate over map/set entries (`iter_over_hash_type = "deny"`).
   - Never use bare `#[allow(...)]`; use `#[expect(lint, reason = "...")]` if an exemption is genuinely needed.
   - Run `heavy-run -- bash -c 'export PATH="$HOME/.cargo/bin:$PATH"; cargo clippy -j 8 -p tsrs_lint --all-targets'` before committing.

## Stage 1 — Completed Vertical Slice (3 Rules)

| Rule Name | Family | Go Dir | Go LOC | Tests | Checker | Options Struct(s) | Shared Helpers |
|---|---|---|---:|---|---|---|---|
| `must-use-result` | J-OS | `internal/rules/must_use_result` | 839 | 22V+22I (1 fn) | TypeChecker | `MustUseResultOptions(consumers,resolverFile)` | none |
| `no-throw` | J-OS | `internal/rules/no_throw` | 20 | 100 corpus (1 fn) | AST-only | none | none |
| `no-try` | J-OS | `internal/rules/no_try` | 20 | 100 corpus (1 fn) | AST-only | none | none |

## Batch 1: J-OS Core, Syntax, Boundaries & Compat — COMPLETED

- **Execution wave:** Wave 1 (parallel) — **Completed** (100% 1:1 Go vs Rust parity verified on `J-OS-showcase`: 34/34 real-config diagnostics and 4,091/4,091 stress-config diagnostics across 2,057 files)
- **Owned shared helpers:** `jos_rules/shared/{estree_shape,boundaries_shared,thin_view_scope}`
- **Rule count:** 15

| Rule Name | Family | Go Dir | Go LOC | Tests | Checker | Options Struct(s) | Shared Helpers |
|---|---|---|---:|---|---|---|---|
| `ambient-in-dts` | J-OS | `internal/rules/ambient_in_dts` | 31 | 1V+1I (1 fn) | AST-only | none | none |
| `boundaries-dependencies` | J-OS | `internal/rules/boundaries_dependencies` | 202 | 3V+8I (2 fn) | AST-only | `raw/custom` | `boundaries_shared` |
| `boundaries-no-unknown-files` | J-OS | `internal/rules/boundaries_no_unknown_files` | 35 | 1V+1I (1 fn) | AST-only | `raw/custom` | `boundaries_shared` |
| `compat` | J-OS | `internal/rules/compat` | 7,029 | 3V+5I (1 fn) | AST-only | `CompatOptions()` | none |
| `disable-enable-pair` | J-OS | `internal/rules/disable_enable_pair` | 239 | 2V+2I (2 fn) | AST-only | `Options(allowWholeFile)` | none |
| `gated-endpoints` | J-OS | `internal/rules/gated_endpoints` | 149 | 5V+3I (1 fn) | AST-only | `GatedEndpointsOptions(root,backendFiles,allowedBuilders,ignoreCallees)` | `thin_view_scope` |
| `no-backend-id-access` | J-OS | `internal/rules/no_backend_id_access` | 27 | 100 corpus (1 fn) | AST-only | none | `estree_shape` |
| `no-cast-to-object` | J-OS | `internal/rules/no_cast_to_object` | 27 | 100 corpus (1 fn) | AST-only | none | none |
| `no-client-transactions` | J-OS | `internal/rules/no_client_transactions` | 176 | 5V+3I (2 fn) | AST-only | `NoClientTransactionsOptions(root,viewFiles,mutationCallees)` | `thin_view_scope` |
| `no-collect-in-mutation` | J-OS | `internal/rules/no_collect_in_mutation` | 314 | 1V+1I (4 fn) | AST-only | `NoCollectInMutationOptions(permissionBuilder,kindBuilders,chainMethods)` | none |
| `no-data-morph-attribute` | J-OS | `internal/rules/no_data_morph_attribute` | 27 | 100 corpus (1 fn) | AST-only | none | none |
| `no-domain-decisions` | J-OS | `internal/rules/no_domain_decisions` | 373 | 3V+3I (1 fn) | TypeChecker | `NoDomainDecisionsOptions(root,viewFiles,domainSources)` | `thin_view_scope` |
| `no-inline-style` | J-OS | `internal/rules/no_inline_style` | 192 | 100 corpus (1 fn) | AST-only | none | `estree_shape` |
| `no-promise-reject` | J-OS | `internal/rules/no_promise_reject` | 28 | 100 corpus (1 fn) | AST-only | none | `estree_shape` |
| `require-disable-reason` | J-OS | `internal/rules/require_disable_reason` | 174 | 1V+1I (1 fn) | AST-only | none | none |

## Batch 2: J-OS Solid & Unicorn — COMPLETED (`9657cb0`)

- **Execution wave:** Wave 1 (parallel) — **Completed** (100% 1:1 Go vs Rust parity verified on `J-OS-showcase`: 71/71 `solid-reactivity`, 3/3 `unicorn-consistent-boolean-name`, and 2/2 `unicorn-name-replacements` across all 2,057 monorepo files, plus all Go unit/fix/suggestion test suites)
- **Owned shared helpers:** `jos_rules/shared/{solid_shared,unicorn_shared}`
- **Rule count:** 14

| Rule Name | Family | Go Dir | Go LOC | Tests | Checker | Options Struct(s) | Shared Helpers |
|---|---|---|---:|---|---|---|---|
| `solid-components-return-once` | J-OS | `internal/rules/solid_components_return_once` | 253 | 3V+3I (1 fn) | AST-only | none | `solid_shared` |
| `solid-no-destructure` | J-OS | `internal/rules/solid_no_destructure` | 585 | 3V+5I (1 fn) | TypeChecker | `SolidNoDestructureOptions(solidVersion)` | `solid_shared` |
| `solid-no-innerhtml` | J-OS | `internal/rules/solid_no_innerhtml` | 171 | 3V+3I (1 fn) | AST-only | `SolidNoInnerhtmlOptions(allowStatic)` | `solid_shared` |
| `solid-prefer-for` | J-OS | `internal/rules/solid_prefer_for` | 158 | 3V+3I (1 fn) | AST-only | `SolidPreferForOptions(solidVersion)` | `solid_shared` |
| `solid-prefer-show` | J-OS | `internal/rules/solid_prefer_show` | 113 | 3V+3I (1 fn) | AST-only | none | `solid_shared` |
| `solid-reactivity` | J-OS | `internal/rules/solid_reactivity` | 2,434 | 2V+2I (2 fn) | TypeChecker | `SolidReactivityOptions(customReactiveFunctions,solidVersion,moduleSources)` | `solid_shared` |
| `solid-validate-jsx-nesting` | J-OS | `internal/rules/solid_validate_jsx_nesting` | 515 | 3V+3I (1 fn) | AST-only | none | none |
| `unicorn-consistent-boolean-name` | J-OS | `internal/rules/unicorn_consistent_boolean_name` | 6,575 | 5V+5I (5 fn) | TypeChecker | `jsTypeOptions()`, `Options()`, `rawOptions(checkVariables,checkArguments,checkFunctions,checkMethods,checkFields,prefixes,ignore)` | `unicorn_shared` |
| `unicorn-name-replacements` | J-OS | `internal/rules/unicorn_name_replacements` | 1,179 | 2V+2I (2 fn) | TypeChecker | `UnicornNameReplacementsOptions(checkProperties,checkVariables,checkDefaultAndNamespaceImports,checkShorthandImports,checkShorthandProperties,checkFilenames,extendDefaultReplacements,replacements,extendDefaultAllowList,allowList,ignore)`, `preparedOptions()` | `unicorn_shared` |
| `unicorn-no-break-in-nested-loop` | J-OS | `internal/rules/unicorn_no_break_in_nested_loop` | 110 | 1V+1I (1 fn) | AST-only | `UnicornNoBreakInNestedLoopOptions(checkContinue)` | `unicorn_shared` |
| `unicorn-no-declarations-before-early-exit` | J-OS | `internal/rules/unicorn_no_declarations_before_early_exit` | 592 | 2V+2I (2 fn) | TypeChecker | none | `unicorn_shared` |
| `unicorn-no-unreadable-for-of-expression` | J-OS | `internal/rules/unicorn_no_unreadable_for_of_expression` | 154 | 1V+1I (1 fn) | TypeChecker | none | `unicorn_shared` |
| `unicorn-prefer-combined-guards` | J-OS | `internal/rules/unicorn_prefer_combined_guards` | 345 | 1V+1I (1 fn) | TypeChecker | `UnicornPreferCombinedGuardsOptions(checkCompoundConditions,checkMultiStatementBodies)` | `unicorn_shared` |
| `unicorn-prefer-early-return` | J-OS | `internal/rules/unicorn_prefer_early_return` | 535 | 1V+1I (1 fn) | TypeChecker | `UnicornPreferEarlyReturnOptions(maximumStatements,checkShortBodies)` | `unicorn_shared` |

## Batch 3: Sonar Core Shared Foundation + Core/Typed Rules A — COMPLETED

- **Execution wave:** Wave 1 (parallel; unlocks Wave 2 sonar core helpers) — **Completed** (100% 1:1 Go vs Rust parity verified on `J-OS-showcase`: 0/0 real-config diagnostics across 2,057 files, 13/13 strict `class-name` stress diagnostics across 2,057 files, and 54/54 synthetic 22-rule adversarial corpus diagnostics including exact ranges, labeled ranges, fixes, and suggestions)
- **Owned shared helpers:** `sonar_rules/shared/{ast,ancestor,scope,scope_builder,cache,estree,module,module_ts,type_helpers,location,numbers,offsets,collection,dependencies,parser_services,reaching_definitions,type_origin}`
- **Rule count:** 22

| Rule Name | Family | Go Dir | Go LOC | Tests | Checker | Options Struct(s) | Shared Helpers |
|---|---|---|---:|---|---|---|---|
| `arguments-order` (S2234) | Sonar | `internal/rules/arguments_order` | 842 | 5V+5I (2 fn) | TypeChecker | none | `sonar` |
| `array-callback-without-return` (S3796) | Sonar | `internal/rules/array_callback_without_return` | 135 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `class-name` (S101) | Sonar | `internal/rules/class_name` | 110 | 1V+1I (1 fn) | AST-only | `ClassNameOptions(format)` | none |
| `function-return-type` (S3800) | Sonar | `internal/rules/function_return_type` | 298 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `index-of-compare-to-positive-number` (S2692) | Sonar | `internal/rules/index_of_compare_to_positive_number` | 79 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `jsx-no-leaked-render` (S6439) | Sonar | `internal/rules/jsx_no_leaked_render` | 164 | 2V+2I (2 fn) | TypeChecker | none | `sonar` |
| `no-async-constructor` (S7059) | Sonar | `internal/rules/no_async_constructor` | 214 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `no-collection-size-mischeck` (S3981) | Sonar | `internal/rules/no_collection_size_mischeck` | 130 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `no-empty-collection` (S4158) | Sonar | `internal/rules/no_empty_collection` | 284 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `no-ignored-return` (S2201) | Sonar | `internal/rules/no_ignored_return` | 391 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `no-in-misuse` (S4619) | Sonar | `internal/rules/no_in_misuse` | 98 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `no-invariant-returns` (S3516) | Sonar | `internal/rules/no_invariant_returns` | 970 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `no-inverted-boolean-check` (S1940) | Sonar | `internal/rules/no_inverted_boolean_check` | 119 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `no-redundant-optional` (S4782) | Sonar | `internal/rules/no_redundant_optional` | 410 | 2V+2I (2 fn) | TypeChecker | none | `sonar` |
| `no-selector-parameter` (S2301) | Sonar | `internal/rules/no_selector_parameter` | 383 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `no-unused-collection` (S4030) | Sonar | `internal/rules/no_unused_collection` | 218 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `prefer-single-boolean-return` (S1126) | Sonar | `internal/rules/prefer_single_boolean_return` | 311 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `prefer-while` (S1264) | Sonar | `internal/rules/prefer_while` | 98 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `public-static-readonly` (S1444) | Sonar | `internal/rules/public_static_readonly` | 105 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `reduce-initial-value` (S6959) | Sonar | `internal/rules/reduce_initial_value` | 61 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `updated-loop-counter` (S2310) | Sonar | `internal/rules/updated_loop_counter` | 314 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `use-type-alias` (S4323) | Sonar | `internal/rules/use_type_alias` | 166 | 1V+1I (1 fn) | AST-only | none | `sonar` |

## Batch 4: Sonar Regex & SCSLRE — COMPLETED

- **Execution wave:** Wave 2 (parallel after Batch 3 core) — **Completed** (100% 1:1 Go vs Rust parity verified on `J-OS-showcase`: 6/6 official-config diagnostics across 2,057 files, 119/119 strict `regex-complexity` `threshold: 2` stress diagnostics across 2,102 files, 71/71 synthetic 15-rule adversarial corpus diagnostics including exact ranges, labeled ranges, fixes, and suggestions, and 1,407/1,407 diagnostics across all 1,753 `scslre` oracle regexes)
- **Owned shared helpers:** `sonar_rules/shared/{regex,scslre}`
- **Rule count:** 15

| Rule Name | Family | Go Dir | Go LOC | Tests | Checker | Options Struct(s) | Shared Helpers |
|---|---|---|---:|---|---|---|---|
| `anchor-precedence` (S5850) | Sonar | `internal/rules/anchor_precedence` | 108 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/regex` |
| `concise-regex` (S6353) | Sonar | `internal/rules/concise_regex` | 182 | 1V+1I (1 fn) | AST-only | none | `sonar/regex` |
| `duplicates-in-character-class` (S5869) | Sonar | `internal/rules/duplicates_in_character_class` | 82 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/regex` |
| `empty-string-repetition` (S5842) | Sonar | `internal/rules/empty_string_repetition` | 81 | 1V+1I (1 fn) | AST-only | none | `sonar/regex` |
| `existing-groups` (S6328) | Sonar | `internal/rules/existing_groups` | 126 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/regex` |
| `no-empty-after-reluctant` (S6019) | Sonar | `internal/rules/no_empty_after_reluctant` | 89 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/regex` |
| `no-empty-alternatives` (S6323) | Sonar | `internal/rules/no_empty_alternatives` | 76 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/regex` |
| `no-empty-group` (S6331) | Sonar | `internal/rules/no_empty_group` | 57 | 1V+1I (1 fn) | AST-only | none | `sonar/regex` |
| `regex-complexity` (S5843) | Sonar | `internal/rules/regex_complexity` | 357 | 1V+1I (1 fn) | AST-only | `RegexComplexityOptions(threshold)` | `sonar`, `sonar/regex` |
| `single-char-in-character-classes` (S6397) | Sonar | `internal/rules/single_char_in_character_classes` | 64 | 1V+1I (1 fn) | AST-only | none | `sonar/regex` |
| `single-character-alternation` (S6035) | Sonar | `internal/rules/single_character_alternation` | 70 | 1V+1I (1 fn) | AST-only | none | `sonar/regex` |
| `slow-regex` (S5852) | Sonar | `internal/rules/slow_regex` | 59 | 1V+1I (1 fn) | AST-only | none | `sonar/regex`, `sonar/scslre` |
| `stateful-regex` (S6351) | Sonar | `internal/rules/stateful_regex` | 306 | 3V+3I (1 fn) | AST-only | none | `sonar`, `sonar/regex` |
| `super-linear-regex` (S8786) | Sonar | `internal/rules/super_linear_regex` | 65 | 1V+1I (1 fn) | AST-only | none | `sonar/regex`, `sonar/scslre` |
| `unused-named-groups` (S5860) | Sonar | `internal/rules/unused_named_groups` | 543 | 1V+1I (1 fn) | TypeChecker | none | `sonar`, `sonar/regex` |

## Batch 5: Sonar Security, Secrets, AWS & JSX Accessibility — COMPLETED

- **Execution wave:** Wave 2 (parallel after Batch 3 core) — **Completed** (100% 1:1 Go vs Rust parity verified on `J-OS-showcase`: 21/21 official-config diagnostics across 2,057 files, 21/21 all-25-rules stress sweep diagnostics across 2,057 files, and 50/50 synthetic 25-rule adversarial corpus diagnostics + 7/7 secondary-location/AWS/non-excluded-URL diagnostics including exact ranges, labeled ranges, fixes, and suggestions)
- **Owned shared helpers:** `sonar_rules/shared/{secrets,aws,jsx}`
- **Rule count:** 25

| Rule Name | Family | Go Dir | Go LOC | Tests | Checker | Options Struct(s) | Shared Helpers |
|---|---|---|---:|---|---|---|---|
| `disabled-resource-integrity` (S5725) | Sonar | `internal/rules/disabled_resource_integrity` | 241 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `encryption-secure-mode` (S5542) | Sonar | `internal/rules/encryption_secure_mode` | 150 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `file-permissions` (S2612) | Sonar | `internal/rules/file_permissions` | 280 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `hardcoded-secret-signatures` (S6437) | Sonar | `internal/rules/hardcoded_secret_signatures` | 221 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/secrets` |
| `hashing` (S4790) | Sonar | `internal/rules/hashing` | 433 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `link-with-target-blank` (S5148) | Sonar | `internal/rules/link_with_target_blank` | 125 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `links-identical-texts-different-targets` (S1101) | Sonar | `internal/rules/links_identical_texts_different_targets` | 1,683 | 1V+1I (2 fn) | AST-only | none | `sonar`, `sonar/jsx` |
| `no-clear-text-protocols` (S5332) | Sonar | `internal/rules/no_clear_text_protocols` | 790 | 4V+4I (7 fn) | AST-only | none | `sonar`, `sonar/aws` |
| `no-hardcoded-ip` (S1313) | Sonar | `internal/rules/no_hardcoded_ip` | 221 | 1V+1I (1 fn) | AST-only | none | none |
| `no-hardcoded-passwords` (S2068) | Sonar | `internal/rules/no_hardcoded_passwords` | 439 | 3V+3I (2 fn) | AST-only | `NoHardcodedPasswordsOptions(passwordWords)` | `sonar`, `sonar/jsx`, `sonar/secrets` |
| `no-hardcoded-secrets` (S6418) | Sonar | `internal/rules/no_hardcoded_secrets` | 469 | 1V+1I (3 fn) | AST-only | `NoHardcodedSecretsOptions(secretWords,randomnessSensibility)` | `sonar`, `sonar/secrets` |
| `no-os-command-from-path` (S4036) | Sonar | `internal/rules/no_os_command_from_path` | 106 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `no-table-as-layout` (S5257) | Sonar | `internal/rules/no_table_as_layout` | 48 | 1V+1I (1 fn) | AST-only | none | `sonar/jsx` |
| `no-weak-cipher` (S5547) | Sonar | `internal/rules/no_weak_cipher` | 100 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `no-weak-keys` (S4426) | Sonar | `internal/rules/no_weak_keys` | 165 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `post-message` (S2819) | Sonar | `internal/rules/post_message` | 586 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `pseudo-random` (S2245) | Sonar | `internal/rules/pseudo_random` | 676 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `publicly-writable-directories` (S5443) | Sonar | `internal/rules/publicly_writable_directories` | 161 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `review-blockchain-mnemonic` (S7639) | Sonar | `internal/rules/review_blockchain_mnemonic` | 123 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `sql-queries` (S2077) | Sonar | `internal/rules/sql_queries` | 193 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `table-header` (S5256) | Sonar | `internal/rules/table_header` | 116 | 1V+1I (1 fn) | AST-only | none | `sonar/jsx` |
| `table-header-reference` (S5260) | Sonar | `internal/rules/table_header_reference` | 165 | 1V+1I (1 fn) | AST-only | none | `sonar/jsx` |
| `unverified-certificate` (S4830) | Sonar | `internal/rules/unverified_certificate` | 93 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `unverified-hostname` (S5527) | Sonar | `internal/rules/unverified_hostname` | 164 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `weak-ssl` (S4423) | Sonar | `internal/rules/weak_ssl` | 340 | 3V+3I (1 fn) | AST-only | none | `sonar`, `sonar/aws` |

## Batch 6: Sonar Testing, Equivalence & Core Rules B — COMPLETED (`3b1e8e1`)

- **Execution wave:** Wave 2 (parallel after Batch 3 core) — **Completed** (100% 1:1 Go vs Rust parity verified on `J-OS-showcase` across all 2,057 monorepo files, plus all Go unit/fix/suggestion/secondary-location test suites)
- **Owned shared helpers:** `sonar_rules/shared/{testing,testinglibrary,equivalence,calltodeclaration}`
- **Rule count:** 24

| Rule Name | Family | Go Dir | Go LOC | Tests | Checker | Options Struct(s) | Shared Helpers |
|---|---|---|---:|---|---|---|---|
| `explicit-test-skip` (S8968) | Sonar | `internal/rules/explicit_test_skip` | 390 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/testing` |
| `max-switch-cases` (S1479) | Sonar | `internal/rules/max_switch_cases` | 117 | 1V+1I (1 fn) | AST-only | `MaxSwitchCasesOptions(maximum)` | `sonar` |
| `no-all-duplicated-branches` (S3923) | Sonar | `internal/rules/no_all_duplicated_branches` | 105 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/equivalence` |
| `no-duplicate-parameterized-test-case` (S9078) | Sonar | `internal/rules/no_duplicate_parameterized_test_case` | 452 | 1V+1I (2 fn) | AST-only | none | `sonar`, `sonar/equivalence`, `sonar/testing` |
| `no-duplicated-branches` (S1871) | Sonar | `internal/rules/no_duplicated_branches` | 197 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/equivalence` |
| `no-element-overwrite` (S4143) | Sonar | `internal/rules/no_element_overwrite` | 232 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/equivalence` |
| `no-empty-parameterized-test-dataset` (S8998) | Sonar | `internal/rules/no_empty_parameterized_test_dataset` | 162 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/testing` |
| `no-equals-in-for-termination` (S888) | Sonar | `internal/rules/no_equals_in_for_termination` | 309 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `no-floating-point-equality` (S1244) | Sonar | `internal/rules/no_floating_point_equality` | 368 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/equivalence`, `sonar/testing` |
| `no-identical-functions` (S4144) | Sonar | `internal/rules/no_identical_functions` | 255 | 1V+1I (1 fn) | AST-only | `NoIdenticalFunctionsOptions(minLines)` | `sonar`, `sonar/equivalence` |
| `no-incompatible-assertion-types` (S5845) | Sonar | `internal/rules/no_incompatible_assertion_types` | 388 | 2V+2I (2 fn) | TypeChecker | none | `sonar`, `sonar/testing` |
| `no-internal-api-use` (S6627) | Sonar | `internal/rules/no_internal_api_use` | 67 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `no-nested-functions` (S2004) | Sonar | `internal/rules/no_nested_functions` | 165 | 1V+1I (1 fn) | AST-only | `NoNestedFunctionsOptions(threshold)` | `sonar`, `sonar/testing` |
| `no-nested-template-literals` (S4624) | Sonar | `internal/rules/no_nested_template_literals` | 62 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `no-small-switch` (S1301) | Sonar | `internal/rules/no_small_switch` | 229 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `no-trivial-assertions` (S5914) | Sonar | `internal/rules/no_trivial_assertions` | 1,183 | 2V+2I (2 fn) | AST-only | none | `sonar`, `sonar/testing` |
| `parameterized-tests` (S5976) | Sonar | `internal/rules/parameterized_tests` | 647 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/equivalence`, `sonar/testing` |
| `prefer-promise-shorthand` (S4634) | Sonar | `internal/rules/prefer_promise_shorthand` | 168 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `prefer-type-guard` (S4322) | Sonar | `internal/rules/prefer_type_guard` | 243 | 1V+1I (1 fn) | AST-only | none | `sonar` |
| `redundant-type-aliases` (S6564) | Sonar | `internal/rules/redundant_type_aliases` | 95 | 1V+1I (1 fn) | TypeChecker | none | `sonar` |
| `synchronous-exception-assertions` (S9072) | Sonar | `internal/rules/synchronous_exception_assertions` | 576 | 1V+1I (1 fn) | TypeChecker | none | `sonar`, `sonar/testing` |
| `synchronous-suite-callback` (S8785) | Sonar | `internal/rules/synchronous_suite_callback` | 670 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/calltodeclaration`, `sonar/testing` |
| `testing-library-prefer-query-by-disappearance` (S9153) | Sonar | `internal/rules/testing_library_prefer_query_by_disappearance` | 194 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/testinglibrary` |
| `testing-library-query-assertion` (S9027) | Sonar | `internal/rules/testing_library_query_assertion` | 271 | 1V+1I (1 fn) | AST-only | none | `sonar`, `sonar/testinglibrary` |
