//! Simplified character class interval map for duplicate detection,
//! ported from `internal/sonar/regex/simplified_character_class.go`.

use super::ast_full::{CharacterSetKind, FlagsData, NodeId, RegexAst, RegexNodeKind};

const MAX_CODE_POINT_OF_CLASS: i32 = 0x10_ffff;

#[derive(Clone, Copy, Debug)]
struct TreeEntry {
    key: i32,
    value: Option<NodeId>,
}

/// Port of `SonarJS` `SimplifiedRegexCharacterClass`.
#[derive(Clone, Debug)]
pub struct SimplifiedRegexCharacterClass {
    contents: Vec<TreeEntry>,
    flags: FlagsData,
}

impl SimplifiedRegexCharacterClass {
    pub fn new(flags: FlagsData, ast: &RegexAst, element: Option<NodeId>) -> Self {
        let mut c = Self { contents: Vec::new(), flags };
        if let Some(el) = element {
            c.add(ast, el);
        }
        c
    }

    pub fn add(&mut self, ast: &RegexAst, element: NodeId) {
        match ast.kind(element) {
            RegexNodeKind::Character { value } => {
                self.builder_add_range(*value, *value, element);
            }
            RegexNodeKind::CharacterClassRange { min, max } => {
                if let (Some(min_val), Some(max_val)) =
                    (ast.character_value(*min), ast.character_value(*max))
                {
                    self.builder_add_range(min_val, max_val, element);
                }
            }
            RegexNodeKind::CharacterSet { kind, negate, .. } => {
                self.visit_character_set(*kind, *negate, element);
            }
            _ => {}
        }
    }

    pub fn find_intersections(&self, that: &Self) -> Vec<NodeId> {
        let mut intersections = Vec::new();
        if that.contents.is_empty() {
            return intersections;
        }
        let last_idx = that.contents.len() - 1;
        for i in 0..last_idx {
            let entry = that.contents[i];
            let next = that.contents[i + 1];
            let to = if next.value.is_some() { next.key } else { next.key - 1 };
            if let Some(val) = entry.value
                && self.has_entry_between(entry.key, to)
            {
                intersections.push(val);
            }
        }
        let last = that.contents[last_idx];
        if let Some(val) = last.value
            && self.has_entry_between(last.key, MAX_CODE_POINT_OF_CLASS)
        {
            intersections.push(val);
        }
        intersections
    }

    fn le(&self, key: i32) -> Option<usize> {
        let i = self.contents.partition_point(|e| e.key <= key);
        if i > 0 { Some(i - 1) } else { None }
    }

    fn gt(&self, key: i32) -> Option<usize> {
        let i = self.contents.partition_point(|e| e.key <= key);
        if i < self.contents.len() { Some(i) } else { None }
    }

    fn find(&self, key: i32) -> (usize, bool) {
        let i = self.contents.partition_point(|e| e.key < key);
        (i, i < self.contents.len() && self.contents[i].key == key)
    }

    fn has_entry_between(&self, from: i32, to: i32) -> bool {
        if let Some(i) = self.le(from)
            && self.contents[i].value.is_some()
        {
            return true;
        }
        !self.is_range_empty(from + 1, to + 1)
    }

    fn is_range_empty(&self, from: i32, to: i32) -> bool {
        if from >= to {
            return true;
        }
        let (i, _) = self.find(from);
        !(i < self.contents.len() && self.contents[i].key < to)
    }

    fn add_range(&mut self, from: i32, to: i32, element: NodeId) {
        let old_entry = self.le(to).map(|idx| self.contents[idx]);
        let old_end = old_entry.and_then(|e| self.gt(e.key).map(|j| self.contents[j].key));
        self.put(from, Some(element));
        // Mirror functional-red-black-tree persistence quirk: only the last matching entry is updated.
        let mut last_match = None;
        for (i, entry) in self.contents.iter().enumerate() {
            if entry.key > from && entry.key <= to && entry.value.is_none() {
                last_match = Some(i);
            }
        }
        if let Some(idx) = last_match {
            self.contents[idx].value = Some(element);
        }
        let next = to + 1;
        if next <= MAX_CODE_POINT_OF_CLASS {
            if let Some(old) = old_entry
                && old.value.is_some()
                && old_end.is_none_or(|oe| oe > next)
            {
                self.put(next, old.value);
            } else if !self.find(next).1 {
                self.put(next, None);
            }
        }
    }

