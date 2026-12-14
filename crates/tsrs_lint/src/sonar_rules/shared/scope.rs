//! `ESLint`-compatible scope model ported from `internal/sonar/scope.go`.

use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{self as ast, Kind, Node, SourceFile, SymbolFlags};
use tsrs_checker::Checker;
use tsrs_core::P;

use crate::rule::RuleContext;

use super::cache::get_or_init_scope_manager;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScopeId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VariableId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ReferenceId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScopeType {
    Global,
    Module,
    Function,
    FunctionExpressionName,
    Block,
    Switch,
    Catch,
    With,
    For,
    Class,
    ClassFieldInitializer,
    ClassStaticBlock,
    TsModule,
    TsEnum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DefinitionType {
    CatchClause,
    ClassName,
    FunctionName,
    ImplicitGlobalVariable,
    ImportBinding,
    Parameter,
    Variable,
    TsEnumName,
    TsEnumMember,
    TsModuleName,
    Type,
}

#[derive(Clone, Debug)]
pub struct Definition {
    pub def_type: DefinitionType,
    pub name: P<Node>,
    pub node: P<Node>,
    pub parent: Option<P<Node>>,
    pub kind: &'static str,
    pub rest: bool,
}

#[derive(Clone, Debug)]
pub struct Variable {
    pub name: String,
    pub identifiers: Vec<P<Node>>,
    pub references: Vec<ReferenceId>,
    pub defs: Vec<Definition>,
    pub scope: ScopeId,
    /// `None` means undefined (local declaration); `Some(false)` marks a builtin global.
    pub writeable: Option<bool>,
}

const REFERENCE_READ: u8 = 0x1;
const REFERENCE_WRITE: u8 = 0x2;
const REFERENCE_READ_WRITE: u8 = REFERENCE_READ | REFERENCE_WRITE;

#[derive(Clone, Copy, Debug)]
pub struct Reference {
    pub identifier: P<Node>,
    pub from: ScopeId,
    pub resolved: Option<VariableId>,
    pub write_expr: Option<P<Node>>,
    pub init: bool,
    pub partial: bool,
    pub(crate) flag: u8,
}

impl Reference {
    pub const READ: u8 = REFERENCE_READ;
    pub const WRITE: u8 = REFERENCE_WRITE;
    pub const READ_WRITE: u8 = REFERENCE_READ_WRITE;

    pub fn is_write(&self) -> bool {
        self.flag & REFERENCE_WRITE != 0
    }

    pub fn is_read(&self) -> bool {
        self.flag & REFERENCE_READ != 0
    }

    pub fn is_write_only(&self) -> bool {
        self.flag == REFERENCE_WRITE
    }

    pub fn is_read_only(&self) -> bool {
        self.flag == REFERENCE_READ
    }

    pub fn is_read_write(&self) -> bool {
        self.flag == REFERENCE_READ_WRITE
    }
}

#[derive(Clone, Debug)]
pub struct Scope {
    pub scope_type: ScopeType,
    pub block: P<Node>,
    pub upper: Option<ScopeId>,
    pub child_scopes: Vec<ScopeId>,
    pub variables: Vec<VariableId>,
    pub references: Vec<ReferenceId>,
    pub through: Vec<ReferenceId>,
    pub variable_scope: ScopeId,
    pub function_expression_scope: bool,
    pub is_strict: bool,

    pub(crate) set: FxHashMap<String, VariableId>,
    pub(crate) left: Vec<ReferenceId>,
}

pub struct ScopeManager {
    pub scopes: Vec<Scope>,
    pub variables: Vec<Variable>,
    pub references: Vec<Reference>,
    pub global_scope: ScopeId,

    pub(crate) node_to_scope: FxHashMap<P<Node>, Vec<ScopeId>>,
    pub(crate) file: P<SourceFile>,
    pub(crate) not_builtin: FxHashSet<String>,
}

impl ScopeManager {
    pub fn scope(&self, id: ScopeId) -> &Scope {
        &self.scopes[id.0]
    }

    pub fn var(&self, id: VariableId) -> &Variable {
        &self.variables[id.0]
    }

    pub fn reference(&self, id: ReferenceId) -> &Reference {
        &self.references[id.0]
    }

    /// Looks up a variable only in `scope_id` (without materializing new builtin globals).
    pub fn find_variable_local(&self, scope_id: ScopeId, name: &str) -> Option<VariableId> {
        self.scopes[scope_id.0].set.get(name).copied()
    }

    /// Looks up a variable only in `scope_id`, materializing a builtin global if `scope_id` is global.
    pub fn find_variable(
        &mut self,
        scope_id: ScopeId,
        name: &str,
        checker: &mut Checker,
    ) -> Option<VariableId> {
        if let Some(&var_id) = self.scopes[scope_id.0].set.get(name) {
            return Some(var_id);
        }
        if self.scopes[scope_id.0].scope_type == ScopeType::Global {
            let file_node = self.file.as_node();
            return self.materialize_builtin_global(name, file_node, checker);
        }
        None
    }

    /// Walks up `scope_id` and its `upper` chain looking for `name`, materializing a builtin global
    /// on the global scope if needed.
    pub fn get_variable_from_scope(
        &mut self,
        mut scope_id: Option<ScopeId>,
        name: &str,
        checker: &mut Checker,
    ) -> Option<VariableId> {
        while let Some(sid) = scope_id {
            if let Some(var_id) = self.find_variable(sid, name, checker) {
                return Some(var_id);
            }
            scope_id = self.scopes[sid.0].upper;
        }
        None
    }

    /// Mirrors `ESLint`'s `scopeManager.acquire(node, inner)`.
    pub fn acquire(&self, node: P<Node>, inner: bool) -> Option<ScopeId> {
        let scopes = self.node_to_scope.get(&node)?;
        if scopes.is_empty() {
            return None;
        }
        if scopes.len() == 1 {
            return Some(scopes[0]);
        }
        let predicate = |sid: ScopeId| {
            let s = &self.scopes[sid.0];
            !(s.scope_type == ScopeType::Function && s.function_expression_scope)
        };
        if inner {
            scopes.iter().rev().copied().find(|&sid| predicate(sid))
        } else {
            scopes.iter().copied().find(|&sid| predicate(sid))
        }
    }

    /// Mirrors `ESLint`'s `sourceCode.getScope(node)`.
    pub fn get_scope(&self, current_node: P<Node>) -> ScopeId {
        let inner = current_node.kind() != Kind::SourceFile;
        let mut child: Option<P<Node>> = None;
        let mut node = Some(current_node);
        while let Some(curr) = node {
            if let Some(c) = child
                && is_outside_method_function_scope(curr, c)
            {
                child = Some(curr);
                node = curr.parent();
                continue;
            }
            if let Some(scope_id) = self.acquire(curr, inner) {
                if self.scopes[scope_id.0].scope_type == ScopeType::FunctionExpressionName
                    && let Some(&first_child) = self.scopes[scope_id.0].child_scopes.first()
                {
                    return first_child;
                }
                return scope_id;
            }
            child = Some(curr);
            node = curr.parent();
        }
        self.global_scope
    }

    pub(crate) fn materialize_builtin_global(
        &mut self,
        name: &str,
        location: P<Node>,
        checker: &mut Checker,
    ) -> Option<VariableId> {
        let global = self.global_scope;
        if let Some(&v) = self.scopes[global.0].set.get(name) {
            return Some(v);
        }
        if self.not_builtin.contains(name) {
            return None;
        }
        if !self.is_builtin_global(name, location, checker) {
            self.not_builtin.insert(name.to_owned());
            return None;
        }
        let var_id = VariableId(self.variables.len());
        self.variables.push(Variable {
            name: name.to_owned(),
            identifiers: Vec::new(),
            references: Vec::new(),
            defs: Vec::new(),
            scope: global,
            writeable: Some(false),
        });
        self.scopes[global.0].set.insert(name.to_owned(), var_id);
        self.scopes[global.0].variables.push(var_id);
        Some(var_id)
    }

    fn is_builtin_global(&self, name: &str, location: P<Node>, checker: &mut Checker) -> bool {
        let Some(symbol) =
            checker.resolve_name_exported(name, location, SymbolFlags::Value, false)
        else {
            return false;
        };
        for &declaration in symbol.declarations() {
            let Some(source_file) = ast::get_source_file_of_node(declaration) else {
                return false;
            };
            if source_file == self.file || !source_file.is_declaration_file() {
                return false;
            }
        }
        true
    }
}

fn is_outside_method_function_scope(node: P<Node>, child: P<Node>) -> bool {
    if !matches!(
        node.kind(),
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor
    ) {
        return false;
    }
    if node.name() == Some(child) {
        return true;
    }
    ast::is_decorator(child) || ast::is_modifier(child)
}

/// Returns the cached `ScopeManager` for `ctx.source_file`, building it on first use.
pub fn get_scope_manager(ctx: &mut RuleContext<'_>) -> Rc<RefCell<ScopeManager>> {
    get_or_init_scope_manager(ctx)
}

/// Returns the innermost `ScopeId` containing `node`.
pub fn get_scope(ctx: &mut RuleContext<'_>, node: P<Node>) -> ScopeId {
    let sm = get_scope_manager(ctx);
    let id = sm.borrow().get_scope(node);
    drop(sm);
    id
}
