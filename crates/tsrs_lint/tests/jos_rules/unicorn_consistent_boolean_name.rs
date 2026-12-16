//! Port of `J-Floor/tsgolint`'s `unicorn_consistent_boolean_name` tests (main + regression).
//!
//! Script-mode cases are partitioned into identifier-disjoint batches so top-level
//! declarations never leak across files sharing a TypeScript `Program`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct ValidSpec {
    code: &'static str,
    file_name: &'static str,
    options: Option<&'static str>,
}

struct InvalidSpec {
    code: &'static str,
    file_name: &'static str,
    options: Option<&'static str>,
    errors: &'static [(&'static str, usize, usize)],
}

struct BatchSpec {
    valid: &'static [ValidSpec],
    invalid: &'static [InvalidSpec],
}

fn run_batches(batches: &[BatchSpec]) {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    for batch in batches {
        let valid: Vec<ValidCase> = batch
            .valid
            .iter()
            .map(|spec| {
                let mut case = ValidCase::new(spec.code, spec.file_name);
                if let Some(opts) = spec.options {
                    case = case.with_options(opts);
                }
                case
            })
            .collect();
        let invalid: Vec<InvalidCase> = batch
            .invalid
            .iter()
            .map(|spec| {
                let errors = spec
                    .errors
                    .iter()
                    .map(|&(id, line, col)| ExpectedError::at(id, line, col))
                    .collect();
                let mut case = InvalidCase::new(spec.code, spec.file_name, errors);
                if let Some(opts) = spec.options {
                    case = case.with_options(opts);
                }
                case
            })
            .collect();
        run_rule_tester(&fixture_dir, "unicorn-consistent-boolean-name", &valid, &invalid);
    }
}

