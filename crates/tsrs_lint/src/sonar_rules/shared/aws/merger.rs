//! Rule and listener merging helpers,
//! ported from `internal/sonar/aws/merger.go` (`SonarJS` `rules/helpers/decorators/merger.ts`).

use rustc_hash::FxHashMap;
use tsrs_ast::Node;
use tsrs_core::P;

use crate::rule::{Listener, Rule, RuleContext};

/// Callback registered on a single [`Listener`] inside [`RuleListeners`].
pub type NodeCallback = Box<dyn FnMut(&mut RuleContext<'_>, P<Node>)>;

/// Insertion-ordered map from [`Listener`] to callback, matching Go's `rule.RuleListeners`.
#[derive(Default)]
pub struct RuleListeners {
    index: FxHashMap<Listener, usize>,
    entries: Vec<(Listener, NodeCallback)>,
}

impl RuleListeners {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `callback` for `listener`, replacing any previous callback for that listener.
    pub fn insert(
        &mut self,
        listener: Listener,
        callback: impl FnMut(&mut RuleContext<'_>, P<Node>) + 'static,
    ) {
        self.insert_boxed(listener, Box::new(callback));
    }

    fn insert_boxed(&mut self, listener: Listener, callback: NodeCallback) {
        if let Some(&idx) = self.index.get(&listener) {
            self.entries[idx].1 = callback;
        } else {
            let idx = self.entries.len();
            self.index.insert(listener, idx);
            self.entries.push((listener, callback));
        }
    }

    pub fn contains(&self, listener: Listener) -> bool {
        self.index.contains_key(&listener)
    }

    pub fn get_mut(&mut self, listener: Listener) -> Option<&mut NodeCallback> {
        let &idx = self.index.get(&listener)?;
        Some(&mut self.entries[idx].1)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Rule for RuleListeners {
    fn listens_to(&self, listener: Listener) -> bool {
        self.contains(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if let Some(callback) = self.get_mut(listener) {
            callback(context, node);
        }
    }
}

/// Merges listener maps (`mergeRules(...listeners)` / `MergeListeners`).
///
/// For each [`Listener`], the merged callback invokes every callback registered for that
/// listener in input order. A listener registered by only one input keeps its callback
/// directly without extra wrapping.
pub fn merge_listeners(sets: impl IntoIterator<Item = RuleListeners>) -> RuleListeners {
    let mut index: FxHashMap<Listener, usize> = FxHashMap::default();
    let mut grouped: Vec<(Listener, Vec<NodeCallback>)> = Vec::new();
    for set in sets {
        for (listener, callback) in set.entries {
            if let Some(&idx) = index.get(&listener) {
                grouped[idx].1.push(callback);
            } else {
                let idx = grouped.len();
                index.insert(listener, idx);
                grouped.push((listener, vec![callback]));
            }
        }
    }
    let mut merged = RuleListeners::new();
    for (listener, callbacks) in grouped {
        merged.insert_boxed(listener, merge_callbacks(callbacks));
    }
    merged
}

fn merge_callbacks(mut callbacks: Vec<NodeCallback>) -> NodeCallback {
    if callbacks.len() == 1 {
        return callbacks.pop().expect("single callback");
    }
    Box::new(move |ctx: &mut RuleContext<'_>, node: P<Node>| {
        for callback in &mut callbacks {
            callback(ctx, node);
        }
    })
}

/// Composite [`Rule`] that runs multiple sub-rules together on the same file in order
/// (`MergeRules`, used by rules like `no-clear-text-protocols` and `weak-ssl` to combine
/// library and AWS CDK sub-rules).
#[derive(Default)]
pub struct MergedRule {
    rules: Vec<Box<dyn Rule>>,
    active_by_listener: FxHashMap<Listener, Vec<usize>>,
}

impl MergedRule {
    /// Creates a merged rule from an ordered list of sub-rules.
    pub fn new(rules: Vec<Box<dyn Rule>>) -> Self {
        Self { rules, active_by_listener: FxHashMap::default() }
    }

    /// Creates a merged rule from two sub-rules (e.g. library rule + AWS CDK rule).
    pub fn pair<A: Rule + 'static, B: Rule + 'static>(first: A, second: B) -> Self {
        Self::new(vec![Box::new(first), Box::new(second)])
    }

    /// Appends another sub-rule to this merged rule.
    pub fn push(&mut self, rule: impl Rule + 'static) {
        self.active_by_listener.clear();
        self.rules.push(Box::new(rule));
    }

    /// Builder form of [`MergedRule::push`].
    #[must_use]
    pub fn with_rule(mut self, rule: impl Rule + 'static) -> Self {
        self.push(rule);
        self
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

impl Rule for MergedRule {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        self.active_by_listener.clear();
        for rule in &mut self.rules {
            rule.initialize(context);
        }
    }

    fn listens_to(&self, listener: Listener) -> bool {
        self.rules.iter().any(|rule| rule.listens_to(listener))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        let active = self.active_by_listener.entry(listener).or_insert_with(|| {
            self.rules
                .iter()
                .enumerate()
                .filter_map(|(index, rule)| rule.listens_to(listener).then_some(index))
                .collect()
        });
        for &index in &*active {
            self.rules[index].visit(listener, node, context);
        }
    }
}

/// Creates a [`MergedRule`] from an ordered list of sub-rules (`MergeRules`).
pub fn merge_rules(rules: Vec<Box<dyn Rule>>) -> MergedRule {
    MergedRule::new(rules)
}

/// Convenience helper for merging two sub-rules (e.g. a library rule and an AWS CDK rule).
pub fn merge_two_rules<A: Rule + 'static, B: Rule + 'static>(first: A, second: B) -> MergedRule {
    MergedRule::pair(first, second)
}
