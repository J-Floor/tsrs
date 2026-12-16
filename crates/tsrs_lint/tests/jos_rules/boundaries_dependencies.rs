//! Port of `J-Floor/tsgolint`'s `internal/rules/boundaries_dependencies/boundaries_dependencies_test.go`.

use std::collections::BTreeMap;
use std::path::Path;

use tsrs_core::json::{self, Value};

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

const MODULE_MESSAGE: &str = "A module may import itself, another module's entity.ts, shared/, lib/ and convex/. Code several modules use belongs in shared/; code that composes modules belongs in shell/.";
const SHELL_MESSAGE: &str = "shell/ may not import the app layer (index, app, routing) or sw/. Move what both need into shared/ or lib/.";
const CONVEX_MESSAGE: &str =
    "convex/ must not import src/: the backend cannot depend on the frontend.";
const SHARED_MESSAGE: &str = "shared/ may import only shared/, lib/ and convex/. Code that needs a module belongs in shell/ (it composes modules); code a module needs from another belongs in shared/.";
const NO_LAYER: &str = "This file belongs to no layer. Place it in routing/, shell/, modules/<name>/, shared/, lib/, sw/ or convex/ (see src/AGENTS.md, Layers).";

const TWO_MODULES_OPTIONS: &str = r#"{
  "elements": [
    { "type": "module", "pattern": "src/modules/*", "capture": ["name"] },
    { "type": "shared", "pattern": "src/shared" }
  ],
  "files": [{ "category": "entity", "pattern": "src/modules/*/entity.ts" }],
  "include": ["src/**/*"],
  "default": "disallow",
  "policies": []
}"#;

const PROJECT_FILES: &[(&str, &str)] = &[
    ("src/modules/foo/view.tsx", "export const view = 1;"),
    ("src/modules/bar/entity.ts", "export const entity = 1;"),
    ("src/modules/bar/list.tsx", "export const list = 1;"),
    ("src/modules/foo/entity.ts", "export const own = 1;"),
    ("src/modules/foo/view.module.scss", ".root {}"),
    ("src/shared/money.ts", "export const money = 1;"),
    ("src/shell/Layout.tsx", "export const Layout = 1;"),
    ("src/routing/index.tsx", "export const route = 1;"),
    ("src/other/x.ts", "export const other = 1;"),
    ("convex/lib.ts", "export const lib = 1;"),
];

fn files_for(file_name: &str) -> BTreeMap<String, String> {
    let mut others = BTreeMap::new();
    for &(name, source) in PROJECT_FILES {
        if name != file_name {
            others.insert(name.to_owned(), source.to_owned());
        }
    }
    others
}

fn with_root(fixture_dir: &Path, options_json: &str) -> String {
    let mut value = json::unmarshal(options_json).expect("valid options JSON");
    let Value::Object(ref mut map) = value else { panic!("options must be an object") };
    let root = fixture_dir.to_string_lossy().replace('\\', "/");
    map.insert("root", Value::String(root));
    json::marshal(&value).expect("marshal options")
}

fn jos_options(fixture_dir: &Path) -> String {
    let raw = std::fs::read_to_string(fixture_dir.join("jos-options.json"))
        .expect("read jos-options.json");
    with_root(fixture_dir, &raw)
}