const MAIN_BATCHES_0: &[BatchSpec] = &[
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Callback = (_: boolean, __?: boolean) => void;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param flag {string} Description. */ function check(flag = false) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
            },
            ValidSpec {
                code: "/** @returns {Promise<boolean> | undefined} */ function isReady() { return source; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {function(this): boolean} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ let isFoo;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {string} */ const value = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ let first, second;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec { code: "const doesPassCheck = true;", file_name: "file.ts", options: None },
            ValidSpec {
                code: "const does_pass_check = false;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const DOES_PASS_CHECK = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec { code: "const _doesPassCheck = true;", file_name: "file.ts", options: None },
            ValidSpec {
                code: "type Fn<A, B> = () => B; function f<A, B>(g: Fn<B, A>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function useReady() { return true; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"ignore\":[\"^useReady$\"]}",
                ),
            },
            ValidSpec { code: "const isCompleted = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const hasCompleted = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const canComplete = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const shouldComplete = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const wasCompleted = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const didComplete = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const willComplete = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const requiresLogin = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "function requireLogin() {}", file_name: "file.ts", options: None },
            ValidSpec { code: "const _isCompleted = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const __isCompleted = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const is_ready = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const is2FAEnabled = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const IS_COMPLETED = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const _IS_COMPLETED = true;", file_name: "file.ts", options: None },
            ValidSpec { code: "const completed = 1;", file_name: "file.ts", options: None },
            ValidSpec { code: "const island = 1;", file_name: "file.ts", options: None },
            ValidSpec {
                code: "function download(shouldShowProgress = false) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec { code: "function doWork() {}", file_name: "file.ts", options: None },
            ValidSpec {
                code: "const tracksReady = 1;",
                file_name: "file.ts",
                options: Some("{\"prefixes\":{\"tracks\":false}}"),
            },
            ValidSpec {
                code: "const hasName = \"Sindre\";",
                file_name: "file.ts",
                options: Some("{\"prefixes\":{\"has\":false}}"),
            },
            ValidSpec { code: "const areFilesValid = true;", file_name: "file.ts", options: None },
            ValidSpec {
                code: "const haveItemsLoaded = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec { code: "const wereLoaded = true;", file_name: "file.ts", options: None },
            ValidSpec {
                code: "const valueIsSet = true;",
                file_name: "file.ts",
                options: Some("{\"ignore\":[\"value\"]}"),
            },
            ValidSpec {
                code: "function useIsReady() { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function useIsMyFlag(): boolean;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function useIS_READY() { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function useCool() { return 1; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isInsideSale = async (salesRep: string | null) => {\n\tif (salesRep) {\n\t\treturn false;\n\t}\n\treturn true;\n};",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const options: {strict: boolean}; const {strict} = options;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const values: [boolean]; const [enabled] = values;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const o: {a: {b: boolean}}; const {a: {b}} = o;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Options {isX?: boolean} const test = ({isX}: Options = {}) => isX;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Task { isComplete: string; }",
                file_name: "file.ts",
                options: Some("{\"checkMethods\":\"never\",\"checkFields\":\"never\"}"),
            },
            ValidSpec {
                code: "function run(shouldCheck: () => boolean | PromiseLike<boolean>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let isFirst = isSecond; let isSecond = isFirst;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Box<T> = T; declare const isValue: Box;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid(): boolean | undefined { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function valid(): boolean | undefined { return undefined; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "export type ExampleFunction = (_: boolean) => void;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "import completed from \"completed\";",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @type {boolean} */ let foo;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 28)],
            },
            InvalidSpec {
                code: "const passCheck = true; console.log(passCheck);",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":true,\"did\":false,\"will\":false,\"requires\":false,\"is\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "declare function useMyFlag(): boolean;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 18)],
            },
            InvalidSpec {
                code: "function useREADY() { return true; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "function use2FA() { return true; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "function useIS_COOL() { return 1; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "declare function useIsCool(): number;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 18)],
            },
            InvalidSpec {
                code: "function isDownloaded(showProgress = false) { return showProgress; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 23)],
            },
            InvalidSpec {
                code: "const area = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const haven = false;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const wasRed = 2;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "function hasTitle() { return \"Unicorn\"; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "const _COMPLETED = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const doesntMatch = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const candy = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const willow = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const haste = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const didUpdate = true;",
                file_name: "file.ts",
                options: Some("{\"prefixes\":{\"did\":false}}"),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "let count = 1; const isBar = (count += 1);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 22)],
            },
            InvalidSpec {
                code: "const isOpenRef = 1;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "export const completed = true;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 14)],
            },
            InvalidSpec {
                code: "const completed = true; export {completed};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const completed = true; export {completed as isCompleted};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const completed = true; export default completed;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "export const completed = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 14)],
            },
            InvalidSpec {
                code: "const completed = true; export {completed};",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const completed = true; export {completed as isCompleted};",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "export function completed() { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 17)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Constructor = new (_: boolean) => object;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {string} text */ function run(text, pattern) { const ready = text.replace(pattern, \"\").includes(\"x\"); consume(ready); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {?PromiseLike<boolean>} */ function isReady() { return source; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean | undefined} */ let value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function doesPassCheck() { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Id<T> = T; type Fn<A, B> = () => B; function f<A, B>(g: Fn<Id<B>, Id<A>>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = maybeBoolean;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isCompleted() { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const hasCompleted = () => true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const canComplete = function () { return true; };",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function areFilesValid() { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const useIsReady = () => true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const useReady: (() => boolean) | undefined;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function useCool(): number;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const wasCompleted: true = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function download(shouldShowProgress: boolean) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const options: {strict: boolean}; const {strict: renamed} = options;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo(...items) { const enabled = items; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec { code: "const isFoo = bar!;", file_name: "file.ts", options: None },
            ValidSpec {
                code: "namespace ns { export interface Base {} } interface Loader extends ns.Base { (): boolean } declare const isValue: Loader;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid(): Promise<boolean> {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "type Callback = (_ready: boolean) => void;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 18)],
            },
            InvalidSpec {
                code: "/** @arg flag {Boolean} Description. */ function check(flag) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 56)],
            },
            InvalidSpec {
                code: "declare const useIsCool: {(): number};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 15)],
            },
            InvalidSpec {
                code: "const hasName = \"Sindre\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const requiresLogin = \"yes\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const tracksReady = 1;",
                file_name: "file.ts",
                options: Some("{\"prefixes\":{\"tracks\":true}}"),
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const island = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function hasTitle(): string | false {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "async function isLoad() { return Math.random() > 0.5 ? 'a' : undefined; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 16)],
            },
            InvalidSpec {
                code: "function valid(): boolean | undefined { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Callable { (_: boolean): void; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {PromiseLike<boolean> | null} */ const isReady = () => source;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {Object<string, boolean>} options */ function run(options) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {{(): unknown; (value: string): boolean}} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function check(doesPassCheck = false) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Fn<A, B> = () => B; function f<A, B>(g: Fn<B | undefined, A | undefined>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = object && object.property;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isCompleted = maybeBoolean;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const useIsReady: () => boolean;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Hook = (() => boolean) | undefined; declare const useReady: Hook;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const useCool: () => number;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo({strict}: {strict: boolean}) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function download(showProgress = false) {}",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"never\"}"),
            },
            ValidSpec {
                code: "const isValid = (): boolean | Promise<boolean> => {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean?} */ const isValue = unknownValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "declare const useIsCool: (() => number) | undefined;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 15)],
            },
            InvalidSpec {
                code: "const hasName = \"Sindre\";",
                file_name: "file.ts",
                options: Some("{\"checkVariables\":\"prohibit\"}"),
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "function hasTitle() { return \"Unicorn\"; }",
                file_name: "file.ts",
                options: Some("{\"checkFunctions\":\"prohibit\"}"),
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "const isFoo = new Foo();",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "namespace Flags { export type Ready = false; } function valid(): Flags.Ready { throw new Error(); }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 57)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Constructable { new (_: boolean): object; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {Promise<boolean> | PromiseLike<boolean>} */ const isReady = function () { return source; };",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {string} text */ function run(text) { const ready = (text as {includes(): string}).includes(); consume(ready); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean */ let value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const doesPassCheck: boolean = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Fn<A, B> = () => B; function f<A, B>(g: Fn<B & {}, A & {}>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function completed() { return () => true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Hook = () => boolean; declare const useIsReady: Hook;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const useCool: (() => number) | undefined;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isCompleted: boolean = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const options: {strict?: boolean}; const {strict = true} = options;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "async function foo() { const isFoo = await bar; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(() => boolean) | undefined} */ let useReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {unknown} */ const isValue = true; const isAlias = isValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @argument [flag] {boolean} Description. */ function check(flag) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 63)],
            },
            InvalidSpec {
                code: "function download(showProgress: boolean) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 19)],
            },
            InvalidSpec {
                code: "function valid(): boolean | string { return true; } const isValid = valid;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 59)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Task { run(_: boolean): void; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {Promise<boolean> | string} */ function isReady() { return source; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {{(): boolean | undefined}} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} isReferrerAllowed */ function checkSecureRel(isReferrerAllowed) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ let value; value = \"yes\";",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Id<T> = T; type Fn<A, B> = B; function f<A, B>(g: Fn<Id<B>, Id<A>>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = object || object.property;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const needsUpdate = true; const didUpdate = true; const doesPassCheck = true;",
                file_name: "file.ts",
                options: Some("{\"prefixes\":{\"needs\":true}}"),
            },
            ValidSpec {
                code: "interface Hook {(): boolean;} declare const useIsReady: Hook;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type BooleanAlias = boolean; const isCompleted: BooleanAlias = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo({strict}: {strict?: boolean} = {}) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Pending extends PromiseLike<boolean> {} function isValid(): Pending { throw new Error(); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ const isValue = \"text\"; const isAlias = isValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @arg{Boolean} flag */ function check(flag = false) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 42)],
            },
            InvalidSpec {
                code: "function useReady() { return true; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "function download(showProgress = false) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 19)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @returns {?Promise<boolean>} */ export function isReady() { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {Object} */ const isOptions = source;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} isFlag */ function run(isFlag) { const ready = isFlag as string; consume(ready); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ let value: string;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const doesPassCheck = \"yes\";",
                file_name: "file.ts",
                options: Some("{\"prefixes\":{\"does\":false}}"),
            },
            ValidSpec {
                code: "type Id<T> = T; type Fn<A, B, C> = () => C; function f<A, B, C>(g: Fn<Id<B>, Id<C>, Id<A>>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = () => () => true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const useIsReady: (() => boolean) | undefined;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Hook = () => number; declare const useCool: Hook;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "class Task { constructor(readonly isCompleted = false) {} }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Pending extends PromiseLike<boolean> {} function valid(): Pending | undefined { return undefined; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {string} */ const isValue: boolean = true; const isAlias = isValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @argument{boolean} [flag] */ function check(flag) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 49)],
            },
            InvalidSpec {
                code: "function useReady() { return true; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"ignore\":[\"^ready$\"]}",
                ),
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "function download(showProgress: boolean) {\n\tconsole.log(showProgress);\n}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 19)],
            },
            InvalidSpec {
                code: "function* isValid(): Generator<boolean> { yield true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 11)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @type {object} */ const isOptions = source;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} isFlag */ function run(isFlag) { const ready = <boolean | string>isFlag; consume(ready); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {{(): boolean; label: string}} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Fn<A, B, C> = () => C; function f<A, B, C>(g: Fn<B, C, A>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = new Boolean(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Hook = (() => boolean) | undefined; declare const useIsReady: Hook;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isCompleted(): boolean {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid(): Promise<boolean> { return Promise.resolve(true); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {string} */ const isValue = true as boolean; const isAlias = isValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @argument{boolean}flag */ function check(flag = false) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 46)],
            },
            InvalidSpec {
                code: "const doesPassCheck = 1;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const useReady = () => true;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function download(showProgress = false) {}",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"always\"}"),
                errors: &[("consistent-boolean-name", 1, 19)],
            },
            InvalidSpec {
                code: "interface Pending extends PromiseLike<boolean> {} function valid(): Pending { throw new Error(); }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 60)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {function(): boolean | undefined=} ready */ function run(ready) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {{(): unknown; (value: string): boolean}} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {{(): boolean}} */ function makePredicate() { return source; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Fn<A, B> = () => Promise<B>; function f<A, B>(g: Fn<B, A>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const pattern = {global: \"yes\"}; const completed = pattern.global;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isCompleted = (): boolean => true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Pending<T> extends PromiseLike<T> {} function isValid(): Pending<boolean> { throw new Error(); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "declare const useReady: () => boolean;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 15)],
            },
            InvalidSpec {
                code: "type Hook = () => number; declare const useIsCool: Hook;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 41)],
            },
            InvalidSpec {
                code: "const doesPassCheck = true;",
                file_name: "file.ts",
                options: Some("{\"prefixes\":{\"does\":false}}"),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function download(showProgress = false) {}",
                file_name: "file.ts",
                options: Some("{\"checkVariables\":\"never\"}"),
                errors: &[("consistent-boolean-name", 1, 19)],
            },
            InvalidSpec {
                code: "declare const isValue: ((() => boolean) & {name: string}) | string;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 15)],
            },
            InvalidSpec {
                code: "function outer() { function check() {} function check() {} function isCheck() { return check; } }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 69)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {() => boolean | string=} ready */ function run(ready) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {{(): boolean | undefined}} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = object.has(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isCompleted: () => boolean = getCompleted;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Callback<A = B, B = A> = () => A; declare const isValue: Callback;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = (): boolean | Promise<boolean> => Promise.resolve(true);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ const first = source, second = source;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {?(() => boolean)} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @returns {unknown} */ function check() { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 36)],
            },
            InvalidSpec {
                code: "function doesPassCheck() { return \"yes\"; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "type Hook = () => boolean; declare const useReady: Hook;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 42)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {function(): function(): boolean=} ready */ function run(ready) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {?boolean} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = object.includes(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Predicate = () => boolean; const isCompleted: Predicate = getCompleted;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = function (): PromiseLike<boolean> { return Promise.resolve(true); };",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => unknown} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @returns {Object.<string, boolean>} */ function isOptions() { return source; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 53)],
            },
            InvalidSpec {
                code: "interface Hook {(): boolean;} declare const useReady: Hook;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 45)],
            },
            InvalidSpec {
                code: "type Box<T> = T; type Callback<B> = () => Box<B>; function foo<B>() { let isValue: Callback<B[]>; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 75)],
            },
            InvalidSpec {
                code: "function outer() { function check() { return true; } function check() { return false; } }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 29)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {function(this): boolean} ready */ function run(ready) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {?boolean} */ function isReady() { return value; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const pattern = /unicorn/; const completed = pattern.source;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Predicate { (): boolean; } const isCompleted: Predicate = getCompleted;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type MaybePromise<T> = T | Promise<T>; function isValid(): MaybePromise<boolean> { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {Unresolved} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "declare const useReady: {(): boolean};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 15)],
            },
            InvalidSpec {
                code: "interface Hook {(): number;} declare const useIsCool: Hook;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 44)],
            },
            InvalidSpec {
                code: "/** @type {boolean} */ let isValue = true; isValue = \"text\"; const isAlias = isValue;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 28), ("non-boolean-prefix", 1, 68)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {boolean | undefined} value */ function run(value) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {Promise<boolean>} */ async function isReady() { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const pattern = /unicorn/; const completed = pattern.lastIndex;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Predicate { (): boolean; readonly description: string; } const isCompleted: Predicate = getCompleted;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => unknown} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(() => boolean) | string} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends boolean ? T | PromiseLike<T> : never; declare const check: () => Result<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 80)],
            },
            InvalidSpec {
                code: "/** @type {boolean} */ const Flag = source; const element = <Flag />;",
                file_name: "react.tsx",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
            InvalidSpec {
                code: "/** @type {boolean | (() => boolean)} */ let useReady;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 46)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {boolean | string} value */ function run(value) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Id<T> = T; type Fn<A, B> = () => B; function f<A, B>(isReady: Fn<Id<B>, Id<A>>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = pattern?.global;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isCompleted: boolean | undefined = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function isValid(): Promise<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => Unresolved} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const useIsReady: string = source;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "type Hook = (() => boolean) & {description: string}; declare const useReady: Hook;",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 68)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {boolean} different */ function run(value) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Fn<A, B = A | undefined> = () => Promise<B>; function f<A>(g: Fn<A>, isReady: Fn<A>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function* getCompleted() { return true; } const completed = getCompleted();",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type BooleanAlias = boolean; declare const isEnabled: BooleanAlias; const isCompleted = isEnabled;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => any} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const useIsReady = ((): boolean => true)!;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "interface Pending extends PromiseLike<string> {} function isValid(): Pending { throw new Error(); }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 59)],
            },
            InvalidSpec {
                code: "/** @type {() => boolean} */ const useReady = source; useReady();",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 36)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/* @param {boolean} value */ function run(value) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Id<T> = T; type Fn<A, B> = () => B; function f<A, B>(g: Fn<Id<B> | Id<B>, Id<A> | Id<A>>, isReady: Fn<Id<B> | Id<B>, Id<A> | Id<A>>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let isPredicate = () => true; const task = {completed: isPredicate};",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid(): Promise<boolean> { return Promise.resolve(true); } const isAvailable = isValid;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean | undefined} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const useIsReady = ((): boolean => true) satisfies Function;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "declare const options: {enabled: string}; const isCompleted = options.enabled;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 49)],
            },
            InvalidSpec {
                code: "/** @type {(() => boolean) & {label: string}} */ const useReady = source; useReady();",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 56)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {boolean} value\n * @param {string} value */ function run(value) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let isReady = true; isReady = false;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let completed = true; completed = \"yes\";",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = (): Promise<boolean> => Promise.resolve(true); const isAvailable = isValid;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => ?boolean} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const useIsReady = true;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "/** @type {(() => boolean) | (() => true)} */ const useReady = source; useReady();",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 53)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @returns {Promise<boolean>} */ function isReady() { return value; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const task = {completed: progress === 100};",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {string} isValue */ function run(isValue) {}",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"never\"}"),
            },
            ValidSpec {
                code: "/** @type {function(): Unresolved} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @type {() => string} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 33)],
            },
            InvalidSpec {
                code: "/** @type {boolean} */ const useReady = source;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 30)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @param {boolean} value */ function run(value: string) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec { code: "const {completed} = task;", file_name: "file.ts", options: None },
            ValidSpec {
                code: "function foo({isReady = \"yes\"} = {}) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid(): Promise<boolean | undefined> { return Promise.resolve(undefined); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {function(): (boolean | null)} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @type {(() => string) | undefined} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 47)],
            },
            InvalidSpec {
                code: "/** @type {() => boolean} */ const useReady: boolean = source;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 36)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare function computed(getter: () => boolean): {value: boolean}; /** @type {() => boolean} */ const isValue = source; const isReady = computed(isValue);",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"never\"}"),
            },
            ValidSpec {
                code: "function foo({completed = true}) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function run(shouldCheck: () => boolean | Promise<boolean>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(() => unknown) | undefined} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param flag {unknown} Description. */ function check(flag = false) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 58)],
            },
            InvalidSpec {
                code: "/** @type {(() => string)=} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 36)],
            },
            InvalidSpec {
                code: "const useReady = ((): boolean => true)!;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare function computed(getter: () => boolean): {value: boolean}; /** @type {() => boolean} */ let isValue; const isReady = computed(isValue);",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"never\"}"),
            },
            ValidSpec {
                code: "function foo([completed = true]) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type MaybePromise<T> = T | Promise<T>; function run(shouldCheck: () => MaybePromise<boolean>) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(() => boolean) & (() => string)} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param flag {boolean} Description with flag. */ function check(flag) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 68)],
            },
            InvalidSpec {
                code: "const useReady = ((): boolean => true) satisfies Function;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare function computed(getter: () => boolean): {value: boolean}; /** @param {() => boolean} isValue */ function run(isValue) { const isReady = computed(isValue); }",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"never\"}"),
            },
            ValidSpec { code: "function completed() {}", file_name: "file.ts", options: None },
            ValidSpec {
                code: "function valid(): Promise<boolean | undefined> { return Promise.resolve(undefined); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(() => boolean) & ((() => string) & {label: string})} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "const useReady = (() => true) as boolean;",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 7)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare function computed(getter: () => boolean): {value: boolean}; /** @type {unknown} */ const isValue = (): boolean => true; const isReady = computed(isValue);",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"never\"}"),
            },
            ValidSpec { code: "class completed {}", file_name: "file.ts", options: None },
            ValidSpec {
                code: "function isValid(): Promise<boolean> | undefined { return undefined; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(() => boolean) & (() => unknown)} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function run(_: boolean) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 14)],
            },
            InvalidSpec {
                code: "/** @param [flag=false] {boolean} Description. */ function check(flag = false) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 66)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec { code: "const isReady = value;", file_name: "file.ts", options: None },
            ValidSpec { code: "try {} catch (completed) {}", file_name: "file.ts", options: None },
            ValidSpec {
                code: "function valid(): Promise<boolean> | undefined { return undefined; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(is: string) => boolean | undefined} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "declare function run(_: boolean): void;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 22)],
            },
            InvalidSpec {
                code: "/**\r\n * @param flag {boolean} Keep flag in the description.\r\n */\r\nfunction check(flag = source) {\r\n  return flag;\r\n}",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 4, 16)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed = array?.includes(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const {isReady = \"yes\"} = task;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function valid(): boolean | Promise<boolean> | undefined { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(is: keyof Options) => boolean} */ let ready;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param flag {string} Description. */ function check(flag: boolean) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 57)],
            },
            InvalidSpec {
                code: "/** 😀\r\n * @argument {boolean} válue Keep válue.\r\n */ Task.prototype.run = function (válue) { consume(válue); };",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 3, 36)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed = set?.has(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo([isReady = \"yes\"] = []) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid(): boolean | Promise<boolean> | undefined { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {Void} */ function ready() {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param{boolean} flag */ function check(flag) { return flag; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
            InvalidSpec {
                code: "/** 🦄\n * @argument {boolean} [r𐐨ady=false] Keep r𐐨ady.\n */ function run(r𐐨ady) { consume(r𐐨ady); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 3, 18)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed = pattern?.test(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/* global isReady:writable */ isReady = \"yes\";",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const predicate: () => Promise<boolean> | string = (): Promise<boolean> => Promise.resolve(true); const available = predicate;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = ((): string => \"text\")!;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param{boolean} [flag=false] Description with flag. */ function check(flag = false) { return flag; }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 75)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const object = {includes() { return \"yes\"; }}; const completed = object.includes(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "async function isReady() { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const predicate: (() => Promise<boolean>) | string = (): Promise<boolean> => Promise.resolve(true); const available = predicate;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = (function* () { yield true; })!;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/**\r\n * @param{boolean} [flag=false] Keep flag in the description.\r\n */\r\nfunction check(flag = false) {\r\n  return flag;\r\n}",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 4, 16)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const URL = {canParse() { return \"yes\"; }}; const completed = URL.canParse(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isReady = async () => true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const predicate: () => Promise<boolean> | undefined = (): Promise<boolean> => Promise.resolve(true); const available = predicate;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = ((): string => \"text\") satisfies Function;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param{boolean} flag */ function check(flag: boolean) { return flag; }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 44)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed = new WeakSet().isSubsetOf(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "class isReady {} isReady = \"yes\";",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Result<T> = T extends string ? Promise<string> : Promise<boolean>; function isValid<T>(): Result<T> { throw new Error(); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = (function* () { yield true; }) satisfies Function;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param{string} flag */ function check(flag: boolean) { return flag; }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 43)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function getCompleted() { return value; } const completed = getCompleted();",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "try {} catch (isReady) { isReady = \"yes\"; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Result<T> = T extends string ? Promise<string> : Promise<boolean>; function valid<T>(): Result<T> { throw new Error(); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = ((() => true) as (() => unknown))!;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {Object<string, boolean>} isOptions */ function run(isOptions) {}",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 64)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed = true;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"is\":false,\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
            },
            ValidSpec {
                code: "const value = true;",
                file_name: "file.ts",
                options: Some("{\"ignore\":[\"value\"]}"),
            },
            ValidSpec {
                code: "let isReady = true; isReady &&= false;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid() { return Promise.resolve(true); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {boolean} */ const ready = (() => source) as (() => string);",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {boolean} allowReferrer */ function checkSecureRel(allowReferrer) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 63)],
            },
            InvalidSpec {
                code: "function run(check: () => boolean | PromiseLike<boolean>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 14)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed = true;",
                file_name: "file.ts",
                options: Some("{\"ignore\":[\"^completed$\"]}"),
            },
            ValidSpec {
                code: "declare function useRef<T>(value: T): {current: T}; const consentRef = useRef(false);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let isReady = true; isReady ||= false; isReady ??= true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = () => Promise.resolve(true);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = (): string => \"text\";",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {boolean} first\n * @arg {boolean} second */ function run(first, second) { consume({first, second}); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 2, 42), ("consistent-boolean-name", 2, 49)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed = true;",
                file_name: "file.ts",
                options: Some("{\"ignore\":[\"other\",\"completed\"]}"),
            },
            ValidSpec {
                code: "declare function useRef<T>(value: T): {current: T}; const hasConsentRef = useRef(false);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let isReady = true; [isReady] = [false];",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid() { return Math.random() > 0.5 ? Promise.resolve(true) : undefined; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = (): void => {};",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {boolean} isValue */ function run(isValue) { function mutate() { isValue++; } }",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 46)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed: boolean | undefined = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function useRef<T>(value: T): {current: T}; const hasConsentReference = useRef(false);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let isReady = true; for (isReady of [false]) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function valid() { return Math.random() > 0.5 ? Promise.resolve(true) : undefined; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = (): unknown => source;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {string} isValue */ task.run = function (isValue) {};",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 53)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type MaybeBoolean = boolean | undefined; const completed: MaybeBoolean = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const React: {useRef<T>(value: T): {current: T}}; const isMountedRef = React.useRef(false);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "class Task { constructor(public isReady: boolean) {} }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isValid() { return Math.random() > 0.5 ? Promise.resolve(true) : false; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = (): boolean | undefined => source;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {boolean} [__ready=false] */ function run(__ready = false) { consume(__ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 54)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const object = {value: true};\nObject.defineProperty(object, 'value', {get() { return 1; }});\nconst completed = object.value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "async function isReady(): Promise<boolean> {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => string} */ const ready = (function (): string { return \"text\"; })!;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {boolean} READY */ function run(READY) { return () => consume({READY}); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 44)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function ref<T>(value: T): Ref<T>; const isBranch = ref(false);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let completed = true; completed++;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isReady = async (): Promise<boolean> => true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {string} */ const ready = (): boolean => true;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function ref<T>(value: T): Ref<T>; let isBranch = ref(false);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "let completed = true; completed += false;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isReady(): Promise<boolean>;\nasync function isReady() {\n\treturn true;\n}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = function* () { yield true; };",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function ref<T>(value: T): Ref<T>; const isBranch = ref(value === true);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const getReady: () => Promise<() => boolean>; const completed = getReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Alias = boolean; type Value = Alias; { type Alias = string; const isReady: Value = true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean} */ const ready = async function* () { yield true; };",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare function computed<T>(getter: () => T): {value: T}; declare const departments: unknown[]; const hasDepartment = computed(() => departments.length > 0);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const completed: () => () => Promise<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Predicate = {(): boolean}; const isReady: Predicate = getReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const ready: boolean & {} = true;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Ref<T>; let hasDepartment = computed(() => true);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Predicate = () => Promise<() => boolean>; declare const getReady: Predicate; const completed = getReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const options: {isReady?: string}; const {isReady = \"yes\"} = options;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} ready */ const run = wrap(ready => consume(ready));",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Ref<T>; declare const isAvailable: () => boolean; const hasDepartment = computed(isAvailable);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Predicate { (): Promise<() => boolean>; } declare const getReady: Predicate; const completed = getReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const values: string[]; const [isReady = \"yes\"] = values;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} ready */ const run = outer => ready => consume(ready, outer);",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare const isSet: boolean; declare function computed<T>(getter: () => T): {value: T}; const hasDepartment = computed(() => { const isValue = isSet; return isValue; });",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type ReturnValue = boolean; interface Predicate { (): ReturnValue; } { type ReturnValue = string; const isReady: Predicate = getReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function completed();",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = (() => Promise.resolve(true)) as () => Promise<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} ready */ function run({ready = false}) { consume(ready); }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Ref<T>; const isReady = computed((() => true) as () => boolean);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function completed(): () => boolean { return () => true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = (() => Promise.resolve(true)) satisfies () => Promise<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ const [ready] = source;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Ref<T>; const isReady = computed((() => true) satisfies () => boolean);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Predicate = () => boolean; function completed(): Predicate { return getReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = (() => Promise.resolve(true)) satisfies () => Promise<boolean | string>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} ready */ function run(/** @type {string} */ ready = true) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[],
    },
];

#[test]
fn unicorn_consistent_boolean_name_main_part_0() {
    run_batches(MAIN_BATCHES_0);
}

const MAIN_BATCHES_1: &[BatchSpec] = &[
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Ref<T>; declare const isGetter: () => boolean; const isReady = computed(isGetter!);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function* completed(): Generator<boolean> { yield true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = ((): Promise<boolean> => Promise.resolve(true))!;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ let ready;",
                file_name: "file.ts",
                options: Some("{\"checkVariables\":\"prohibit\"}"),
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Ref<T> {value: T} declare function ref<T>(value: T): Ref<T>; let isReady = ref(false); isReady.value = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type BooleanAlias = boolean; namespace Foo { export type BooleanAlias = string; } const completed: Foo.BooleanAlias = \"x\";",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = ((): Promise<boolean | undefined> => Promise.resolve(undefined))!;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {boolean} */ function ready() { return source; }",
                file_name: "file.ts",
                options: Some("{\"checkFunctions\":\"prohibit\"}"),
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const completed = URL.canParse(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function run<T>(isReady: T) { return isReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = (() => Promise.resolve(true)) as () => Promise<boolean>; const isAvailable = isValid;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "type Callback = (ready: boolean) => void;",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 18)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const task = {set completed(value: boolean) {}};",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type ReturnValue = boolean; type Predicate = {(): ReturnValue}; { type ReturnValue = string; const isReady: Predicate = getReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = (() => Promise.resolve(true)) satisfies () => Promise<boolean>; const isAvailable = isValid;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "type Constructor = new (ready: boolean) => object;",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 25)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "class Task { set completed(value: boolean) {} }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo({isReady = \"yes\"}: {isReady?: string} = {}) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isValid = ((): Promise<boolean> => Promise.resolve(true))!; const isAvailable = isValid;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {Map<string, number>} values */ function run(values, key) { const ready = values.delete(key); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 78)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "class Task { set completed(value: boolean = false) {} }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo([isReady = \"yes\"]: [string?] = []) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const predicate = (() => Promise.resolve(true)) as () => Promise<boolean | undefined>; const isAvailable = predicate;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {Set<string>} values */ function run(values, key) { const ready = values.delete(key); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 70)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "abstract class Task { abstract set completed(value: boolean); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo({isReady: renamed = \"yes\"} = {}) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const task: {predicate: () => Promise<boolean>}; const isValid = task.predicate; const isAvailable = isValid;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {WeakMap<object, number>} values */ function run(values, key) { const ready = values.delete(key); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 82)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const isReady: unknown = value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type BooleanAlias = BooleanAlias; const completed: BooleanAlias = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function create(): () => Promise<boolean>; const isValid = create(); const isAvailable = isValid;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "interface Task { run(ready: boolean): void; }",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 22)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec { code: "const isReady: any = value;", file_name: "file.ts", options: None },
            ValidSpec {
                code: "declare const options: {enabled: string}; const completed = options.enabled;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const useIsReady = (() => Promise.resolve(true)) as () => Promise<boolean>;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {WeakSet<object>} values */ function run(values, key) { const ready = values.delete(key); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 74)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare const value: unknown; const isReady = value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const task = {completed: true};",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const useIsReady = (() => Promise.resolve(true)) satisfies () => Promise<boolean>;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {Map<string, number> | Set<string>} values */ function run(values, key) { const ready = values.delete(key); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 92)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare const value: any; const isReady = value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "class Task { completed = true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function createHook(): () => Promise<boolean>; const useIsReady = createHook(); const useIsAvailable = useIsReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {string} text */ function run(text) { const ready = String.raw`prefix${text}`.includes(\"x\"); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 56)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function run<T>(value: T) { const isReady = value; return isReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Task { completed: boolean; }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @returns {string} */ function read() { return source; } const ready = read().toUpperCase().startsWith(\"X\"); consume(ready);",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 67)],
            },
            InvalidSpec {
                code: "function valid(): Promise<boolean> { return Promise.resolve(true); }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function run<T extends unknown>(value: T) { const isReady = value; return isReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = true;",
                file_name: "file.ts",
                options: Some("{\"checkVariables\":\"never\"}"),
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @type {{(): boolean; label: string}} */ let ready;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 49)],
            },
            InvalidSpec {
                code: "const valid = (): boolean | Promise<boolean> => Promise.resolve(true);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function run<T extends any>(value: T) { const isReady = value; return isReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const completed = true;",
                file_name: "file.ts",
                options: Some("{\"checkVariables\":\"prohibit\"}"),
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @type {() => boolean} */ let ready;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 34)],
            },
            InvalidSpec {
                code: "const valid = function (): PromiseLike<boolean> { return Promise.resolve(true); };",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function isRun<T extends boolean>(value: T) { const isReady = value; return isReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function completed() { return true; }",
                file_name: "file.ts",
                options: Some("{\"checkFunctions\":\"prohibit\"}"),
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {Array<string>} values */ function run(values) { const ready = values.join().includes(\"x\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 67)],
            },
            InvalidSpec {
                code: "declare function valid(): Promise<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 18)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function run<T extends boolean | undefined>(value: T) { const isReady = value; return isReady; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "class Task { completed = true; hasTitle() { return \"Unicorn\"; } }",
                file_name: "file.ts",
                options: Some("{\"checkFields\":\"never\",\"checkMethods\":\"never\"}"),
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function isValid(): Promise<boolean> { return Promise.resolve(true); } const available = isValid;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 78)],
            },
            InvalidSpec {
                code: "declare function create(): () => boolean; const ready = create();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 49)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Empty {} const isReady: Empty = value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function download(completed: (() => Promise<boolean>) | undefined) {}",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"always\"}"),
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {Uint8Array} values */ function run(values) { const ready = values.join().includes(\"x\"); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 64)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Empty {} declare const value: Empty; const isReady: Empty = value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Maybe<T> = T | undefined; const completed: Maybe<boolean> = true;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {BigInt64Array} values */ function run(values) { const ready = values.join().includes(\"x\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 67)],
            },
            InvalidSpec {
                code: "const isValid = (): Promise<boolean> => Promise.resolve(true); const available = isValid;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 70)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Empty = {}; const isReady: Empty = value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Result<T> = T extends string ? boolean | undefined : boolean | undefined; declare const completed: Result<boolean>;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {string} text */ function run(text) { const ready = text.toWellFormed().isWellFormed(); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 56)],
            },
            InvalidSpec {
                code: "function isValid(): Promise<string> { return Promise.resolve(\"yes\"); }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Empty = {}; declare const value: Empty; const isReady: Empty = value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Recursive<T> = Recursive<T>; declare const completed: Recursive<boolean>;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {URLSearchParams} values */ function run(values) { const ready = values.has(\"key\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 69)],
            },
            InvalidSpec {
                code: "const isValid = (): boolean | Promise<string> => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function completed(): boolean; function completed(value: string): string; function completed(value?: string) { return value ?? true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo({nested: {isReady = \"yes\"}} = {nested: {}}) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {Headers} values */ function run(values) { const ready = values.has(\"key\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 61)],
            },
            InvalidSpec {
                code: "type Result<T> = T extends boolean ? T | Promise<T> : never; declare const check: () => Result<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 76)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function assertString(value: unknown): asserts value is string {} const completed = assertString(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo({...isReady}: Record<string, string> = {}) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {FormData} values */ function run(values) { const ready = values.has(\"key\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 62)],
            },
            InvalidSpec {
                code: "type MaybePromise<T> = T | Promise<T>; function valid(): MaybePromise<boolean> { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 49)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function assertString(value: unknown): asserts value {} const completed = assertString(value);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function foo([first, ...isReady]: string[] = []) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {string} text */ function run(text) { const ready = text.trim().includes(\"x\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 56)],
            },
            InvalidSpec {
                code: "function isValid(): string | Promise<boolean> { return \"yes\"; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const isReady = \"yes\";",
                file_name: "file.ts",
                options: Some("{\"checkVariables\":\"never\"}"),
            },
            ValidSpec {
                code: "interface Predicate { (): boolean; (value: string): Promise<boolean>; } declare const shouldCheck: Predicate;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type First<T> = Second<T>; type Second<T> = First<T>; declare const completed: First<boolean>;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {Uint8Array} values */ function run(values, cache) { const ready = (cache = values).some(predicate); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 71)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function download(isReady = \"yes\") {}",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"never\"}"),
            },
            ValidSpec {
                code: "type Box<T> = T; type Pair<T, U> = T | U; type Outer<T, U> = Pair<Box<U>, Box<T>>; declare const completed: Outer;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const {value} = object; const isValue = value;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function run() { const ready = (source as string).includes(\"x\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 24)],
            },
            InvalidSpec {
                code: "function isValid(): Promise<() => boolean> { return Promise.resolve(() => true); }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function isReady() { return \"yes\"; }",
                file_name: "file.ts",
                options: Some("{\"checkFunctions\":\"never\"}"),
            },
            ValidSpec {
                code: "class Task { constructor(public completed: boolean) {} }",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"never\",\"checkFields\":\"never\"}"),
            },
            ValidSpec {
                code: "declare function load(): Promise<boolean | undefined>; type Value = ReturnType<typeof load>; declare const value: Value;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {string} text */ function run(text) { const ready = (flag ? text : \"fallback\").startsWith(\"x\"); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 56)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare const completed: () => boolean | Promise<boolean> | undefined; declare const isReady: () => boolean | Promise<boolean> | undefined; declare const isAvailable: (() => boolean | Promise<boolean>) | undefined; declare const available: (() => boolean | Promise<boolean>) | undefined; type MaybePromise<T> = T | Promise<T> | undefined; declare const hasAccess: () => MaybePromise<boolean>; declare const access: () => MaybePromise<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Base = { (): number }; interface Loader extends Base {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {Uint8Array} values */ function run(values) { const ready = (effect(), values).some(predicate); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 64)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Result<T> = T extends boolean ? T | Promise<T> : never; declare const isReady: () => Result<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Base = { () }; interface Loader extends Base {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Value = Value; async function completed(): Value & {} { throw new Error(); }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "function run() { const ready = new Uint8Array(length).some(predicate); consume(ready); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 24)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Result<T> = T extends boolean ? T | PromiseLike<T> : never; declare const isReady: () => Result<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function load(): Promise<boolean> | undefined; type Value = ReturnType<typeof load>; async function isLoad(): Value { return value; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type First = Second; type Second = First; function f(completed: () => First & {}) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {function(): boolean=} ready Description. */ function run(ready) { consume(ready()); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 70)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Result<T> = T extends boolean ? T | Promise<T | undefined> : never; declare const completed: () => Result<boolean>; declare const isReady: () => Result<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Self = Self; interface Loader extends Self {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {() => boolean=} ready Description. */ function run(ready) { consume(ready()); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 64)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Result<T> = T extends string ? string : boolean; declare const isReady: Result<boolean>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Loader { (): Loader } declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "/** @param {(function(): boolean)=} ready Description. */ function run(ready) { consume(ready()); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 72)],
            },
            InvalidSpec {
                code: "type Id<A> = A; type Inner<A, B> = A; type Outer<B> = Inner<() => Id<B>, B>; function f(completed: Outer<boolean>) { return completed(); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 87), ("consistent-boolean-name", 1, 89)],
            },
            InvalidSpec {
                code: "function isValid(): () => boolean | Promise<boolean> { return () => true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "async function completed(): Promise<boolean | undefined> {} async function isReady(): Promise<boolean | undefined> {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Generic<T> = () => T; type Base = Generic; interface Loader extends Base {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {(() => boolean)=} ready Description. */ function run(ready) { consume(ready()); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 66)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare const completed: () => Promise<boolean | undefined>; declare const isReady: () => Promise<boolean | undefined>;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare const value: () => Missing;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "class Task { /** @param {boolean} ready */ constructor(public ready) {} }",
            file_name: "file.ts",
            options: Some("{\"checkArguments\":\"always\",\"checkFields\":\"never\"}"),
            errors: &[("consistent-boolean-name", 1, 63)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare const completed: (() => Promise<boolean>) | undefined; declare const isReady: (() => Promise<boolean>) | undefined;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Box<T> = T; declare const box: Box; const value = box;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @returns {string} */ function text() { return source; } const ready = text().includes(\"x\");",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 67)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Result = Promise<boolean | undefined>; declare const completed: () => Result; declare const isReady: () => Result;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Loader extends Loader {} declare const value: Loader;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {Array<{\n * active: boolean\n * label: string\n * }>} values */ function run(values) { const ready = values.some(predicate); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 4, 47)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Result = PromiseLike<boolean | undefined>; declare const completed: () => Result; declare const isReady: () => Result;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function load(): Promise<boolean | undefined>; type Inner = ReturnType<typeof load>; type Value<T> = Inner; declare const value: Value<string>;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @type {(() => boolean) & {label: string}} */ let ready;",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 54)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare const completed: {(): Promise<boolean | undefined>}; declare const isReady: {(): Promise<boolean | undefined>};",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Self<T> = Self<T>; async function load(): Self<boolean> { return value; }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @type {(() => boolean) & (() => true) & {label: string}} */ let ready;",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 69)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Base {(): Promise<boolean | undefined>} interface Predicate extends Base {} declare const completed: Predicate; declare const isReady: Predicate;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Loader { name: string } async function load(): Loader { return value; }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @type {(() => boolean) & ({label: string} & {tag: string})} */ let ready;",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 72)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "interface Base<T> {(): T} interface Predicate extends Base<Promise<boolean | undefined>> {} declare const completed: Predicate; declare const isReady: Predicate;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "async function load(): {} { return value; }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @type {() => string} */ const ready = (((): boolean => true) satisfies Function)!;",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 35)],
        }],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "type Result<T> = T extends string ? string : boolean; interface Predicate<T> { (): Result<T>; } function run<T>(value: T) { \tconst isReady: Predicate<T> = value as Predicate<T>; }",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "function foo() { const completed = true; return completed; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 10), ("consistent-boolean-name", 1, 24)],
            },
            InvalidSpec {
                code: "const predicate: () => Promise<boolean> | string = (): Promise<boolean> => Promise.resolve(true); const isValid = predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 105)],
            },
            InvalidSpec {
                code: "/** @type {() => boolean} */ const ready = (function (): boolean { return true; })!;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 36)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "type Result<T> = T extends string ? Promise<string> : Promise<boolean>; interface Predicate<T> { (): Result<T>; } function run<T>(value: T) { \tconst isReady: Predicate<T> = value as Predicate<T>; }",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "function foo() { let completed: boolean; completed = true; return completed; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 10), ("consistent-boolean-name", 1, 22)],
            },
            InvalidSpec {
                code: "/** @type {() => boolean} */ const ready = (((): boolean => true) satisfies (() => boolean))!;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 36)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Result<T> = T extends string ? Promise<string> : Promise<boolean>; async function isReady<T>(): Result<T> { throw new Error(); }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isCheck(): {}; function isCheck(value: string): {}; function isCheck(value?: string): any {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function foo() { const completed /* keep */: boolean = true; return completed; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 10), ("consistent-boolean-name", 1, 24)],
            },
            InvalidSpec {
                code: "/** @type {() => string} */ const ready = (): boolean => true;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 35)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "async function completed() { return Math.random() > 0.5 ? true : undefined; } async function isReady() { return Math.random() > 0.5 ? true : undefined; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Generic<T> { (): Promise<T> } interface Loader extends Generic {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "/** @param {() => boolean} ready */ function run(ready = (): string => \"text\") {}",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 50)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "let isReady = null; isReady = true;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Box<T> = T; async function load(): Box { return value; }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function isFoo(completed /* keep */: boolean) { return completed; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 16)],
            },
            InvalidSpec {
                code: "function run(check: () => boolean | Promise<boolean>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 14)],
            },
            InvalidSpec {
                code: "/** @type {boolean & {}} */ const ready = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 35)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "async function load(): (() => Promise<boolean>) & (() => Promise<boolean>) { return value; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Id<T> = T; type Loop<T> = Id<Loop<T>>; function f(g: Loop<boolean>, isReady: Loop<string>) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "declare const completed: boolean;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 15)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready */ function run(ready?) { consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
        ],
    },
];

#[test]
fn unicorn_consistent_boolean_name_main_part_1() {
    run_batches(MAIN_BATCHES_1);
}

const MAIN_BATCHES_2: &[BatchSpec] = &[
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "type Base = string; interface Loader extends Base {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "type Id<T> = T; type First<T> = Id<Second<T>>; type Second<T> = Id<First<T>>; function f(g: First<boolean>, isReady: First<string>) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = true;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function run(shouldCheck: () => string | Promise<boolean>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 14)],
            },
            InvalidSpec {
                code: "/** @type {boolean} */ const isValue = \"text\"; const isFirst = isValue; const ready = isFirst;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 79)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const isFoo = undeclared.value;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface First<T> extends Second<T> {} interface Second<T> extends First<T> {} function f(g: First<boolean>, isReady: First<string>) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function foo() { const completed = true; return completed; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10), ("consistent-boolean-name", 1, 24)],
            },
            InvalidSpec {
                code: "function run(shouldCheck: () => boolean | Promise<string>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 14)],
            },
            InvalidSpec {
                code: "/** @param [ready=false] Use ready. */ export default (ready = false) => consume(ready);",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 56)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function isValid(value: string): boolean; function isValid(value: number): Promise<boolean>; function isValid(value: unknown): boolean | Promise<boolean> { return true; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "declare function create(): () => boolean; const isReady = create();",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = true;\n\nfunction foo() {\n\tconst isCompleted = false;\n\treturn completed;\n}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7), ("consistent-boolean-name", 3, 10)],
            },
            InvalidSpec {
                code: "#!/usr/bin/env node\n/** 🦄\n * @param {boolean} ready */ function run(ready) { consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 3, 43)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const isValid = () => Promise.resolve(true); const isAvailable = isValid; const isReady = isAvailable;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} value */ function run(value) {}",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"prohibit\"}"),
            },
        ],
        invalid: &[InvalidSpec {
            code: "function foo() { const completed = () => true; return completed; }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 24)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function predicate<T extends boolean>(value: T): Promise<T> { return Promise.resolve(value); } const available = predicate;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {{1.5n: boolean}} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function foo() { const completed: () => boolean = getCompleted; return completed; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 24)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready */ function run(r\\u0065ady) { consume(r\\u0065ady); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function run(value: boolean | string) { if (typeof value === \"boolean\") { const isAvailable = value; } }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function isReady(): boolean | Promise<boolean> | undefined { return true; } const ready = isReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "let array = [1]; array = object; const completed = array.includes(1);",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 40)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare function load(): boolean | string; const value = load(); if (typeof value === \"boolean\") { const isAvailable = value; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const isReady = (): boolean | Promise<boolean> | undefined => true; const ready = isReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "const Object = {hasOwn() { return \"yes\"; }}; const completed = Object.hasOwn(object, property);",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 52)],
        }],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; function isGetValue(): boolean { return true; } const isReady = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "const Object = {isFrozen() { return \"yes\"; }}; const completed = Object.isFrozen(object);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 54)],
            },
            InvalidSpec {
                code: "const predicate: () => Promise<boolean> | string = async (): Promise<boolean> => true; const isValid = predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 94)],
            },
            InvalidSpec {
                code: "/** @param {string} ready */ function run(/** @type {boolean} */ ready) { consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 66)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; const isGetValue = (): boolean => true; const isReady = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "const Reflect = {has() { return \"yes\"; }}; const completed = Reflect.has(object, property);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 50)],
            },
            InvalidSpec {
                code: "const predicate: (() => Promise<boolean>) | string = (): Promise<boolean> => Promise.resolve(true); const isValid = predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 107)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready\n * @arg {string} ready */ function run(/** @type {boolean} */ ready) { consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 2, 63)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; const isReady: {value: boolean} = computed((): boolean => true);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "const RegExp = class { constructor() { this.global = \"yes\"; } }; const pattern = new RegExp(\"unicorn\"); const completed = pattern.global;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 111)],
            },
            InvalidSpec {
                code: "type Predicate = () => Promise<boolean>; interface Callback extends Predicate {} function isValid(): Callback { return () => Promise.resolve(true); }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 91)],
            },
            InvalidSpec {
                code: "class Task { /** @argument {boolean} [ready=false] */ static run(ready = false) { consume(ready); } }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 66)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; function isGetValue(): boolean { return true; } const isReady: {value: boolean} = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "const pattern = /unicorn/; const completed = pattern?.global;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 34)],
            },
            InvalidSpec {
                code: "const isValid: Promise<boolean> = Promise.resolve(true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready */ function* run(ready) { yield ready; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 45)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; const isGetValue = (): boolean => true; const isReady: {value: boolean} = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "function getCompleted() { return true; return false; } const completed = getCompleted();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10), ("consistent-boolean-name", 1, 62)],
            },
            InvalidSpec {
                code: "function valid() { return Promise.resolve(true); }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready */ async function run(ready) { await consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 50)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; const isGetValue: () => boolean = () => true; const isReady: {value: boolean} = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "async function getCompleted() { return true; } const completed = getCompleted();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 16)],
            },
            InvalidSpec {
                code: "function valid() { return Promise.resolve(true); }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "class Task { /** @param {boolean} ready */ constructor(ready) { this.ready = ready; } }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 56)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; function isGetValue(value?: string): boolean; function isGetValue(value: number): boolean; function isGetValue(value?: string | number): boolean | string { return true; } const isReady: {value: boolean} = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "let isPredicate = () => true; isPredicate = () => false; const completed = isPredicate();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 64)],
            },
            InvalidSpec {
                code: "const valid = () => Promise.resolve(true);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const task = {/** @param {boolean} ready */ run: ready => consume({ready})};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 50)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare const task: {ready(value: string): boolean; ready(value: number): Promise<boolean>}; const isReady = task.ready;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[InvalidSpec {
            code: "const completed = true;",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 7)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const isReady = (() => Promise.resolve(true)) as (() => boolean) & (() => Promise<boolean>);",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} value */ function run(value) {}",
                file_name: "file.ts",
                options: Some("{\"ignore\":[\"^value$\"]}"),
            },
        ],
        invalid: &[InvalidSpec {
            code: "const completed = false;",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 7)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "let isReady = () => Promise.resolve(true); let isLater = isReady; isReady = isLater;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} value */ function run(value) { value = \"changed\"; }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "const completed = true;",
            file_name: "file.ts",
            options: Some("{\"ignore\":[\"other\"]}"),
            errors: &[("consistent-boolean-name", 1, 7)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function isReady() { return Promise.resolve(true); } const isLater = isReady; isReady = isLater;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean | undefined} */ const value = unknownValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "let isPredicate = () => true; isPredicate = () => \"yes\"; const completed = isPredicate();",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 5), ("consistent-boolean-name", 1, 64)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready */ function run(ready) { ({ready} = source); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare const task: {isReady: () => Promise<boolean>}; const {isReady: predicate} = task; const isReady = predicate;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean=} */ const value = unknownValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function isPredicate() { return true; } isPredicate = () => \"yes\"; const completed = isPredicate();",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10), ("consistent-boolean-name", 1, 74)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready */ function run(ready, callback = () => ready) { consume(callback, ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function run({predicate}: {predicate: () => Promise<boolean>}) { const isReady = predicate; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {function(): boolean | undefined} */ const value = unknownValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "function isPredicate() { return true; } isPredicate = () => \"yes\"; const task = {completed: isPredicate};",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready */ function first(ready) { consume(ready); } /** @arg {boolean} ready */ function second(ready) { consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 46), ("consistent-boolean-name", 1, 117)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function run({ready, isReady}: {ready: () => Promise<boolean>; isReady: () => Promise<string>}) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => boolean | undefined} */ const value = unknownValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[InvalidSpec {
            code: "const completed = progress === 100;",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 7)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "const isReady = (): Promise<boolean> => Promise.resolve(true); const useIsReady = isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {Array<boolean>} */ const value = unknownValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const hasProperty = key in object; const completed = hasProperty;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 42)],
            },
            InvalidSpec {
                code: "/** @param {boolean} ready */ function run(ready) { consume({get ready() { return ready; }}); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "function isReady(): PromiseLike<boolean> { return Promise.resolve(true); } const useIsReady = isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean[]} */ const value = unknownValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = key in object;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "/** @param {boolean} [ready={\"ready\":[true]}] */ function run(ready) { consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 63)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @type {Array<{1e3n: boolean}>} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {{ready: boolean}} */ const value = unknownValue;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = delete object.property;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "type MaybePromise<T> = T | Promise<T>; function run(check: () => MaybePromise<boolean>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 53)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @type {\"left\n * right\"} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @returns {boolean | undefined} */ function value() { return unknownValue; }",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = Atomics.isLockFree(4);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function valid() { return Math.random() > 0.5 ? Promise.resolve(true) : false; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "/** @ARGUMENT {boolean} ready Keep @param ready in this description. */ function run(ready) { consume(\"ready\", ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 86)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @returns {\"left\r\n * right\"} */ function isReady() { return source; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} [value].ready */ function run(value) {}",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = Object.hasOwn(object, property);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const isValid = (() => Promise.resolve(true)) as () => Promise<boolean | string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @returns {Array<boolean>} */ function value() { return unknownValue; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => unknown} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = Object.isExtensible(object);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function isValid(): Promise<boolean> { return Promise.resolve(true); } const isResult = isValid();",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 78)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @callback Check\n * @param {boolean} value\n * @returns {string} */ function run(value) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => Unresolved} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = Object.isFrozen(object);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function valid(): Promise<boolean> { return Promise.resolve(true); } valid();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @typedef {function(): string} Check\n * @returns {string} */ function isReady() { return source; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} value */ task.run ||= function (value) { consume(value); };",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = Object.isSealed(object);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const valid = (): boolean | Promise<boolean> => Promise.resolve(true); valid();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @overload\n * @param {boolean} value\n * @returns {string} */ function run(value) {}",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {() => any} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = Reflect.deleteProperty(object, property);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const isValid = (): Promise<boolean> => Promise.resolve(true); const available = isValid; available();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 70)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @type {() => boolean | undefined} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @param {boolean} value */ consume(task.run = function (value) {});",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = Reflect.has(object, property);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const isValid = () => Promise.resolve(true); const available = isValid; available();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 52)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @type {() => ?boolean} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {(value:) => boolean} */ let useIsReady;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = \"hello\".includes(\"h\");",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const valid = (() => Promise.resolve(true)) as () => Promise<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @type {function(): Unresolved} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "/** @type {boolean} */ const value: string = \"text\"; const text = value;",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = \"hello\".startsWith(\"h\");",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const valid = (() => Promise.resolve(true)) satisfies () => Promise<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "/** @type {function(): (boolean | null)} */ let isReady;",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "const task = {/** @param {boolean} ready */ set value(ready) { consume(ready); }};",
                file_name: "file.ts",
                options: None,
            },
        ],
        invalid: &[
            InvalidSpec {
                code: "const completed = `hello`.endsWith(\"o\");",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const valid = ((): Promise<boolean> => Promise.resolve(true))!;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {(() => unknown) | undefined} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {object} target */ function run(target, key, descriptor, value, prototype) { const ready = Reflect.defineProperty(target, key, descriptor); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 95)],
            },
            InvalidSpec {
                code: "const completed = [1, 2, 3].includes(2);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const isValid = (() => Promise.resolve(true)) as () => Promise<boolean>; const available = isValid;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 80)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {(() => boolean) & (() => unknown)} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {object} target */ function run(target, key, descriptor, value, prototype) { const ready = Reflect.isExtensible(target); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 95)],
            },
            InvalidSpec {
                code: "const completed = [1, 2, 3].some(Boolean);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const isValid = (() => Promise.resolve(true)) as () => Promise<boolean>; const available = isValid; available();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 80)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {(() => boolean) & ({label: string} & {tag: string})} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {object} target */ function run(target, key, descriptor, value, prototype) { const ready = Reflect.preventExtensions(target); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 95)],
            },
            InvalidSpec {
                code: "const completed = [1, 2, 3].every(Boolean);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const useIsReady = (() => Promise.resolve(\"yes\")) as () => Promise<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {unknown | string} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {object} target */ function run(target, key, descriptor, value, prototype) { const ready = Reflect.set(target, key, value); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 95)],
            },
            InvalidSpec {
                code: "const array = [1, 2, 3]; const completed = array.includes(2);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 32)],
            },
            InvalidSpec {
                code: "const useReady = (() => Promise.resolve(true)) as () => Promise<boolean>; useReady();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "let isReady: unknown | string;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {object} target */ function run(target, key, descriptor, value, prototype) { const ready = Reflect.setPrototypeOf(target, prototype); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 95)],
            },
            InvalidSpec {
                code: "const array = [1, 2, 3]; const completed = array[\"some\"](Boolean);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 32)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {any | number} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "function run(template, value) { const ready = String.raw(template, value).startsWith(\"x\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 39)],
            },
            InvalidSpec {
                code: "const array = [1, 2, 3]; const completed = array.every(Boolean);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 32)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "let isReady: any | number;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "function run() { const ready = `${value}`.startsWith(\"x\"); consume(ready); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 24)],
            },
            InvalidSpec {
                code: "const set = new Set(); const completed = set.isSubsetOf(other);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {Unresolved | string} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/**\r\n * @param {{(): boolean; (value: string): boolean}} [ready=source] Description.\r\n */\r\nfunction run(ready = source) { return ready(); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 4, 14)],
            },
            InvalidSpec {
                code: "const set = new Set(); const completed = set[\"isSubsetOf\"](other);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "let isReady: Unresolved | string;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {boolean} value */ function check(value = false) { return value; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 40), ("consistent-boolean-name", 1, 46)],
            },
            InvalidSpec {
                code: "const set = new Set(); const completed = set.isSupersetOf(other);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
            InvalidSpec {
                code: "const isValid = () => Promise.resolve(true); const isAvailable = isValid; const ready = isAvailable;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 81)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {boolean | unknown | string} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {boolean} value */ function check(value = false) { return value; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 46)],
            },
            InvalidSpec {
                code: "const set = new Set(); const completed = set.isDisjointFrom(other);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
            InvalidSpec {
                code: "const ready = (() => Promise.resolve(true)) as (() => boolean) & (() => Promise<boolean>);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "let isReady: boolean | unknown | string;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {boolean} value */ function check(value: boolean) { return value; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 46)],
            },
            InvalidSpec {
                code: "const completed = new Set().isDisjointFrom(other);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "let ready = () => Promise.resolve(true); let later = ready; ready = later;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 5), ("consistent-boolean-name", 1, 46)],
            },
        ],
    },
];

