//! The globs J-OS writes in `lint-typed.config.ts`, matched and scanned as `Bun.Glob` does.
//!
//! `*` and `?` stay inside a
//! path segment, `**` spans segments (a trailing `**` needs at least one), `[...]` and `[!...]` (or `[^...]`) classes,
//! nested `{a,b}` alternatives, `\` escapes and a leading `!` that negates. A scan, like `Bun.Glob.scan` with
//! `onlyFiles` and no `dot`, lists regular files only and enters no hidden entry and no symbolic link.

use std::fs;
use std::path::Path;

/// Whether the repo-relative `path` matches `pattern`.
pub fn is_match(pattern: &str, path: &str) -> bool {
    let path: Vec<Vec<char>> = path.split('/').map(|segment| segment.chars().collect()).collect();
    COMPILED.with(|compiled| {
        let mut compiled = compiled.borrow_mut();
        let glob = compiled.entry(pattern.to_owned()).or_insert_with(|| Glob::new(pattern));
        glob.matches(&path)
    })
}

thread_local! {
    static COMPILED: std::cell::RefCell<rustc_hash::FxHashMap<String, Glob>> =
        std::cell::RefCell::default();
}

/// A pattern split into its brace alternatives, each a list of segments.
struct Glob {
    negated: bool,
    alternatives: Vec<Vec<Segment>>,
}

enum Segment {
    Globstar,
    Chars(Vec<char>),
}

impl Glob {
    fn new(pattern: &str) -> Self {
        let (negated, pattern) = match pattern.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, pattern),
        };
        let alternatives = expand_braces(pattern)
            .iter()
            .map(|alternative| {
                alternative
                    .split('/')
                    .map(|segment| {
                        if segment == "**" {
                            Segment::Globstar
                        } else {
                            Segment::Chars(segment.chars().collect())
                        }
                    })
                    .collect()
            })
            .collect();
        Self { negated, alternatives }
    }

    fn matches(&self, path: &[Vec<char>]) -> bool {
        self.alternatives.iter().any(|segments| match_segments(segments, path)) != self.negated
    }
}

/// The regular files under `root` that `pattern` matches, as `/`-separated paths relative to `root`.
pub fn scan(root: &Path, pattern: &str) -> Vec<String> {
    let base = literal_prefix(pattern);
    let mut found = Vec::new();
    let start = if base.is_empty() { root.to_path_buf() } else { root.join(&base) };
    walk(&start, &base, &mut |relative| {
        if is_match(pattern, relative) {
            found.push(relative.to_owned());
        }
    });
    found
}

/// The leading segments of `pattern` that hold no glob syntax: where a scan can start.
fn literal_prefix(pattern: &str) -> String {
    let segments: Vec<&str> = pattern.split('/').collect();
    let mut prefix = Vec::new();
    // The last segment names what is matched, never a folder to start in.
    for segment in &segments[..segments.len().saturating_sub(1)] {
        if segment.is_empty() || segment.contains(['*', '?', '[', '{', '\\', '!']) {
            break;
        }
        prefix.push(*segment);
    }
    prefix.join("/")
}

fn walk(directory: &Path, relative: &str, visit: &mut dyn FnMut(&str)) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let child =
            if relative.is_empty() { name.to_owned() } else { format!("{relative}/{name}") };
        if kind.is_dir() {
            walk(&entry.path(), &child, visit);
        } else if !kind.is_symlink() && !kind.is_dir() && entry.path().is_file() {
            visit(&child);
        }
    }
}

fn match_segments(pattern: &[Segment], path: &[Vec<char>]) -> bool {
    let Some((first, rest)) = pattern.split_first() else {
        return path.is_empty();
    };
    match first {
        // A trailing `**` matches one or more segments; elsewhere it may match none.
        Segment::Globstar => {
            let least = usize::from(rest.is_empty());
            (least..=path.len()).any(|skip| match_segments(rest, &path[skip..]))
        }
        Segment::Chars(chars) => match path.split_first() {
            Some((segment, others)) => {
                match_segment(chars, segment) && match_segments(rest, others)
            }
            None => false,
        },
    }
}

