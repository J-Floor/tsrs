//! Immutable canonical character set (`refa` 0.12.1), ported from
//! `internal/sonar/scslre/refa/charset.go`.

use std::fmt;
use std::sync::{Arc, LazyLock};

/// A UTF-16 code unit or Unicode code point.
pub type Char = i32;

pub const MAXIMUM_UTF16: Char = 0xffff;
pub const MAXIMUM_UNICODE: Char = 0x10_ffff;

/// Inclusive range of characters `[min, max]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharRange {
    pub min: Char,
    pub max: Char,
}

/// Error returned by `refa`, `regexpastanalysis`, or `scslre`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScslreError {
    pub message: String,
    /// Marks documented subset limits (v-flag string sets).
    pub unsupported: bool,
}

impl ScslreError {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), unsupported: false }
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self { message: message.into(), unsupported: true }
    }
}

impl fmt::Display for ScslreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Immutable, canonical (sorted, non-overlapping, non-adjacent) character set.
#[derive(Clone, Debug)]
pub struct CharSet {
    maximum: Char,
    ranges: Arc<[CharRange]>,
}

static EMPTY_UTF16: LazyLock<CharSet> =
    LazyLock::new(|| CharSet { maximum: MAXIMUM_UTF16, ranges: Arc::from([]) });
static EMPTY_UNICODE: LazyLock<CharSet> =
    LazyLock::new(|| CharSet { maximum: MAXIMUM_UNICODE, ranges: Arc::from([]) });
static ALL_UTF16: LazyLock<CharSet> = LazyLock::new(|| CharSet {
    maximum: MAXIMUM_UTF16,
    ranges: Arc::from([CharRange { min: 0, max: MAXIMUM_UTF16 }]),
});
static ALL_UNICODE: LazyLock<CharSet> = LazyLock::new(|| CharSet {
    maximum: MAXIMUM_UNICODE,
    ranges: Arc::from([CharRange { min: 0, max: MAXIMUM_UNICODE }]),
});

impl PartialEq for CharSet {
    fn eq(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.ranges, &other.ranges) && self.maximum == other.maximum {
            return true;
        }
        self.maximum == other.maximum && *self.ranges == *other.ranges
    }
}

impl Eq for CharSet {}

impl CharSet {
    pub fn empty(maximum: Char) -> Self {
        match maximum {
            MAXIMUM_UTF16 => EMPTY_UTF16.clone(),
            MAXIMUM_UNICODE => EMPTY_UNICODE.clone(),
            _ => Self { maximum, ranges: Arc::from([]) },
        }
    }

    pub fn all(maximum: Char) -> Self {
        match maximum {
            MAXIMUM_UTF16 => ALL_UTF16.clone(),
            MAXIMUM_UNICODE => ALL_UNICODE.clone(),
            _ => Self { maximum, ranges: Arc::from([CharRange { min: 0, max: maximum }]) },
        }
    }

    pub fn from_characters(maximum: Char, characters: &[Char]) -> Result<Self, ScslreError> {
        let mut ranges: Vec<CharRange> = Vec::new();
        for (i, &c) in characters.iter().enumerate() {
            if i > 0 && c < characters[i - 1] {
                return Err(ScslreError::new("The character iterable has to be sorted."));
            }
            if let Some(last) = ranges.last_mut() {
                if c <= last.max {
                    continue;
                }
                if c == last.max + 1 {
                    last.max = c;
                    continue;
                }
            }
            ranges.push(CharRange { min: c, max: c });
        }
        if ranges.is_empty() {
            return Ok(Self::empty(maximum));
        }
        if let Some(last) = ranges.last()
            && last.max > maximum
        {
            return Err(ScslreError::new(format!(
                "The character iterable contained the char {} but all chars have to be <= maximum={maximum}.",
                last.max
            )));
        }
        if ranges.len() == 1 && ranges[0].min == 0 && ranges[0].max == maximum {
            return Ok(Self::all(maximum));
        }
        Ok(Self { maximum, ranges: Arc::from(ranges) })
    }

