//! `ESLint`-compatible scope builder ported from `internal/sonar/scope_builder.go`.

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{self as ast, Kind, Node, NodeFlags, NodeList, SourceFile};
use tsrs_checker::Checker;
use tsrs_core::P;

use super::scope::{
    Definition, DefinitionType, Reference, ReferenceId, Scope, ScopeId, ScopeManager, ScopeType,
    Variable, VariableId,
};

struct ScopeBuilder<'a> {
    m: ScopeManager,
    current: Option<ScopeId>,
    checker: &'a mut Checker,
}

pub(crate) fn build_scope_manager(file: P<SourceFile>, checker: &mut Checker) -> ScopeManager {
    let m = ScopeManager {
        scopes: Vec::new(),
        variables: Vec::new(),
        references: Vec::new(),
        global_scope: ScopeId(0),
        node_to_scope: FxHashMap::default(),
        file,
        not_builtin: FxHashSet::default(),
    };
    let mut b = ScopeBuilder { m, current: None, checker };
    let root = file.as_node();
    let global = b.nest(ScopeType::Global, root);
    b.m.global_scope = global;
    b.nest(ScopeType::Module, root);
    for &statement in file.statements().nodes() {
        b.visit(statement);
    }
    b.close(root);
    b.m
}

fn is_variable_scope_type(t: ScopeType) -> bool {
    matches!(
        t,
        ScopeType::Global
            | ScopeType::Module
            | ScopeType::Function
            | ScopeType::ClassFieldInitializer
            | ScopeType::ClassStaticBlock
            | ScopeType::TsModule
    )
}

