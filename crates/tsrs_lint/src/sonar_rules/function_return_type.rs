//! Port of `SonarJS` rule `function-return-type` (S3800) from `internal/rules/function_return_type`.

use tsrs_ast::{self as ast, Kind, Node, SourceFile};
use tsrs_checker::printer_types::Flags as NodeBuilderFlags;
use tsrs_checker::{Checker, Signature, Type, TypeFlags};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

#[derive(Default)]
struct FunctionScope {
    return_statements: Vec<P<Node>>,
}

fn is_a_sanitation_function(signature: P<Signature>, checker: &mut Checker) -> bool {
    let return_type = checker.get_return_type_of_signature_exported(signature);
    if !return_type.flags().intersects(TypeFlags::Union) {
        return false;
    }
    let types = return_type.types();
    types.len() == 2
        && types.iter().copied().any(sonar::is_boolean_true_type)
        && types.iter().copied().any(sonar::is_string_type)
}

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "differentReturnTypes".into(),
        description: "Refactor this function to always return the same type.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct FunctionReturnType {
    scopes: Vec<FunctionScope>,
}

impl Rule for FunctionReturnType {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::ArrowFunction
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
                    | Kind::ReturnStatement
                    | Kind::EndOfFile
            ) | Listener::Exit(
                Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::ArrowFunction
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        match listener {
            Listener::Enter(Kind::ReturnStatement) => {
                if let Some(scope) = self.scopes.last_mut()
                    && return_argument(node).is_some()
                {
                    scope.return_statements.push(node);
                }
            }
            Listener::Enter(Kind::EndOfFile) => {
                self.scopes.clear();
            }
            Listener::Enter(_) => {
                if sonar::is_function_node(node) {
                    self.scopes.push(FunctionScope::default());
                }
            }
            Listener::Exit(_) => {
                if !sonar::is_function_node(node) {
                    return;
                }
                let Some(scope) = self.scopes.pop() else {
                    return;
                };
                let return_statements = scope.return_statements;
                if return_statements.len() <= 1
                    || return_statements.iter().any(|&ret_stmt| {
                        return_argument(ret_stmt).is_some_and(|arg| arg.kind() == Kind::ThisKeyword)
                    })
                {
                    return;
                }
                let signature = ctx.checker.get_signature_from_declaration_exported(node);
                if !has_multiple_return_types(signature, ctx.checker, ctx.source_file) {
                    return;
                }
                if is_a_sanitation_function(signature, ctx.checker) {
                    return;
                }

                let mut stmts = Vec::new();
                for &ret_stmt in &return_statements {
                    let Some(arg) = return_argument(ret_stmt) else {
                        continue;
                    };
                    let t = sonar::get_type_from_tree_node(ctx, arg);
                    if !is_null_like(t) && !sonar::is_any(t) {
                        stmts.push(ret_stmt);
                    }
                }
                let mut stmts_types = Vec::with_capacity(stmts.len());
                for &ret_stmt in &stmts {
                    let arg = return_argument(ret_stmt).expect("filtered return has argument");
                    stmts_types.push(sonar::get_type_from_tree_node(ctx, arg));
                }
                let stmt_categories: Vec<String> =
                    stmts_types.iter().map(|&t| pretty_print(t, ctx.checker)).collect();
                if distinct(&stmt_categories).len() <= 1 {
                    return;
                }
                let Some(loc) = sonar::get_main_function_token_location(
                    ctx.source_file,
                    node,
                    sonar::get_parent(node),
                ) else {
                    return;
                };
                let secondary_locations: Vec<sonar::IssueLocation> = stmts
                    .iter()
                    .zip(stmts_types.iter())
                    .map(|(&stmt, &ty)| {
                        sonar::to_secondary_location(
                            ctx.source_file,
                            stmt,
                            format!("Returns {}", pretty_print(ty, ctx.checker)),
                        )
                    })
                    .collect();
                sonar::report_range(ctx, loc, build_message(), &secondary_locations);
            }
            _ => {}
        }
    }
}

fn return_argument(ret_stmt: P<Node>) -> Option<P<Node>> {
    ret_stmt.expression().map(sonar::unparen)
}

fn has_multiple_return_types(
    signature: P<Signature>,
    checker: &mut Checker,
    file: P<SourceFile>,
) -> bool {
    let raw_return = checker.get_return_type_of_signature_exported(signature);
    let return_type = checker.get_base_type_of_literal_type_exported(raw_return);
    is_mixing_types(return_type, checker) && !has_return_type_jsdoc(signature, file)
}

fn is_mixing_types(t: P<Type>, checker: &mut Checker) -> bool {
    if !t.flags().intersects(TypeFlags::Union) {
        return false;
    }
    let mut printed = Vec::new();
    for &tp in t.types() {
        if !is_null_like(tp) {
            printed.push(pretty_print(tp, checker));
        }
    }
    distinct(&printed).len() > 1
}

fn has_return_type_jsdoc(signature: P<Signature>, file: P<SourceFile>) -> bool {
    let Some(declaration) = signature.declaration() else {
        return false;
    };
    for tag in declaration_jsdoc_tags(declaration, file) {
        let tag_name = tag.tag_name();
        if matches!(tag_name.text(), "return" | "returns") {
            return true;
        }
    }
    false
}

fn declaration_jsdoc_tags(declaration: P<Node>, file: P<SourceFile>) -> Vec<P<Node>> {
    let mut tags = Vec::new();
    let mut current = Some(declaration);
    while let Some(curr) = current {
        let jsdocs = curr.jsdoc(Some(file.get()));
        if let Some(&last_jsdoc) = jsdocs.last()
            && let Some(tag_list) = last_jsdoc.as_jsdoc().tags
        {
            tags.extend_from_slice(tag_list.nodes());
        }
        current = ast::get_next_jsdoc_comment_location(curr);
    }
    tags
}

fn distinct(values: &[String]) -> Vec<String> {
    let mut result = Vec::with_capacity(values.len());
    for v in values {
        if !result.contains(v) {
            result.push(v.clone());
        }
    }
    result
}

fn pretty_print(t: P<Type>, checker: &mut Checker) -> String {
    if t.flags().intersects(TypeFlags::UnionOrIntersection) {
        let delimiter = if t.flags().intersects(TypeFlags::Union) { " | " } else { " & " };
        let printed: Vec<String> = t.types().iter().map(|&tp| pretty_print(tp, checker)).collect();
        return distinct(&printed).join(delimiter);
    }
    if t.flags().intersects(TypeFlags::Object) {
        if let Some(type_node) = checker.type_to_type_node(t, None, NodeBuilderFlags::None, None) {
            if type_node.kind() == Kind::FunctionType {
                return "function".into();
            }
            if type_node.kind() == Kind::ArrayType || is_typed_array(t, checker) {
                return "array".into();
            }
        }
        return "object".into();
    }
    let base = checker.get_base_type_of_literal_type_exported(t);
    checker.type_to_string_exported(base)
}

fn is_typed_array(t: P<Type>, checker: &mut Checker) -> bool {
    let type_as_string = checker.type_to_string_exported(t);
    if type_as_string.ends_with("Array") {
        return true;
    }
    if !type_as_string.ends_with('>') {
        return false;
    }
    let Some(generic_start) = type_as_string.rfind('<') else {
        return false;
    };
    generic_start > 0
        && type_as_string[..generic_start].ends_with("Array")
        && !type_as_string[generic_start + 1..type_as_string.len() - 1].contains('>')
}

fn is_null_like(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::Null | TypeFlags::Void | TypeFlags::Undefined)
}