#[test]
fn unicorn_consistent_boolean_name_main_part_2() {
    run_batches(MAIN_BATCHES_2);
}

const MAIN_BATCHES_3: &[BatchSpec] = &[
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {null} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @type {unknown} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
            InvalidSpec {
                code: "const map = new Map(); const completed = map.has(key);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
            InvalidSpec {
                code: "function ready() { return Promise.resolve(true); } const later = ready; ready = later;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10), ("consistent-boolean-name", 1, 58)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec { code: "let isReady: null;", file_name: "file.ts", options: None }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {boolean} [value] */ function run(value) {}",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 46)],
            },
            InvalidSpec {
                code: "const weakMap = new WeakMap(); const completed = weakMap.has(key);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 38)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {undefined} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @arg {Boolean} value */ const run = value => {};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 41)],
            },
            InvalidSpec {
                code: "const completed = /unicorn/.global;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "let isReady: undefined;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @argument {true | false} value */ const run = function (value) {};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 61)],
            },
            InvalidSpec {
                code: "const completed = /unicorn/i.ignoreCase;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {null | undefined} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @type {boolean} */ export let value;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 35)],
            },
            InvalidSpec {
                code: "const completed = /unicorn/m.multiline;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function run({predicate}: {predicate: () => Promise<boolean>}) { const ready = predicate; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 72)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "let isReady: null | undefined;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @returns {boolean} */ function ready() { return value; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 36)],
            },
            InvalidSpec {
                code: "const completed = /unicorn/s.dotAll;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => (unknown | string)} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @return {boolean} */ const ready = () => value;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 32)],
            },
            InvalidSpec {
                code: "const completed = /unicorn/u.unicode;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "let isReady: () => (unknown | string);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @param {boolean} value */ function run(value) {}",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
            InvalidSpec {
                code: "const completed = /unicorn/y.sticky;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => (null | undefined)} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @type {boolean} */ let value;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 28)],
            },
            InvalidSpec {
                code: "const completed = /unicorn/d.hasIndices;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function run([predicate]: [() => Promise<boolean>]) { const ready = predicate; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 61)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "let isReady: () => (null | undefined);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/** @type {string} */ let value: boolean;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 27)],
            },
            InvalidSpec {
                code: "const pattern = /unicorn/; const completed = pattern.global;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 34)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {boolean | Null | Undefined} */ let isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "/**\r\n * @param {boolean} [value=false] Description.\r\n */\r\nfunction check(value = false) {\r\n  return value;\r\n}",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 4, 16)],
            },
            InvalidSpec {
                code: "const pattern = /unicorn/; const completed = pattern[\"sticky\"];",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 34)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => string} */ const isReady = ((): boolean => true)!;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "declare function useRef<T>(value: T): {current: T}; const hasConsentRef = useRef(\"no\");",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 59)],
            },
            InvalidSpec {
                code: "const pattern = new RegExp(\"unicorn\"); const completed = pattern.multiline;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 46)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {boolean} */ const isReady = ((): string => \"text\")!;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "declare function useRef<T>(value: T): {current: T}; const hasConsent = useRef(false);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 59)],
            },
            InvalidSpec {
                code: "const completed = new RegExp(\"unicorn\").unicodeSets;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @param {() => boolean} isReady */ function run(isReady = ((): string => \"text\")!) {}",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "declare function useRef<T>(value: T): {current: T}; const isHandlerRef = useRef(() => true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 59)],
            },
            InvalidSpec {
                code: "const completed = \"unicorn\".isWellFormed();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => string} */ const isReady = ((): boolean => true) satisfies Function;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "declare function useRef<T>(value: T): {current: T}; const isPredicate = () => true; const isHandlerRef = useRef(isPredicate);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 91)],
            },
            InvalidSpec {
                code: "const text = \"unicorn\"; const completed = text.includes(\"corn\");",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 31)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {boolean} */ const isReady = ((): string => \"text\") satisfies Function;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "declare function useRef<T>(value: T): {current: T}; let hasConsentRef = useRef(false); hasConsentRef = \"yes\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 57)],
            },
            InvalidSpec {
                code: "function getCompleted() { return true; } const completed = getCompleted();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10), ("consistent-boolean-name", 1, 48)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @param {() => boolean} isReady */ function run(isReady = ((): string => \"text\") satisfies Function) {}",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function ref<T>(value: T): Ref<T>; const isBranch = ref(\"main\");",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 78)],
            },
            InvalidSpec {
                code: "const getCompleted = function () { return progress === 100; }; const completed = getCompleted();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7), ("consistent-boolean-name", 1, 70)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => string} */ const isReady = (): boolean => true;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function ref<T>(value: T): Ref<T>; const isHandler = ref(() => true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 78)],
            },
            InvalidSpec {
                code: "const text = `unicorn`; const completed = text.startsWith(\"uni\");",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 31)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => string} */ const isReady = (): unknown => source;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function ref<T>(value: T): Ref<T>; const isPredicate = () => true; const isHandler = ref(isPredicate);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 110)],
            },
            InvalidSpec {
                code: "const text = \"unicorn\"; const completed = text.isWellFormed();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 31)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => string} */ const isReady = (): boolean | undefined => source;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Readonly<Ref<T>>; const hasDepartment = computed(() => \"sales\");",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 100)],
            },
            InvalidSpec {
                code: "const text = \"unicorn\"; const completed = text[\"isWellFormed\"]();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 31)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "type Result = boolean; /** @type {function(): string} */ const isReady = (): Result => source;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Ref<T>; declare const getDepartment: () => string; const hasDepartment = computed(getDepartment);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 133)],
            },
            InvalidSpec {
                code: "const getCompleted = () => progress === 100; const completed = getCompleted();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7), ("consistent-boolean-name", 1, 52)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => boolean} */ const isReady = (((): boolean => true) satisfies (() => boolean))!;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Readonly<Ref<T>>; const hasDepartment = computed(async () => true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 100)],
            },
            InvalidSpec {
                code: "const completed = condition ? true : false;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {boolean} */ const isReady = (): string => \"text\";",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Readonly<Ref<T>>; const hasDepartment = computed((function* () { yield true; }) as () => boolean);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 100)],
            },
            InvalidSpec {
                code: "const completed = (doSomething(), true);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {unknown} */ const isReady = (): boolean => true;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Readonly<Ref<T>>; const getDepartment = async () => true; const hasDepartment = computed(getDepartment);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 100), ("non-boolean-prefix", 1, 140)],
            },
            InvalidSpec {
                code: "const completed = true;\n\nconst task = {completed};",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {string} */ const value = true; const isReady = (0, value);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[InvalidSpec {
            code: "const completed = true;\n\nfunction foo() {\n\tconst isCompleted = false;\n\tconst hasCompleted = false;\n\tconst canCompleted = false;\n\tconst shouldCompleted = false;\n\tconst wasCompleted = false;\n\tconst didCompleted = false;\n\tconst willCompleted = false;\n\treturn completed;\n}",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 7), ("consistent-boolean-name", 3, 10)],
        }],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {{}} */ const isReady = true;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Readonly<Ref<T>>; const hasDepartment = computed(true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 100)],
            },
            InvalidSpec {
                code: "const completed = true;",
                file_name: "file.ts",
                options: Some("{\"prefixes\":{\"tracks\":true}}"),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @param {{}} isReady */ function run(isReady = true) {}",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Readonly<Ref<T>>; const hasDepartment = computed(() => () => true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 100)],
            },
            InvalidSpec {
                code: "function completed() { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @returns {{}} */ function isReady() { return true; }",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function ref<T>(value: T): Ref<T>; let isBranch = ref(false); isBranch = ref(true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 76)],
            },
            InvalidSpec {
                code: "const completed = () => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "const isReady: {} = true;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function vueRef<T>(value: T): Ref<T>; const isBranch = vueRef(false);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 81)],
            },
            InvalidSpec {
                code: "const completed = function () { return progress === 100; };",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "function run(isReady: {} = true) {}",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare const Vue: {ref<T>(value: T): Ref<T>}; const isBranch = Vue.ref(false);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 82)],
            },
            InvalidSpec {
                code: "namespace Foo { export type BooleanAlias = boolean; } const completed: Foo.BooleanAlias = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 61)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "function isReady(): {} { return true; }",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function vueComputed<T>(getter: () => T): Ref<T>; const hasDepartment = vueComputed(() => true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 93)],
            },
            InvalidSpec {
                code: "const completed: boolean = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "/** @type {() => boolean} */ const isReady = source; const useIsReady = isReady;",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare const Vue: {computed<T>(getter: () => T): Ref<T>}; const hasDepartment = Vue.computed(() => true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 94)],
            },
            InvalidSpec {
                code: "declare const completed: boolean;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 15)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @returns {Array<Promise<boolean>>} */ function isReady() { return source; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 52)],
            },
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function shallowRef<T>(value: T): Ref<T>; const isBranch = shallowRef(false);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 85)],
            },
            InvalidSpec {
                code: "const completed: true = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @returns {() => Promise<boolean>} */ function isReady() { return source; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 51)],
            },
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(options: {get(): T; set(value: T): void}): Ref<T>; const hasDepartment = computed({get: () => true, set() {}});",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 115)],
            },
            InvalidSpec {
                code: "const completed: true | false = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @returns {{task: Promise<boolean>}} */ function isReady() { return source; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 53)],
            },
            InvalidSpec {
                code: "interface Ref<T> {value: T} declare function computed<T>(getter: () => T): Readonly<Ref<T>>; let hasDepartment = computed(() => true); hasDepartment = computed(() => false);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 98)],
            },
            InvalidSpec {
                code: "type BooleanAlias = boolean; const completed: BooleanAlias = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 36)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @type {{(): boolean; (value: string): string}} */ let isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 59)],
            },
            InvalidSpec {
                code: "function download(completed?: boolean) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 19)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @type {{(): () => boolean}} */ let isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 40)],
            },
            InvalidSpec {
                code: "const completed = Array.isArray?.(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @type {{readonly(): boolean}} */ let isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 42)],
            },
            InvalidSpec {
                code: "const Array = {isArray() { return \"yes\"; }}; const completed = Array.isArray(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 52)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @type {string} */ let isReady;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 27)],
            },
            InvalidSpec {
                code: "const Number = {isFinite() { return \"yes\"; }}; const completed = Number.isFinite(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 54)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @type {Array<boolean>} */ let isReady;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 35)],
            },
            InvalidSpec {
                code: "const Set = class { has() { return \"yes\"; } }; const set = new Set(); const completed = set.has(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 77)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @param {string} isReady */ function run(isReady) {}",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 45)],
            },
            InvalidSpec {
                code: "const Set = class { isSubsetOf() { return \"yes\"; } }; const set = new Set(); const completed = set.isSubsetOf(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 84)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "/** @returns {string} */ function isReady() { return true; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("non-boolean-prefix", 1, 35)],
            },
            InvalidSpec {
                code: "const Map = class { has() { return \"yes\"; } }; const map = new Map(); const completed = map.has(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 77)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Id<T> = T; type Value<T> = Id<T>; function f(completed: Value<Value<boolean>>, isReady: Value<Value<string>>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 51), ("non-boolean-prefix", 1, 85)],
            },
            InvalidSpec {
                code: "interface Predicate { (): boolean; (value: string): Promise<boolean>; } declare const check: Predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 87)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Id<T> = T; type Value<T> = Id<Id<T>>; function f(completed: Value<Value<boolean>>, isReady: Value<Value<string>>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 55), ("non-boolean-prefix", 1, 89)],
            },
            InvalidSpec {
                code: "var check = async () => true; var check; const value = check;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 48)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Id<T> = T; type Fn<A, B> = () => Id<A> | Id<B>; type Both<T> = Fn<T, T>; function f(completed: Both<boolean>, isReady: Both<string>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 90), ("non-boolean-prefix", 1, 116)],
            },
            InvalidSpec {
                code: "interface Loader { (): Promise<boolean>; name: string } declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 96)],
            },
        ],
    },
];

