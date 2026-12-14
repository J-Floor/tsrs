//! Port of `J-Floor/tsgolint`'s `internal/rules/thin_view_scope/scope.go`.
//!
//! Shared `root` option and glob matching for the thin-view rules. Globs match the file's
//! path relative to `root`, with forward slashes, and follow minimatch with `dot: true`.

use std::sync::{Mutex, OnceLock};

use regex::Regex;
use rustc_hash::FxHashMap;

/// Matches file names against globs relative to one root folder.
#[derive(Clone, Debug)]
pub struct Scope {
    root: String,
}

impl Scope {
    /// Returns the scope for an absolute root folder, or an error on an empty or relative root.
    pub fn new(root: &str) -> Result<Self, String> {
        if root.is_empty() || !is_abs_path(root) {
            return Err(format!("the root option must be an absolute path, got {root:?}"));
        }
        Ok(Self { root: clean_path(root) })
    }

    /// The file's path relative to `root`, with forward slashes.
    pub fn relative(&self, file_name: &str) -> String {
        rel_path(&self.root, &clean_path(file_name))
    }

    /// Reports whether `file_name` matches any of `globs`.
    pub fn matches(&self, file_name: &str, globs: &[String]) -> bool {
        let relative = self.relative(file_name);
        globs.iter().any(|glob| glob_regexp(glob).is_match(&relative))
    }
}

pub(crate) fn is_abs_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    if bytes.first() == Some(&b'/') {
        return true;
    }
    // Windows drive path (e.g. C:/... or C:\...)
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

/// Cleans a POSIX/slash path like Go's `path.Clean` / `filepath.Clean` on Unix.
pub(crate) fn clean_path(input: &str) -> String {
    let normalized = input.replace('\\', "/");
    if normalized.is_empty() {
        return ".".into();
    }
    let rooted = normalized.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for segment in normalized.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if let Some(&last) = stack.last() {
                    if last != ".." {
                        stack.pop();
                    } else if !rooted {
                        stack.push("..");
                    }
                } else if !rooted {
                    stack.push("..");
                }
            }
            other => stack.push(other),
        }
    }
    if rooted {
        if stack.is_empty() { "/".into() } else { format!("/{}", stack.join("/")) }
    } else if stack.is_empty() {
        ".".into()
    } else {
        stack.join("/")
    }
}

/// Computes `target` relative to `base`, matching Go's `filepath.Rel` on cleaned POSIX paths.
pub(crate) fn rel_path(base: &str, target: &str) -> String {
    let base_abs = base.starts_with('/');
    let target_abs = target.starts_with('/');
    if base_abs != target_abs {
        return target.to_owned();
    }
    let base_parts: Vec<&str> = base.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
    let target_parts: Vec<&str> =
        target.split('/').filter(|s| !s.is_empty() && *s != ".").collect();

    let mut common = 0usize;
    while common < base_parts.len()
        && common < target_parts.len()
        && base_parts[common] == target_parts[common]
    {
        common += 1;
    }

    let mut result = vec![".."; base_parts.len() - common];
    result.extend_from_slice(&target_parts[common..]);
    if result.is_empty() { ".".into() } else { result.join("/") }
}

fn glob_cache() -> &'static Mutex<FxHashMap<String, Regex>> {
    static CACHE: OnceLock<Mutex<FxHashMap<String, Regex>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(FxHashMap::default()))
}

fn glob_regexp(glob: &str) -> Regex {
    let mut cache = glob_cache().lock().expect("thin_view_scope glob cache lock");
    if let Some(re) = cache.get(glob) {
        return re.clone();
    }
    let pattern = format!("^{}$", glob_body(glob));
    let re = Regex::new(&pattern).expect("compiled thin_view_scope glob regex");
    cache.insert(glob.to_owned(), re.clone());
    re
}

/// Translates a glob to a regex body: `**` crosses folders (`**/` matches zero or more),
/// `*` stays in one folder, `?` is one character, `{a,b}` is either alternative.
/// Names starting with a dot match wildcards (`dot: true`).
fn glob_body(glob: &str) -> String {
    let chars: Vec<char> = glob.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '*' => {
                if i + 1 < chars.len() && chars[i + 1] == '*' {
                    if i + 2 < chars.len() && chars[i + 2] == '/' {
                        out.push_str("(?:.*/)?");
                        i += 3;
                        continue;
                    }
                    out.push_str(".*");
                    i += 2;
                    continue;
                }
                out.push_str("[^/]*");
            }
            '?' => out.push_str("[^/]"),
            '{' => {
                let mut end = None;
                for (j, &ch) in chars.iter().enumerate().skip(i + 1) {
                    if ch == '}' {
                        end = Some(j);
                        break;
                    }
                }
                let Some(end) = end else {
                    let rest: String = chars[i..].iter().collect();
                    out.push_str(&regex::escape(&rest));
                    return out;
                };
                let inside: String = chars[i + 1..end].iter().collect();
                let parts: Vec<String> = inside.split(',').map(glob_body).collect();
                out.push_str("(?:");
                out.push_str(&parts.join("|"));
                out.push(')');
                i = end + 1;
                continue;
            }
            ch => {
                let mut buf = [0u8; 4];
                out.push_str(&regex::escape(ch.encode_utf8(&mut buf)));
            }
        }
        i += 1;
    }
    out
}
