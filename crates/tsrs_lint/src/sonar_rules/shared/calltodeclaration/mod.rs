//! Port of `internal/sonar/calltodeclaration/call_to_declaration.go`.

use tsrs_ast::{Kind, Node, NodeFlags, SourceFile, Symbol, SymbolFlags};
use tsrs_checker::Checker;
use tsrs_core::P;

use crate::rule::{RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn is_member_expression(child: Option<P<Node>>) -> bool {
    child.is_some_and(|n| sonar::is_member_expression(n) && !sonar::has_chain_expression_parent(n))
}

fn normalize_to_function_like_declaration(declaration: Option<P<Node>>) -> Option<P<Node>> {
    let declaration = declaration?;
    if tsrs_ast::is_function_like(declaration) {
        return Some(declaration);
    }
    if declaration.kind() == Kind::VariableDeclaration && is_const_variable_declaration(declaration)
    {
        let initializer = declaration.initializer()?;
        if tsrs_ast::is_function_like(initializer) {
            return Some(initializer);
        }
    }
    if declaration.kind() == Kind::PropertyAssignment {
        let initializer = declaration.initializer()?;
        if tsrs_ast::is_function_like(initializer) {
            return Some(initializer);
        }
    }
    None
}

fn is_const_variable_declaration(declaration: P<Node>) -> bool {
    declaration.parent().is_some_and(|p| {
        p.kind() == Kind::VariableDeclarationList && p.flags().contains(NodeFlags::Const)
    })
}

pub fn has_body(declaration: Option<P<Node>>) -> bool {
    declaration.is_some_and(|d| is_function_like_declaration(d) && d.body().is_some())
}

pub fn is_function_like_declaration(declaration: P<Node>) -> bool {
    matches!(
        declaration.kind(),
        Kind::FunctionDeclaration
            | Kind::FunctionExpression
            | Kind::ArrowFunction
            | Kind::MethodDeclaration
            | Kind::Constructor
            | Kind::GetAccessor
            | Kind::SetAccessor
    )
}

pub fn follow_call_to_declaration(ctx: &mut RuleContext<'_>, call: P<Node>) -> Option<P<Node>> {
    let signature = sonar::get_signature_from_callee(ctx, call);
    normalize_to_function_like_declaration(signature.declaration())
}

pub fn follow_reference_to_declaration(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
) -> Option<P<Node>> {
    let sym = ctx.checker.get_symbol_at_location_exported(node);
    follow_symbol_to_declaration(sym, ctx.checker)
}

fn follow_member_property_to_declaration(
    ctx: &mut RuleContext<'_>,
    call: P<Node>,
) -> Option<P<Node>> {
    let callee = sonar::callee(call)?;
    if !is_member_expression(Some(callee)) || sonar::is_computed_member(callee) {
        return None;
    }
    let property = sonar::member_property(callee)?;
    if !sonar::is_identifier(Some(property), &[]) {
        return None;
    }
    if let Some(obj) = sonar::member_object(callee)
        && let Some(decl) = follow_object_literal_member_to_declaration(ctx, obj, property.text())
    {
        return Some(decl);
    }
    follow_reference_to_declaration(ctx, property)
}

fn follow_object_literal_member_to_declaration(
    ctx: &mut RuleContext<'_>,
    object: P<Node>,
    property_name: &str,
) -> Option<P<Node>> {
    if !sonar::is_identifier(Some(object), &[]) {
        return None;
    }
    let sym = ctx.checker.get_symbol_at_location_exported(object);
    follow_object_literal_symbol_member_to_declaration(sym, property_name, ctx.checker)
}

fn get_aliased_symbol(symbol: Option<P<Symbol>>, checker: &mut Checker) -> Option<P<Symbol>> {
    let symbol = symbol?;
    if symbol.flags().contains(SymbolFlags::Alias) {
        Some(checker.get_aliased_symbol(symbol))
    } else {
        Some(symbol)
    }
}

fn follow_symbol_to_declaration(
    symbol: Option<P<Symbol>>,
    checker: &mut Checker,
) -> Option<P<Node>> {
    let aliased = get_aliased_symbol(symbol, checker)?;
    let decls = aliased.declarations();
    if decls.len() != 1 {
        return None;
    }
    normalize_to_function_like_declaration(Some(decls[0]))
}

fn follow_object_literal_symbol_member_to_declaration(
    symbol: Option<P<Symbol>>,
    property_name: &str,
    checker: &mut Checker,
) -> Option<P<Node>> {
    let aliased = get_aliased_symbol(symbol, checker)?;
    let decls = aliased.declarations();
    if decls.len() != 1 {
        return None;
    }
    follow_object_literal_declaration_member_to_declaration(decls[0], property_name)
}

fn follow_object_literal_declaration_member_to_declaration(
    declaration: P<Node>,
    property_name: &str,
) -> Option<P<Node>> {
    if declaration.kind() != Kind::VariableDeclaration
        || !is_const_variable_declaration(declaration)
    {
        return None;
    }
    let name = declaration.name()?;
    let initializer = declaration.initializer()?;
    let source_file = tsrs_ast::get_source_file_of_node(declaration)?;
    if name.kind() != Kind::Identifier
        || initializer.kind() != Kind::ObjectLiteralExpression
        || has_property_write(name.text(), property_name, source_file)
    {
        return None;
    }
    for &property in initializer.properties() {
        if let Some(prop_name_node) = property.name()
            && node_text(source_file, prop_name_node) == property_name
        {
            return normalize_to_function_like_declaration(Some(property));
        }
    }
    None
}

fn follow_typescript_reference_to_declaration(
    node: P<Node>,
    checker: &mut Checker,
) -> Option<P<Node>> {
    let sym = checker.get_symbol_at_location_exported(node);
    follow_symbol_to_declaration(sym, checker)
}

fn follow_typescript_object_literal_member_to_declaration(
    expression: P<Node>,
    property_name: &str,
    checker: &mut Checker,
) -> Option<P<Node>> {
    let sym = checker.get_symbol_at_location_exported(expression);
    follow_object_literal_symbol_member_to_declaration(sym, property_name, checker)
}

fn follow_typescript_callee_to_declaration(
    call: P<Node>,
    checker: &mut Checker,
) -> Option<P<Node>> {
    let expression = call.expression()?;
    if expression.kind() == Kind::Identifier {
        return follow_typescript_reference_to_declaration(expression, checker);
    }
    if expression.kind() == Kind::PropertyAccessExpression {
        let name = expression.name()?;
        if let Some(obj) = expression.expression()
            && let Some(decl) =
                follow_typescript_object_literal_member_to_declaration(obj, name.text(), checker)
        {
            return Some(decl);
        }
        return follow_typescript_reference_to_declaration(name, checker);
    }
    None
}

fn has_property_write(object_name: &str, property_name: &str, source_file: P<SourceFile>) -> bool {
    fn visit(node: P<Node>, object_name: &str, property_name: &str, found: &mut bool) {
        if *found {
            return;
        }
        if node.kind() == Kind::BinaryExpression {
            let binary = node.as_binary_expression();
            if binary.operator_token.kind() == Kind::EqualsToken
                && is_property_access(binary.left, object_name, property_name)
            {
                *found = true;
                return;
            }
        }
        node.for_each_child(&mut |child| {
            visit(child, object_name, property_name, found);
            false
        });
    }
    let mut found = false;
    source_file.as_node().for_each_child(&mut |child| {
        visit(child, object_name, property_name, &mut found);
        false
    });
    found
}

fn node_text(source_file: P<SourceFile>, node: P<Node>) -> String {
    let r = trim_node_range(source_file, node);
    source_file.text()[r.pos as usize..r.end as usize].to_owned()
}

fn is_property_access(node: P<Node>, object_name: &str, property_name: &str) -> bool {
    node.kind() == Kind::PropertyAccessExpression
        && node
            .expression()
            .is_some_and(|e| e.kind() == Kind::Identifier && e.text() == object_name)
        && node.name().is_some_and(|n| n.text() == property_name)
}

pub fn follow_call_to_implementation(ctx: &mut RuleContext<'_>, call: P<Node>) -> Option<P<Node>> {
    let declaration = follow_call_to_declaration(ctx, call);
    if has_body(declaration) {
        return declaration;
    }
    if let Some(callee) = sonar::callee(call)
        && sonar::is_identifier(Some(callee), &[])
    {
        if let Some(followed) = follow_reference_to_declaration(ctx, callee) {
            return Some(followed);
        }
        return declaration;
    }
    if let Some(followed) = follow_member_property_to_declaration(ctx, call) {
        return Some(followed);
    }
    declaration
}

pub fn follow_typescript_call_to_implementation(
    call: P<Node>,
    checker: &mut Checker,
) -> Option<P<Node>> {
    let signature = checker.get_resolved_signature_exported(call);
    let declaration = normalize_to_function_like_declaration(signature.declaration());
    if has_body(declaration) {
        return declaration;
    }
    if let Some(followed) = follow_typescript_callee_to_declaration(call, checker) {
        return Some(followed);
    }
    declaration
}