#[test]
fn unicorn_consistent_boolean_name_main_part_3() {
    run_batches(MAIN_BATCHES_3);
}

const MAIN_BATCHES_4: &[BatchSpec] = &[
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Id<A> = A; type Inner<A, B> = A; type Outer<B> = Inner<() => Id<B>, B>; function f(completed: Outer<boolean>, isReady: Outer<string>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 89), ("non-boolean-prefix", 1, 116)],
            },
            InvalidSpec {
                code: "declare const Vue: {computed<T>(getter: () => T): {value: T}}; const computed = Vue.computed; const hasReady = computed(() => true);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 101)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Id<A> = A; type Inner<A, B> = A; type Outer<B> = Inner<{(): Promise<Id<B>>}, B>; function f(completed: Outer<boolean>, isReady: Outer<string>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 98), ("non-boolean-prefix", 1, 125)],
            },
            InvalidSpec {
                code: "type Box<T> = () => T; declare function load(): Box<boolean>; const value = load();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 69)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Fn<A, B> {(): Promise<B>} function f<A, B>(g: Fn<B, A>, isReady: Fn<B, A>, concrete: Fn<string, boolean>, isText: Fn<boolean, string>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 86), ("non-boolean-prefix", 1, 117)],
            },
            InvalidSpec {
                code: "const RegExp = class { test() { return \"yes\"; } }; const pattern = new RegExp(\"unicorn\"); const completed = pattern.test(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 97)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Fn<A, B> = () => B; type Swapped<A, B> = Fn<B, A>; function f(g: Swapped<boolean, string>, isReady: Swapped<string, boolean>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 68), ("non-boolean-prefix", 1, 97)],
            },
            InvalidSpec {
                code: "const set = new Set(); const completed = set?.has(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Id<T> = T; type Fn<A, B> = () => B; function f(g: Fn<Id<string>, Id<Id<boolean>>>, isReady: Fn<Id<boolean>, Id<Id<string>>>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 53), ("non-boolean-prefix", 1, 89)],
            },
            InvalidSpec {
                code: "const completed = value instanceof Error;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady = () => \"yes\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const completed = Boolean(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady = async () => \"yes\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const completed = isFinite(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isReady() {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "const completed = isNaN(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isReady() { return \"yes\"; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "const completed = !value;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "async function isReady() { return \"yes\"; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 16)],
            },
            InvalidSpec {
                code: "const completed = Array.isArray(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function* isReady() { yield true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 11)],
            },
            InvalidSpec {
                code: "const completed = ArrayBuffer.isView(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "async function* isReady() { yield true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 17)],
            },
            InvalidSpec {
                code: "const completed = Number.isFinite(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isReady() { return () => true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "const completed = Number.isInteger(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady = () => () => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const completed = Number.isNaN(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isPredicate = () => true; function isReady() { return isPredicate; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 42)],
            },
            InvalidSpec {
                code: "const completed = Number.isSafeInteger(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isPredicate() { return true; } function isReady() { return isPredicate; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 50)],
            },
            InvalidSpec {
                code: "const completed = Object.is(value, otherValue);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isReady() { return condition ? () => true : () => false; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "const set = new Set(); const completed = set.has(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "let predicate; function isReady() { return (predicate = () => true); }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 25)],
            },
            InvalidSpec {
                code: "const weakSet = new WeakSet(); const completed = weakSet.has(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 38)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isReady() { return (doSomething(), () => true); }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "const completed = /unicorn/.test(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady = () => {};",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const pattern = /unicorn/; const completed = pattern.test(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 34)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isReady() { return; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "const pattern = new RegExp(\"unicorn\"); const completed = pattern.test(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 46)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "let isReady = true; isReady = \"yes\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 5)],
            },
            InvalidSpec {
                code: "function completed(value) { return value === true; } completed(true);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady = true; const hasAccess = true; const completed = isReady && hasAccess;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 53)],
            },
            InvalidSpec {
                code: "type Base = (() => Promise<boolean>) & {name: string}; interface Loader extends Base {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 128)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady = true; const hasAccess = true; const completed = isReady || hasAccess;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 53)],
            },
            InvalidSpec {
                code: "namespace ns { export interface Base {} } interface Inner extends ns.Base { (): Promise<boolean> } type Alias = Inner; interface Loader extends Alias {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 193)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady = true; function foo() { const completed = isReady; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 46)],
            },
            InvalidSpec {
                code: "declare function load(): (() => Promise<boolean>) & (() => Promise<boolean>); const value = load();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 85)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const completed = value as () => boolean;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const isReady: () => () => boolean = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const completed = value as boolean;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "function isReady(): () => boolean { return () => true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const completed = value as unknown as boolean;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "type Predicate = () => boolean; function isReady(): Predicate { return getReady; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 42)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const completed = <boolean>value;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "type Predicate = () => () => boolean; const isReady: Predicate = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 45)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const completed = value satisfies boolean;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "const isReady: string = \"yes\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady: boolean = true; const completed = isReady!;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 38)],
            },
            InvalidSpec {
                code: "type Base<T> = T; interface Loader extends Base<() => Promise<boolean>> {} declare function load(): Loader; const value = load();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 115)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function check(value: unknown): value is string { return typeof value === \"string\"; } const completed = check(value);",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10), ("consistent-boolean-name", 1, 93)],
            },
            InvalidSpec {
                code: "const isReady: () => string = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "class Task { constructor(readonly completed = false) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 35)],
            },
            InvalidSpec {
                code: "const isReady = true as string;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "function isCheck(): (() => boolean) & {name: string} { return value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "class Task { constructor(public completed = value === true) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 33)],
            },
            InvalidSpec {
                code: "const isReady = (): string => true as string;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "class Task { constructor(public completed: boolean) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 33)],
            },
            InvalidSpec {
                code: "const isReady = (value === true) as string;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function completed(): boolean {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "const isReady = value as Promise<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare function completed(): boolean;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 18)],
            },
            InvalidSpec {
                code: "const isReady = value satisfies Promise<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function completed(): boolean; function completed() { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "interface Predicate { (): string; } const isReady: Predicate = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 43)],
            },
            InvalidSpec {
                code: "async function isLoad(): { (): boolean } { return value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 16)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function completed(): boolean; function completed(value: unknown): boolean; function completed(value?: unknown) { if (value) { return true; } return false; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
            InvalidSpec {
                code: "type Predicate = {(): string}; const isReady: Predicate = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 38)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isPredicate(): boolean; function isPredicate() { return true; } const completed = isPredicate();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 80)],
            },
            InvalidSpec {
                code: "interface Options {value: string} const isReady: Options = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 41)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isPredicate(): boolean;\nfunction isPredicate(value: unknown): boolean;\nfunction isPredicate(value?: unknown) {\n\tif (value) {\n\t\treturn true;\n\t}\n\treturn false;\n}\nconst completed = isPredicate();",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 9, 7)],
            },
            InvalidSpec {
                code: "type Alias = string; type Value = Alias; { type Alias = boolean; const isReady: Value = \"yes\"; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 72)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const completed = (): boolean => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "type Options = {value: string}; const isReady: Options = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 39)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const completed: () => boolean = getCompleted;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
            InvalidSpec {
                code: "interface Options {value: string} declare const value: Options; const isReady = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 71)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const isPredicate: () => boolean; const completed = isPredicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 49)],
            },
            InvalidSpec {
                code: "type Options = {value: string}; declare const value: Options; const isReady = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 69)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate = () => boolean; const completed: Predicate = getCompleted;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 39)],
            },
            InvalidSpec {
                code: "async function isReady(): Promise<string> {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 16)],
            },
            InvalidSpec {
                code: "function useFlag(value: string): boolean; function useFlag(value: number): boolean; function useFlag(value: any) { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
];

