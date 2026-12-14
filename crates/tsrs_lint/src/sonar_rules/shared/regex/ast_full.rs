//! AST of `@eslint-community/regexpp` 4.12.4, ported from `internal/sonar/regex/ast_full.go`.
//!
//! Uses an arena (`RegexAst`) with `NodeId` handles so parent pointers and
//! capturing-group <-> backreference links stay cycle-free and `Copy`.

/// Handle to a node in a [`RegexAst`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub usize);

/// Flags of a regular expression literal (`AST.Flags`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlagsData {
    pub global: bool,
    pub ignore_case: bool,
    pub multiline: bool,
    pub unicode: bool,
    pub sticky: bool,
    pub dot_all: bool,
    pub has_indices: bool,
    pub unicode_sets: bool,
}

/// Assertion kind (`Assertion.kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AssertionKind {
    Start,
    End,
    Word,
    Lookahead,
    Lookbehind,
}

impl AssertionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
            Self::Word => "word",
            Self::Lookahead => "lookahead",
            Self::Lookbehind => "lookbehind",
        }
    }

    pub fn is_lookaround(self) -> bool {
        matches!(self, Self::Lookahead | Self::Lookbehind)
    }
}

/// `CharacterSet` kind (`CharacterSet.kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterSetKind {
    Any,
    Digit,
    Space,
    Word,
    Property,
}

impl CharacterSetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Digit => "digit",
            Self::Space => "space",
            Self::Word => "word",
            Self::Property => "property",
        }
    }
}

/// Backreference target (`Backreference.ref`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackrefKind {
    Number(i32),
    Name(String),
}

/// Concrete node payload in a [`RegexAst`].
#[derive(Clone, Debug)]
pub enum RegexNodeKind {
    RegExpLiteral {
        pattern: NodeId,
        flags: NodeId,
    },
    Pattern {
        alternatives: Vec<NodeId>,
    },
    Alternative {
        elements: Vec<NodeId>,
    },
    Group {
        modifiers: Option<NodeId>,
        alternatives: Vec<NodeId>,
    },
    CapturingGroup {
        name: Option<String>,
        alternatives: Vec<NodeId>,
        references: Vec<NodeId>,
    },
    Assertion {
        kind: AssertionKind,
        negate: bool,
        alternatives: Vec<NodeId>,
    },
    Quantifier {
        min: f64,
        max: f64,
        greedy: bool,
        element: NodeId,
    },
    CharacterClass {
        unicode_sets: bool,
        negate: bool,
        elements: Vec<NodeId>,
    },
    CharacterClassRange {
        min: NodeId,
        max: NodeId,
    },
    CharacterSet {
        kind: CharacterSetKind,
        negate: bool,
        strings: bool,
        key: String,
        value: Option<String>,
    },
    ExpressionCharacterClass {
        negate: bool,
        expression: NodeId,
    },
    ClassIntersection {
        left: NodeId,
        right: NodeId,
    },
    ClassSubtraction {
        left: NodeId,
        right: NodeId,
    },
    ClassStringDisjunction {
        alternatives: Vec<NodeId>,
    },
    StringAlternative {
        elements: Vec<NodeId>,
    },
    Character {
        value: i32,
    },
    Backreference {
        ref_kind: BackrefKind,
        ambiguous: bool,
        resolved: Vec<Option<NodeId>>,
    },
    Modifiers {
        add: Option<NodeId>,
        remove: Option<NodeId>,
    },
    ModifierFlags {
        dot_all: bool,
        ignore_case: bool,
        multiline: bool,
    },
    Flags(FlagsData),
}

impl RegexNodeKind {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::RegExpLiteral { .. } => "RegExpLiteral",
            Self::Pattern { .. } => "Pattern",
            Self::Alternative { .. } => "Alternative",
            Self::Group { .. } => "Group",
            Self::CapturingGroup { .. } => "CapturingGroup",
            Self::Assertion { .. } => "Assertion",
            Self::Quantifier { .. } => "Quantifier",
            Self::CharacterClass { .. } => "CharacterClass",
            Self::CharacterClassRange { .. } => "CharacterClassRange",
            Self::CharacterSet { .. } => "CharacterSet",
            Self::ExpressionCharacterClass { .. } => "ExpressionCharacterClass",
            Self::ClassIntersection { .. } => "ClassIntersection",
            Self::ClassSubtraction { .. } => "ClassSubtraction",
            Self::ClassStringDisjunction { .. } => "ClassStringDisjunction",
            Self::StringAlternative { .. } => "StringAlternative",
            Self::Character { .. } => "Character",
            Self::Backreference { .. } => "Backreference",
            Self::Modifiers { .. } => "Modifiers",
            Self::ModifierFlags { .. } => "ModifierFlags",
            Self::Flags(_) => "Flags",
        }
    }
}

/// One node stored in a [`RegexAst`].
#[derive(Clone, Debug)]
pub struct RegexNode {
    pub start: usize,
    pub end: usize,
    pub raw: String,
    pub parent: Option<NodeId>,
    pub kind: RegexNodeKind,
}

/// Arena-backed parsed `RegExpLiteral` AST.
#[derive(Clone, Debug)]
pub struct RegexAst {
    pub nodes: Vec<RegexNode>,
    pub root: NodeId,
    pub pattern: NodeId,
    pub flags: NodeId,
}

impl RegexAst {
    pub fn node(&self, id: NodeId) -> &RegexNode {
        &self.nodes[id.0]
    }

    pub fn kind(&self, id: NodeId) -> &RegexNodeKind {
        &self.nodes[id.0].kind
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes[id.0].parent
    }

    pub fn start(&self, id: NodeId) -> usize {
        self.nodes[id.0].start
    }

    pub fn end(&self, id: NodeId) -> usize {
        self.nodes[id.0].end
    }

    pub fn raw(&self, id: NodeId) -> &str {
        &self.nodes[id.0].raw
    }

    pub fn type_name(&self, id: NodeId) -> &'static str {
        self.nodes[id.0].kind.type_name()
    }

    pub fn flags_data(&self) -> FlagsData {
        match self.nodes[self.flags.0].kind {
            RegexNodeKind::Flags(f) => f,
            _ => FlagsData::default(),
        }
    }

    pub fn alternatives(&self, id: NodeId) -> Option<&[NodeId]> {
        match &self.nodes[id.0].kind {
            RegexNodeKind::Pattern { alternatives }
            | RegexNodeKind::Group { alternatives, .. }
            | RegexNodeKind::CapturingGroup { alternatives, .. } => Some(alternatives),
            RegexNodeKind::Assertion { kind, alternatives, .. } if kind.is_lookaround() => {
                Some(alternatives)
            }
            _ => None,
        }
    }

    pub fn alternative_elements(&self, id: NodeId) -> &[NodeId] {
        match &self.nodes[id.0].kind {
            RegexNodeKind::Alternative { elements } => elements,
            _ => &[],
        }
    }

    pub fn character_value(&self, id: NodeId) -> Option<i32> {
        match self.nodes[id.0].kind {
            RegexNodeKind::Character { value } => Some(value),
            _ => None,
        }
    }
}
