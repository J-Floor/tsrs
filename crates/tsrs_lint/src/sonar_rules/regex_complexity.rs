//! Port of `SonarJS` rule `regex-complexity` (S5843) from `internal/rules/regex_complexity`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::regex::{
    self, AssertionKind, NodeId, RegExpVisitor, RegexAst, RegexNodeKind,
};

const DEFAULT_THRESHOLD: i64 = 20;

fn build_message(complexity: i64, threshold: i64) -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: format!(
            "Simplify this regular expression to reduce its complexity from {complexity} to the {threshold} allowed."
        ),
        help: String::new(),
    }
}

pub struct RegexComplexity {
    threshold: i64,
    regex_nodes: Vec<P<Node>>,
}

impl RegexComplexity {
    pub fn new(options: &Value) -> Self {
        let mut threshold = DEFAULT_THRESHOLD;
        let obj = match options {
            Value::Array(items) => items.first().and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            }),
            Value::Object(map) => Some(map),
            _ => None,
        };
        if let Some(map) = obj
            && let Some(&Value::Number(n)) = map.get("threshold")
            && n.is_finite()
        {
            threshold = n as i64;
        }
        Self { threshold, regex_nodes: Vec::new() }
    }
}

impl Rule for RegexComplexity {
    fn initialize(&mut self, _ctx: &mut RuleContext<'_>) {
        self.regex_nodes.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Exit(
                Kind::RegularExpressionLiteral
                    | Kind::NewExpression
                    | Kind::CallExpression
                    | Kind::EndOfFile
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Exit(Kind::RegularExpressionLiteral) => {
                if sonar::is_regex_literal(node) {
                    self.regex_nodes.push(node);
                }
            }
            Listener::Exit(Kind::NewExpression) => {
                if regex::is_regexp_constructor(node) {
                    self.regex_nodes.push(node);
                }
            }
            Listener::Exit(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                if sonar::is_required_parser_services(ctx)
                    && regex::is_string_regex_method_call(node, ctx)
                {
                    if let Some(&arg0) = node.arguments().first() {
                        self.regex_nodes.push(sonar::unparen(arg0));
                    }
                } else if regex::is_regexp_constructor(node) {
                    self.regex_nodes.push(node);
                }
            }
            Listener::Exit(Kind::EndOfFile) => {
                let nodes = std::mem::take(&mut self.regex_nodes);
                for regex_node in nodes {
                    check_regex_complexity(regex_node, self.threshold, ctx);
                }
            }
            _ => {}
        }
    }
}

fn check_regex_complexity(regex_node: P<Node>, threshold: i64, ctx: &mut RuleContext<'_>) {
    for regex_parts in find_regex_parts(regex_node, ctx) {
        let mut complexity = 0i64;
        let mut secondary_locations = Vec::new();
        for &regex_part in &regex_parts {
            let parsed = regex::get_parsed_regex(regex_part, ctx);
            if let Some(ref ast) = parsed {
                let mut calc = ComplexityCalculator {
                    nesting: 1,
                    complexity: 0,
                    components: Vec::new(),
                    regex_part,
                    ctx,
                };
                regex::visit_regexp_ast(ast, ast.root, &mut calc);
                for comp in calc.components {
                    secondary_locations
                        .push(sonar::to_secondary_location_range(comp.location, comp.message));
                }
                complexity += calc.complexity;
            }
        }
        if complexity > threshold
            && let Some(&first_part) = regex_parts.first()
        {
            sonar::report_node(
                ctx,
                first_part,
                build_message(complexity, threshold),
                &secondary_locations,
            );
        }
    }
}

fn find_regex_parts(node: P<Node>, ctx: &mut RuleContext<'_>) -> Vec<Vec<P<Node>>> {
    let mut finder = RegexPartFinder { ctx, parts: Vec::new(), handled_identifiers: Vec::new() };
    finder.find(node);
    finder.parts
}

struct RegexPartFinder<'a, 'b> {
    ctx: &'a mut RuleContext<'b>,
    parts: Vec<Vec<P<Node>>>,
    handled_identifiers: Vec<P<Node>>,
}

impl RegexPartFinder<'_, '_> {
    fn find(&mut self, node: P<Node>) {
        let node = sonar::unparen(node);
        if regex::is_regexp_constructor(node) {
            if let Some(&arg0) = node.arguments().first() {
                self.find(arg0);
            }
        } else if sonar::is_regex_literal(node)
            || sonar::is_string_literal(node)
            || sonar::is_static_template_literal(node)
        {
            self.parts.push(vec![node]);
        } else if sonar::is_identifier(Some(node), &[]) {
            if !self.handled_identifiers.contains(&node) {
                self.handled_identifiers.push(node);
                if let Some(initializer) =
                    sonar::get_unique_write_usage(self.ctx, node.text(), node)
                {
                    self.find(initializer);
                }
            }
        } else if sonar::is_binary_plus(node) {
            let mut literals = Vec::new();
            let binary = node.as_binary_expression();
            self.find_in_string_concatenation(binary.left, &mut literals);
            self.find_in_string_concatenation(binary.right(), &mut literals);
            if !literals.is_empty() {
                self.parts.push(literals);
            }
        }
    }

