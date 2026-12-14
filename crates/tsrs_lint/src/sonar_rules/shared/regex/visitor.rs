//! `RegExpVisitor` / `visit_regexp_ast` ported from `internal/sonar/regex/visitor.go`.

use super::ast_full::{NodeId, RegexAst, RegexNodeKind};

/// Visitor trait mirroring `@eslint-community/regexpp` `RegExpVisitor.Handlers`.
///
/// Every method defaults to a no-op.
pub trait RegExpVisitor {
    fn on_alternative_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_alternative_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_assertion_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_assertion_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_backreference_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_backreference_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_capturing_group_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_capturing_group_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_character_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_character_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_character_class_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_character_class_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_character_class_range_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_character_class_range_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_character_set_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_character_set_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_class_intersection_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_class_intersection_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_class_string_disjunction_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_class_string_disjunction_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_class_subtraction_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_class_subtraction_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_expression_character_class_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_expression_character_class_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_flags_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_flags_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_group_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_group_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_modifier_flags_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_modifier_flags_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_modifiers_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_modifiers_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_pattern_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_pattern_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_quantifier_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_quantifier_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_regexp_literal_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_regexp_literal_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_string_alternative_enter(&mut self, _ast: &RegexAst, _id: NodeId) {}
    fn on_string_alternative_leave(&mut self, _ast: &RegexAst, _id: NodeId) {}
}

/// Visits `node` and all its descendants in exact `regexpp` traversal order.
pub fn visit_regexp_ast<V: RegExpVisitor + ?Sized>(ast: &RegexAst, node: NodeId, visitor: &mut V) {
    match &ast.node(node).kind {
        RegexNodeKind::Alternative { elements } => {
            visitor.on_alternative_enter(ast, node);
            for &el in elements {
                visit_regexp_ast(ast, el, visitor);
            }
            visitor.on_alternative_leave(ast, node);
        }
        RegexNodeKind::Assertion { kind, alternatives, .. } => {
            visitor.on_assertion_enter(ast, node);
            if kind.is_lookaround() {
                for &alt in alternatives {
                    visit_regexp_ast(ast, alt, visitor);
                }
            }
            visitor.on_assertion_leave(ast, node);
        }
        RegexNodeKind::Backreference { .. } => {
            visitor.on_backreference_enter(ast, node);
            visitor.on_backreference_leave(ast, node);
        }
        RegexNodeKind::CapturingGroup { alternatives, .. } => {
            visitor.on_capturing_group_enter(ast, node);
            for &alt in alternatives {
                visit_regexp_ast(ast, alt, visitor);
            }
            visitor.on_capturing_group_leave(ast, node);
        }
        RegexNodeKind::Character { .. } => {
            visitor.on_character_enter(ast, node);
            visitor.on_character_leave(ast, node);
        }
        RegexNodeKind::CharacterClass { elements, .. } => {
            visitor.on_character_class_enter(ast, node);
            for &el in elements {
                visit_regexp_ast(ast, el, visitor);
            }
            visitor.on_character_class_leave(ast, node);
        }
        RegexNodeKind::CharacterClassRange { min, max } => {
            visitor.on_character_class_range_enter(ast, node);
            visit_regexp_ast(ast, *min, visitor);
            visit_regexp_ast(ast, *max, visitor);
            visitor.on_character_class_range_leave(ast, node);
        }
        RegexNodeKind::CharacterSet { .. } => {
            visitor.on_character_set_enter(ast, node);
            visitor.on_character_set_leave(ast, node);
        }
        RegexNodeKind::ClassIntersection { left, right } => {
            visitor.on_class_intersection_enter(ast, node);
            visit_regexp_ast(ast, *left, visitor);
            visit_regexp_ast(ast, *right, visitor);
            visitor.on_class_intersection_leave(ast, node);
        }
        RegexNodeKind::ClassStringDisjunction { alternatives } => {
            visitor.on_class_string_disjunction_enter(ast, node);
            for &alt in alternatives {
                visit_regexp_ast(ast, alt, visitor);
            }
            visitor.on_class_string_disjunction_leave(ast, node);
        }
        RegexNodeKind::ClassSubtraction { left, right } => {
            visitor.on_class_subtraction_enter(ast, node);
            visit_regexp_ast(ast, *left, visitor);
            visit_regexp_ast(ast, *right, visitor);
            visitor.on_class_subtraction_leave(ast, node);
        }
        RegexNodeKind::ExpressionCharacterClass { expression, .. } => {
            visitor.on_expression_character_class_enter(ast, node);
            visit_regexp_ast(ast, *expression, visitor);
            visitor.on_expression_character_class_leave(ast, node);
        }
        RegexNodeKind::Flags(_) => {
            visitor.on_flags_enter(ast, node);
            visitor.on_flags_leave(ast, node);
        }
        RegexNodeKind::Group { modifiers, alternatives } => {
            visitor.on_group_enter(ast, node);
            if let Some(m) = *modifiers {
                visit_regexp_ast(ast, m, visitor);
            }
            for &alt in alternatives {
                visit_regexp_ast(ast, alt, visitor);
            }
            visitor.on_group_leave(ast, node);
        }
        RegexNodeKind::ModifierFlags { .. } => {
            visitor.on_modifier_flags_enter(ast, node);
            visitor.on_modifier_flags_leave(ast, node);
        }
        RegexNodeKind::Modifiers { add, remove } => {
            visitor.on_modifiers_enter(ast, node);
            if let Some(a) = *add {
                visit_regexp_ast(ast, a, visitor);
            }
            if let Some(r) = *remove {
                visit_regexp_ast(ast, r, visitor);
            }
            visitor.on_modifiers_leave(ast, node);
        }
        RegexNodeKind::Pattern { alternatives } => {
            visitor.on_pattern_enter(ast, node);
            for &alt in alternatives {
                visit_regexp_ast(ast, alt, visitor);
            }
            visitor.on_pattern_leave(ast, node);
        }
        RegexNodeKind::Quantifier { element, .. } => {
            visitor.on_quantifier_enter(ast, node);
            visit_regexp_ast(ast, *element, visitor);
            visitor.on_quantifier_leave(ast, node);
        }
        RegexNodeKind::RegExpLiteral { pattern, flags } => {
            visitor.on_regexp_literal_enter(ast, node);
            visit_regexp_ast(ast, *pattern, visitor);
            visit_regexp_ast(ast, *flags, visitor);
            visitor.on_regexp_literal_leave(ast, node);
        }
        RegexNodeKind::StringAlternative { elements } => {
            visitor.on_string_alternative_enter(ast, node);
            for &el in elements {
                visit_regexp_ast(ast, el, visitor);
            }
            visitor.on_string_alternative_leave(ast, node);
        }
    }
}