#[test]
fn boundaries_dependencies_matches_go_tests() {
    let fixture_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/boundaries_dependencies");
    let opts = jos_options(&fixture_dir);

    let mk_valid = |file_name: &str, code: &str| {
        ValidCase::new(code, file_name)
            .with_options(opts.clone())
            .preserve_filename()
            .with_extra_files(files_for(file_name))
    };
    let mk_invalid = |file_name: &str, code: &str, message: &'static str| {
        InvalidCase::new(code, file_name, vec![ExpectedError::id(message)])
            .with_options(opts.clone())
            .preserve_filename()
            .with_extra_files(files_for(file_name))
    };

    let valid = vec![
        mk_valid(
            "src/modules/foo/view.tsx",
            "import { entity } from \"../bar/entity\";\nvoid entity;",
        ),
        mk_valid(
            "src/modules/foo/view.tsx",
            "import { money } from \"../../shared/money\";\nvoid money;",
        ),
        mk_valid("src/modules/foo/view.tsx", "import { own } from \"./entity\";\nvoid own;"),
        mk_valid(
            "src/modules/foo/view.tsx",
            "import styles from \"./view.module.scss\";\nvoid styles;",
        ),
        mk_valid(
            "src/modules/foo/view.tsx",
            "import { createSignal } from \"solid-js\";\nvoid createSignal;",
        ),
        mk_valid(
            "src/shell/Layout.tsx",
            "import { list } from \"../modules/bar/list\";\nvoid list;",
        ),
        mk_valid("convex/notes.ts", "import { lib } from \"./lib\";\nvoid lib;"),
        mk_valid(
            "src/modules/foo/view.tsx",
            "import { createSignal } from \"node:fs\";\nvoid createSignal;",
        ),
        mk_valid("src/modules/foo/view.tsx", "import { Dyn } from \"fs/promises\";\nvoid Dyn;"),
        mk_valid(
            "src/modules/foo/view.tsx",
            "import styles from \"./view.module.scss?raw\";\nvoid styles;",
        ),
        mk_valid("src/shell/Layout.tsx", "import { thing } from \"test-utils\";\nvoid thing;"),
    ];

    let invalid = vec![
        mk_invalid(
            "src/modules/foo/view.tsx",
            "import { list } from \"../bar/list\";\nvoid list;",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "import { Layout } from \"../../shell/Layout\";\nvoid Layout;",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "import { route } from \"../../routing/index\";\nvoid route;",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "import { other } from \"../../other/x\";\nvoid other;",
            NO_LAYER,
        ),
        mk_invalid(
            "src/shell/Layout.tsx",
            "import { route } from \"../routing/index\";\nvoid route;",
            SHELL_MESSAGE,
        ),
        mk_invalid(
            "src/shared/money.ts",
            "import { entity } from \"../modules/bar/entity\";\nvoid entity;",
            SHARED_MESSAGE,
        ),
        mk_invalid(
            "convex/notes.ts",
            "import { money } from \"../src/shared/money\";\nvoid money;",
            CONVEX_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "export { list } from \"../bar/list\";",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "export const loaded = import(\"../bar/list\");",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "import type { list } from \"../bar/list\";\nvoid list;",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "import { nothing } from \"./doesNotExist\";\nvoid nothing;",
            NO_LAYER,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "import styles from \"./missing.module.scss\";\nvoid styles;",
            NO_LAYER,
        ),
        mk_invalid(
            "src/shell/Layout.tsx",
            "import styles from \"./missing.module.scss?raw\";\nvoid styles;",
            NO_LAYER,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "type List = typeof import(\"../bar/list\");\nvoid (null as unknown as List);",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "type Entry = import(\"../bar/list\").list;\nvoid (null as unknown as Entry);",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "import list = require(\"../bar/list\");\nvoid list;",
            MODULE_MESSAGE,
        ),
        InvalidCase::new(
            "const loaded = import(\"../bar/list\" as string);\nvoid loaded;",
            "src/modules/foo/view.tsx",
            vec![ExpectedError::at(MODULE_MESSAGE, 1, 23)],
        )
        .with_options(opts.clone())
        .preserve_filename()
        .with_extra_files(files_for("src/modules/foo/view.tsx")),
        mk_invalid(
            "src/modules/foo/cast.ts",
            "const loaded = import(<string>\"../bar/list\");\nvoid loaded;",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "const loaded = import(\"../bar/list\"!);\nvoid loaded;",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "const loaded = import((\"../bar/list\" satisfies string));\nvoid loaded;",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "const list = require(\"../bar/list\" as string);\nvoid list;",
            MODULE_MESSAGE,
        ),
        mk_invalid(
            "src/modules/foo/view.tsx",
            "const list = require(name, \"../bar/list\");\nvoid list;",
            MODULE_MESSAGE,
        ),
    ];

    run_rule_tester(&fixture_dir, "boundaries-dependencies", &valid, &invalid);
}

#[test]
fn boundaries_dependencies_default_and_policy_messages() {
    let fixture_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/boundaries_dependencies");

    let mk = |options_json: &str, file_name: &str, code: &str, message: &'static str| {
        InvalidCase::new(code, file_name, vec![ExpectedError::id(message)])
            .with_options(with_root(&fixture_dir, options_json))
            .preserve_filename()
            .with_extra_files(files_for(file_name))
    };

    let invalid = vec![
        mk(
            TWO_MODULES_OPTIONS,
            "src/modules/foo/view.tsx",
            "import { list } from \"../bar/list\";\nvoid list;",
            r#"There is no policy allowing dependencies from elements of type "module" and captured values: name="foo" to elements of type "module" and captured values: name="bar""#,
        ),
        mk(
            TWO_MODULES_OPTIONS,
            "src/modules/bar/entity.ts",
            "import { view } from \"../foo/view\";\nvoid view;",
            r#"There is no policy allowing dependencies from file of category "entity" belonging to elements of type "module" and captured values: name="bar" to elements of type "module" and captured values: name="foo""#,
        ),
        mk(
            r#"{
  "elements": [
    { "type": "module", "pattern": "src/modules/*", "capture": ["name"] },
    { "type": "shared", "pattern": "src/shared" }
  ],
  "include": ["src/**/*"],
  "default": "allow",
  "policies": [{ "from": { "element": { "type": "module" } }, "disallow": [{ "to": { "element": { "type": "shared" } } }] }]
}"#,
            "src/modules/foo/view.tsx",
            "import { money } from \"../../shared/money\";\nvoid money;",
            r#"Dependencies to elements of type "shared" are not allowed in elements of type "module". Denied by policy at index 0"#,
        ),
        mk(
            r#"{
  "elements": [
    { "type": "module", "pattern": "src/modules/*", "capture": ["name"] },
    { "type": "shared", "pattern": "src/shared" }
  ],
  "files": [{ "category": "entity", "pattern": "src/modules/*/entity.ts" }],
  "include": ["src/**/*"],
  "default": "allow",
  "policies": [{ "from": { "file": { "categories": "entity" } }, "disallow": [{ "to": { "element": { "type": "shared" } } }] }]
}"#,
            "src/modules/bar/entity.ts",
            "import { money } from \"../../shared/money\";\nvoid money;",
            r#"Dependencies to elements of type "shared" are not allowed in file of category "entity". Denied by policy at index 0"#,
        ),
    ];

    run_rule_tester(&fixture_dir, "boundaries-dependencies", &[], &invalid);
}