impl ScopeBuilder<'_> {
    fn current_id(&self) -> ScopeId {
        self.current.expect("scope builder always has a current scope")
    }

    fn nest(&mut self, scope_type: ScopeType, block: P<Node>) -> ScopeId {
        let id = ScopeId(self.m.scopes.len());
        let upper = self.current;
        let variable_scope = if is_variable_scope_type(scope_type) {
            id
        } else {
            self.m.scopes[upper.expect("non-variable scope has upper").0].variable_scope
        };
        let scope = Scope {
            scope_type,
            block,
            upper,
            child_scopes: Vec::new(),
            variables: Vec::new(),
            references: Vec::new(),
            through: Vec::new(),
            variable_scope,
            function_expression_scope: false,
            is_strict: true,
            set: FxHashMap::default(),
            left: Vec::new(),
        };
        self.m.scopes.push(scope);
        if let Some(u) = upper {
            self.m.scopes[u.0].child_scopes.push(id);
        }
        self.m.node_to_scope.entry(block).or_default().push(id);
        self.current = Some(id);
        id
    }

    fn nest_function(&mut self, block: P<Node>) {
        let s = self.nest(ScopeType::Function, block);
        if block.kind() != Kind::ArrowFunction {
            let var_id = VariableId(self.m.variables.len());
            self.m.variables.push(Variable {
                name: "arguments".to_owned(),
                identifiers: Vec::new(),
                references: Vec::new(),
                defs: Vec::new(),
                scope: s,
                writeable: None,
            });
            self.m.scopes[s.0].set.insert("arguments".to_owned(), var_id);
            self.m.scopes[s.0].variables.push(var_id);
        }
    }

    fn close(&mut self, block: P<Node>) {
        while let Some(curr) = self.current {
            if self.m.scopes[curr.0].block != block {
                break;
            }
            self.current = self.close_scope(curr);
        }
    }

    fn close_scope(&mut self, sid: ScopeId) -> Option<ScopeId> {
        let scope_type = self.m.scopes[sid.0].scope_type;
        let upper = self.m.scopes[sid.0].upper;
        let left = std::mem::take(&mut self.m.scopes[sid.0].left);

        if scope_type == ScopeType::Global {
            for ref_id in left {
                let ident = self.m.references[ref_id.0].identifier;
                let name = ident.text();
                let v = if let Some(&existing) = self.m.scopes[sid.0].set.get(name) {
                    Some(existing)
                } else {
                    self.m.materialize_builtin_global(name, ident, self.checker)
                };
                if let Some(var_id) = v {
                    self.m.references[ref_id.0].resolved = Some(var_id);
                    self.m.variables[var_id.0].references.push(ref_id);
                } else {
                    self.m.scopes[sid.0].through.push(ref_id);
                }
            }
            return upper;
        }

        for ref_id in left {
            let name = self.m.references[ref_id.0].identifier.text();
            if let Some(&var_id) = self.m.scopes[sid.0].set.get(name) {
                self.m.references[ref_id.0].resolved = Some(var_id);
                self.m.variables[var_id.0].references.push(ref_id);
            } else {
                if let Some(u) = upper {
                    self.m.scopes[u.0].left.push(ref_id);
                }
                self.m.scopes[sid.0].through.push(ref_id);
            }
        }
        upper
    }

    fn define(&mut self, scope_id: ScopeId, name_node: Option<P<Node>>, def: Definition) {
        let Some(name_node) = name_node else {
            return;
        };
        if name_node.kind() != Kind::Identifier {
            return;
        }
        let name = name_node.text();
        let var_id = if let Some(&existing) = self.m.scopes[scope_id.0].set.get(name) {
            existing
        } else {
            let vid = VariableId(self.m.variables.len());
            self.m.variables.push(Variable {
                name: name.to_owned(),
                identifiers: Vec::new(),
                references: Vec::new(),
                defs: Vec::new(),
                scope: scope_id,
                writeable: None,
            });
            self.m.scopes[scope_id.0].set.insert(name.to_owned(), vid);
            self.m.scopes[scope_id.0].variables.push(vid);
            vid
        };
        self.m.variables[var_id.0].defs.push(def);
        self.m.variables[var_id.0].identifiers.push(name_node);
    }

    fn referencing(
        &mut self,
        node: Option<P<Node>>,
        flag: u8,
        write_expr: Option<P<Node>>,
        partial: bool,
        init: bool,
    ) {
        let Some(node) = node else {
            return;
        };
        if node.kind() != Kind::Identifier {
            return;
        }
        let sid = self.current_id();
        let ref_id = ReferenceId(self.m.references.len());
        self.m.references.push(Reference {
            identifier: node,
            from: sid,
            resolved: None,
            write_expr,
            init,
            partial,
            flag,
        });
        self.m.scopes[sid.0].references.push(ref_id);
        self.m.scopes[sid.0].left.push(ref_id);
    }

    fn referencing_default_value(
        &mut self,
        id: P<Node>,
        assignments: &[PatternAssignment],
        init: bool,
    ) {
        for assignment in assignments {
            self.referencing(
                Some(id),
                Reference::WRITE,
                Some(assignment.right),
                id != assignment.left,
                init,
            );
        }
    }

    fn visit_all(&mut self, list: Option<P<NodeList>>) {
        let Some(list) = list else {
            return;
        };
        for &n in list.nodes() {
            self.visit(n);
        }
    }

    fn visit_children(&mut self, node: P<Node>) {
        node.for_each_child(&mut |child| {
            self.visit(child);
            false
        });
    }

    fn visit_type(&mut self, node: P<Node>) {
        if node.kind() == Kind::TypeQuery {
            let expr_name_orig = node.as_type_query_node().expr_name;
            let mut expr_name = expr_name_orig;
            while expr_name.kind() == Kind::QualifiedName {
                expr_name = expr_name.as_qualified_name().left;
            }
            if expr_name.kind() == Kind::Identifier {
                self.referencing(Some(expr_name), Reference::READ, None, false, false);
            }
            node.for_each_child(&mut |child| {
                if child != expr_name_orig {
                    self.visit_type(child);
                }
                false
            });
            return;
        }
        node.for_each_child(&mut |child| {
            self.visit_type(child);
            false
        });
    }

    fn visit_type_children(&mut self, node: P<Node>) {
        node.for_each_child(&mut |child| {
            if ast::is_type_node_kind(child.kind()) || child.kind() == Kind::TypeParameter {
                self.visit_type(child);
            }
            false
        });
    }

    fn visit_decorators(&mut self, node: P<Node>) {
        if let Some(modifiers) = node.modifiers() {
            for &m in modifiers.nodes() {
                if m.kind() == Kind::Decorator {
                    self.visit(m);
                }
            }
        }
    }

    fn visit(&mut self, node: P<Node>) {
        match node.kind() {
            Kind::Identifier => {
                self.referencing(Some(node), Reference::READ, None, false, false);
            }
            Kind::PropertyAccessExpression => {
                if let Some(expr) = node.expression() {
                    self.visit(expr);
                }
            }
            Kind::QualifiedName => {
                self.visit(node.as_qualified_name().left);
            }
            Kind::FunctionDeclaration | Kind::FunctionExpression | Kind::ArrowFunction => {
                self.visit_function(node);
            }
            Kind::MethodDeclaration
            | Kind::GetAccessor
            | Kind::SetAccessor
            | Kind::Constructor => {
                self.visit_method(node);
            }
            Kind::ClassDeclaration | Kind::ClassExpression => {
                self.visit_class(node);
            }
            Kind::VariableStatement => {
                self.visit_decorators(node);
                self.visit(node.as_variable_statement().declaration_list);
            }
            Kind::VariableDeclarationList => {
                self.visit_variable_declaration_list(node);
            }
            Kind::BinaryExpression => {
                self.visit_binary_expression(node);
            }
            Kind::PrefixUnaryExpression => {
                let prefix = node.as_prefix_unary_expression();
                if matches!(prefix.operator, Kind::PlusPlusToken | Kind::MinusMinusToken) {
                    self.visit_update(node, prefix.operand);
                } else {
                    self.visit_children(node);
                }
            }
            Kind::PostfixUnaryExpression => {
                self.visit_update(node, node.as_postfix_unary_expression().operand);
            }
            Kind::ForInStatement | Kind::ForOfStatement => {
                self.visit_for_in(node);
            }
            Kind::ForStatement => {
                let init = node.as_for_statement().initializer;
                if let Some(init_node) = init
                    && init_node.kind() == Kind::VariableDeclarationList
                    && variable_declaration_kind(init_node) != "var"
                {
                    self.nest(ScopeType::For, node);
                }
                self.visit_children(node);
                self.close(node);
            }
            Kind::Block => {
                self.nest(ScopeType::Block, node);
                self.visit_all(Some(node.as_block().statements));
                self.close(node);
            }
            Kind::SwitchStatement => {
                let sw = node.as_switch_statement();
                self.visit(sw.expression);
                self.nest(ScopeType::Switch, node);
                self.visit_children(sw.case_block);
                self.close(node);
            }
            Kind::CatchClause => {
                self.visit_catch_clause(node);
            }
            Kind::WithStatement => {
                let w = node.as_with_statement();
                self.visit(w.expression);
                self.nest(ScopeType::With, node);
                self.visit(w.statement());
                self.close(node);
            }
            Kind::ImportDeclaration => {
                self.visit_import_declaration(node);
            }
            Kind::ImportEqualsDeclaration => {
                self.visit_import_equals_declaration(node);
            }
            Kind::ExportDeclaration => {
                self.visit_export_declaration(node);
            }
            Kind::ExportAssignment => {
                self.visit(node.as_export_assignment().expression());
            }
            Kind::PropertyAssignment => {
                if let Some(name) = node.name()
                    && name.kind() == Kind::ComputedPropertyName
                {
                    self.visit(name.as_computed_property_name().expression);
                }
                self.visit(node.as_property_assignment().initializer.get());
            }
            Kind::ShorthandPropertyAssignment => {
                if let Some(name) = node.name() {
                    self.visit(name);
                }
                if let Some(init) =
                    node.as_shorthand_property_assignment().object_assignment_initializer.get()
                {
                    self.visit(init);
                }
            }
            Kind::LabeledStatement => {
                self.visit(node.as_labeled_statement().statement);
            }
            Kind::BreakStatement
            | Kind::ContinueStatement
            | Kind::MetaProperty
            | Kind::JsxClosingElement
            | Kind::JsxNamespacedName => {}
            Kind::ModuleDeclaration => {
                self.visit_module_declaration(node);
            }
            Kind::EnumDeclaration => {
                self.visit_enum_declaration(node);
            }
            Kind::TypeAliasDeclaration | Kind::InterfaceDeclaration => {
                let name = node.name();
                if let Some(name_node) = name {
                    let sid = self.current_id();
                    self.define(
                        sid,
                        Some(name_node),
                        Definition {
                            def_type: DefinitionType::Type,
                            name: name_node,
                            node,
                            parent: None,
                            kind: "",
                            rest: false,
                        },
                    );
                }
                node.for_each_child(&mut |child| {
                    if Some(child) != name {
                        self.visit_type(child);
                    }
                    false
                });
            }
            Kind::TypeParameter
            | Kind::IndexSignature
            | Kind::PropertySignature
            | Kind::MethodSignature
            | Kind::CallSignature
            | Kind::ConstructSignature
            | Kind::NamespaceExportDeclaration
            | Kind::ImportAttributes
            | Kind::MissingDeclaration
            | Kind::JSTypeAliasDeclaration
            | Kind::JSImportDeclaration
            | Kind::SemicolonClassElement => {
                self.visit_type(node);
            }
            Kind::HeritageClause => {
                self.visit_heritage_clause(node);
            }
            Kind::ExpressionWithTypeArguments => {
                let e = node.as_expression_with_type_arguments();
                self.visit(e.expression);
                if let Some(type_args) = e.type_arguments.get() {
                    for &t in type_args.nodes() {
                        self.visit_type(t);
                    }
                }
            }
            Kind::JsxOpeningElement | Kind::JsxSelfClosingElement => {
                let tag_name = node.tag_name();
                self.visit_jsx_tag_name(Some(tag_name));
                node.for_each_child(&mut |child| {
                    if child == tag_name {
                        return false;
                    }
                    if ast::is_type_node_kind(child.kind()) {
                        self.visit_type(child);
                    } else {
                        self.visit(child);
                    }
                    false
                });
            }
            Kind::JsxAttribute => {
                if let Some(init) = node.as_jsx_attribute().initializer {
                    self.visit(init);
                }
            }
            kind => {
                if ast::is_type_node_kind(kind) {
                    self.visit_type(node);
                } else {
                    self.visit_children(node);
                }
            }
        }
    }

    fn visit_jsx_tag_name(&mut self, tag: Option<P<Node>>) {
        let Some(tag) = tag else {
            return;
        };
        match tag.kind() {
            Kind::Identifier => {
                let name = tag.text();
                if let Some(first) = name.chars().next() {
                    let upper: String = first.to_uppercase().collect();
                    let mut buf = [0u8; 4];
                    if upper.as_str() == first.encode_utf8(&mut buf) {
                        self.referencing(Some(tag), Reference::READ, None, false, false);
                    }
                }
            }
            Kind::PropertyAccessExpression => {
                if let Some(expr) = tag.expression() {
                    self.visit_jsx_member_object(expr);
                }
            }
            _ => {}
        }
    }

    fn visit_jsx_member_object(&mut self, object: P<Node>) {
        match object.kind() {
            Kind::Identifier => {
                self.referencing(Some(object), Reference::READ, None, false, false);
            }
            Kind::PropertyAccessExpression => {
                if let Some(expr) = object.expression() {
                    self.visit_jsx_member_object(expr);
                }
            }
            _ => {}
        }
    }

    fn visit_function(&mut self, node: P<Node>) {
        let name = node.name();
        if node.kind() == Kind::FunctionDeclaration
            && let Some(name_node) = name
        {
            let sid = self.current_id();
            self.define(
                sid,
                Some(name_node),
                Definition {
                    def_type: DefinitionType::FunctionName,
                    name: name_node,
                    node,
                    parent: None,
                    kind: "",
                    rest: false,
                },
            );
        }
        if node.kind() == Kind::FunctionExpression
            && let Some(name_node) = name
        {
            let s = self.nest(ScopeType::FunctionExpressionName, node);
            self.m.scopes[s.0].function_expression_scope = true;
            self.define(
                s,
                Some(name_node),
                Definition {
                    def_type: DefinitionType::FunctionName,
                    name: name_node,
                    node,
                    parent: None,
                    kind: "",
                    rest: false,
                },
            );
        }
        self.nest_function(node);
        self.visit_parameters_and_body(node);
        self.close(node);
    }

    fn visit_method(&mut self, node: P<Node>) {
        self.visit_decorators(node);
        if let Some(name) = node.name()
            && name.kind() == Kind::ComputedPropertyName
        {
            self.visit(name.as_computed_property_name().expression);
        }
        self.nest_function(node);
        self.visit_parameters_and_body(node);
        self.close(node);
    }

    fn visit_parameters_and_body(&mut self, node: P<Node>) {
        for &param in node.parameters() {
            self.visit_parameter(node, param);
        }
        node.for_each_child(&mut |child| {
            if ast::is_type_node_kind(child.kind()) || child.kind() == Kind::TypeParameter {
                self.visit_type(child);
            }
            false
        });
        let Some(body) = node.body() else {
            return;
        };
        if body.kind() == Kind::Block {
            self.visit_all(Some(body.as_block().statements));
        } else {
            self.visit(body);
        }
    }

    fn visit_parameter(&mut self, fn_node: P<Node>, param: P<Node>) {
        self.visit_decorators(param);
        let p = param.as_parameter_declaration();
        let name = param.name();
        if let Some(name_node) = name
            && name_node.kind() == Kind::Identifier
            && name_node.text() == "this"
        {
            self.visit_type_children(param);
            return;
        }
        let mut pv = PatternVisitor::new(param);
        if p.dot_dot_dot_token().is_some() {
            if let Some(name_node) = name {
                pv.visit_rest(name_node);
            }
        } else if let Some(init) = p.initializer() {
            if let Some(name_node) = name {
                pv.visit_assignment_pattern(name_node, ast::skip_parentheses(init));
            }
        } else if let Some(name_node) = name {
            pv.root = name_node;
            pv.visit(name_node);
        }
        let sid = self.current_id();
        for (id, info) in pv.collected {
            self.define(
                sid,
                Some(id),
                Definition {
                    def_type: DefinitionType::Parameter,
                    name: id,
                    node: fn_node,
                    parent: None,
                    kind: "",
                    rest: info.rest,
                },
            );
            self.referencing_default_value(id, &info.assignments, true);
        }
        for rhs in pv.right_hand_nodes {
            self.visit(rhs);
        }
        self.visit_type_children(param);
    }

    fn visit_variable_declaration_list(&mut self, list: P<Node>) {
        let kind = variable_declaration_kind(list);
        let curr = self.current_id();
        let variable_target_scope =
            if kind == "var" { self.m.scopes[curr.0].variable_scope } else { curr };
        for &decl in list.as_variable_declaration_list().declarations.nodes() {
            let raw_init = decl.as_variable_declaration().initializer();
            let init = raw_init.map(ast::skip_parentheses);
            if let Some(decl_name) = decl.name() {
                let mut pv = PatternVisitor::new(decl_name);
                pv.visit(decl_name);
                for (id, info) in pv.collected {
                    self.define(
                        variable_target_scope,
                        Some(id),
                        Definition {
                            def_type: DefinitionType::Variable,
                            name: id,
                            node: decl,
                            parent: Some(list),
                            kind,
                            rest: false,
                        },
                    );
                    self.referencing_default_value(id, &info.assignments, true);
                    if let Some(init_node) = init {
                        self.referencing(
                            Some(id),
                            Reference::WRITE,
                            Some(init_node),
                            !info.top_level,
                            true,
                        );
                    }
                }
                for rhs in pv.right_hand_nodes {
                    self.visit(rhs);
                }
            }
            self.visit_type_children(decl);
            if let Some(raw_init_node) = raw_init {
                self.visit(raw_init_node);
            }
        }
    }

    fn visit_binary_expression(&mut self, node: P<Node>) {
        let expr = node.as_binary_expression();
        let op = expr.operator_token.kind();
        if !ast::is_assignment_operator(op) {
            self.visit_children(node);
            return;
        }
        let left = ast::skip_parentheses(expr.left);
        let right = ast::skip_parentheses(expr.right());
        if is_assignment_pattern_target(left) {
            if op == Kind::EqualsToken {
                let mut pv = PatternVisitor::new(left);
                pv.visit(left);
                for (id, info) in pv.collected {
                    self.referencing_default_value(id, &info.assignments, false);
                    self.referencing(
                        Some(id),
                        Reference::WRITE,
                        Some(right),
                        !info.top_level,
                        false,
                    );
                }
                for rhs in pv.right_hand_nodes {
                    self.visit(rhs);
                }
            } else {
                self.referencing(Some(left), Reference::READ_WRITE, Some(right), false, false);
            }
        } else {
            self.visit(expr.left);
        }
        self.visit(expr.right());
    }

    fn visit_update(&mut self, node: P<Node>, operand: P<Node>) {
        let argument = ast::skip_parentheses(operand);
        if is_assignment_pattern_target(argument) {
            self.referencing(Some(argument), Reference::READ_WRITE, None, false, false);
        } else {
            self.visit_children(node);
        }
    }

    fn visit_for_in(&mut self, node: P<Node>) {
        let stmt = node.as_for_in_or_of_statement();
        let init = stmt.initializer();
        let right = ast::skip_parentheses(stmt.expression());
        if init.kind() == Kind::VariableDeclarationList && variable_declaration_kind(init) != "var"
        {
            self.nest(ScopeType::For, node);
        }
        if init.kind() == Kind::VariableDeclarationList {
            self.visit(init);
            let declarations = init.as_variable_declaration_list().declarations.nodes();
            if let Some(&first_decl) = declarations.first()
                && let Some(decl_name) = first_decl.name()
            {
                let mut pv = PatternVisitor::new(decl_name);
                pv.visit(decl_name);
                for (id, _) in pv.collected {
                    self.referencing(Some(id), Reference::WRITE, Some(right), true, true);
                }
            }
        } else {
            let left = ast::skip_parentheses(init);
            let mut pv = PatternVisitor::new(left);
            pv.visit(left);
            for (id, info) in pv.collected {
                self.referencing_default_value(id, &info.assignments, false);
                self.referencing(Some(id), Reference::WRITE, Some(right), true, false);
            }
            for rhs in pv.right_hand_nodes {
                self.visit(rhs);
            }
        }
        self.visit(stmt.expression());
        self.visit(stmt.statement());
        self.close(node);
    }

    fn visit_catch_clause(&mut self, node: P<Node>) {
        let clause = node.as_catch_clause();
        self.nest(ScopeType::Catch, node);
        if let Some(var_decl) = clause.variable_declaration {
            if let Some(param) = var_decl.name() {
                let mut pv = PatternVisitor::new(param);
                pv.visit(param);
                let sid = self.current_id();
                for (id, info) in pv.collected {
                    self.define(
                        sid,
                        Some(id),
                        Definition {
                            def_type: DefinitionType::CatchClause,
                            name: param,
                            node,
                            parent: None,
                            kind: "",
                            rest: false,
                        },
                    );
                    self.referencing_default_value(id, &info.assignments, true);
                }
                for rhs in pv.right_hand_nodes {
                    self.visit(rhs);
                }
            }
            self.visit_type_children(var_decl);
        }
        self.visit(clause.block);
        self.close(node);
    }

    fn visit_class(&mut self, node: P<Node>) {
        self.visit_decorators(node);
        let name = node.name();
        if node.kind() == Kind::ClassDeclaration
            && let Some(name_node) = name
        {
            let sid = self.current_id();
            self.define(
                sid,
                Some(name_node),
                Definition {
                    def_type: DefinitionType::ClassName,
                    name: name_node,
                    node,
                    parent: None,
                    kind: "",
                    rest: false,
                },
            );
        }
        let class_scope = self.nest(ScopeType::Class, node);
        if let Some(name_node) = name {
            self.define(
                class_scope,
                Some(name_node),
                Definition {
                    def_type: DefinitionType::ClassName,
                    name: name_node,
                    node,
                    parent: None,
                    kind: "",
                    rest: false,
                },
            );
        }
        if let Some(class_data) = node.class_like_data() {
            if let Some(type_params) = class_data.type_parameters.get() {
                for &t in type_params.nodes() {
                    self.visit_type(t);
                }
            }
            self.visit_all(class_data.heritage_clauses.get());
            for &member in class_data.members.nodes() {
                self.visit_class_member(member);
            }
        }
        self.close(node);
    }

    fn visit_class_member(&mut self, member: P<Node>) {
        match member.kind() {
            Kind::PropertyDeclaration => {
                self.visit_decorators(member);
                if let Some(name) = member.name()
                    && name.kind() == Kind::ComputedPropertyName
                {
                    self.visit(name.as_computed_property_name().expression);
                }
                self.visit_type_children(member);
                if let Some(init) = member.as_property_declaration().initializer() {
                    let block = ast::skip_parentheses(init);
                    self.nest(ScopeType::ClassFieldInitializer, block);
                    self.visit(init);
                    self.close(block);
                }
            }
            Kind::ClassStaticBlockDeclaration => {
                self.nest(ScopeType::ClassStaticBlock, member);
                let body = member.as_class_static_block_declaration().body;
                self.visit_all(Some(body.as_block().statements));
                self.close(member);
            }
            _ => {
                self.visit(member);
            }
        }
    }

    fn visit_heritage_clause(&mut self, node: P<Node>) {
        let clause = node.as_heritage_clause();
        for &t in clause.types.get().nodes() {
            if clause.token == Kind::ExtendsKeyword && t.kind() == Kind::ExpressionWithTypeArguments
            {
                self.visit(t);
            } else {
                self.visit_type(t);
            }
        }
    }

    fn visit_import_declaration(&mut self, node: P<Node>) {
        let Some(clause) = node.as_import_declaration().import_clause else {
            return;
        };
        let sid = self.current_id();
        if let Some(name) = clause.name() {
            self.define(
                sid,
                Some(name),
                Definition {
                    def_type: DefinitionType::ImportBinding,
                    name,
                    node: clause,
                    parent: Some(node),
                    kind: "",
                    rest: false,
                },
            );
        }
        let Some(named_bindings) = clause.as_import_clause().named_bindings else {
            return;
        };
        match named_bindings.kind() {
            Kind::NamespaceImport => {
                if let Some(name) = named_bindings.name() {
                    self.define(
                        sid,
                        Some(name),
                        Definition {
                            def_type: DefinitionType::ImportBinding,
                            name,
                            node: named_bindings,
                            parent: Some(node),
                            kind: "",
                            rest: false,
                        },
                    );
                }
            }
            Kind::NamedImports => {
                for &specifier in named_bindings.as_named_imports().elements.nodes() {
                    if let Some(name) = specifier.name() {
                        self.define(
                            sid,
                            Some(name),
                            Definition {
                                def_type: DefinitionType::ImportBinding,
                                name,
                                node: specifier,
                                parent: Some(node),
                                kind: "",
                                rest: false,
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn visit_import_equals_declaration(&mut self, node: P<Node>) {
        let decl = node.as_import_equals_declaration();
        if let Some(name) = node.name() {
            let sid = self.current_id();
            self.define(
                sid,
                Some(name),
                Definition {
                    def_type: DefinitionType::ImportBinding,
                    name,
                    node,
                    parent: Some(node),
                    kind: "",
                    rest: false,
                },
            );
        }
        let mut reference = decl.module_reference;
        while reference.kind() == Kind::QualifiedName {
            reference = reference.as_qualified_name().left;
        }
        if reference.kind() == Kind::Identifier {
            self.referencing(Some(reference), Reference::READ, None, false, false);
        }
    }

    fn visit_export_declaration(&mut self, node: P<Node>) {
        let decl = node.as_export_declaration();
        if decl.module_specifier.is_some() {
            return;
        }
        let Some(export_clause) = decl.export_clause else {
            return;
        };
        if export_clause.kind() != Kind::NamedExports {
            return;
        }
        for &specifier in export_clause.as_named_exports().elements.nodes() {
            let local = specifier.property_name().or_else(|| specifier.name());
            if let Some(local_node) = local
                && local_node.kind() == Kind::Identifier
            {
                self.referencing(Some(local_node), Reference::READ, None, false, false);
            }
        }
    }

    fn visit_module_declaration(&mut self, node: P<Node>) {
        if let Some(name) = node.name()
            && name.kind() == Kind::Identifier
            && !ast::is_global_scope_augmentation(node)
        {
            let sid = self.current_id();
            self.define(
                sid,
                Some(name),
                Definition {
                    def_type: DefinitionType::TsModuleName,
                    name,
                    node,
                    parent: None,
                    kind: "",
                    rest: false,
                },
            );
        }
        self.nest(ScopeType::TsModule, node);
        if let Some(body) = node.body() {
            if body.kind() == Kind::ModuleBlock {
                self.visit_all(Some(body.as_module_block().statements));
            } else {
                self.visit(body);
            }
        }
        self.close(node);
    }

    fn visit_enum_declaration(&mut self, node: P<Node>) {
        if let Some(name) = node.name() {
            let sid = self.current_id();
            self.define(
                sid,
                Some(name),
                Definition {
                    def_type: DefinitionType::TsEnumName,
                    name,
                    node,
                    parent: None,
                    kind: "",
                    rest: false,
                },
            );
        }
        let enum_scope = self.nest(ScopeType::TsEnum, node);
        for &member in node.as_enum_declaration().members.nodes() {
            if let Some(member_name) = member.name()
                && member_name.kind() == Kind::Identifier
            {
                self.define(
                    enum_scope,
                    Some(member_name),
                    Definition {
                        def_type: DefinitionType::TsEnumMember,
                        name: member_name,
                        node: member,
                        parent: None,
                        kind: "",
                        rest: false,
                    },
                );
            }
            if let Some(init) = member.as_enum_member().initializer {
                self.visit(init);
            }
        }
        self.close(node);
    }
}

fn variable_declaration_kind(list: P<Node>) -> &'static str {
    let flags = list.flags() & NodeFlags::BlockScoped;
    if flags == NodeFlags::Let {
        "let"
    } else if flags == NodeFlags::Const {
        "const"
    } else if flags == NodeFlags::Using {
        "using"
    } else if flags == NodeFlags::AwaitUsing {
        "await using"
    } else {
        "var"
    }
}

fn is_assignment_pattern_target(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::Identifier | Kind::ObjectLiteralExpression | Kind::ArrayLiteralExpression
    )
}

#[derive(Clone, Copy)]
struct PatternAssignment {
    left: P<Node>,
    right: P<Node>,
}

struct PatternInfo {
    top_level: bool,
    rest: bool,
    assignments: Vec<PatternAssignment>,
}

struct PatternVisitor {
    root: P<Node>,
    assignments: Vec<PatternAssignment>,
    rest_arguments: Vec<P<Node>>,
    right_hand_nodes: Vec<P<Node>>,
    collected: Vec<(P<Node>, PatternInfo)>,
}

impl PatternVisitor {
    fn new(root: P<Node>) -> Self {
        Self {
            root,
            assignments: Vec::new(),
            rest_arguments: Vec::new(),
            right_hand_nodes: Vec::new(),
            collected: Vec::new(),
        }
    }

    fn visit(&mut self, node: P<Node>) {
        match node.kind() {
            Kind::Identifier => {
                let rest = self.rest_arguments.last().copied() == Some(node);
                self.collected.push((
                    node,
                    PatternInfo {
                        top_level: node == self.root,
                        rest,
                        assignments: self.assignments.clone(),
                    },
                ));
            }
            Kind::ParenthesizedExpression
            | Kind::NonNullExpression
            | Kind::AsExpression
            | Kind::SatisfiesExpression
            | Kind::TypeAssertionExpression => {
                if let Some(expr) = node.expression() {
                    self.visit(expr);
                }
            }
            Kind::ObjectBindingPattern => {
                for &element in node.as_binding_pattern().elements.nodes() {
                    let el = element.as_binding_element();
                    if el.dot_dot_dot_token().is_some() {
                        if let Some(name) = element.name() {
                            self.visit_rest(name);
                        }
                        continue;
                    }
                    if let Some(prop_name) = el.property_name()
                        && prop_name.kind() == Kind::ComputedPropertyName
                    {
                        self.right_hand_nodes.push(prop_name.as_computed_property_name().expression);
                    }
                    if let Some(name) = element.name() {
                        if let Some(init) = el.initializer() {
                            self.visit_assignment_pattern(name, ast::skip_parentheses(init));
                        } else {
                            self.visit(name);
                        }
                    }
                }
            }
            Kind::ArrayBindingPattern => {
                for &element in node.as_binding_pattern().elements.nodes() {
                    if element.kind() != Kind::BindingElement {
                        continue;
                    }
                    let el = element.as_binding_element();
                    if let Some(name) = element.name() {
                        if el.dot_dot_dot_token().is_some() {
                            self.visit_rest(name);
                        } else if let Some(init) = el.initializer() {
                            self.visit_assignment_pattern(name, ast::skip_parentheses(init));
                        } else {
                            self.visit(name);
                        }
                    }
                }
            }
            Kind::ObjectLiteralExpression => {
                for &property in node.as_object_literal_expression().properties.nodes() {
                    match property.kind() {
                        Kind::PropertyAssignment => {
                            if let Some(name) = property.name()
                                && name.kind() == Kind::ComputedPropertyName
                            {
                                self.right_hand_nodes
                                    .push(name.as_computed_property_name().expression);
                            }
                            self.visit_assignment_target(
                                property.as_property_assignment().initializer.get(),
                            );
                        }
                        Kind::ShorthandPropertyAssignment => {
                            let init = property
                                .as_shorthand_property_assignment()
                                .object_assignment_initializer
                                .get();
                            if let Some(name) = property.name() {
                                if let Some(init_node) = init {
                                    self.visit_assignment_pattern(
                                        name,
                                        ast::skip_parentheses(init_node),
                                    );
                                } else {
                                    self.visit(name);
                                }
                            }
                        }
                        Kind::SpreadAssignment => {
                            self.visit_rest(ast::skip_parentheses(
                                property.as_spread_assignment().expression,
                            ));
                        }
                        _ => {}
                    }
                }
            }
            Kind::ArrayLiteralExpression => {
                for &element in node.as_array_literal_expression().elements.nodes() {
                    match element.kind() {
                        Kind::OmittedExpression => {}
                        Kind::SpreadElement => {
                            self.visit_rest(ast::skip_parentheses(
                                element.as_spread_element().expression,
                            ));
                        }
                        _ => {
                            self.visit_assignment_target(element);
                        }
                    }
                }
            }
            Kind::PropertyAccessExpression | Kind::ElementAccessExpression => {
                self.right_hand_nodes.push(node);
            }
            _ => {}
        }
    }

    fn visit_assignment_target(&mut self, node: P<Node>) {
        let target = ast::skip_parentheses(node);
        if target.kind() == Kind::BinaryExpression
            && target.as_binary_expression().operator_token.kind() == Kind::EqualsToken
        {
            let expr = target.as_binary_expression();
            self.visit_assignment_pattern(
                ast::skip_parentheses(expr.left),
                ast::skip_parentheses(expr.right()),
            );
            return;
        }
        self.visit(target);
    }

    fn visit_assignment_pattern(&mut self, left: P<Node>, right: P<Node>) {
        self.assignments.push(PatternAssignment { left, right });
        self.visit(left);
        self.right_hand_nodes.push(right);
        self.assignments.pop();
    }

    fn visit_rest(&mut self, argument: P<Node>) {
        self.rest_arguments.push(argument);
        self.visit(argument);
        self.rest_arguments.pop();
    }
}