#[test]
fn unicorn_consistent_boolean_name_main_part_4() {
    run_batches(MAIN_BATCHES_4);
}

const MAIN_BATCHES_5: &[BatchSpec] = &[
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate = {(): boolean}; const completed: Predicate = getCompleted;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 39)],
            },
            InvalidSpec {
                code: "const isReady = async (): Promise<string> => \"yes\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "function valid<T extends boolean>(value: T): T { return value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Predicate { (): boolean; } const completed: Predicate = getCompleted;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 44)],
            },
            InvalidSpec {
                code: "async function isReady(): Promise<() => boolean> { return () => true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 16)],
            },
            InvalidSpec {
                code: "function isValid<T extends string>(value: T): T { return value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Predicate { (): boolean; readonly description: string; } const completed: Predicate = getCompleted;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 74)],
            },
            InvalidSpec {
                code: "const isReady = async (): Promise<() => boolean> => () => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "function valid<T extends boolean>(value: T): T | false { return value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Alias = boolean; type Value = Alias; { type Alias = string; const completed: Value = true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 72)],
            },
            InvalidSpec {
                code: "type ReturnValue = string; interface Predicate { (): ReturnValue; } { type ReturnValue = boolean; const isReady: Predicate = getReady; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 105)],
            },
            InvalidSpec {
                code: "function isValid(value: string): Promise<boolean>; function isValid(value: number): Promise<boolean>; async function isValid(value: any) { return true; } const check = isValid;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 161)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type ReturnValue = boolean; interface Predicate { (): ReturnValue; } { type ReturnValue = string; const completed: Predicate = getCompleted; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 105)],
            },
            InvalidSpec {
                code: "function isReady(): Promise<() => boolean>;\nasync function isReady() {\n\treturn () => true;\n}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "function isValid<T extends string>(value: T): T | boolean { return value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type ReturnValue = boolean; type Predicate = {(): ReturnValue}; { type ReturnValue = string; const completed: Predicate = getCompleted; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 100)],
            },
            InvalidSpec {
                code: "function isReady(): Promise<string>;\nasync function isReady() {\n\treturn \"yes\";\n}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "function valid<T extends boolean>(value: T): T | undefined { return value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type ReturnValue = string; type Predicate = {(): ReturnValue}; { type ReturnValue = boolean; const isReady: Predicate = getReady; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 100)],
            },
            InvalidSpec {
                code: "function isRun<T extends boolean>(value: T) { const completed = value; return completed; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 53)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function* isReady(): Generator<boolean> { yield true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 11)],
            },
            InvalidSpec {
                code: "declare const options: {enabled: boolean}; const completed = options.enabled;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 50)],
            },
            InvalidSpec {
                code: "type Base = () => Promise<boolean>; interface Loader extends Base {} declare const value: Loader;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 84)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function isReady(): AsyncGenerator<boolean>;\nasync function* isReady() {\n\tyield true;\n}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
            InvalidSpec {
                code: "type BooleanAlias = boolean; declare const isEnabled: BooleanAlias; const completed = isEnabled;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 75)],
            },
            InvalidSpec {
                code: "function valid(value: string): boolean; function valid(value: number): Promise<boolean>; function valid(value: unknown): boolean | Promise<boolean> { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady: Promise<boolean> = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "let completed = true; completed &&= false;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 5)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady: PromiseLike<boolean> = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "const completed = true;",
                file_name: "file.ts",
                options: Some("{\"checkVariables\":\"always\"}"),
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady: Promise<boolean> | undefined = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "type Result<T> = PromiseLike<T>; async function completed(): Result<boolean> {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 49)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type ReadyPromise = Promise<boolean>; const isReady: ReadyPromise = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 45)],
            },
            InvalidSpec {
                code: "type Predicate<T> = {(): PromiseLike<T>}; const completed: Predicate<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 49)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const isReady: Promise<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 15)],
            },
            InvalidSpec {
                code: "type Predicate<T> = () => T; const completed: Predicate<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 36)],
            },
            InvalidSpec {
                code: "/** @param {boolean} value Keep value here. */ function run(value) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":true,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false,\"is\":false,\"accepts\":true},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 61)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function foo(isReady: Promise<boolean> | undefined) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 14)],
            },
            InvalidSpec {
                code: "interface Predicate<T> { (): T; } const completed: Predicate<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 41)],
            },
            InvalidSpec {
                code: "/** @param {boolean} value */ export default function run(value) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 59)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const value: Promise<boolean>; const isReady = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 46)],
            },
            InvalidSpec {
                code: "interface Base<T> { (): T; } interface Predicate<T> extends Base<T> {} const completed: Predicate<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 78)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const getReady: () => () => boolean; const isReady = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 52)],
            },
            InvalidSpec {
                code: "async function completed(): Promise<boolean> {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 16)],
            },
            InvalidSpec {
                code: "function isValid<T extends string>(value: T): T | undefined { return value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function run<T extends string>(value: T) { const isReady = value; return isReady; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 50)],
            },
            InvalidSpec {
                code: "type Result = Promise<boolean>; const completed = async (): Result => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 39)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "let isReady = true; isReady++;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 5)],
            },
            InvalidSpec {
                code: "type Result = Promise<boolean>;\ndeclare const isCondition: boolean;\nasync function completed(): Result {\n\tif (isCondition) {\n\t\treturn false;\n\t}\n\treturn true;\n}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 3, 16)],
            },
            InvalidSpec {
                code: "function ready<T extends boolean>(value: T) { const isResult = value; return isResult; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "let isReady = true; isReady += false;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 5)],
            },
            InvalidSpec {
                code: "type Result<T> = Promise<T>; async function completed(): Result<boolean> {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 45)],
            },
            InvalidSpec {
                code: "/** @param {boolean} value */ function run(value) { function child(value) { consume(value); } consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "let isReady = true; isReady &&= \"yes\";",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 5)],
            },
            InvalidSpec {
                code: "type Result<T> = Promise<T>; type Outer<T> = Result<T>; async function completed(): Outer<boolean> {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 72)],
            },
            InvalidSpec {
                code: "/** @param {boolean} value */ function run(value) { return <Child value={value} />; }",
                file_name: "react.tsx",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "let isReady = true; for (isReady in {value: true}) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 5)],
            },
            InvalidSpec {
                code: "interface Inner<T> { (): Promise<T>; } type Outer<T> = Inner<T>; const completed: Outer<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 72)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const Vue: {ref<T>(value: T): {value: T}}; const {ref} = Vue; const isReady = ref(false);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 77)],
            },
            InvalidSpec {
                code: "const completed: () => Promise<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const Vue: {ref<T>(value: T): {value: T}}; const ref = Vue.ref; const isReady = ref(false);",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 79)],
            },
            InvalidSpec {
                code: "function completed(): Promise<boolean>; async function completed() {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 10)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "for (const isReady in {value: true}) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 12)],
            },
            InvalidSpec {
                code: "type Predicate<T> = () => Promise<T>; const completed: Predicate<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 45)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result = string; interface Predicate {(): Result;} { type Result = Promise<boolean>; const isReady: Predicate = value; }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 97)],
            },
            InvalidSpec {
                code: "type Value<T> = T; declare const completed: Value<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 34)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "function download(isReady = \"yes\") {}",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"prohibit\"}"),
                errors: &[("non-boolean-prefix", 1, 19)],
            },
            InvalidSpec {
                code: "interface Predicate<T> { (): Promise<T>; } const completed: Predicate<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 50)],
            },
            InvalidSpec {
                code: "/** @param {unknown} [value] */ function run(value /* keep */ ?: boolean) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 46)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady: () => (() => boolean) | Promise<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "type Box<T> = T; interface Base<T> { (): T; } interface Predicate<T> extends Base<Box<T>> {} declare const completed: Predicate<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 108)],
            },
            InvalidSpec {
                code: "/** @param {boolean} value */ function run(value, isNext = value) { consume({value, isNext}); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 44)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Predicate { (): () => boolean; } const isReady: Predicate = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 50)],
            },
            InvalidSpec {
                code: "type Value<T = boolean> = T; declare const completed: Value;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 44)],
            },
            InvalidSpec {
                code: "declare const task: {ready(value: string): boolean; ready(value: number): Promise<boolean>}; const ready = task.ready;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 100)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady: {(): () => boolean} = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 7)],
            },
            InvalidSpec {
                code: "type Wrapper<T> = T & {description: string}; type Predicate = Wrapper<() => Promise<boolean>>; declare const completed: Predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 110)],
            },
            InvalidSpec {
                code: "/** @param {boolean} value */ function run(/** @type {boolean} */ value) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 67)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result = Promise<string>;\ndeclare const isCondition: boolean;\nasync function isReady(): Result {\n\tif (isCondition) {\n\t\treturn \"no\";\n\t}\n\treturn \"yes\";\n}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 3, 16)],
            },
            InvalidSpec {
                code: "type Value<T> = T; declare const completed: Value<boolean> | false;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 34)],
            },
            InvalidSpec {
                code: "/** @arg {Boolean} value A value. */ const run = value => consume(value);",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 50)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "async function isReady(): Promise<boolean> {} const completed = isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 53)],
            },
            InvalidSpec {
                code: "/** @argument {boolean=} value */ function run(value) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 48)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "const isReady = async (): Promise<boolean> => true; const completed = isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 59)],
            },
            InvalidSpec {
                code: "/** @param {boolean} [value = false] Keep value in the description. */ function run(value) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 85)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const isReady: () => Promise<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 15)],
            },
            InvalidSpec {
                code: "type Result<T> = T extends string ? string : boolean; declare const value: Result<boolean>; const completed = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 69), ("consistent-boolean-name", 1, 99)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = Promise<T>; async function isReady(): Result<string> {}",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 45)],
            },
            InvalidSpec {
                code: "class Task { constructor(public completed: boolean = false) { this.completed = completed; } }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 33)],
            },
            InvalidSpec {
                code: "/** @param {boolean} [value=\"[value]\"] */ function run(value) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 56)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Base<T> = {(): Promise<T>}; interface Predicate<T> extends Base<T> {} const completed: Predicate<boolean> = getReady; const isReady: Predicate<string> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 82), ("non-boolean-prefix", 1, 130)],
            },
            InvalidSpec {
                code: "/** 😀\n * @param {(true | false)} value\n * Keep value here.\n */ function run(value) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 4, 18)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Inner<T> = {(): Promise<T>}; type Base<T> = Inner<T>; interface Predicate<T> extends Base<T> {} const completed: Predicate<boolean> = getReady; const isReady: Predicate<string> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 108), ("non-boolean-prefix", 1, 156)],
            },
            InvalidSpec {
                code: "/**\r\n * @param {\r\n * Boolean\r\n * } value Description.\r\n */\r\nconst run = function (value) {\r\n    consume(value);\r\n};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 6, 23)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Parent<T> { (): Promise<T>; } type Base<T> = Parent<T>; interface Predicate<T> extends Base<T> {} const completed: Predicate<boolean> = getReady; const isReady: Predicate<string> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 115), ("non-boolean-prefix", 1, 163)],
            },
            InvalidSpec {
                code: "const task = {/** @param {!boolean} value */ run(value) { consume(value); }};",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 50)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Parent<T> { (): Promise<T>; } interface Child<T> extends Parent<T> {} type Base<T> = Child<T>; interface Predicate<T> extends Base<T> {} const completed: Predicate<boolean> = getReady; const isReady: Predicate<string> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 154), ("non-boolean-prefix", 1, 202)],
            },
            InvalidSpec {
                code: "class Task { /** @param {true | false} value */ run(value) { consume(value); } }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 53)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate<T> = {(): PromiseLike<T>}; const isReady: Predicate<string> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 49)],
            },
            InvalidSpec {
                code: "async function completed() { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 16)],
            },
            InvalidSpec {
                code: "/** @param {string} other\n * @param {boolean} value\n */ function run(other, value) { consume({value}, other); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 3, 25)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate<T> = (() => Promise<T>) & {description: string}; const completed: Predicate<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 71)],
            },
            InvalidSpec {
                code: "class Task { constructor(public isReady: string) {} }",
                file_name: "file.ts",
                options: Some("{\"checkArguments\":\"prohibit\",\"checkFields\":\"never\"}"),
                errors: &[("non-boolean-prefix", 1, 33)],
            },
            InvalidSpec {
                code: "/** @param {Array<{matches(value: string): boolean}>} values */ function run(values) { const ready = values.some(predicate); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 94)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate<T> = (() => T) & {description: string}; const completed: Predicate<boolean> = getReady; const isReady: Predicate<string> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 62), ("non-boolean-prefix", 1, 110)],
            },
            InvalidSpec {
                code: "/** @type {Array<} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 29)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate<T> = (() => PromiseLike<T>) & {description: string}; const completed: Predicate<boolean> = getReady; const isReady: Predicate<string> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 75), ("non-boolean-prefix", 1, 123)],
            },
            InvalidSpec {
                code: "/** @type {boolean |} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 32)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate = (() => Promise<boolean>) & ((value: string) => Promise<boolean>); declare const completed: Predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 98)],
            },
            InvalidSpec {
                code: "type Inner<T, U = T> = U; type Outer<T> = Inner<string>; declare const isReady: Outer<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 72)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate = (() => Promise<boolean>) & (() => string); declare const isReady: Predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 75)],
            },
            InvalidSpec {
                code: "type Result<T> = T extends string ? string : boolean; declare const completed: Result<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 69)],
            },
            InvalidSpec {
                code: "/** @type {boolean &} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 32)],
            },
        ],
    },
];

