//! `RegExpParserState` callbacks that build a [`RegexAst`], ported from
//! `internal/sonar/regex/parser_state.go`.

use rustc_hash::FxHashMap;

use super::ast_full::{
    AssertionKind, BackrefKind, CharacterSetKind, FlagsData, NodeId, RegexNode, RegexNodeKind,
};
use super::regexpp::{HYPHEN_MINUS, ModifierFlagsVal, RegExpSyntaxError, from_utf16};

pub(super) struct ParserState {
    pub source: Vec<u16>,
    pub nodes: Vec<RegexNode>,
    pub current: Option<NodeId>,
    pub expression_buffer_map: FxHashMap<NodeId, NodeId>,
    pub flags: Option<NodeId>,
    pub backreferences: Vec<NodeId>,
    pub capturing_groups: Vec<NodeId>,
}

impl ParserState {
    pub fn new(source: Vec<u16>) -> Self {
        Self {
            source,
            nodes: Vec::new(),
            current: None,
            expression_buffer_map: FxHashMap::default(),
            flags: None,
            backreferences: Vec::new(),
            capturing_groups: Vec::new(),
        }
    }

    fn unknown_error() -> RegExpSyntaxError {
        RegExpSyntaxError { message: "UnknownError".to_owned(), index: 0 }
    }

    pub fn alloc(&mut self, node: RegexNode) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    fn slice(&self, start: usize, end: usize) -> String {
        from_utf16(&self.source[start..end])
    }

    fn set_parent(&mut self, id: NodeId, parent: Option<NodeId>) {
        self.nodes[id.0].parent = parent;
    }

