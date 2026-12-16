use std::sync::LazyLock;

// Go defaults to `7.1.1-rc` and can override it with ldflags. tsrs can override it at build time with
// TSRS_TS_VERSION to match a tsgo binary's tsbuildinfo `version`; default builds keep Go's source default.
#[cfg(not(feature = "typescript-7-0"))]
const VERSION: &str = match option_env!("TSRS_TS_VERSION") {
    Some(v) => v,
    None => "7.1.1-rc",
};
// `typescript-7-0`: the version of the TypeScript 7.0 release whose libraries the build embeds. A TSRS_TS_VERSION that
// names another version fails the build rather than mixing the two.
#[cfg(feature = "typescript-7-0")]
const VERSION: &str = match option_env!("TSRS_TS_VERSION") {
    None => TYPESCRIPT_7_0,
    Some(v) if same(v, TYPESCRIPT_7_0) => TYPESCRIPT_7_0,
    Some(_) => panic!("TSRS_TS_VERSION must be 7.0.2 with the typescript-7-0 feature"),
};
#[cfg(feature = "typescript-7-0")]
const TYPESCRIPT_7_0: &str = "7.0.2";

#[cfg(feature = "typescript-7-0")]
const fn same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut i = 0;
    while i < left.len() {
        if left[i] != right[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub fn version() -> &'static str {
    VERSION
}

static VERSION_MAJOR_MINOR: LazyLock<&'static str> = LazyLock::new(|| {
    let mut seen_major = false;
    let i = VERSION.char_indices().find(|&(_, r)| {
        if r == '.' {
            if seen_major {
                return true;
            }
            seen_major = true;
        }
        false
    });
    match i {
        None => panic!("invalid version string: {VERSION}"),
        Some((i, _)) => &VERSION[..i],
    }
});

pub fn version_major_minor() -> &'static str {
    &VERSION_MAJOR_MINOR
}