#[test]
fn unicorn_consistent_boolean_name_main_part_5() {
    run_batches(MAIN_BATCHES_5);
}

const MAIN_BATCHES_6: &[BatchSpec] = &[
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends string ? string : boolean; interface Predicate<T> { (): Result<T>; } declare const completed: Predicate<boolean>; declare const isReady: Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 111), ("non-boolean-prefix", 1, 156)],
            },
            InvalidSpec {
                code: "/** @type {boolean string} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 37)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "namespace Api { export interface Predicate<T> { (): Promise<T>; } } declare const completed: Api.Predicate<boolean>; declare const isReady: Api.Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 83), ("non-boolean-prefix", 1, 132)],
            },
            InvalidSpec {
                code: "/** @type {keyof Task} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 33)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends string ? Promise<string> : Promise<boolean>; interface Predicate<T> { (): Result<T>; } declare const completed: Predicate<boolean>; declare const isReady: Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 129), ("non-boolean-prefix", 1, 174)],
            },
            InvalidSpec {
                code: "/** @type {typeof task} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 34)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends string ? Promise<string> : Promise<boolean>; interface Predicate<T> { (): Result<T>; (value: number): Promise<string>; } declare const isReady: Predicate<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 163)],
            },
            InvalidSpec {
                code: "const completed = async () => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 7)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends string ? Promise<boolean> | undefined : Promise<string> | undefined; interface Predicate<T> { (): Result<T>; } declare const completed: Predicate<string>; declare const isReady: Predicate<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 197)],
            },
            InvalidSpec {
                code: "/** @type {Task[\"ready\"]} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 36)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends string ? PromiseLike<string> : PromiseLike<boolean>; interface Predicate<T> { (): Result<T>; } declare const completed: Predicate<boolean>; declare const isReady: Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 137), ("non-boolean-prefix", 1, 182)],
            },
            InvalidSpec {
                code: "/** @type {function(,): boolean} */ const value = () => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 43)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends string ? PromiseLike<boolean> | undefined : PromiseLike<string> | undefined; interface Predicate<T> { (): Result<T>; } declare const completed: Predicate<string>; declare const isReady: Predicate<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 205)],
            },
            InvalidSpec {
                code: "/** @type {(value:: string) => boolean} */ const value = () => true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 50)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Base<T> { (): Promise<T>; } interface Predicate<T> extends Base<T> {} const completed: Predicate<boolean> = getReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 87)],
            },
            InvalidSpec {
                code: "let isReady = null; isReady = 1;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 5)],
            },
            InvalidSpec {
                code: "/** @type {Array<function(,): boolean>} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 50)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Base<T> { (): Promise<T>; } interface Predicate<T> extends Base<T> {} declare const isReady: Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 95)],
            },
            InvalidSpec {
                code: "/** @type {{ready: }} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 32)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Box<T> = T; interface Base<T> { (): T; } interface Predicate<T> extends Base<Box<T>> {} declare const isReady: Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 108)],
            },
            InvalidSpec {
                code: "type Value = Promise<boolean>; function f(completed: {(): Value & {}; (value: string): Value & {}}) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 43)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Box<T> = T; interface Base<T> { (): T; } interface Predicate<T> extends Base<Box<T> | false> {} declare const completed: Predicate<boolean>; declare const isReady: Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 116), ("non-boolean-prefix", 1, 161)],
            },
            InvalidSpec {
                code: "/** @type {Array<{ready: }>} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 39)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Box<T> = T; interface Base<T> { (): Promise<T>; } interface Predicate<T> extends Base<Box<T>> {} declare const completed: Predicate<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 117)],
            },
            InvalidSpec {
                code: "/** @type {`ready`} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 30)],
            },
            InvalidSpec {
                code: "/** @type {{.5: boolean}} */ let isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 34)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Box<T> = T; interface Base<T> { (): Promise<T>; } interface Predicate<T> extends Base<Box<T>> {} declare const isReady: Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 117)],
            },
            InvalidSpec {
                code: "/** @type {Array<`ready`>} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 37)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Identity<T> = T; type Compose<T> = Identity<T>; type Outer<T> = Compose<Identity<T>>; declare const completed: Outer<boolean>; declare const isReady: Outer<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 106), ("non-boolean-prefix", 1, 147)],
            },
            InvalidSpec {
                code: "/** @returns {boolean |} */ function value() { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 38)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Identity<T> = T; type Result<T> = Promise<Identity<T>>; async function completed(): Result<boolean> {} async function isReady(): Result<string> {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 77), ("non-boolean-prefix", 1, 124)],
            },
            InvalidSpec {
                code: "/** @callback Check\n * @param {boolean} value */ function run(value = false) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 2, 43)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Value<T> = T; declare const isReady: Value<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 34)],
            },
            InvalidSpec {
                code: "interface Predicate {(): boolean} interface Alias extends Predicate {} { interface Predicate extends Alias {} function f(completed: Predicate) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 122)],
            },
            InvalidSpec {
                code: "/** @param {boolean} [value].ready */ function run(value = false) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 52)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends string ? string : boolean; declare const isReady: Result<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 69)],
            },
            InvalidSpec {
                code: "interface Predicate {(): Promise<boolean>} interface Alias extends Predicate {} { interface Predicate extends Alias {} function f(completed: Predicate) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 131)],
            },
            InvalidSpec {
                code: "/** @overload\n * @param {boolean} value */ function run(value = false) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 2, 43)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Result<T> = T extends string ? string : boolean; type Outer<T> = Result<T>; declare const completed: Outer<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 96)],
            },
            InvalidSpec {
                code: "interface BooleanResult {(): Promise<boolean | undefined>} interface StringResult {(): string} interface Predicate extends BooleanResult, StringResult {} declare const isReady: Predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 169)],
            },
            InvalidSpec {
                code: "/** @param value Description mentioning value. */ function run(value = false) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 64)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate<T> = () => T; declare const isReady: Predicate<string>;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 44)],
            },
            InvalidSpec {
                code: "type Value = Promise<boolean>; type Alias = Value; { type Value = Alias; async function completed(): Value & {} { throw new Error(); } }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 89)],
            },
            InvalidSpec {
                code: "/** @arg [value=false] */ function run(value = false) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 40)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Value<T> = T; type BooleanValue = Value<boolean>; declare const completed: BooleanValue;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 70)],
            },
            InvalidSpec {
                code: "interface BooleanResult {(): Promise<boolean | undefined>} interface StringResult {(): string} interface Predicate extends BooleanResult {} interface Predicate extends StringResult {} declare const isReady: Predicate;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 199)],
            },
            InvalidSpec {
                code: "/**\r\n * @argument [value = false] Preserve value.\r\n */\r\nfunction run(value = false) {\r\n  consume(value);\r\n}",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 4, 14)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Value<T> = T; function completed(): Value<boolean> { return true; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 29)],
            },
            InvalidSpec {
                code: "declare const isReady: {(): Promise<boolean | undefined>; (): string};",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 15)],
            },
            InvalidSpec {
                code: "/** @param value */ function run(value: boolean) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 34)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const isReady: () => Promise<boolean>; const completed = isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 54)],
            },
            InvalidSpec {
                code: "/** @type {Array<T extends boolean ? string : number>} */ const value = true;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 65)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate = () => Promise<boolean>; declare const isReady: Predicate; const completed = isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 82)],
            },
            InvalidSpec {
                code: "function run(/** @type {boolean=} */ value) { consume(value); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 38)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Predicate { (): Promise<boolean>; } declare const isReady: Predicate; const completed = isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 87)],
            },
            InvalidSpec {
                code: "/** @param {boolean} [value = false] Keep value. */ task.run = function (value, isValue) { consume(value, isValue); };",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 74)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare const isReady: () => PromiseLike<boolean>; const completed = isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 58)],
            },
            InvalidSpec {
                code: "/** @arg {Boolean} value */ module.exports = value => consume({value});",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\"}",
                ),
                errors: &[("consistent-boolean-name", 1, 46)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Predicate<T> { value: string; } interface Predicate<T> { (): T; } declare const completed: Predicate<boolean>;",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 91)],
            },
            InvalidSpec {
                code: "const predicate: (() => Promise<boolean>) | string = () => Promise.resolve(true); const available = predicate; const isReady = available;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 118)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Id<T> = T; type Value<T> = Id<Id<T>>; function f(completed: Value<boolean>, isReady: Value<string>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 55), ("non-boolean-prefix", 1, 82)],
            },
            InvalidSpec {
                code: "const /** @type {boolean} */ value = source, other = source;",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 30)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface First<T> extends Second<T> {} interface Second<T> extends First<T> {(): T} function f(completed: First<boolean>, isReady: First<string>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 97), ("non-boolean-prefix", 1, 124)],
            },
            InvalidSpec {
                code: "/** @param {(is: string) => boolean} ready */ function run(ready) { consume(ready(\"value\")); }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
                ),
                errors: &[("consistent-boolean-name", 1, 60)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface First<T> extends Second<T> {} interface Second<T> extends First<T> {(): Promise<T>} function f(completed: First<boolean>, isReady: First<string>) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 106), ("non-boolean-prefix", 1, 133)],
            },
            InvalidSpec {
                code: "/** @type {string} */ const value = true; const isAlias = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 49)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Predicate {(): string} interface Alias extends Predicate {} { interface Predicate extends Alias {} function f(isReady: Predicate) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 121)],
            },
            InvalidSpec {
                code: "type Id<T> = T; async function completed(): Id<Id<Promise<boolean>>> & {} { throw new Error(); }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 32)],
            },
            InvalidSpec {
                code: "/** @type {string} */ const value = true; const first = value; const isAlias = first;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 70)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate = () => boolean; type Alias = Predicate; { type Predicate = Alias; type Derived = Predicate; interface Callable extends Derived {} function f(completed: Callable) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 158)],
            },
            InvalidSpec {
                code: "declare function computed<T>(getter: () => T): {value: T}; const isReady = computed((): Promise<boolean> => Promise.resolve(true));",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 66)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate = () => string; type Alias = Predicate; { type Predicate = Alias; type Derived = Predicate; interface Callable extends Derived {} function f(isReady: Callable) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 157)],
            },
            InvalidSpec {
                code: "/** @type {unknown} */ const value = \"text\"; const isAlias = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 52)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Predicate = () => Promise<boolean>; type Alias = Predicate; { type Predicate = Alias; type Derived = Predicate; interface Callable extends Derived {} function f(completed: Callable) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 167)],
            },
            InvalidSpec {
                code: "/** @type {() => string} */ let isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 33)],
            },
            InvalidSpec {
                code: "/** @type {boolean} */ const value = \"text\" as string; const isAlias = value;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 62)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Base {(): boolean} interface First extends Base {} interface Second extends Base {} interface Predicate extends First, Second {} function f(completed: Predicate) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 151)],
            },
            InvalidSpec {
                code: "declare function computed<T>(getter: () => T): {value: T}; const isReady = computed(() => Promise.resolve(true));",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 66)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Value = Promise<boolean>; type Alias = Value; { type Value = Alias; function f(completed: () => Value & {}) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 85)],
            },
            InvalidSpec {
                code: "/** @type {() => Array<boolean>} */ let isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 41)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Value = Promise<boolean>; type Alias = Value; { type Value = Alias; function f(completed: {(): Value & {}}) {} }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 85)],
            },
            InvalidSpec {
                code: "/** @type {() => () => boolean} */ let isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 40)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "type Id<T> = T; function f(completed: () => Id<Id<Promise<boolean>>> & {}) {}",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 1, 28)],
            },
            InvalidSpec {
                code: "/** @type {(() => boolean) & (() => string)} */ let isReady;",
                file_name: "file.ts",
                options: None,
                errors: &[("non-boolean-prefix", 1, 53)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "let predicate = () => Promise.resolve(true); predicate = () => Promise.resolve(\"yes\"); const isReady = predicate;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 94)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "function isReady(): boolean | Promise<boolean> { return true; } const ready = isReady;",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 71)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "const isReady = (): boolean | Promise<boolean> => true; const ready = isReady;",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 63)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; function isGetValue(): boolean | Promise<boolean> { return true; } const isReady = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 133)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; const isGetValue = (): boolean | Promise<boolean> => true; const isReady = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 125)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; function isGetValue(): boolean | Promise<boolean> { return true; } const isReady: {value: boolean | Promise<boolean>} = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 133)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; const isGetValue = (): boolean | Promise<boolean> => true; const isReady: {value: boolean | Promise<boolean>} = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 125)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare function computed<T>(getter: () => T): {value: T}; const isGetValue: () => boolean | Promise<boolean> = () => true; const isReady: {value: boolean | Promise<boolean>} = computed(isGetValue);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 131)],
        }],
    },
];

