//! `scslre` 0.3.0 super-linear regex analyser, ported from `internal/sonar/scslre/scslre.go`.

use rustc_hash::{FxHashMap, FxHashSet};

use crate::sonar_rules::shared::regex::{
    CharacterSetKind, NodeId, RegExpVisitor, RegexAst, RegexNodeKind, visit_regexp_ast,
};

use super::astutil::{
    ConsumedRepeatedChar, assert_consumed_repeated_char, can_reach_child, concat_slice,
    get_consumed_repeated_char, is_stared, union_consumed_repeated_chars,
};
use super::refa::{self, CharSet, Flags, ScslreError};
use super::regexpastanalysis::{
    self as raa, FollowOps, MatchingDirection, StartMode, follow_paths,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportType {
    Trade,
    SelfLoop,
    Move,
}

impl ReportType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trade => "Trade",
            Self::SelfLoop => "Self",
            Self::Move => "Move",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    pub report_type: ReportType,
    pub exponential: bool,
    pub character: CharSet,
    pub start_quant: Option<NodeId>,
    pub end_quant: Option<NodeId>,
    pub quant: Option<NodeId>,
    pub parent_quant: Option<NodeId>,
}

#[derive(Clone, Debug, Default)]
pub struct AnalysisResult {
    pub reports: Vec<Report>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AnalysisOptions {
    pub assume_rejecting_suffix: bool,
}

/// Runs `scslre.analyse(literal, options)` on a parsed [`RegexAst`].
pub fn analyse(ast: &RegexAst, options: AnalysisOptions) -> Result<AnalysisResult, ScslreError> {
    if has_unsupported_strings(ast) {
        return Err(ScslreError::unsupported("scslre: v-flag string sets are not supported"));
    }
    let mut analyser = Analyser {
        ast,
        flags: refa::flags_from_ast(ast.flags_data()),
        assume_rejecting_suffix: options.assume_rejecting_suffix,
        crc_cache: FxHashMap::default(),
        self_reports: FxHashSet::default(),
        trade_reports: FxHashSet::default(),
        reports: Vec::new(),
    };
    analyser.run()?;
    Ok(AnalysisResult { reports: analyser.reports })
}

struct UnsupportedStringsVisitor {
    found: bool,
}

impl RegExpVisitor for UnsupportedStringsVisitor {
    fn on_character_set_enter(&mut self, ast: &RegexAst, id: NodeId) {
        if let RegexNodeKind::CharacterSet {
            kind: CharacterSetKind::Property, strings: true, ..
        } = ast.kind(id)
        {
            self.found = true;
        }
    }

    fn on_string_alternative_enter(&mut self, ast: &RegexAst, id: NodeId) {
        if let RegexNodeKind::StringAlternative { elements } = ast.kind(id)
            && elements.len() != 1
        {
            self.found = true;
        }
    }
}

fn has_unsupported_strings(ast: &RegexAst) -> bool {
    if !ast.flags_data().unicode_sets {
        return false;
    }
    let mut visitor = UnsupportedStringsVisitor { found: false };
    visit_regexp_ast(ast, ast.pattern, &mut visitor);
    visitor.found
}

struct Analyser<'a> {
    ast: &'a RegexAst,
    flags: Flags,
    assume_rejecting_suffix: bool,
    crc_cache: FxHashMap<NodeId, ConsumedRepeatedChar>,
    self_reports: FxHashSet<(NodeId, NodeId)>,
    trade_reports: FxHashSet<(NodeId, NodeId)>,
    reports: Vec<Report>,
}