    fn put(&mut self, key: i32, value: Option<NodeId>) {
        let (i, ok) = self.find(key);
        if ok {
            self.contents[i].value = value;
            return;
        }
        self.contents.insert(i, TreeEntry { key, value });
    }

    fn visit_character_set(&mut self, kind: CharacterSetKind, negate: bool, element: NodeId) {
        match kind {
            CharacterSetKind::Digit => {
                if negate {
                    self.add_range(0x00, i32::from(b'0') - 1, element);
                    if self.flags.unicode {
                        self.add_range(i32::from(b'9') + 1, 0xff, element);
                    } else {
                        self.add_range(i32::from(b'9') + 1, MAX_CODE_POINT_OF_CLASS, element);
                    }
                } else {
                    self.add_range(i32::from(b'0'), i32::from(b'9'), element);
                }
            }
            CharacterSetKind::Space => {
                if negate {
                    self.add_range(0x00, i32::from(b'\t') - 1, element);
                    self.add_range(i32::from(b'\r') + 1, i32::from(b' ') - 1, element);
                    if self.flags.unicode {
                        self.add_range(i32::from(b' ') + 1, 0x84, element);
                        self.add_range(0x86, 0x9f, element);
                        self.add_range(0xa1, 0x167f, element);
                        self.add_range(0x1681, 0x1fff, element);
                        self.add_range(0x200b, 0x2027, element);
                        self.add_range(0x202a, 0x202e, element);
                        self.add_range(0x2030, 0x205e, element);
                        self.add_range(0x2060, 0x2fff, element);
                        self.add_range(0x3001, MAX_CODE_POINT_OF_CLASS, element);
                    } else {
                        self.add_range(i32::from(b' ') + 1, MAX_CODE_POINT_OF_CLASS, element);
                    }
                } else {
                    self.add_range(i32::from(b'\t'), i32::from(b'\r'), element);
                    self.add_range(i32::from(b' '), i32::from(b' '), element);
                    if self.flags.unicode {
                        self.add_range(0x85, 0x85, element);
                        self.add_range(0xa0, 0xa0, element);
                        self.add_range(0x1680, 0x1680, element);
                        self.add_range(0x2000, 0x200a, element);
                        self.add_range(0x2028, 0x2029, element);
                        self.add_range(0x202f, 0x202f, element);
                        self.add_range(0x205f, 0x205f, element);
                        self.add_range(0x3000, 0x3000, element);
                    }
                }
            }
            CharacterSetKind::Word => {
                if negate {
                    self.add_range(0x00, i32::from(b'0') - 1, element);
                    self.add_range(i32::from(b'9') + 1, i32::from(b'A') - 1, element);
                    self.add_range(i32::from(b'Z') + 1, i32::from(b'_') - 1, element);
                    self.add_range(i32::from(b'`'), i32::from(b'`'), element);
                    if self.flags.unicode {
                        self.add_range(i32::from(b'z') + 1, 0x00b5 - 1, element);
                    } else {
                        self.add_range(i32::from(b'z') + 1, MAX_CODE_POINT_OF_CLASS, element);
                    }
                } else {
                    self.add_range(i32::from(b'0'), i32::from(b'9'), element);
                    self.add_range(i32::from(b'A'), i32::from(b'Z'), element);
                    self.add_range(i32::from(b'_'), i32::from(b'_'), element);
                    self.add_range(i32::from(b'a'), i32::from(b'z'), element);
                }
            }
            CharacterSetKind::Any | CharacterSetKind::Property => {}
        }
    }

    fn builder_add_range(&mut self, from: i32, to: i32, element: NodeId) {
        let upper_case_from = js_upper_first(from);
        let upper_case_to = js_upper_first(to);
        let lower_case_from = js_lower_first(upper_case_from);
        let lower_case_to = js_lower_first(upper_case_to);
        if self.flags.ignore_case
            && lower_case_from != upper_case_from
            && lower_case_to != upper_case_to
            && ((from < 128 && to < 128) || self.flags.unicode)
        {
            self.add_range(upper_case_from, upper_case_to, element);
            self.add_range(lower_case_from, lower_case_to, element);
        } else {
            self.add_range(from, to, element);
        }
    }
}