#[test]
fn unicorn_consistent_boolean_name_main_part_6() {
    run_batches(MAIN_BATCHES_6);
}

const MAIN_BATCHES_7: &[BatchSpec] = &[
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare const task: {ready(value: string): string; ready(value: number): Promise<boolean>}; const isReady = task.ready;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 99)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "let predicate = () => Promise.resolve(true); let alternate = predicate; predicate = alternate; alternate = () => Promise.resolve(\"yes\"); const isReady = predicate;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 144)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare const task: {isReady: () => Promise<boolean>}; const {isReady: predicate} = task; const ready = predicate;",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 97)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare const task: {isReady: () => Promise<string>}; const {isReady: predicate} = task; const isReady = predicate;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 96)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "function run({predicate}: {predicate: () => Promise<string>}) { const isReady = predicate; }",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 71)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "function run([predicate]: [() => Promise<string>]) { const isReady = predicate; }",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 60)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "const isReady = (): Promise<boolean> => Promise.resolve(true); const useReady = isReady; useReady();",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 70)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {(() => boolean) & ((() => string) & {label: string})} */ let isReady;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 73)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @returns {Void} */ function isReady() {}",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 33)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @param {Void} isReady */ function run(isReady) {}",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 43)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = ((): string => \"text\")!;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = (function* () { yield true; })!;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = ((): string => \"text\") satisfies Function;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = (function* () { yield true; }) satisfies Function;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @returns {boolean} */ const isReady = ((<() => string>(() => source)) satisfies (() => string))!;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 33)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = ((() => true) as (() => string))!;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = (): string => source;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = (): void => source;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {string} */ const isReady = (): boolean => true;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 29)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @param {() => string} isReady */ function run(isReady = (): boolean => true) {}",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 51)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = function* () { yield true; };",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = async function* () { yield true; };",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {unknown} */ const value = \"text\"; const isReady = (0, value);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 52)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {unknown} */ const value = \"text\"; const isReady = true ? value : value;",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 52)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {unknown} */ const value = \"text\"; const isReady = [value][0];",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 52)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {unknown} */ const value = \"text\"; const isReady = value + \"\";",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 52)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ const isReady = source; const useReady = isReady; useReady();",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 60)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @returns {boolean} */ function isReady() { return source; } const useReady = isReady; useReady();",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 71)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "const isReady = () => true; const useReady = isReady; useReady();",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 35)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {boolean} */ const isReady = true; const useReady = isReady; consume(useReady);",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 52)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "const isReady: () => boolean = source; const useReady = isReady; useReady();",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false}}",
            ),
            errors: &[("consistent-boolean-name", 1, 46)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @param {boolean} ready */ function run(ready) { function child(isReady) { consume(ready, isReady); } child(source); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 44)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @param {boolean} isReady */ function run(/** @type {string} */ isReady) {}",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 68)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @returns {string} */ function isReady() { return source; }",
            file_name: "file.ts",
            options: Some("{\"checkFunctions\":\"prohibit\"}"),
            errors: &[("non-boolean-prefix", 1, 35)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @param {boolean} isReady */ function run(isReady) { isReady = {value: isReady}; }",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 46)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @type {() => boolean} */ let isReady = source; isReady = () => \"changed\";",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 34)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "/** @returns {boolean} */ function isReady() { return source; } isReady = () => \"changed\";",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 36)],
        }],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare module \"vue\" { export function ref<T>(value: T): {value: T}; export function computed<T>(getter: () => T): {value: T}; }\nimport {ref, computed} from \"vue\";\nconst isReady: {value: boolean} = ref(false); const hasReady: {value: boolean} = computed(() => true);",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare global { const completed: boolean; }",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 1, 24)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare module \"other\" { export function ref<T>(value: T): {value: T}; } import {ref} from \"other\"; const isReady: {value: string} = ref(false);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 107)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare module \"vue\" { export function computed<T>(getter: () => T): {value: T}; } import {computed as ref} from \"vue\"; const isReady: {value: string} = ref(false);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 1, 127)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare module \"vue\" { function ref<T>(value: T): {value: T}; export = ref; }\nimport ref = require(\"vue\");\nconst isReady: {value: string} = ref(false);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 3, 7)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare module \"vue\" { export function ref<T>(value: T): {value: T}; }\nimport {ref} from \"vue\";\nlet isReady: {value: boolean} = ref(false); isReady = ref(true);",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 3, 5)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare module \"vue\" { export function ref<T>(value: T): {value: T}; export function computed<T>(getter: () => T): {value: T}; }\nimport {ref, computed} from \"vue\";\nconst isReady: {value: string} = ref(\"value\"); const hasReady: {value: string} = computed(() => \"value\");",
            file_name: "file.ts",
            options: None,
            errors: &[("non-boolean-prefix", 3, 7), ("non-boolean-prefix", 3, 54)],
        }],
    },
];