    pub fn from_range(maximum: Char, r: CharRange) -> Result<Self, ScslreError> {
        if r.max > maximum {
            return Err(ScslreError::new(format!(
                "The range [min={}, max={}] contains characters greater than the maximum={maximum}.",
                r.min, r.max
            )));
        }
        Ok(Self { maximum, ranges: Arc::from([r]) })
    }

    pub fn from_character(maximum: Char, c: Char) -> Result<Self, ScslreError> {
        if c > maximum {
            return Err(ScslreError::new(format!(
                "The character {c} is greater than the maximum={maximum}."
            )));
        }
        Ok(Self { maximum, ranges: Arc::from([CharRange { min: c, max: c }]) })
    }

    pub fn maximum(&self) -> Char {
        self.maximum
    }

    pub fn ranges(&self) -> &[CharRange] {
        &self.ranges
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn is_all(&self) -> bool {
        self.ranges.len() == 1 && self.ranges[0].min == 0 && self.ranges[0].max == self.maximum
    }

    pub fn size(&self) -> usize {
        self.ranges.iter().map(|r| (r.max - r.min + 1) as usize).sum()
    }

    fn check_compatibility(&self, other: &Self) -> Result<(), ScslreError> {
        if self.maximum != other.maximum {
            return Err(ScslreError::new(format!(
                "The maximum of the other set ({}) has to be equal the maximum of this set ({}).",
                other.maximum, self.maximum
            )));
        }
        Ok(())
    }

    #[must_use]
    pub fn negate(&self) -> Self {
        if self.ranges.is_empty() {
            return Self::all(self.maximum);
        }
        let mut result = Vec::with_capacity(self.ranges.len() + 1);
        if self.ranges[0].min > 0 {
            result.push(CharRange { min: 0, max: self.ranges[0].min - 1 });
        }
        for i in 1..self.ranges.len() {
            result.push(CharRange { min: self.ranges[i - 1].max + 1, max: self.ranges[i].min - 1 });
        }
        if let Some(last) = self.ranges.last()
            && last.max < self.maximum
        {
            result.push(CharRange { min: last.max + 1, max: self.maximum });
        }
        if result.is_empty() {
            return Self::empty(self.maximum);
        }
        Self { maximum: self.maximum, ranges: Arc::from(result) }
    }

    pub fn union(&self, other: &Self) -> Result<Self, ScslreError> {
        self.check_compatibility(other)?;
        if other.ranges.is_empty() {
            return Ok(self.clone());
        }
        if self.ranges.is_empty() {
            return Ok(other.clone());
        }
        let mut merged = Vec::with_capacity(self.ranges.len() + other.ranges.len());
        merged.extend_from_slice(&self.ranges);
        merged.extend_from_slice(&other.ranges);
        Ok(Self { maximum: self.maximum, ranges: Arc::from(optimize_ranges(merged)) })
    }

    pub fn union_ranges(&self, ranges: &[CharRange]) -> Result<Self, ScslreError> {
        let mut merged = Vec::with_capacity(self.ranges.len() + ranges.len());
        merged.extend_from_slice(&self.ranges);
        for &r in ranges {
            if r.max > self.maximum {
                return Err(ScslreError::new(format!(
                    "max={} has to be <= maximum={}.",
                    r.max, self.maximum
                )));
            }
            merged.push(r);
        }
        Ok(Self { maximum: self.maximum, ranges: Arc::from(optimize_ranges(merged)) })
    }

    pub fn intersect(&self, other: &Self) -> Result<Self, ScslreError> {
        self.check_compatibility(other)?;
        let a = &self.ranges;
        let b = &other.ranges;
        let mut out = Vec::new();
        let (mut i, mut j) = (0usize, 0usize);
        while i < a.len() && j < b.len() {
            let ar = a[i];
            let br = b[j];
            if ar.max < br.min {
                i += 1;
                continue;
            }
            if br.max < ar.min {
                j += 1;
                continue;
            }
            out.push(CharRange { min: ar.min.max(br.min), max: ar.max.min(br.max) });
            match ar.max.cmp(&br.max) {
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => {
                    i += 1;
                    j += 1;
                }
            }
        }
        if out.is_empty() {
            return Ok(Self::empty(self.maximum));
        }
        Ok(Self { maximum: self.maximum, ranges: Arc::from(out) })
    }

    pub fn without(&self, other: &Self) -> Result<Self, ScslreError> {
        self.check_compatibility(other)?;
        let a = &self.ranges;
        let b = &other.ranges;
        let mut out = Vec::new();
        let (mut i, mut j) = (0usize, 0usize);
        let mut ar = if i < a.len() { Some(a[i]) } else { None };
        while let Some(cur_a) = ar {
            if j >= b.len() {
                break;
            }
            let br = b[j];
            if cur_a.max < br.min {
                out.push(cur_a);
                i += 1;
                ar = a.get(i).copied();
            } else if br.max < cur_a.min {
                j += 1;
            } else if cur_a.min < br.min {
                out.push(CharRange { min: cur_a.min, max: br.min - 1 });
                if br.max < cur_a.max {
                    ar = Some(CharRange { min: br.max + 1, max: cur_a.max });
                    j += 1;
                } else {
                    i += 1;
                    ar = a.get(i).copied();
                }
            } else if cur_a.max > br.max {
                ar = Some(CharRange { min: br.max + 1, max: cur_a.max });
                j += 1;
            } else {
                i += 1;
                ar = a.get(i).copied();
            }
        }
        while let Some(cur_a) = ar {
            out.push(cur_a);
            i += 1;
            ar = a.get(i).copied();
        }
        if out.is_empty() {
            return Ok(Self::empty(self.maximum));
        }
        Ok(Self { maximum: self.maximum, ranges: Arc::from(out) })
    }

    pub fn has(&self, c: Char) -> bool {
        let mut lo = 0usize;
        let mut hi = self.ranges.len();
        while lo < hi {
            let m = lo + (hi - lo) / 2;
            let r = self.ranges[m];
            if c < r.min {
                hi = m;
            } else if c > r.max {
                lo = m + 1;
            } else {
                return true;
            }
        }
        false
    }

    pub fn is_superset_of(&self, other: &Self) -> bool {
        let mut i = 0usize;
        for &o in other.ranges.iter() {
            while i < self.ranges.len() && self.ranges[i].max < o.min {
                i += 1;
            }
            if i == self.ranges.len() || self.ranges[i].min > o.min || self.ranges[i].max < o.max {
                return false;
            }
        }
        true
    }

    pub fn is_subset_of(&self, other: &Self) -> bool {
        other.is_superset_of(self)
    }

    pub fn is_disjoint_with(&self, other: &Self) -> bool {
        let a = &self.ranges;
        let b = &other.ranges;
        let (mut i, mut j) = (0usize, 0usize);
        while i < a.len() && j < b.len() {
            if b[j].max < a[i].min {
                j += 1;
            } else if a[i].max < b[j].min {
                i += 1;
            } else {
                return false;
            }
        }
        true
    }

    pub fn is_disjoint_with_range(&self, r: CharRange) -> bool {
        for &x in self.ranges.iter() {
            if x.max < r.min {
                continue;
            }
            return x.min > r.max;
        }
        true
    }
}

fn optimize_ranges(mut ranges: Vec<CharRange>) -> Vec<CharRange> {
    ranges.sort_by_key(|r| r.min);
    let mut out: Vec<CharRange> = Vec::with_capacity(ranges.len());
    for r in ranges {
        if let Some(last) = out.last_mut()
            && r.min <= last.max + 1
        {
            if r.max > last.max {
                last.max = r.max;
            }
            continue;
        }
        out.push(r);
    }
    out
}

pub(super) fn sorted_copy(chars: &[Char]) -> Vec<Char> {
    let mut out = chars.to_vec();
    out.sort_unstable();
    out
}