/// Sorted overrides matching `jsUpperFirstOverrides` in Go.
const JS_UPPER_FIRST_OVERRIDES: &[(i32, i32)] = &[
    (0xdf, 0x53),
    (0x149, 0x2bc),
    (0x1f0, 0x4a),
    (0x390, 0x399),
    (0x3b0, 0x3a5),
    (0x587, 0x535),
    (0x1e96, 0x48),
    (0x1e97, 0x54),
    (0x1e98, 0x57),
    (0x1e99, 0x59),
    (0x1e9a, 0x41),
    (0x1f50, 0x3a5),
    (0x1f52, 0x3a5),
    (0x1f54, 0x3a5),
    (0x1f56, 0x3a5),
    (0x1f80, 0x1f08),
    (0x1f81, 0x1f09),
    (0x1f82, 0x1f0a),
    (0x1f83, 0x1f0b),
    (0x1f84, 0x1f0c),
    (0x1f85, 0x1f0d),
    (0x1f86, 0x1f0e),
    (0x1f87, 0x1f0f),
    (0x1f88, 0x1f08),
    (0x1f89, 0x1f09),
    (0x1f8a, 0x1f0a),
    (0x1f8b, 0x1f0b),
    (0x1f8c, 0x1f0c),
    (0x1f8d, 0x1f0d),
    (0x1f8e, 0x1f0e),
    (0x1f8f, 0x1f0f),
    (0x1f90, 0x1f28),
    (0x1f91, 0x1f29),
    (0x1f92, 0x1f2a),
    (0x1f93, 0x1f2b),
    (0x1f94, 0x1f2c),
    (0x1f95, 0x1f2d),
    (0x1f96, 0x1f2e),
    (0x1f97, 0x1f2f),
    (0x1f98, 0x1f28),
    (0x1f99, 0x1f29),
    (0x1f9a, 0x1f2a),
    (0x1f9b, 0x1f2b),
    (0x1f9c, 0x1f2c),
    (0x1f9d, 0x1f2d),
    (0x1f9e, 0x1f2e),
    (0x1f9f, 0x1f2f),
    (0x1fa0, 0x1f68),
    (0x1fa1, 0x1f69),
    (0x1fa2, 0x1f6a),
    (0x1fa3, 0x1f6b),
    (0x1fa4, 0x1f6c),
    (0x1fa5, 0x1f6d),
    (0x1fa6, 0x1f6e),
    (0x1fa7, 0x1f6f),
    (0x1fa8, 0x1f68),
    (0x1fa9, 0x1f69),
    (0x1faa, 0x1f6a),
    (0x1fab, 0x1f6b),
    (0x1fac, 0x1f6c),
    (0x1fad, 0x1f6d),
    (0x1fae, 0x1f6e),
    (0x1faf, 0x1f6f),
    (0x1fb2, 0x1fba),
    (0x1fb3, 0x391),
    (0x1fb4, 0x386),
    (0x1fb6, 0x391),
    (0x1fb7, 0x391),
    (0x1fbc, 0x391),
    (0x1fc2, 0x1fca),
    (0x1fc3, 0x397),
    (0x1fc4, 0x389),
    (0x1fc6, 0x397),
    (0x1fc7, 0x397),
    (0x1fcc, 0x397),
    (0x1fd2, 0x399),
    (0x1fd3, 0x399),
    (0x1fd6, 0x399),
    (0x1fd7, 0x399),
    (0x1fe2, 0x3a5),
    (0x1fe3, 0x3a5),
    (0x1fe4, 0x3a1),
    (0x1fe6, 0x3a5),
    (0x1fe7, 0x3a5),
    (0x1ff2, 0x1ffa),
    (0x1ff3, 0x3a9),
    (0x1ff4, 0x38f),
    (0x1ff6, 0x3a9),
    (0x1ff7, 0x3a9),
    (0x1ffc, 0x3a9),
    (0xfb00, 0x46),
    (0xfb01, 0x46),
    (0xfb02, 0x46),
    (0xfb03, 0x46),
    (0xfb04, 0x46),
    (0xfb05, 0x53),
    (0xfb06, 0x53),
    (0xfb13, 0x544),
    (0xfb14, 0x544),
    (0xfb15, 0x544),
    (0xfb16, 0x54e),
    (0xfb17, 0x544),
];

fn js_upper_first(c: i32) -> i32 {
    if let Ok(idx) = JS_UPPER_FIRST_OVERRIDES.binary_search_by_key(&c, |&(k, _)| k) {
        return JS_UPPER_FIRST_OVERRIDES[idx].1;
    }
    char::from_u32(c as u32)
        .and_then(|ch| ch.to_uppercase().next())
        .map_or(c, |ch| ch as i32)
}

fn js_lower_first(c: i32) -> i32 {
    char::from_u32(c as u32)
        .and_then(|ch| ch.to_lowercase().next())
        .map_or(c, |ch| ch as i32)
}