impl Analyser<'_> {
    fn get_crc(&mut self, element: NodeId) -> Result<ConsumedRepeatedChar, ScslreError> {
        if let Some(cached) = self.crc_cache.get(&element) {
            return Ok(cached.clone());
        }
        let val = get_consumed_repeated_char(self.ast, element, self.flags)?;
        self.crc_cache.insert(element, val.clone());
        Ok(val)
    }

    fn get_crc_after_element(
        &mut self,
        after: NodeId,
    ) -> Result<ConsumedRepeatedChar, ScslreError> {
        let init = ConsumedRepeatedChar {
            consume: raa::chars_empty(self.flags),
            assert: raa::chars_all(self.flags),
        };
        let mut ops = SharedOps { analyser: self, mode: OpsMode::AfterOnly };
        follow_paths(ops.analyser.ast, after, StartMode::Next, init, &mut ops, None)
    }

    fn get_vulnerable_char(
        &mut self,
        prefix: &ConsumedRepeatedChar,
        quant: NodeId,
    ) -> Result<CharSet, ScslreError> {
        let quant_crc = self.get_crc(quant)?;
        let prefix_union = prefix.consume.union(&prefix.assert)?;
        let vulnerable = quant_crc.consume.intersect(&prefix_union)?;
        if vulnerable.is_empty() {
            return Ok(vulnerable);
        }
        if self.assume_rejecting_suffix {
            return Ok(vulnerable);
        }
        let after = self.get_crc_after_element(quant)?;
        let accepting = assert_consumed_repeated_char(&after)?.assert;
        vulnerable.without(&accepting)
    }

    fn check_quantifier(
        &mut self,
        start: NodeId,
        end: NodeId,
        state: &ConsumedRepeatedChar,
    ) -> Result<(), ScslreError> {
        if !is_infinite_quant(self.ast, end) {
            return Ok(());
        }
        let vulnerable_char = self.get_vulnerable_char(state, end)?;
        if vulnerable_char.is_empty() {
            return Ok(());
        }

        let (quant, parent) = if start == end {
            (Some(start), Some(get_parent_quant(self.ast, start)?))
        } else if is_parent_of(self.ast, end, start) {
            (Some(start), Some(end))
        } else if is_parent_of(self.ast, start, end) {
            (Some(end), Some(start))
        } else {
            (None, None)
        };

        let assertion = match (quant, parent) {
            (Some(q), Some(p)) => assertion_between_parent_and_child(self.ast, p, q)?,
            _ => None,
        };

        if let Some(a) = assertion {
            if self.trade_reports.insert((start, a)) {
                self.reports.push(Report {
                    report_type: ReportType::Trade,
                    exponential: false,
                    character: vulnerable_char,
                    start_quant: Some(start),
                    end_quant: Some(end),
                    quant: None,
                    parent_quant: None,
                });
            }
        } else if let (Some(q), Some(p)) = (quant, parent)
            && can_reach_child(
                self.ast,
                p,
                q,
                &vulnerable_char,
                MatchingDirection::Ltr,
                self.flags,
            )?
            && can_reach_child(
                self.ast,
                p,
                q,
                &vulnerable_char,
                MatchingDirection::Rtl,
                self.flags,
            )?
        {
            if self.self_reports.insert((q, p)) {
                self.reports.push(Report {
                    report_type: ReportType::SelfLoop,
                    exponential: is_stared(self.ast, p),
                    character: vulnerable_char,
                    start_quant: None,
                    end_quant: None,
                    quant: Some(q),
                    parent_quant: Some(p),
                });
            }
        } else if self.trade_reports.insert((start, end)) {
            let ancestor = raa::get_closest_ancestor(self.ast, start, end)?;
            self.reports.push(Report {
                report_type: ReportType::Trade,
                exponential: is_stared(self.ast, ancestor),
                character: vulnerable_char,
                start_quant: Some(start),
                end_quant: Some(end),
                quant: None,
                parent_quant: None,
            });
        }
        Ok(())
    }

    fn check_move_quantifier(
        &mut self,
        quant: NodeId,
        state: &ConsumedRepeatedChar,
    ) -> Result<(), ScslreError> {
        if !is_infinite_quant(self.ast, quant) {
            return Ok(());
        }
        let vulnerable_char = self.get_vulnerable_char(state, quant)?;
        if vulnerable_char.is_empty() {
            return Ok(());
        }
        self.reports.push(Report {
            report_type: ReportType::Move,
            exponential: false,
            character: vulnerable_char,
            start_quant: None,
            end_quant: None,
            quant: Some(quant),
            parent_quant: None,
        });
        Ok(())
    }

    fn run(&mut self) -> Result<(), ScslreError> {
        // Collect quantifiers in post-order (exact `OnQuantifierLeave` order).
        let mut quant_visitor = QuantCollector { quants: Vec::new() };
        visit_regexp_ast(self.ast, self.ast.pattern, &mut quant_visitor);

        for quant in quant_visitor.quants {
            let RegexNodeKind::Quantifier { max, element, .. } = *self.ast.kind(quant) else {
                continue;
            };
            if !max.is_infinite() {
                continue;
            }
            let start_char = self.get_crc(element)?;
            if start_char.consume.is_empty() {
                continue;
            }
            {
                let mut ops = SharedOps { analyser: self, mode: OpsMode::QuantNext(quant) };
                follow_paths(
                    ops.analyser.ast,
                    quant,
                    StartMode::Next,
                    start_char.clone(),
                    &mut ops,
                    None,
                )?;
            }
            {
                let mut ops = SharedOps { analyser: self, mode: OpsMode::QuantEnter(quant) };
                follow_paths(
                    ops.analyser.ast,
                    quant,
                    StartMode::Enter,
                    start_char,
                    &mut ops,
                    None,
                )?;
            }
        }

        if !self.ast.flags_data().sticky {
            let start_char = ConsumedRepeatedChar {
                consume: raa::chars_all(self.flags),
                assert: raa::chars_empty(self.flags),
            };
            let alts = self.ast.alternatives(self.ast.pattern).unwrap_or(&[]).to_vec();
            for alt in alts {
                let elements = self.ast.alternative_elements(alt);
                if let Some(&first_el) = elements.first() {
                    let mut ops = SharedOps { analyser: self, mode: OpsMode::Move };
                    follow_paths(
                        ops.analyser.ast,
                        first_el,
                        StartMode::Enter,
                        start_char.clone(),
                        &mut ops,
                        None,
                    )?;
                }
            }
        }

        Ok(())
    }
}

