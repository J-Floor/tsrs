//! Dependency manifest helpers ported from `internal/sonar/dependencies.go`.

use std::sync::{Arc, Mutex, OnceLock};

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_core::json::{self, Value};
use tsrs_core::tspath;
use tsrs_vfs::FS;

use crate::rule::RuleContext;

use super::cache::get_or_init_dependencies;

const DEFINITELY_TYPED: &str = "@types/";

/// Dependency names visible to a file (`DependencySet`).
#[derive(Clone, Debug, Default)]
pub struct DependencySet {
    names: Vec<String>,
    set: FxHashSet<String>,
}

impl DependencySet {
    pub fn has(&self, name: &str) -> bool {
        self.set.contains(name)
    }

    pub fn names(&self) -> Vec<String> {
        self.names.clone()
    }

    fn add(&mut self, name: String) {
        if self.set.insert(name.clone()) {
            self.names.push(name);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct DependencyCacheKey {
    dir: String,
    top_dir: String,
}

#[derive(Default)]
struct GlobalDepCaches {
    dependencies: FxHashMap<DependencyCacheKey, Arc<DependencySet>>,
    repository_root: FxHashMap<String, String>,
    package_json_names: FxHashMap<String, Vec<String>>,
}

fn global_caches() -> &'static Mutex<GlobalDepCaches> {
    static CACHES: OnceLock<Mutex<GlobalDepCaches>> = OnceLock::new();
    CACHES.get_or_init(|| Mutex::new(GlobalDepCaches::default()))
}

/// Returns the dependency names visible to the file being linted (`getDependenciesSanitizePaths`).
pub fn get_dependencies_sanitize_paths(ctx: &RuleContext<'_>) -> Arc<DependencySet> {
    get_or_init_dependencies(ctx, |c| {
        let fs = c.program.host().fs();
        let file_path = tspath::normalize_path(c.source_file.file_name());
        let top_dir = get_dependency_top_dir(fs, &file_path);
        get_dependencies(fs, &tspath::get_directory_path(&file_path), &top_dir)
    })
}

fn get_dependency_top_dir(fs: &dyn FS, file_path: &str) -> String {
    let cwd = std::env::current_dir()
        .ok()
        .map_or_else(String::new, |p| tspath::normalize_path(&p.to_string_lossy()));
    let file_dir = tspath::get_directory_path(file_path);
    let case_sensitive = fs.use_case_sensitive_file_names();
    if let Some(repo_root) = get_repository_root(fs, &file_dir) {
        if cwd.is_empty() || !is_path_under_or_equal(&repo_root, &cwd, case_sensitive) {
            return repo_root;
        }
        return cwd;
    }
    if cwd.is_empty() || !is_path_under_or_equal(&file_dir, &cwd, case_sensitive) {
        return file_dir;
    }
    cwd
}

fn get_repository_root(fs: &dyn FS, start_dir: &str) -> Option<String> {
    {
        let caches = global_caches().lock().unwrap();
        if let Some(root) = caches.repository_root.get(start_dir) {
            return (!root.is_empty()).then(|| root.clone());
        }
    }
    let mut root = String::new();
    let mut dir = start_dir.to_owned();
    loop {
        let git_path = tspath::combine_paths(&dir, &[".git"]);
        if fs.file_exists(&git_path) || fs.directory_exists(&git_path) {
            root.clone_from(&dir);
            break;
        }
        if is_root_path(&dir) {
            break;
        }
        dir = tspath::get_directory_path(&dir);
    }
    {
        let mut caches = global_caches().lock().unwrap();
        caches.repository_root.insert(start_dir.to_owned(), root.clone());
    }
    (!root.is_empty()).then_some(root)
}

fn is_root_path(dir: &str) -> bool {
    tspath::get_directory_path(dir) == dir
}

fn equal_path(a: &str, b: &str, case_sensitive: bool) -> bool {
    if case_sensitive { a == b } else { a.eq_ignore_ascii_case(b) }
}

fn is_path_under_or_equal(path: &str, ancestor: &str, case_sensitive: bool) -> bool {
    if equal_path(path, ancestor, case_sensitive) {
        return true;
    }
    let prefix =
        if ancestor.ends_with('/') { ancestor.to_owned() } else { format!("{ancestor}/") };
    path.len() > prefix.len()
        && path.is_char_boundary(prefix.len())
        && equal_path(&path[..prefix.len()], &prefix, case_sensitive)
}

fn get_dependencies(fs: &dyn FS, dir: &str, top_dir: &str) -> Arc<DependencySet> {
    let key = DependencyCacheKey { dir: dir.to_owned(), top_dir: top_dir.to_owned() };
    {
        let caches = global_caches().lock().unwrap();
        if let Some(cached) = caches.dependencies.get(&key) {
            return Arc::clone(cached);
        }
    }

    let mut result = DependencySet::default();
    let case_sensitive = fs.use_case_sensitive_file_names();
    let mut current_dir = dir.to_owned();
    loop {
        let pkg_path = tspath::combine_paths(&current_dir, &["package.json"]);
        for name in read_package_json_dependency_names(fs, &pkg_path) {
            result.add(name);
        }
        if equal_path(&current_dir, top_dir, case_sensitive) || is_root_path(&current_dir) {
            break;
        }
        current_dir = tspath::get_directory_path(&current_dir);
    }

    let arc = Arc::new(result);
    {
        let mut caches = global_caches().lock().unwrap();
        caches.dependencies.insert(key, Arc::clone(&arc));
    }
    arc
}

fn read_package_json_dependency_names(fs: &dyn FS, path: &str) -> Vec<String> {
    {
        let caches = global_caches().lock().unwrap();
        if let Some(names) = caches.package_json_names.get(path) {
            return names.clone();
        }
    }

    let names = if fs.file_exists(path) {
        fs.read_file(path).map_or_else(Vec::new, |content| build_dependency_names(&content))
    } else {
        Vec::new()
    };

    {
        let mut caches = global_caches().lock().unwrap();
        caches.package_json_names.insert(path.to_owned(), names.clone());
    }
    names
}

fn build_dependency_names(content: &str) -> Vec<String> {
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let Ok(Value::Object(pkg)) = json::unmarshal(content) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut add_name = |name: &str| {
        names.push(name.strip_prefix(DEFINITELY_TYPED).unwrap_or(name).to_owned());
    };
    if let Some(Value::String(name)) = pkg.get("name")
        && !name.is_empty()
    {
        add_name(name);
    }
    for field in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
        "_moduleAliases",
    ] {
        let Some(Value::Object(deps)) = pkg.get(field) else {
            continue;
        };
        let mut keys: Vec<&str> = deps
            .iter()
            .filter_map(|(k, v)| matches!(v, Value::String(_)).then_some(k))
            .collect();
        keys.sort_unstable();
        for key in keys {
            add_name(key);
        }
    }
    names
}
