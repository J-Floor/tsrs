//! Port of `SonarJS` rule `no-redundant-optional` (S4782) from
//! `internal/rules/no_redundant_optional`.

use tsrs_ast::{self as ast, Kind, ModifierFlags, Node, SourceFile};
use tsrs_checker::{Checker, Type, TypeFlags};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_redundant_undefined_message() -> RuleMessage {
    RuleMessage {
        id: "redundantUndefined".into(),
        description: "Remove this redundant 'undefined' type annotation.".into(),
        help: String::new(),
    }
}

fn build_redundant_undefined_type_message() -> RuleMessage {
    RuleMessage {
        id: "redundantUndefinedType".into(),
        description: "Consider removing the redundant 'undefined' type.".into(),
        help: String::new(),
    }
}

fn build_undefined_in_annotation_message(root_type_text: &str) -> RuleMessage {
    RuleMessage {
        id: "undefinedInAnnotation".into(),
        description: format!(
            "The type annotation '{root_type_text}' includes 'undefined'. Use a type without 'undefined' here, keeping '?'."
        ),
        help: String::new(),
    }
}

fn build_remove_undefined_suggestion_message() -> RuleMessage {
    RuleMessage {
        id: "removeUndefined".into(),
        description: r#"Remove "undefined" type annotation"#.into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoRedundantOptional;

impl Rule for NoRedundantOptional {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(Kind::PropertyDeclaration | Kind::PropertySignature)
        )
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        if node.kind() == Kind::PropertyDeclaration
            && ast::has_syntactic_modifier(node, ModifierFlags::Abstract | ModifierFlags::Accessor)
        {
            return;
        }
        let compiler_options = ctx.program.options();
        let can_resolve_types =
            compiler_options.get_strict_option_value(compiler_options.strict_null_checks);
        let exact_optional = compiler_options.exact_optional_property_types.is_true();

        let Some(optional_token) = get_first_question_token(ctx.source_file, node) else {
            return;
        };
        let Some(root_type) =
            sonar::estree_type_annotation(node.type_node()).map(ast::skip_type_parentheses)
        else {
            return;
        };
        let optional = node.postfix_token().is_some_and(|t| t.kind() == Kind::QuestionToken);
        if !optional {
            return;
        }

        if exact_optional {
            if can_resolve_types
                && let Some(redundant_undefined) =
                    find_redundant_undefined_type_node(root_type, ctx.checker)
            {
                let loc = trim_node_range(ctx.source_file, redundant_undefined);
                let file = ctx.source_file;
                sonar::report_range_with_suggestions(
                    ctx,
                    loc,
                    build_redundant_undefined_message(),
                    &[],
                    || vec![get_undefined_removal_suggestion(file, redundant_undefined)],
                );
            }
            return;
        }

        let Some(type_node) = find_undefined_type_node(ctx, root_type, can_resolve_types) else {
            return;
        };
        if is_unresolved_never_union(root_type, type_node, can_resolve_types, ctx.checker) {
            return;
        }

        let file = ctx.source_file;
        let has_union_parent =
            estree_type_parent(type_node).is_some_and(|p| p.kind() == Kind::UnionType);
        let secondary = [sonar::to_secondary_location(file, type_node, "")];
        if has_union_parent {
            sonar::report_range_with_suggestions(
                ctx,
                optional_token,
                build_redundant_undefined_type_message(),
                &secondary,
                || vec![get_undefined_removal_suggestion(file, type_node)],
            );
        } else {
            let r = trim_node_range(file, root_type);
            let root_text = &file.text()[r.pos as usize..r.end as usize];
            sonar::report_range(
                ctx,
                optional_token,
                build_undefined_in_annotation_message(root_text),
                &secondary,
            );
        }
    }
}

fn find_undefined_type_node(
    ctx: &mut RuleContext<'_>,
    root_type: P<Node>,
    can_resolve_types: bool,
) -> Option<P<Node>> {
    let syntactic = if root_type.kind() == Kind::UnionType {
        find_syntactic_undefined_type_node(root_type)
    } else {
        None
    };
    if syntactic.is_some() || !can_resolve_types {
        return syntactic;
    }
    find_semantic_undefined_type_node(ctx, root_type)
}

fn is_unresolved_never_union(
    root_type: P<Node>,
    type_node: P<Node>,
    can_resolve_types: bool,
    checker: &mut Checker,
) -> bool {
    if can_resolve_types {
        return false;
    }
    for member in union_constituents(root_type) {
        if !(member == type_node
            || is_intrinsic_never_type(checker.get_type_at_location(member)))
        {
            return false;
        }
    }
    true
}

fn get_first_question_token(file: P<SourceFile>, node: P<Node>) -> Option<Range> {
    let start = trim_node_range(file, node).pos;
    let node_end = node.end().expect_source("property end");
    let mut s = tsrs_scanner::get_scanner_for_source_file(file, start);
    while s.token() != Kind::EndOfFile && s.token_start() < node_end {
        if s.token() == Kind::QuestionToken {
            return Some(Range { pos: s.token_start(), end: s.token_end() });
        }
        s.scan();
    }
    None
}

fn estree_type_parent(node: P<Node>) -> Option<P<Node>> {
    let mut parent = node.parent();
    while let Some(p) = parent {
        if p.kind() != Kind::ParenthesizedType {
            return Some(p);
        }
        parent = p.parent();
    }
    None
}