    pub fn pattern(&self) -> Result<NodeId, RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        if matches!(self.nodes[id.0].kind, RegexNodeKind::Pattern { .. }) {
            Ok(id)
        } else {
            Err(Self::unknown_error())
        }
    }

    pub fn get_flags(&self) -> Result<NodeId, RegExpSyntaxError> {
        self.flags.ok_or_else(Self::unknown_error)
    }

    fn is_class_set_operand(&self, id: NodeId) -> bool {
        matches!(
            self.nodes[id.0].kind,
            RegexNodeKind::Character { .. }
                | RegexNodeKind::CharacterSet { .. }
                | RegexNodeKind::CharacterClass { .. }
                | RegexNodeKind::ExpressionCharacterClass { .. }
                | RegexNodeKind::ClassStringDisjunction { .. }
        )
    }

    pub fn on_regexp_flags(&mut self, start: usize, end: usize, flags: FlagsData) {
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: None,
            kind: RegexNodeKind::Flags(flags),
        });
        self.flags = Some(id);
    }

    pub fn on_pattern_enter(&mut self, start: usize) {
        let id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: None,
            kind: RegexNodeKind::Pattern { alternatives: Vec::new() },
        });
        self.current = Some(id);
        self.backreferences.clear();
        self.capturing_groups.clear();
    }

    pub fn on_pattern_leave(&mut self, start: usize, end: usize) -> Result<(), RegExpSyntaxError> {
        let id = self.pattern()?;
        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;

        let backreferences = std::mem::take(&mut self.backreferences);
        for reference in backreferences {
            let ref_kind = match &self.nodes[reference.0].kind {
                RegexNodeKind::Backreference { ref_kind, .. } => ref_kind.clone(),
                _ => return Err(Self::unknown_error()),
            };
            let groups: Vec<Option<NodeId>> = match ref_kind {
                BackrefKind::Number(ref_num) => {
                    let idx = (ref_num - 1) as usize;
                    if ref_num >= 1 && idx < self.capturing_groups.len() {
                        vec![Some(self.capturing_groups[idx])]
                    } else {
                        vec![None]
                    }
                }
                BackrefKind::Name(ref ref_name) => self
                    .capturing_groups
                    .iter()
                    .copied()
                    .filter(|&g| match &self.nodes[g.0].kind {
                        RegexNodeKind::CapturingGroup { name: Some(n), .. } => n == ref_name,
                        _ => false,
                    })
                    .map(Some)
                    .collect(),
            };
            let ambiguous = groups.len() != 1;
            if let RegexNodeKind::Backreference {
                ambiguous: amb,
                resolved: res,
                ..
            } = &mut self.nodes[reference.0].kind
            {
                *amb = ambiguous;
                res.clone_from(&groups);
            }
            for g in groups.into_iter().flatten() {
                if let RegexNodeKind::CapturingGroup { references, .. } = &mut self.nodes[g.0].kind
                {
                    references.push(reference);
                }
            }
        }
        Ok(())
    }

    pub fn on_alternative_enter(&mut self, start: usize) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        let alt_id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: Some(parent),
            kind: RegexNodeKind::Alternative { elements: Vec::new() },
        });
        match &mut self.nodes[parent.0].kind {
            RegexNodeKind::Assertion { alternatives, .. }
            | RegexNodeKind::CapturingGroup { alternatives, .. }
            | RegexNodeKind::Group { alternatives, .. }
            | RegexNodeKind::Pattern { alternatives } => alternatives.push(alt_id),
            _ => return Err(Self::unknown_error()),
        }
        self.current = Some(alt_id);
        Ok(())
    }

    pub fn on_alternative_leave(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[id.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;
        self.current = self.nodes[id.0].parent;
        Ok(())
    }

    pub fn on_group_enter(&mut self, start: usize) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let group_id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: Some(parent),
            kind: RegexNodeKind::Group { modifiers: None, alternatives: Vec::new() },
        });
        if let RegexNodeKind::Alternative { elements } = &mut self.nodes[parent.0].kind {
            elements.push(group_id);
        }
        self.current = Some(group_id);
        Ok(())
    }

    pub fn on_group_leave(&mut self, start: usize, end: usize) -> Result<(), RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[id.0].kind, RegexNodeKind::Group { .. }) {
            return Err(Self::unknown_error());
        }
        let parent = self.nodes[id.0].parent.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;
        self.current = Some(parent);
        Ok(())
    }

    pub fn on_modifiers_enter(&mut self, start: usize) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Group { .. }) {
            return Err(Self::unknown_error());
        }
        let mods_id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: Some(parent),
            kind: RegexNodeKind::Modifiers { add: None, remove: None },
        });
        if let RegexNodeKind::Group { modifiers, .. } = &mut self.nodes[parent.0].kind {
            *modifiers = Some(mods_id);
        }
        self.current = Some(mods_id);
        Ok(())
    }

    pub fn on_modifiers_leave(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[id.0].kind, RegexNodeKind::Modifiers { .. }) {
            return Err(Self::unknown_error());
        }
        let parent = self.nodes[id.0].parent.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Group { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;
        self.current = Some(parent);
        Ok(())
    }

    pub fn on_add_modifiers(
        &mut self,
        start: usize,
        end: usize,
        flags: ModifierFlagsVal,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Modifiers { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        let flags_id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: Some(parent),
            kind: RegexNodeKind::ModifierFlags {
                ignore_case: flags.ignore_case,
                multiline: flags.multiline,
                dot_all: flags.dot_all,
            },
        });
        if let RegexNodeKind::Modifiers { add, .. } = &mut self.nodes[parent.0].kind {
            *add = Some(flags_id);
        }
        Ok(())
    }

    pub fn on_remove_modifiers(
        &mut self,
        start: usize,
        end: usize,
        flags: ModifierFlagsVal,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Modifiers { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        let flags_id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: Some(parent),
            kind: RegexNodeKind::ModifierFlags {
                ignore_case: flags.ignore_case,
                multiline: flags.multiline,
                dot_all: flags.dot_all,
            },
        });
        if let RegexNodeKind::Modifiers { remove, .. } = &mut self.nodes[parent.0].kind {
            *remove = Some(flags_id);
        }
        Ok(())
    }

    pub fn on_capturing_group_enter(
        &mut self,
        start: usize,
        name: Option<String>,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let group_id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: Some(parent),
            kind: RegexNodeKind::CapturingGroup {
                name,
                alternatives: Vec::new(),
                references: Vec::new(),
            },
        });
        if let RegexNodeKind::Alternative { elements } = &mut self.nodes[parent.0].kind {
            elements.push(group_id);
        }
        self.capturing_groups.push(group_id);
        self.current = Some(group_id);
        Ok(())
    }

    pub fn on_capturing_group_leave(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[id.0].kind, RegexNodeKind::CapturingGroup { .. }) {
            return Err(Self::unknown_error());
        }
        let parent = self.nodes[id.0].parent.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;
        self.current = Some(parent);
        Ok(())
    }

    pub fn on_quantifier(
        &mut self,
        _start: usize,
        end: usize,
        min: f64,
        max: f64,
        greedy: bool,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        let element = match &mut self.nodes[parent.0].kind {
            RegexNodeKind::Alternative { elements } => elements.pop(),
            _ => return Err(Self::unknown_error()),
        }
        .ok_or_else(Self::unknown_error)?;

        if matches!(self.nodes[element.0].kind, RegexNodeKind::Quantifier { .. }) {
            return Err(Self::unknown_error());
        }
        if let RegexNodeKind::Assertion { kind, .. } = self.nodes[element.0].kind
            && kind != AssertionKind::Lookahead
        {
            return Err(Self::unknown_error());
        }

        let elem_start = self.nodes[element.0].start;
        let raw = self.slice(elem_start, end);
        let quant_id = self.alloc(RegexNode {
            start: elem_start,
            end,
            raw,
            parent: Some(parent),
            kind: RegexNodeKind::Quantifier { min, max, greedy, element },
        });
        self.set_parent(element, Some(quant_id));
        if let RegexNodeKind::Alternative { elements } = &mut self.nodes[parent.0].kind {
            elements.push(quant_id);
        }
        Ok(())
    }

    pub fn on_lookaround_assertion_enter(
        &mut self,
        start: usize,
        kind: AssertionKind,
        negate: bool,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: Some(parent),
            kind: RegexNodeKind::Assertion { kind, negate, alternatives: Vec::new() },
        });
        if let RegexNodeKind::Alternative { elements } = &mut self.nodes[parent.0].kind {
            elements.push(id);
        }
        self.current = Some(id);
        Ok(())
    }

    pub fn on_lookaround_assertion_leave(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[id.0].kind, RegexNodeKind::Assertion { .. }) {
            return Err(Self::unknown_error());
        }
        let parent = self.nodes[id.0].parent.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;
        self.current = Some(parent);
        Ok(())
    }

    pub fn on_edge_assertion(
        &mut self,
        start: usize,
        end: usize,
        kind: AssertionKind,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: Some(parent),
            kind: RegexNodeKind::Assertion { kind, negate: false, alternatives: Vec::new() },
        });
        if let RegexNodeKind::Alternative { elements } = &mut self.nodes[parent.0].kind {
            elements.push(id);
        }
        Ok(())
    }

    pub fn on_word_boundary_assertion(
        &mut self,
        start: usize,
        end: usize,
        negate: bool,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: Some(parent),
            kind: RegexNodeKind::Assertion {
                kind: AssertionKind::Word,
                negate,
                alternatives: Vec::new(),
            },
        });
        if let RegexNodeKind::Alternative { elements } = &mut self.nodes[parent.0].kind {
            elements.push(id);
        }
        Ok(())
    }

    pub fn on_any_character_set(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: Some(parent),
            kind: RegexNodeKind::CharacterSet {
                kind: CharacterSetKind::Any,
                negate: false,
                strings: false,
                key: String::new(),
                value: None,
            },
        });
        if let RegexNodeKind::Alternative { elements } = &mut self.nodes[parent.0].kind {
            elements.push(id);
        }
        Ok(())
    }

    fn append_to_alternative_or_class(
        &mut self,
        element: NodeId,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        self.set_parent(element, Some(parent));
        match &mut self.nodes[parent.0].kind {
            RegexNodeKind::Alternative { elements }
            | RegexNodeKind::CharacterClass { elements, .. } => {
                elements.push(element);
                Ok(())
            }
            _ => Err(Self::unknown_error()),
        }
    }

    pub fn on_escape_character_set(
        &mut self,
        start: usize,
        end: usize,
        kind: CharacterSetKind,
        negate: bool,
    ) -> Result<(), RegExpSyntaxError> {
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: None,
            kind: RegexNodeKind::CharacterSet {
                kind,
                negate,
                strings: false,
                key: String::new(),
                value: None,
            },
        });
        self.append_to_alternative_or_class(id)
    }

    pub fn on_unicode_property_character_set(
        &mut self,
        start: usize,
        end: usize,
        key: String,
        value: Option<String>,
        negate: bool,
        strings: bool,
    ) -> Result<(), RegExpSyntaxError> {
        if strings {
            if let Some(cur) = self.current
                && let RegexNodeKind::CharacterClass { unicode_sets, .. } = self.nodes[cur.0].kind
                && !unicode_sets
            {
                return Err(Self::unknown_error());
            }
            if negate || value.is_some() {
                return Err(Self::unknown_error());
            }
        }
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: None,
            kind: RegexNodeKind::CharacterSet {
                kind: CharacterSetKind::Property,
                negate,
                strings,
                key,
                value,
            },
        });
        self.append_to_alternative_or_class(id)
    }

    pub fn on_character(
        &mut self,
        start: usize,
        end: usize,
        value: i32,
    ) -> Result<(), RegExpSyntaxError> {
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: None,
            kind: RegexNodeKind::Character { value },
        });
        if let Some(parent) = self.current
            && matches!(self.nodes[parent.0].kind, RegexNodeKind::StringAlternative { .. })
        {
            self.set_parent(id, Some(parent));
            if let RegexNodeKind::StringAlternative { elements } = &mut self.nodes[parent.0].kind {
                elements.push(id);
            }
            return Ok(());
        }
        self.append_to_alternative_or_class(id)
    }

    pub fn on_backreference_number(
        &mut self,
        start: usize,
        end: usize,
        ref_num: i32,
    ) -> Result<(), RegExpSyntaxError> {
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: None,
            kind: RegexNodeKind::Backreference {
                ref_kind: BackrefKind::Number(ref_num),
                ambiguous: false,
                resolved: Vec::new(),
            },
        });
        self.add_backreference(id)
    }

    pub fn on_backreference_name(
        &mut self,
        start: usize,
        end: usize,
        ref_name: String,
    ) -> Result<(), RegExpSyntaxError> {
        let raw = self.slice(start, end);
        let id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: None,
            kind: RegexNodeKind::Backreference {
                ref_kind: BackrefKind::Name(ref_name),
                ambiguous: false,
                resolved: Vec::new(),
            },
        });
        self.add_backreference(id)
    }

    fn add_backreference(&mut self, id: NodeId) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::Alternative { .. }) {
            return Err(Self::unknown_error());
        }
        self.set_parent(id, Some(parent));
        if let RegexNodeKind::Alternative { elements } = &mut self.nodes[parent.0].kind {
            elements.push(id);
        }
        self.backreferences.push(id);
        Ok(())
    }

    pub fn on_character_class_enter(
        &mut self,
        start: usize,
        negate: bool,
        unicode_sets: bool,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        let id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: Some(parent),
            kind: RegexNodeKind::CharacterClass { unicode_sets, negate, elements: Vec::new() },
        });
        match &mut self.nodes[parent.0].kind {
            RegexNodeKind::Alternative { elements } => elements.push(id),
            RegexNodeKind::CharacterClass { unicode_sets: p_us, elements, .. } => {
                if !*p_us || !unicode_sets {
                    return Err(Self::unknown_error());
                }
                elements.push(id);
            }
            _ => return Err(Self::unknown_error()),
        }
        self.current = Some(id);
        Ok(())
    }

    pub fn on_character_class_leave(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        let (negate, elem_len) = match &self.nodes[id.0].kind {
            RegexNodeKind::CharacterClass { negate, elements, .. } => (*negate, elements.len()),
            _ => return Err(Self::unknown_error()),
        };
        let parent = self.nodes[id.0].parent.ok_or_else(Self::unknown_error)?;
        if !matches!(
            self.nodes[parent.0].kind,
            RegexNodeKind::Alternative { .. } | RegexNodeKind::CharacterClass { .. }
        ) {
            return Err(Self::unknown_error());
        }

        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;
        self.current = Some(parent);

        let Some(expression) = self.expression_buffer_map.remove(&id) else {
            return Ok(());
        };
        if elem_len > 0 {
            return Err(Self::unknown_error());
        }

        let node_start = self.nodes[id.0].start;
        let node_end = self.nodes[id.0].end;
        let node_raw = self.nodes[id.0].raw.clone();
        let new_id = self.alloc(RegexNode {
            start: node_start,
            end: node_end,
            raw: node_raw,
            parent: Some(parent),
            kind: RegexNodeKind::ExpressionCharacterClass { negate, expression },
        });
        self.set_parent(expression, Some(new_id));
        match &mut self.nodes[parent.0].kind {
            RegexNodeKind::Alternative { elements }
            | RegexNodeKind::CharacterClass { elements, .. } => {
                if elements.pop() != Some(id) {
                    return Err(Self::unknown_error());
                }
                elements.push(new_id);
            }
            _ => return Err(Self::unknown_error()),
        }
        Ok(())
    }

    pub fn on_character_class_range(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        let (max_id, min_id) = match &mut self.nodes[parent.0].kind {
            RegexNodeKind::CharacterClass { unicode_sets, elements, .. } => {
                let max_id = elements.pop().ok_or_else(Self::unknown_error)?;
                let hyphen_id = if *unicode_sets {
                    None
                } else {
                    Some(elements.pop().ok_or_else(Self::unknown_error)?)
                };
                let min_id = elements.pop().ok_or_else(Self::unknown_error)?;
                (max_id, (hyphen_id, min_id))
            }
            _ => return Err(Self::unknown_error()),
        };
        let (hyphen_id, min_id) = min_id;

        if !matches!(self.nodes[max_id.0].kind, RegexNodeKind::Character { .. }) {
            return Err(Self::unknown_error());
        }
        if let Some(h) = hyphen_id {
            match self.nodes[h.0].kind {
                RegexNodeKind::Character { value } if value == HYPHEN_MINUS => {}
                _ => return Err(Self::unknown_error()),
            }
        }
        if !matches!(self.nodes[min_id.0].kind, RegexNodeKind::Character { .. }) {
            return Err(Self::unknown_error());
        }

        let raw = self.slice(start, end);
        let range_id = self.alloc(RegexNode {
            start,
            end,
            raw,
            parent: Some(parent),
            kind: RegexNodeKind::CharacterClassRange { min: min_id, max: max_id },
        });
        self.set_parent(min_id, Some(range_id));
        self.set_parent(max_id, Some(range_id));
        if let RegexNodeKind::CharacterClass { elements, .. } = &mut self.nodes[parent.0].kind {
            elements.push(range_id);
        }
        Ok(())
    }

    fn class_operation(
        &mut self,
        start: usize,
        end: usize,
        intersection: bool,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        let (right, left) = match &mut self.nodes[parent.0].kind {
            RegexNodeKind::CharacterClass { unicode_sets: true, elements, .. } => {
                let right = elements.pop().ok_or_else(Self::unknown_error)?;
                let left = if let Some(&buf) = self.expression_buffer_map.get(&parent) {
                    buf
                } else {
                    elements.pop().ok_or_else(Self::unknown_error)?
                };
                (right, left)
            }
            _ => return Err(Self::unknown_error()),
        };

        if !self.is_class_set_operand(right) {
            return Err(Self::unknown_error());
        }
        if intersection {
            if matches!(self.nodes[left.0].kind, RegexNodeKind::ClassSubtraction { .. })
                || (!matches!(self.nodes[left.0].kind, RegexNodeKind::ClassIntersection { .. })
                    && !self.is_class_set_operand(left))
            {
                return Err(Self::unknown_error());
            }
        } else if matches!(self.nodes[left.0].kind, RegexNodeKind::ClassIntersection { .. })
            || (!matches!(self.nodes[left.0].kind, RegexNodeKind::ClassSubtraction { .. })
                && !self.is_class_set_operand(left))
        {
            return Err(Self::unknown_error());
        }

        let raw = self.slice(start, end);
        let kind = if intersection {
            RegexNodeKind::ClassIntersection { left, right }
        } else {
            RegexNodeKind::ClassSubtraction { left, right }
        };
        let op_id = self.alloc(RegexNode { start, end, raw, parent: Some(parent), kind });
        self.set_parent(left, Some(op_id));
        self.set_parent(right, Some(op_id));
        self.expression_buffer_map.insert(parent, op_id);
        Ok(())
    }

    pub fn on_class_intersection(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        self.class_operation(start, end, true)
    }

    pub fn on_class_subtraction(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        self.class_operation(start, end, false)
    }

    pub fn on_class_string_disjunction_enter(
        &mut self,
        start: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(
            self.nodes[parent.0].kind,
            RegexNodeKind::CharacterClass { unicode_sets: true, .. }
        ) {
            return Err(Self::unknown_error());
        }
        let id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: Some(parent),
            kind: RegexNodeKind::ClassStringDisjunction { alternatives: Vec::new() },
        });
        if let RegexNodeKind::CharacterClass { elements, .. } = &mut self.nodes[parent.0].kind {
            elements.push(id);
        }
        self.current = Some(id);
        Ok(())
    }

    pub fn on_class_string_disjunction_leave(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[id.0].kind, RegexNodeKind::ClassStringDisjunction { .. }) {
            return Err(Self::unknown_error());
        }
        let parent = self.nodes[id.0].parent.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::CharacterClass { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;
        self.current = Some(parent);
        Ok(())
    }

    pub fn on_string_alternative_enter(&mut self, start: usize) -> Result<(), RegExpSyntaxError> {
        let parent = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[parent.0].kind, RegexNodeKind::ClassStringDisjunction { .. }) {
            return Err(Self::unknown_error());
        }
        let id = self.alloc(RegexNode {
            start,
            end: start,
            raw: String::new(),
            parent: Some(parent),
            kind: RegexNodeKind::StringAlternative { elements: Vec::new() },
        });
        if let RegexNodeKind::ClassStringDisjunction { alternatives } =
            &mut self.nodes[parent.0].kind
        {
            alternatives.push(id);
        }
        self.current = Some(id);
        Ok(())
    }

    pub fn on_string_alternative_leave(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<(), RegExpSyntaxError> {
        let id = self.current.ok_or_else(Self::unknown_error)?;
        if !matches!(self.nodes[id.0].kind, RegexNodeKind::StringAlternative { .. }) {
            return Err(Self::unknown_error());
        }
        let raw = self.slice(start, end);
        self.nodes[id.0].end = end;
        self.nodes[id.0].raw = raw;
        self.current = self.nodes[id.0].parent;
        Ok(())
    }
}
