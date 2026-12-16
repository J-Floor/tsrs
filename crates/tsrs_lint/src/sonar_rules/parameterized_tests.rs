//! Port of `SonarJS` rule `parameterized-tests` (S5976) from `internal/rules/parameterized_tests`.

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::equivalence;
use crate::sonar_rules::shared::testing;

const MESSAGE_REPLACE_WITH_PARAMETERIZED_TEST: &str =
    "Replace these {{count}} tests with a single Parameterized one.";

const JEST_MODULES: &[&str] = &["jest", "@jest/globals"];
const PLAYWRIGHT_MODULES: &[&str] = &["@playwright/test"];
const VITEST_MODULES: &[&str] = &["vitest"];
const BUN_MODULES: &[&str] = &["bun:test"];
const SUPPORTED_MODULE_FQNS: &[&str] =
    &["bun:test", "jest", "@jest.globals", "vitest", "@playwright.test"];
const UNSUPPORTED_TEST_MODULES: &[&str] =
    &["cypress", "jasmine", "jasmine-core", "jasmine-node", "karma-jasmine", "mocha"];

const TEST_FUNCTION_NAMES: &[&str] = &["it", "test"];
const COMMON_TEST_MODIFIERS: &[&str] = &["only"];
const JEST_TEST_MODIFIERS: &[&str] = &["concurrent", "failing"];
const PLAYWRIGHT_TEST_MODIFIERS: &[&str] = &["fail", "slow"];
const VITEST_TEST_MODIFIERS: &[&str] = &["concurrent", "fails", "sequential"];

const MIN_SIMILAR_TESTS: usize = 3;
const MIN_STATEMENTS: usize = 2;
const MAX_PARAMETERS: usize = 3;

#[derive(Clone, Copy, Default)]
struct ActiveFrameworks {
    jest: bool,
    playwright: bool,
    vitest: bool,
    bun: bool,
}

struct ScopeFrame {
    disabled: bool,
    tests: Vec<TestCandidate>,
}

#[derive(Clone, Copy)]
struct TestCall {
    callback: P<Node>,
    concrete: bool,
}