struct QuantCollector {
    quants: Vec<NodeId>,
}

impl RegExpVisitor for QuantCollector {
    fn on_quantifier_leave(&mut self, _ast: &RegexAst, id: NodeId) {
        self.quants.push(id);
    }
}

#[derive(Clone, Copy)]
enum OpsMode {
    AfterOnly,
    QuantNext(NodeId),
    QuantEnter(NodeId),
    Move,
}

struct SharedOps<'a, 'b> {
    analyser: &'a mut Analyser<'b>,
    mode: OpsMode,
}

impl FollowOps<ConsumedRepeatedChar> for SharedOps<'_, '_> {
    fn fork(
        &mut self,
        state: &ConsumedRepeatedChar,
        _direction: MatchingDirection,
    ) -> ConsumedRepeatedChar {
        state.clone()
    }

    fn join(
        &mut self,
        states: Vec<ConsumedRepeatedChar>,
        _direction: MatchingDirection,
    ) -> Result<ConsumedRepeatedChar, ScslreError> {
        union_consumed_repeated_chars(&states, self.analyser.flags)
    }

    fn continue_after(
        &mut self,
        element: NodeId,
        state: &ConsumedRepeatedChar,
        _direction: MatchingDirection,
    ) -> bool {
        let base = !(state.assert.is_empty() && state.consume.is_empty());
        match self.mode {
            OpsMode::QuantEnter(node) => base && element != node,
            _ => base,
        }
    }

    fn continue_into(
        &mut self,
        _element: NodeId,
        state: &ConsumedRepeatedChar,
        _direction: MatchingDirection,
    ) -> bool {
        !(state.assert.is_empty() && state.consume.is_empty())
    }

    fn enter(
        &mut self,
        element: NodeId,
        state: ConsumedRepeatedChar,
        _direction: MatchingDirection,
    ) -> Result<ConsumedRepeatedChar, ScslreError> {
        if matches!(self.analyser.ast.kind(element), RegexNodeKind::Quantifier { .. }) {
            match self.mode {
                OpsMode::AfterOnly => {}
                OpsMode::QuantNext(node) => {
                    self.analyser.check_quantifier(node, element, &state)?;
                }
                OpsMode::QuantEnter(node) => {
                    if element != node {
                        self.analyser.check_quantifier(node, element, &state)?;
                    }
                }
                OpsMode::Move => {
                    self.analyser.check_move_quantifier(element, &state)?;
                }
            }
        }
        Ok(state)
    }

    fn leave(
        &mut self,
        element: NodeId,
        state: ConsumedRepeatedChar,
        _direction: MatchingDirection,
    ) -> Result<ConsumedRepeatedChar, ScslreError> {
        match self.analyser.ast.kind(element) {
            RegexNodeKind::Assertion { .. }
            | RegexNodeKind::Backreference { .. }
            | RegexNodeKind::Character { .. }
            | RegexNodeKind::CharacterClass { .. }
            | RegexNodeKind::CharacterSet { .. }
            | RegexNodeKind::ExpressionCharacterClass { .. } => {
                let elem_crc = self.analyser.get_crc(element)?;
                concat_slice(&[state, elem_crc], self.analyser.flags)
            }
            RegexNodeKind::CapturingGroup { .. }
            | RegexNodeKind::Group { .. }
            | RegexNodeKind::Quantifier { .. } => Ok(state),
            _ => Err(ScslreError::new(format!(
                "unexpected element type {}",
                self.analyser.ast.type_name(element)
            ))),
        }
    }
}

fn is_infinite_quant(ast: &RegexAst, id: NodeId) -> bool {
    matches!(ast.kind(id), RegexNodeKind::Quantifier { max, .. } if max.is_infinite())
}

fn get_parent_quant(ast: &RegexAst, element: NodeId) -> Result<NodeId, ScslreError> {
    let mut cur = ast.parent(element);
    while let Some(node) = cur {
        if matches!(ast.kind(node), RegexNodeKind::Quantifier { .. }) {
            return Ok(node);
        }
        cur = ast.parent(node);
    }
    Err(ScslreError::new(format!("Cannot get parent quant of `{}`", ast.raw(element))))
}

fn is_parent_of(ast: &RegexAst, parent: NodeId, child: NodeId) -> bool {
    raa::has_some_ancestor(ast, child, |a| a == parent)
}

fn assertion_between_parent_and_child(
    ast: &RegexAst,
    parent: NodeId,
    child: NodeId,
) -> Result<Option<NodeId>, ScslreError> {
    let mut p = ast.parent(child);
    let mut assertion = None;
    while let Some(cur) = p {
        if cur == parent {
            return Ok(assertion);
        }
        if matches!(ast.kind(cur), RegexNodeKind::Assertion { .. }) {
            assertion = Some(cur);
        }
        p = ast.parent(cur);
    }
    Err(ScslreError::new("The given nodes are not parent and child."))
}