/// One segment against one glob segment: `*`, `?`, classes and escapes.
fn match_segment(pattern: &[char], text: &[char]) -> bool {
    let Some((&first, rest)) = pattern.split_first() else {
        return text.is_empty();
    };
    match first {
        '*' => {
            let rest = trim_stars(rest);
            (0..=text.len()).any(|skip| match_segment(rest, &text[skip..]))
        }
        '?' => !text.is_empty() && match_segment(rest, &text[1..]),
        '[' => match parse_class(rest) {
            Some((class, after)) => {
                text.first().is_some_and(|&c| class.contains(c)) && match_segment(after, &text[1..])
            }
            None => text.first() == Some(&'[') && match_segment(rest, &text[1..]),
        },
        '\\' => match rest.split_first() {
            Some((&escaped, after)) => {
                text.first() == Some(&escaped) && match_segment(after, &text[1..])
            }
            None => text.first() == Some(&'\\') && text.len() == 1,
        },
        literal => text.first() == Some(&literal) && match_segment(rest, &text[1..]),
    }
}

fn trim_stars(pattern: &[char]) -> &[char] {
    let stars = pattern.iter().take_while(|&&c| c == '*').count();
    &pattern[stars..]
}

struct Class {
    negated: bool,
    ranges: Vec<(char, char)>,
}

impl Class {
    fn contains(&self, c: char) -> bool {
        self.ranges.iter().any(|&(low, high)| low <= c && c <= high) != self.negated
    }
}

/// The class after a `[`, and the pattern after its `]`; `None` when the class never closes.
fn parse_class(pattern: &[char]) -> Option<(Class, &[char])> {
    let (negated, mut rest) = match pattern.split_first() {
        Some((&('!' | '^'), after)) => (true, after),
        _ => (false, pattern),
    };
    let mut ranges = Vec::new();
    let mut first = true;
    loop {
        let (&c, after) = rest.split_first()?;
        if c == ']' && !first {
            return Some((Class { negated, ranges }, after));
        }
        first = false;
        let (low, after) =
            if c == '\\' { after.split_first().map(|(&e, a)| (e, a))? } else { (c, after) };
        match after {
            ['-', high, tail @ ..] if *high != ']' => {
                let (high, tail) = if *high == '\\' {
                    tail.split_first().map(|(&e, a)| (e, a))?
                } else {
                    (*high, tail)
                };
                ranges.push((low, high));
                rest = tail;
            }
            _ => {
                ranges.push((low, low));
                rest = after;
            }
        }
    }
}

/// Every alternative a pattern's `{a,b}` groups spell, nested groups included.
fn expand_braces(pattern: &str) -> Vec<String> {
    let chars: Vec<char> = pattern.chars().collect();
    let Some((open, close)) = first_group(&chars) else {
        return vec![pattern.to_owned()];
    };
    let before: String = chars[..open].iter().collect();
    let after: String = chars[close + 1..].iter().collect();
    let mut alternatives = Vec::new();
    for option in split_options(&chars[open + 1..close]) {
        for expanded in expand_braces(&format!("{before}{option}{after}")) {
            alternatives.push(expanded);
        }
    }
    alternatives
}

/// The first top-level `{...}` group that holds a `,`, by the indexes of its braces.
fn first_group(chars: &[char]) -> Option<(usize, usize)> {
    let mut index = 0;
    while index < chars.len() {
        match chars[index] {
            '\\' => index += 1,
            '{' => {
                if let Some(close) = closing_brace(chars, index) {
                    if split_options(&chars[index + 1..close]).len() > 1 {
                        return Some((index, close));
                    }
                    index = close;
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

fn closing_brace(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open;
    while index < chars.len() {
        match chars[index] {
            '\\' => index += 1,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// A group's options, split on its top-level commas.
fn split_options(chars: &[char]) -> Vec<String> {
    let mut options = vec![String::new()];
    let mut depth = 0usize;
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        match c {
            '\\' => {
                let last = options.last_mut().expect("options start with one entry");
                last.push(c);
                if let Some(&escaped) = chars.get(index + 1) {
                    last.push(escaped);
                }
                index += 2;
                continue;
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                options.push(String::new());
                index += 1;
                continue;
            }
            _ => {}
        }
        options.last_mut().expect("options start with one entry").push(c);
        index += 1;
    }
    options
}
