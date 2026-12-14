//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_name_replacements/dictionary.go`.

pub const DEFAULT_REPLACEMENTS: &[(&str, &[&str])] = &[
    ("acc", &["accumulator"]),
    ("application", &["app"]),
    ("applications", &["apps"]),
    ("arg", &["argument"]),
    ("args", &["arguments"]),
    ("arr", &["array"]),
    ("attr", &["attribute"]),
    ("attrs", &["attributes"]),
    ("btn", &["button"]),
    ("buf", &["buffer"]),
    ("cb", &["callback"]),
    ("cfg", &["config"]),
    ("cmd", &["command"]),
    ("conf", &["config"]),
    ("configuration", &["config"]),
    ("ctx", &["context"]),
    ("cur", &["current"]),
    ("curr", &["current"]),
    ("db", &["database"]),
    ("decl", &["declaration"]),
    ("decls", &["declarations"]),
    ("def", &["defer", "deferred", "define", "definition"]),
    ("dep", &["dependency"]),
    ("deps", &["dependencies"]),
    ("dest", &["destination"]),
    ("dev", &["development"]),
    ("dir", &["direction", "directory"]),
    ("dirs", &["directories"]),
    ("dist", &["distribution"]),
    ("doc", &["document"]),
    ("docs", &["documentation", "documents"]),
    ("dst", &["daylightSavingTime", "destination", "distribution"]),
    ("e", &["error", "event"]),
    ("el", &["element"]),
    ("elem", &["element"]),
    ("elems", &["elements"]),
    ("env", &["environment"]),
    ("envs", &["environments"]),
    ("err", &["error"]),
    ("ev", &["event"]),
    ("evt", &["event"]),
    ("expr", &["expression"]),
    ("exprs", &["expressions"]),
    ("ext", &["extension"]),
    ("exts", &["extensions"]),
    ("fn", &["function"]),
    ("func", &["function"]),
    ("i", &["index"]),
    ("ident", &["identifier"]),
    ("idents", &["identifiers"]),
    ("idx", &["index"]),
    ("j", &["index"]),
    ("len", &["length"]),
    ("lib", &["library"]),
    ("mod", &["module"]),
    ("msg", &["message"]),
    ("num", &["number"]),
    ("obj", &["object"]),
    ("opts", &["options"]),
    ("param", &["parameter"]),
    ("params", &["parameters"]),
    ("perf", &["performance"]),
    ("pkg", &["package"]),
    ("prev", &["previous"]),
    ("prod", &["production"]),
    ("prop", &["property"]),
    ("props", &["properties"]),
    ("proto", &["prototype"]),
    ("ref", &["reference"]),
    ("refs", &["references"]),
    ("rel", &["related", "relationship", "relative"]),
    ("repo", &["repository"]),
    ("req", &["request"]),
    ("res", &["resource", "response", "result"]),
    ("ret", &["returnValue"]),
    ("retval", &["returnValue"]),
    ("sep", &["separator"]),
    ("src", &["source"]),
    ("stdDev", &["standardDeviation"]),
    ("stmt", &["statement"]),
    ("stmts", &["statements"]),
    ("str", &["string"]),
    ("tbl", &["table"]),
    ("temp", &["temporary"]),
    ("tit", &["title"]),
    ("tmp", &["temporary"]),
    ("util", &["utility"]),
    ("utils", &["utilities"]),
    ("val", &["value"]),
    ("var", &["variable"]),
    ("vars", &["variables"]),
    ("ver", &["version"]),
];

pub const DEFAULT_ALLOW_LIST: &[&str] = &[
    "defaultProps",
    "devDependencies",
    "EmberENV",
    "getDerivedStateFromProps",
    "getInitialProps",
    "getServerSideProps",
    "getStaticProps",
    "ImportMetaEnv",
    "iOS",
    "ProcessEnv",
    "propTypes",
    "setupFilesAfterEnv",
];

pub const DEFAULT_IGNORE: &[&str] = &["i18n", "l10n", "a11y", "e2e", "jQuery", "vite-env"];

pub fn is_typescript_reserved_word(name: &str) -> bool {
    matches!(
        name,
        "break"
            | "case"
            | "catch"
            | "class"
            | "const"
            | "continue"
            | "debugger"
            | "default"
            | "delete"
            | "do"
            | "else"
            | "enum"
            | "export"
            | "extends"
            | "false"
            | "finally"
            | "for"
            | "function"
            | "if"
            | "import"
            | "in"
            | "instanceof"
            | "new"
            | "null"
            | "return"
            | "super"
            | "switch"
            | "this"
            | "throw"
            | "true"
            | "try"
            | "typeof"
            | "var"
            | "void"
            | "while"
            | "with"
            | "as"
            | "implements"
            | "interface"
            | "let"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "static"
            | "yield"
            | "any"
            | "boolean"
            | "constructor"
            | "declare"
            | "get"
            | "module"
            | "require"
            | "number"
            | "set"
            | "string"
            | "symbol"
            | "type"
            | "from"
            | "of"
    )
}