fn union_types(union: P<Node>) -> Vec<P<Node>> {
    union
        .as_union_type_node()
        .types()
        .nodes()
        .iter()
        .map(|&t| ast::skip_type_parentheses(t))
        .collect()
}

fn is_intrinsic_never_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::Never)
}

fn find_redundant_undefined_type_node(
    root_type: P<Node>,
    checker: &mut Checker,
) -> Option<P<Node>> {
    let members = union_constituents(root_type);
    members.iter().copied().find(|&member| {
        member.kind() == Kind::UndefinedKeyword
            && members.iter().any(|&other| other != member && contains_undefined(other, checker))
    })
}

fn union_constituents(type_node: P<Node>) -> Vec<P<Node>> {
    let type_node = ast::skip_type_parentheses(type_node);
    if type_node.kind() != Kind::UnionType {
        return vec![type_node];
    }
    let mut result = Vec::new();
    for t in union_types(type_node) {
        result.extend(union_constituents(t));
    }
    result
}

fn find_semantic_undefined_type_node(
    ctx: &mut RuleContext<'_>,
    root_type: P<Node>,
) -> Option<P<Node>> {
    let t = ctx.checker.get_type_at_location(root_type);
    if !t.flags().intersects(TypeFlags::Union) {
        return None;
    }
    let members = t.types();
    let has_undefined = members.iter().copied().any(is_undefined_type);
    let has_all_undefined = members.iter().copied().all(is_undefined_type);
    if !has_undefined || has_all_undefined {
        return None;
    }
    if has_inline_union_position_undefined(root_type, ctx.checker) {
        return Some(root_type);
    }
    let internal = sonar::classify_types_by_origin(ctx, root_type).internal;
    let undefined_reachable_from_internal =
        internal.iter().any(|&member| contains_undefined(member, ctx.checker));
    if undefined_reachable_from_internal {
        return Some(root_type);
    }
    None
}

fn has_inline_union_position_undefined(root: P<Node>, checker: &mut Checker) -> bool {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == Kind::UndefinedKeyword
            && estree_type_parent(node).is_some_and(|p| p.kind() == Kind::UnionType)
        {
            return true;
        }
        push_propagating_children(node, &mut stack, checker);
    }
    false
}

fn push_propagating_children(node: P<Node>, stack: &mut Vec<P<Node>>, checker: &mut Checker) {
    if node.kind() == Kind::UnionType {
        stack.extend(union_types(node));
    } else if node.kind() == Kind::TypeReference
        && propagates_undefined(node, checker)
        && let Some(type_args) = node.as_type_reference_node().type_arguments()
    {
        for &param in type_args.nodes() {
            stack.push(ast::skip_type_parentheses(param));
        }
    }
}

fn is_undefined_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::Undefined)
}

fn propagates_undefined(node: P<Node>, checker: &mut Checker) -> bool {
    let t = checker.get_type_at_location(node);
    t.flags().intersects(TypeFlags::Union) && t.types().iter().copied().any(is_undefined_type)
}

fn contains_undefined(node: P<Node>, checker: &mut Checker) -> bool {
    let t = checker.get_type_at_location(node);
    let undefined_ty = checker.get_undefined_type();
    if t.flags().intersects(TypeFlags::Union) {
        t.types().contains(&undefined_ty)
    } else {
        t == undefined_ty
    }
}

fn find_syntactic_undefined_type_node(type_node: P<Node>) -> Option<P<Node>> {
    if type_node.kind() == Kind::UndefinedKeyword {
        return Some(type_node);
    }
    if type_node.kind() == Kind::UnionType {
        for t in union_types(type_node) {
            if let Some(found) = find_syntactic_undefined_type_node(t) {
                return Some(found);
            }
        }
    }
    None
}

fn get_undefined_removal_suggestion(file: P<SourceFile>, undefined_type: P<Node>) -> Suggestion {
    let mut fixes = Vec::new();
    let union_type = estree_type_parent(undefined_type).expect("union parent");
    let types = union_types(union_type);
    if types.len() == 2 {
        let other_type = if types[0] == undefined_type { types[1] } else { types[0] };
        let other_range = trim_node_range(file, other_type);
        let other_type_text = file.text()[other_range.pos as usize..other_range.end as usize].to_owned();
        let replace_union = replace_node(file, union_type, other_type_text);

        if let Some(parent) = union_type.parent()
            && parent.kind() == Kind::ParenthesizedType
        {
            let paren_range = trim_node_range(file, parent);
            fixes.push(Fix {
                range: Range { pos: paren_range.pos, end: paren_range.pos + 1 },
                text: String::new(),
            });
            fixes.push(replace_union);
            fixes.push(Fix {
                range: Range { pos: paren_range.end - 1, end: paren_range.end },
                text: String::new(),
            });
        } else {
            fixes.push(replace_union);
        }
    } else if let Some(index) = types.iter().position(|&t| t == undefined_type) {
        let undefined_range = trim_node_range(file, undefined_type);
        if index == 0 {
            let next_range = trim_node_range(file, types[1]);
            fixes.push(Fix {
                range: Range { pos: undefined_range.pos, end: next_range.pos },
                text: String::new(),
            });
        } else {
            let previous_range = trim_node_range(file, types[index - 1]);
            fixes.push(Fix {
                range: Range { pos: previous_range.end, end: undefined_range.end },
                text: String::new(),
            });
        }
    }
    Suggestion { message: build_remove_undefined_suggestion_message(), fixes }
}
