//! Per-file cache for Sonar helpers, ported from `internal/sonar/cache.go`.
//!
//! Uses a thread-local single-file slot keyed by `(program_ptr, checker_ptr, file_ptr, text_ptr, text_len)`.
//! Each `tsrs_lint` worker thread processes one file at a time, so this avoids lock contention and
//! automatically frees the previous file's cache when moving to the next file.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use rustc_hash::FxHashSet;

use crate::rule::RuleContext;

use super::dependencies::DependencySet;
use super::scope::ScopeManager;
use super::scope_builder::build_scope_manager;

#[derive(Clone, Copy, PartialEq, Eq)]
struct CacheKey {
    program_ptr: usize,
    checker_ptr: usize,
    file_ptr: usize,
    text_ptr: usize,
    text_len: usize,
}

impl CacheKey {
    fn from_ctx(ctx: &RuleContext<'_>) -> Self {
        let text = ctx.source_file.text();
        Self {
            program_ptr: std::ptr::from_ref(ctx.program) as usize,
            checker_ptr: std::ptr::from_ref(ctx.checker) as usize,
            file_ptr: std::ptr::from_ref(&*ctx.source_file) as usize,
            text_ptr: text.as_ptr() as usize,
            text_len: text.len(),
        }
    }
}

struct FileCacheEntry {
    key: CacheKey,
    scope_manager: Option<Rc<RefCell<ScopeManager>>>,
    imports: Option<Rc<FxHashSet<String>>>,
    dependencies: Option<Arc<DependencySet>>,
}

thread_local! {
    static FILE_CACHE: RefCell<Option<FileCacheEntry>> = const { RefCell::new(None) };
}

fn ensure_entry(key: CacheKey) {
    FILE_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        if guard.as_ref().is_none_or(|e| e.key != key) {
            *guard = Some(FileCacheEntry {
                key,
                scope_manager: None,
                imports: None,
                dependencies: None,
            });
        }
    });
}

pub(crate) fn get_or_init_scope_manager(ctx: &mut RuleContext<'_>) -> Rc<RefCell<ScopeManager>> {
    let key = CacheKey::from_ctx(ctx);
    ensure_entry(key);
    let existing = FILE_CACHE.with(|cell| {
        cell.borrow().as_ref().and_then(|e| e.scope_manager.as_ref().map(Rc::clone))
    });
    if let Some(sm) = existing {
        return sm;
    }
    let sm = Rc::new(RefCell::new(build_scope_manager(ctx.source_file, ctx.checker)));
    FILE_CACHE.with(|cell| {
        if let Some(entry) = cell.borrow_mut().as_mut()
            && entry.key == key
        {
            entry.scope_manager = Some(Rc::clone(&sm));
        }
    });
    sm
}

pub(crate) fn get_or_init_imports(
    ctx: &mut RuleContext<'_>,
    compute: impl FnOnce(&mut RuleContext<'_>) -> FxHashSet<String>,
) -> Rc<FxHashSet<String>> {
    let key = CacheKey::from_ctx(ctx);
    ensure_entry(key);
    let existing = FILE_CACHE.with(|cell| {
        cell.borrow().as_ref().and_then(|e| e.imports.as_ref().map(Rc::clone))
    });
    if let Some(imports) = existing {
        return imports;
    }
    let imports = Rc::new(compute(ctx));
    FILE_CACHE.with(|cell| {
        if let Some(entry) = cell.borrow_mut().as_mut()
            && entry.key == key
        {
            entry.imports = Some(Rc::clone(&imports));
        }
    });
    imports
}

pub(crate) fn get_or_init_dependencies(
    ctx: &RuleContext<'_>,
    compute: impl FnOnce(&RuleContext<'_>) -> Arc<DependencySet>,
) -> Arc<DependencySet> {
    let key = CacheKey::from_ctx(ctx);
    ensure_entry(key);
    let existing = FILE_CACHE.with(|cell| {
        cell.borrow().as_ref().and_then(|e| e.dependencies.as_ref().map(Arc::clone))
    });
    if let Some(deps) = existing {
        return deps;
    }
    let deps = compute(ctx);
    FILE_CACHE.with(|cell| {
        if let Some(entry) = cell.borrow_mut().as_mut()
            && entry.key == key
        {
            entry.dependencies = Some(Arc::clone(&deps));
        }
    });
    deps
}