    fn find_in_string_concatenation(&mut self, node: P<Node>, literals: &mut Vec<P<Node>>) {
        let node = sonar::unparen(node);
        if sonar::is_string_literal(node) {
            literals.push(node);
        } else if sonar::is_binary_plus(node) {
            let binary = node.as_binary_expression();
            self.find_in_string_concatenation(binary.left, literals);
            self.find_in_string_concatenation(binary.right(), literals);
        } else {
            self.find(node);
        }
    }
}

struct ComplexityComponent {
    location: Range,
    message: String,
}

struct ComplexityCalculator<'a, 'b> {
    nesting: i64,
    complexity: i64,
    components: Vec<ComplexityComponent>,
    regex_part: P<Node>,
    ctx: &'a RuleContext<'b>,
}

impl ComplexityCalculator<'_, '_> {
    fn increase_complexity(
        &mut self,
        ast: &RegexAst,
        increment: i64,
        node: NodeId,
        offset: [isize; 2],
    ) {
        self.complexity += increment;
        let message = if increment > 1 {
            format!("+{increment} (incl {} for nesting)", increment - 1)
        } else {
            format!("+{increment}")
        };
        if let Some(loc) = regex::get_regexp_location(self.regex_part, ast, node, self.ctx, offset)
        {
            self.components.push(ComplexityComponent { location: loc, message });
        }
    }

    fn on_disjunction_enter(&mut self, ast: &RegexAst, node: NodeId) {
        let Some(alternatives) = ast.alternatives(node) else {
            return;
        };
        if alternatives.len() > 1 {
            let mut increment = self.nesting;
            let mut slice = alternatives;
            while slice.len() > 1 {
                let r = regex::get_regexp_range(self.regex_part, ast, slice[1]);
                let diff = (r[1] - r[0]).cast_signed();
                self.increase_complexity(ast, increment, slice[1], [-1, -diff]);
                increment = 1;
                slice = &slice[1..];
            }
            self.nesting += 1;
        }
    }

    fn on_disjunction_leave(&mut self, ast: &RegexAst, node: NodeId) {
        if ast.alternatives(node).is_some_and(|alts| alts.len() > 1) {
            self.nesting -= 1;
        }
    }
}

impl RegExpVisitor for ComplexityCalculator<'_, '_> {
    fn on_assertion_enter(&mut self, ast: &RegexAst, id: NodeId) {
        if let RegexNodeKind::Assertion { kind, .. } = ast.kind(id)
            && kind.is_lookaround()
        {
            let r = regex::get_regexp_range(self.regex_part, ast, id);
            let prefix: isize = if *kind == AssertionKind::Lookahead { 2 } else { 3 };
            let shift = -((r[1] - r[0]).cast_signed() - 1) + prefix;
            self.increase_complexity(ast, self.nesting, id, [0, shift]);
            self.nesting += 1;
            self.on_disjunction_enter(ast, id);
        }
    }

    fn on_assertion_leave(&mut self, ast: &RegexAst, id: NodeId) {
        if let RegexNodeKind::Assertion { kind, .. } = ast.kind(id)
            && kind.is_lookaround()
        {
            self.on_disjunction_leave(ast, id);
            self.nesting -= 1;
        }
    }

    fn on_backreference_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.increase_complexity(ast, 1, id, [0, 0]);
    }

    fn on_capturing_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.on_disjunction_enter(ast, id);
    }

    fn on_capturing_group_leave(&mut self, ast: &RegexAst, id: NodeId) {
        self.on_disjunction_leave(ast, id);
    }

    fn on_character_class_enter(&mut self, ast: &RegexAst, id: NodeId) {
        let r = regex::get_regexp_range(self.regex_part, ast, id);
        let shift = -((r[1] - r[0]).cast_signed() - 1);
        self.increase_complexity(ast, 1, id, [0, shift]);
        self.nesting += 1;
    }

    fn on_character_class_leave(&mut self, _ast: &RegexAst, _id: NodeId) {
        self.nesting -= 1;
    }

    fn on_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.on_disjunction_enter(ast, id);
    }

    fn on_group_leave(&mut self, ast: &RegexAst, id: NodeId) {
        self.on_disjunction_leave(ast, id);
    }

    fn on_pattern_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.on_disjunction_enter(ast, id);
    }

    fn on_pattern_leave(&mut self, ast: &RegexAst, id: NodeId) {
        self.on_disjunction_leave(ast, id);
    }

    fn on_quantifier_enter(&mut self, ast: &RegexAst, id: NodeId) {
        if let RegexNodeKind::Quantifier { element, .. } = *ast.kind(id) {
            let start_range = regex::get_regexp_range(self.regex_part, ast, id);
            let element_range = regex::get_regexp_range(self.regex_part, ast, element);
            let shift = element_range[1].cast_signed() - start_range[0].cast_signed();
            self.increase_complexity(ast, self.nesting, id, [shift, 0]);
            self.nesting += 1;
        }
    }

    fn on_quantifier_leave(&mut self, _ast: &RegexAst, _id: NodeId) {
        self.nesting -= 1;
    }
}