#[test]
fn unicorn_consistent_boolean_name_main_part_7() {
    run_batches(MAIN_BATCHES_7);
}

const REGRESSION_BATCHES: &[BatchSpec] = &[
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare function listen(cb: (isOn: boolean) => void): void;\nlisten((on) => { void on; });",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Props { checked?: boolean }\nfunction f(props: Props) { const held = props.checked; void held; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function run(...completed: boolean[]) { return completed; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
            },
        ],
        invalid: &[InvalidSpec {
            code: "type Accessor<T> = () => T;\nfunction useInbox(open: Accessor<boolean>) { return open; }",
            file_name: "file.ts",
            options: None,
            errors: &[("consistent-boolean-name", 2, 19)],
        }],
    },
    BatchSpec {
        valid: &[
            ValidSpec {
                code: "declare function listen(cb: (isOn: boolean) => void): void;\nlisten(function (on) { void on; });",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "interface Props { checked?: boolean }\nfunction f(props: Props) { const held = props.checked; if (held === undefined) return; void held; }",
                file_name: "file.ts",
                options: None,
            },
            ValidSpec {
                code: "function run(...isReady: boolean[]) { return isReady; }",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
            },
        ],
        invalid: &[],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "declare function listen(cb: (isOn: boolean) => void): void;\nlisten((on = false) => { void on; });",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 2, 9)],
            },
            InvalidSpec {
                code: "interface Props { checked: boolean }\nfunction f(props: Props) { const held = props.checked; void held; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 2, 34)],
            },
            InvalidSpec {
                code: "function run(completed: { value: boolean }, isReady: { value: string }) {}",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("non-boolean-prefix", 1, 45)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[
            InvalidSpec {
                code: "interface Props { checked?: boolean }\nfunction f(props: Props) { const held = props.checked ?? false; void held; }",
                file_name: "file.ts",
                options: None,
                errors: &[("consistent-boolean-name", 2, 34)],
            },
            InvalidSpec {
                code: "function run(completed: void, isReady: boolean | void) {}",
                file_name: "file.ts",
                options: Some(
                    "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
                ),
                errors: &[("non-boolean-prefix", 1, 31)],
            },
        ],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "function assertReady(value: unknown): asserts value is boolean { } function run(completed: typeof assertReady, isReady: string) {}",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("non-boolean-prefix", 1, 112)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "interface Holder { flag: boolean; other: string } function run(completed: Holder[\"flag\"], isReady: Holder[\"other\"]) {}",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("non-boolean-prefix", 1, 91)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "function run(completed: boolean & { brand: \"x\" }, isReady: string & { brand: \"y\" }) {}",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("non-boolean-prefix", 1, 51)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "function run(values: boolean[]) { for (const completed of values) { consume(completed); } for (const isReady of values) { consume(isReady); } }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 46)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "function run(ready = true, completed = \"text\") { return [ready, completed]; }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 14)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "function run(useFlag = true) { return useFlag; }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 14)],
        }],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "const useFlag = (value: string) => value.length > 0; function run(flag: boolean) { return useFlag(\"\"); }",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("consistent-boolean-name", 1, 7), ("consistent-boolean-name", 1, 67)],
        }],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare module 'fake-solid' { export type Accessor<T> = () => T; export type Flag = boolean; export interface Getter { (): boolean } }\nimport type { Accessor, Flag, Getter } from 'fake-solid';\nfunction useInbox(open: Accessor<boolean>) { return open; }",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare module 'fake-solid' { export type Accessor<T> = () => T; export type Flag = boolean; export interface Getter { (): boolean } }\nimport type { Accessor, Flag, Getter } from 'fake-solid';\nfunction useInbox(open: Flag) { return open; }",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare module 'fake-solid' { export type Accessor<T> = () => T; export type Flag = boolean; export interface Getter { (): boolean } }\nimport type { Accessor, Flag, Getter } from 'fake-solid';\nfunction useInbox(open: Getter) { return open; }",
            file_name: "file.ts",
            options: None,
        }],
        invalid: &[],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare module \"result-types\" { export interface Result<T> { (): T } export interface Accessor<T> { (): T } } import type { Result } from \"result-types\"; function run(completed: Result<boolean>, isReady: Result<number>) {}",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
        }],
        invalid: &[],
    },
    BatchSpec {
        valid: &[ValidSpec {
            code: "declare module \"result-types\" { export interface Result<T> { (): T } export interface Accessor<T> { (): T } } import type { Accessor } from \"result-types\"; function run(completed: Accessor<boolean>, isReady: Accessor<number>) {}",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
        }],
        invalid: &[],
    },
    BatchSpec {
        valid: &[],
        invalid: &[InvalidSpec {
            code: "declare module \"result-types\" { export type Flag = boolean; } import type { Flag } from \"result-types\"; function run(completed: Flag, isReady: string) {}",
            file_name: "file.ts",
            options: Some(
                "{\"prefixes\":{\"are\":false,\"has\":false,\"have\":false,\"can\":false,\"should\":false,\"was\":false,\"were\":false,\"does\":false,\"did\":false,\"will\":false,\"requires\":false},\"checkFunctions\":\"never\",\"checkMethods\":\"never\"}",
            ),
            errors: &[("non-boolean-prefix", 1, 135)],
        }],
    },
];

#[test]
fn unicorn_consistent_boolean_name_regressions() {
    run_batches(REGRESSION_BATCHES);
}