struct TestCandidate {
    body: Vec<P<Node>>,
    title_node: P<Node>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LiteralCategory {
    None,
    Bigint,
    Boolean,
    Null,
    Number,
    String,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct TokenKey {
    start: usize,
    end: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Classification {
    Undefined,
    Concrete,
    Ignored,
}

#[derive(Default)]
pub struct ParameterizedTests {
    active_frameworks: ActiveFrameworks,
    allow_global_test_functions: bool,
    enabled: bool,
    tokens: Option<equivalence::TokenCache>,
    scope_stack: Vec<ScopeFrame>,
    function_stack: Vec<P<Node>>,
    test_callbacks: FxHashSet<P<Node>>,
}

impl Rule for ParameterizedTests {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.active_frameworks = ActiveFrameworks {
            jest: sonar::imports_or_depends_on_module(ctx, JEST_MODULES, JEST_MODULES),
            playwright: sonar::imports_or_depends_on_module(
                ctx,
                PLAYWRIGHT_MODULES,
                PLAYWRIGHT_MODULES,
            ),
            vitest: sonar::imports_or_depends_on_module(ctx, VITEST_MODULES, VITEST_MODULES),
            bun: sonar::imports_or_depends_on_module(ctx, BUN_MODULES, BUN_MODULES),
        };
        self.enabled = self.active_frameworks.jest
            || self.active_frameworks.playwright
            || self.active_frameworks.vitest
            || self.active_frameworks.bun;
        self.scope_stack.clear();
        self.function_stack.clear();
        self.test_callbacks.clear();

        if self.enabled {
            self.allow_global_test_functions =
                !sonar::imports_module(ctx, UNSUPPORTED_TEST_MODULES);
            self.tokens = Some(equivalence::TokenCache::new(ctx.source_file));
            // Program frame
            self.scope_stack.push(ScopeFrame { disabled: false, tests: Vec::new() });
        } else {
            self.allow_global_test_functions = false;
            self.tokens = None;
        }
    }

    fn listens_to(&self, listener: Listener) -> bool {
        if !self.enabled {
            return false;
        }
        matches!(
            listener,
            Listener::Enter(
                Kind::EndOfFile
                    | Kind::Block
                    | Kind::CallExpression
                    | Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::ArrowFunction
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
            ) | Listener::Exit(
                Kind::Block
                    | Kind::FunctionDeclaration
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
        match listener {
            Listener::Enter(Kind::EndOfFile) => {
                if let Some(frame) = self.scope_stack.pop() {
                    self.check_similar_tests(ctx, &frame.tests);
                }
            }
            Listener::Enter(Kind::Block) => {
                if is_static_block_body(node) {
                    return;
                }
                let is_test_callback_body = self.function_stack.last().is_some_and(|&curr_fn| {
                    self.test_callbacks.contains(&curr_fn) && curr_fn.body() == Some(node)
                });
                let parent_disabled = self.scope_stack.last().is_some_and(|f| f.disabled);
                self.scope_stack.push(ScopeFrame {
                    disabled: parent_disabled || is_test_callback_body,
                    tests: Vec::new(),
                });
            }
            Listener::Exit(Kind::Block) => {
                if is_static_block_body(node) {
                    return;
                }
                if let Some(frame) = self.scope_stack.pop()
                    && !frame.disabled
                {
                    self.check_similar_tests(ctx, &frame.tests);
                }
            }
            Listener::Enter(
                Kind::FunctionDeclaration
                | Kind::FunctionExpression
                | Kind::ArrowFunction
                | Kind::MethodDeclaration
                | Kind::GetAccessor
                | Kind::SetAccessor
                | Kind::Constructor,
            ) => {
                if is_callback_function_node(node) {
                    self.function_stack.push(node);
                }
            }
            Listener::Exit(
                Kind::FunctionDeclaration
                | Kind::FunctionExpression
                | Kind::ArrowFunction
                | Kind::MethodDeclaration
                | Kind::GetAccessor
                | Kind::SetAccessor
                | Kind::Constructor,
            ) => {
                if is_callback_function_node(node) {
                    self.test_callbacks.remove(&node);
                    self.function_stack.pop();
                }
            }
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                let Some(call) = self.get_test_call(ctx, node) else {
                    return;
                };
                self.test_callbacks.insert(call.callback);

                if let Some(candidate) = to_test_candidate(node, call)
                    && let Some(frame) = self.scope_stack.last_mut()
                    && !frame.disabled
                {
                    frame.tests.push(candidate);
                }
            }
            _ => {}
        }
    }
}

impl ParameterizedTests {
    fn get_test_call(&self, ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<TestCall> {
        let classification = self.classify_test_call(ctx, node);
        if classification == Classification::Undefined {
            return None;
        }
        let callback = node
            .arguments()
            .iter()
            .map(|&arg| sonar::unparen(arg))
            .find(|&arg| is_callback_function_node(arg))?;
        Some(TestCall { callback, concrete: classification == Classification::Concrete })
    }

    fn classify_test_call(&self, ctx: &mut RuleContext<'_>, node: P<Node>) -> Classification {
        let Some(callee_parts) = testing::get_mocha_callee_parts(sonar::callee(node)) else {
            return Classification::Undefined;
        };
        let Some((_, modifiers)) =
            self.get_supported_test_construct(ctx, callee_parts.base, &callee_parts.modifiers)
        else {
            return Classification::Undefined;
        };
        if modifiers.iter().all(|m| self.is_concrete_modifier(m)) {
            Classification::Concrete
        } else {
            Classification::Ignored
        }
    }

    fn get_supported_test_construct(
        &self,
        ctx: &mut RuleContext<'_>,
        base: P<Node>,
        modifiers: &[String],
    ) -> Option<(String, Vec<String>)> {
        let fqn = sonar::get_fully_qualified_name(ctx, base);
        if let Some(imported_name) = get_test_name_from_fqn(fqn.as_deref()) {
            return Some((imported_name.to_owned(), modifiers.to_vec()));
        }

        if let Some((first, rest)) = modifiers.split_first()
            && TEST_FUNCTION_NAMES.contains(&first.as_str())
            && is_supported_module(fqn.as_deref())
        {
            return Some((first.clone(), rest.to_vec()));
        }

        let scope_id = sonar::get_scope(ctx, base);
        let var_id = sonar::get_variable_from_scope(ctx, scope_id, base.text());
        let has_defs = if let Some(vid) = var_id {
            let sm_rc = sonar::get_scope_manager(ctx);
            let sm = sm_rc.borrow();
            !sm.var(vid).defs.is_empty()
        } else {
            false
        };

        if self.allow_global_test_functions
            && !has_defs
            && TEST_FUNCTION_NAMES.contains(&base.text())
            && (self.active_frameworks.jest || self.active_frameworks.vitest)
        {
            return Some((base.text().to_owned(), modifiers.to_vec()));
        }

        None
    }

    fn is_concrete_modifier(&self, modifier: &str) -> bool {
        if COMMON_TEST_MODIFIERS.contains(&modifier) {
            return true;
        }
        if self.active_frameworks.jest && JEST_TEST_MODIFIERS.contains(&modifier) {
            return true;
        }
        if self.active_frameworks.playwright && PLAYWRIGHT_TEST_MODIFIERS.contains(&modifier) {
            return true;
        }
        self.active_frameworks.vitest && VITEST_TEST_MODIFIERS.contains(&modifier)
    }

    fn check_similar_tests(&mut self, ctx: &mut RuleContext<'_>, tests: &[TestCandidate]) {
        if tests.len() < MIN_SIMILAR_TESTS {
            return;
        }
        let tokens =
            self.tokens.get_or_insert_with(|| equivalence::TokenCache::new(ctx.source_file));
        let mut handled = vec![false; tests.len()];

        for (index, test) in tests.iter().enumerate() {
            if handled[index] {
                continue;
            }
            let mut literal_collector = LiteralDifferenceCollector::new(tokens, &test.body);
            let mut equivalent_indices = Vec::new();

            for (offset, other_test) in tests[index + 1..].iter().enumerate() {
                let other_idx = index + 1 + offset;
                if handled[other_idx] {
                    continue;
                }
                if literal_collector.matches(tokens, &other_test.body)
                    && literal_collector.accept_current_within_limits(MAX_PARAMETERS)
                {
                    equivalent_indices.push(other_idx);
                }
                literal_collector.clear_current();
            }

            report_if_issue(
                ctx,
                tests,
                index,
                &literal_collector,
                &equivalent_indices,
                &mut handled,
            );
        }
    }
}

fn is_static_block_body(node: P<Node>) -> bool {
    node.parent().is_some_and(|p| p.kind() == Kind::ClassStaticBlockDeclaration)
}

fn get_test_name_from_fqn(fqn: Option<&str>) -> Option<&str> {
    let fqn = fqn?;
    for &module_name in SUPPORTED_MODULE_FQNS {
        if let Some(rest) = fqn.strip_prefix(module_name)
            && let Some(test_name) = rest.strip_prefix('.')
        {
            return TEST_FUNCTION_NAMES.contains(&test_name).then_some(test_name);
        }
    }
    None
}

fn is_supported_module(fqn: Option<&str>) -> bool {
    fqn.is_some_and(|name| SUPPORTED_MODULE_FQNS.contains(&name))
}

fn to_test_candidate(node: P<Node>, call: TestCall) -> Option<TestCandidate> {
    let arguments = node.arguments();
    if !call.concrete || arguments.is_empty() {
        return None;
    }
    let title_node = sonar::unparen(arguments[0]);
    testing::get_static_title(title_node)?;

    let body = call.callback.body()?;
    if body.kind() != Kind::Block {
        return None;
    }
    let statements = body.as_block().statements.nodes();
    if statements.len() < MIN_STATEMENTS {
        return None;
    }

    Some(TestCandidate { body: statements.to_vec(), title_node })
}

fn report_if_issue(
    ctx: &mut RuleContext<'_>,
    tests: &[TestCandidate],
    test_idx: usize,
    literal_collector: &LiteralDifferenceCollector,
    equivalent_indices: &[usize],
    handled: &mut [bool],
) {
    if equivalent_indices.len() + 1 < MIN_SIMILAR_TESTS {
        return;
    }
    let parameter_nodes = &literal_collector.nodes_to_parameterize.nodes;
    if parameter_nodes.is_empty() {
        return;
    }

    handled[test_idx] = true;
    for &idx in equivalent_indices {
        handled[idx] = true;
    }

    let mut secondary_locations =
        Vec::with_capacity(parameter_nodes.len() + equivalent_indices.len());
    for &node in parameter_nodes {
        secondary_locations.push(sonar::to_secondary_location(
            ctx.source_file,
            node,
            "Value to parameterize",
        ));
    }
    for &idx in equivalent_indices {
        secondary_locations.push(sonar::to_secondary_location(
            ctx.source_file,
            tests[idx].title_node,
            "Related test",
        ));
    }

    let count_str = (equivalent_indices.len() + 1).to_string();
    sonar::report_node(
        ctx,
        tests[test_idx].title_node,
        RuleMessage {
            id: "replaceWithParameterizedTest".into(),
            description: sonar::expand_message(
                MESSAGE_REPLACE_WITH_PARAMETERIZED_TEST,
                &[("count", &count_str)],
            ),
            help: String::new(),
        },
        &secondary_locations,
    );
}

#[derive(Default)]
struct NodeSet {
    nodes: Vec<P<Node>>,
    seen: FxHashSet<P<Node>>,
}

impl NodeSet {
    fn add(&mut self, node: P<Node>) {
        if self.seen.insert(node) {
            self.nodes.push(node);
        }
    }

    fn clear(&mut self) {
        self.nodes.clear();
        self.seen.clear();
    }
}

struct LiteralDifferenceCollector {
    base_body: Vec<P<Node>>,
    nodes_to_parameterize: NodeSet,
    literal_nodes_by_token_range: FxHashMap<TokenKey, P<Node>>,
    current_nodes_to_parameterize: NodeSet,
}

impl LiteralDifferenceCollector {
    fn new(tokens: &mut equivalence::TokenCache, base_body: &[P<Node>]) -> Self {
        Self {
            base_body: base_body.to_vec(),
            nodes_to_parameterize: NodeSet::default(),
            literal_nodes_by_token_range: collect_literal_nodes(tokens, base_body),
            current_nodes_to_parameterize: NodeSet::default(),
        }
    }

    fn matches(&mut self, tokens: &mut equivalence::TokenCache, other_body: &[P<Node>]) -> bool {
        let other_literals = collect_literal_nodes(tokens, other_body);
        tokens.are_equivalent_lists(&self.base_body, other_body, |left, right| {
            if left.value == right.value {
                return true;
            }
            let (Some(&left_literal), Some(&right_literal)) = (
                self.literal_nodes_by_token_range.get(&token_range_key(left)),
                other_literals.get(&token_range_key(right)),
            ) else {
                return false;
            };
            let left_category = get_literal_category(left_literal);
            if left_category == LiteralCategory::None
                || left_category != get_literal_category(right_literal)
            {
                return false;
            }
            if same_literal_value(left_literal, right_literal) {
                return true;
            }
            self.current_nodes_to_parameterize.add(left_literal);
            true
        })
    }

    fn accept_current_within_limits(&mut self, max_parameters: usize) -> bool {
        let mut union = NodeSet::default();
        for &node in &self.nodes_to_parameterize.nodes {
            union.add(node);
        }
        for &node in &self.current_nodes_to_parameterize.nodes {
            union.add(node);
        }
        let parameter_count = union.nodes.len();
        if parameter_count > max_parameters || self.base_body.len() <= parameter_count {
            return false;
        }
        for &node in &self.current_nodes_to_parameterize.nodes {
            self.nodes_to_parameterize.add(node);
        }
        true
    }

    fn clear_current(&mut self) {
        self.current_nodes_to_parameterize.clear();
    }
}

fn collect_literal_nodes(
    tokens: &mut equivalence::TokenCache,
    nodes: &[P<Node>],
) -> FxHashMap<TokenKey, P<Node>> {
    let mut result = FxHashMap::default();
    for &node in nodes {
        collect_literal_node(tokens, node, &mut result);
    }
    result
}

fn collect_literal_node(
    tokens: &mut equivalence::TokenCache,
    node: P<Node>,
    result: &mut FxHashMap<TokenKey, P<Node>>,
) {
    if get_literal_category(node) != LiteralCategory::None {
        let node_tokens = tokens.tokens(node);
        if let Some(first) = node_tokens.first() {
            result.insert(token_range_key(first), node);
        }
        return;
    }
    for child in sonar::children_of(node) {
        collect_literal_node(tokens, child, result);
    }
}

fn token_range_key(token: &equivalence::Token) -> TokenKey {
    TokenKey { start: token.start, end: token.end }
}

fn get_literal_category(node: P<Node>) -> LiteralCategory {
    match node.kind() {
        Kind::BigIntLiteral => LiteralCategory::Bigint,
        Kind::TrueKeyword | Kind::FalseKeyword => LiteralCategory::Boolean,
        Kind::NullKeyword => {
            if node.parent().is_some_and(|p| p.kind() == Kind::LiteralType) {
                LiteralCategory::None
            } else {
                LiteralCategory::Null
            }
        }
        Kind::NumericLiteral => LiteralCategory::Number,
        Kind::StringLiteral => LiteralCategory::String,
        _ => LiteralCategory::None,
    }
}

fn same_literal_value(left: P<Node>, right: P<Node>) -> bool {
    match left.kind() {
        Kind::StringLiteral => left.text() == right.text(),
        Kind::NumericLiteral => {
            #[expect(
                clippy::float_cmp,
                reason = "exact JS Object.is comparison on non-negative numeric literals"
            )]
            let eq = jsnum::from_string(left.text()).0 == jsnum::from_string(right.text()).0;
            eq
        }
        Kind::BigIntLiteral => sonar::literal_to_string(left) == sonar::literal_to_string(right),
        Kind::TrueKeyword | Kind::FalseKeyword => left.kind() == right.kind(),
        _ => true,
    }
}

fn is_callback_function_node(node: P<Node>) -> bool {
    match node.kind() {
        Kind::FunctionExpression | Kind::ArrowFunction => true,
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor => {
            node.body().is_some()
        }
        _ => false,
    }
}
