//! Converts TeX hyphenation patterns to the pattern files of paperust-hyphen
//! ([`paperust_hyphen::file`]).
//!
//! The patterns become the automaton of the built-in tries: a trie of their bytes whose equal
//! subtrees are merged, each state with the levels of the pattern that ends in it, the levels
//! shared in one area. The trie is the one of the `hypher` project (MIT OR Apache-2.0), whose
//! serialized form the built-in tries of this crate use. [`Reference`] is Liang's
//! algorithm as TeX runs it, straight from the patterns, which the tests compare the files with.

pub mod tex;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use paperust_hyphen::file::{self, HEADER_LEN, MAGIC, MAX_MIN_LETTERS, MAX_TAG_LEN, VERSION};

/// What a pattern file is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patterns {
    /// The language tag: 2 to 8 ASCII lower-case letters.
    pub tag: String,
    /// Letters kept before and after a break.
    pub min_letters: (u8, u8),
    /// Liang patterns such as `.ab1c` or `2b1c`.
    pub patterns: Vec<String>,
    /// Words with their break points marked by `-`, such as `ta-ble`.
    pub exceptions: Vec<String>,
}

/// Builds the bytes of a pattern file.
pub fn convert(input: &Patterns) -> Result<Vec<u8>, String> {
    let tag = input.tag.as_bytes();
    if !(2..=MAX_TAG_LEN).contains(&tag.len()) || !tag.iter().all(u8::is_ascii_lowercase) {
        return Err(format!("the tag {:?} is not 2 to {MAX_TAG_LEN} ASCII lower-case letters", input.tag));
    }
    let (left, right) = input.min_letters;
    if !(1..=MAX_MIN_LETTERS).contains(&left) || !(1..=MAX_MIN_LETTERS).contains(&right) {
        return Err(format!("the minimum letters ({left}, {right}) are not 1 to {MAX_MIN_LETTERS}"));
    }

    let mut builder = TrieBuilder::new();
    let mut seen = BTreeMap::new();
    for pattern in &input.patterns {
        let pattern = pattern.to_lowercase();
        let letters: String = pattern.chars().filter(|c| !c.is_ascii_digit()).collect();
        // A pattern given twice: the last one counts, as in TeX.
        seen.insert(letters, pattern);
    }
    for pattern in seen.values() {
        builder.insert(pattern)?;
    }
    builder.compress();
    let trie = builder.encode()?;

    let exceptions = exceptions(&input.exceptions)?;
    let letters = letters(seen.keys().map(String::as_str).chain(exceptions.keys().map(String::as_str)));

    let mut letter_bytes = Vec::with_capacity(letters.len() * 8);
    for (cp, lower) in &letters {
        letter_bytes.extend_from_slice(&u32::from(*cp).to_le_bytes());
        letter_bytes.extend_from_slice(&u32::from(*lower).to_le_bytes());
    }
    let mut index = Vec::new();
    let mut entries = Vec::new();
    let base = exceptions.len() * 4;
    for (word, breaks) in &exceptions {
        index.extend_from_slice(&to_u32(base + entries.len())?.to_le_bytes());
        entries.push(u8::try_from(word.len()).map_err(|_| format!("the exception {word} is too long"))?);
        entries.extend_from_slice(word.as_bytes());
        entries.push(u8::try_from(breaks.len()).map_err(|_| format!("the exception {word} has too many breaks"))?);
        entries.extend_from_slice(breaks);
    }
    let exception_bytes = [index, entries].concat();

    let letters_at = HEADER_LEN;
    let trie_at = letters_at + letter_bytes.len();
    let exceptions_at = trie_at + trie.len();
    let len = exceptions_at + exception_bytes.len();
    let mut out = Vec::with_capacity(len);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&[VERSION, left, right, 0]);
    let mut tag_field = [0; MAX_TAG_LEN];
    tag_field[..tag.len()].copy_from_slice(tag);
    out.extend_from_slice(&tag_field);
    out.extend_from_slice(&to_u32(len)?.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    for (at, size) in [(letters_at, letter_bytes.len()), (trie_at, trie.len()), (exceptions_at, exception_bytes.len())]
    {
        out.extend_from_slice(&to_u32(at)?.to_le_bytes());
        out.extend_from_slice(&to_u32(size)?.to_le_bytes());
    }
    out.extend_from_slice(&to_u32(exceptions.len())?.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    debug_assert_eq!(out.len(), HEADER_LEN);
    out.extend_from_slice(&letter_bytes);
    out.extend_from_slice(&trie);
    out.extend_from_slice(&exception_bytes);
    let checksum = file::checksum(&out[HEADER_LEN..]);
    out[20..24].copy_from_slice(&checksum.to_le_bytes());
    Ok(out)
}

fn to_u32(value: usize) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| "the patterns are too large".to_string())
}

/// The exceptions by their word in lower case, with the letters before each break. A word
/// given twice: the last one counts, as in TeX.
fn exceptions(words: &[String]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut exceptions = BTreeMap::new();
    for word in words {
        let lower = word.to_lowercase();
        let mut key = String::new();
        let mut breaks = Vec::new();
        let mut letters = 0usize;
        for c in lower.chars() {
            if c == '-' {
                if letters > 0 {
                    breaks.push(u8::try_from(letters).map_err(|_| format!("the exception {word} is too long"))?);
                }
            } else {
                key.push(c);
                letters += 1;
            }
        }
        breaks.retain(|at| usize::from(*at) < letters);
        breaks.dedup();
        if !key.is_empty() {
            exceptions.insert(key, breaks);
        }
    }
    Ok(exceptions)
}

/// The letters of the language, each with its lower case: every character of the patterns and
/// exceptions but the dot, and every character whose lower case is one of them.
fn letters<'a>(words: impl Iterator<Item = &'a str>) -> BTreeMap<char, char> {
    let lower: BTreeSet<char> = words.flat_map(str::chars).filter(|c| *c != '.').collect();
    let mut letters: BTreeMap<char, char> = lower.iter().map(|c| (*c, *c)).collect();
    // Every code point of the alphabetic blocks below the CJK ones whose lower case is a single
    // letter of the language.
    for c in (0..0x3000).filter_map(char::from_u32) {
        let mut lowered = c.to_lowercase();
        if let (Some(single), None) = (lowered.next(), lowered.next())
            && single != c
            && lower.contains(&single)
        {
            letters.insert(c, single);
        }
    }
    letters
}

/// Liang's algorithm as TeX runs it, straight from the patterns: the reference the pattern
/// files are compared with.
pub struct Reference {
    min_letters: (usize, usize),
    exceptions: BTreeMap<String, Vec<u8>>,
    /// The levels of each pattern by its letters: one more than the letters, the first before
    /// the first letter.
    table: HashMap<Vec<char>, Vec<u8>>,
}

impl Reference {
    pub fn new(input: &Patterns) -> Self {
        let mut table: HashMap<Vec<char>, Vec<u8>> = HashMap::new();
        for pattern in &input.patterns {
            let mut letters = Vec::new();
            let mut levels = vec![0u8];
            for c in pattern.to_lowercase().chars() {
                match c.to_digit(10) {
                    Some(level) => *levels.last_mut().unwrap_or(&mut 0) = level as u8,
                    None => {
                        letters.push(c);
                        levels.push(0);
                    }
                }
            }
            table.insert(letters, levels);
        }
        Self {
            min_letters: (usize::from(input.min_letters.0), usize::from(input.min_letters.1)),
            exceptions: exceptions(&input.exceptions).unwrap_or_default(),
            table,
        }
    }

    /// The break points of `word`, taken in lower case: those of its exception if there is
    /// one, else the odd levels of all patterns that match a part of the word with dots at its
    /// ends; the minimum letters before and after a break apply to both. Each break point is the
    /// number of letters before it.
    pub fn breaks(&self, word: &str) -> Vec<usize> {
        let lower: Vec<char> = word.to_lowercase().chars().collect();
        let n = lower.len();
        let (left, right) = self.min_letters;
        let allowed = move |at: &usize| *at >= left && n.saturating_sub(*at) >= right;
        let key: String = lower.iter().collect();
        if let Some(breaks) = self.exceptions.get(&key) {
            return breaks.iter().map(|at| usize::from(*at)).filter(allowed).collect();
        }
        let dotted: Vec<char> = std::iter::once('.').chain(lower.iter().copied()).chain(std::iter::once('.')).collect();
        // levels[i]: between dotted[i - 1] and dotted[i].
        let mut levels = vec![0u8; dotted.len() + 1];
        for start in 0..dotted.len() {
            for end in start + 1..=dotted.len() {
                if let Some(pattern) = self.table.get(&dotted[start..end]) {
                    for (offset, level) in pattern.iter().enumerate() {
                        let at = &mut levels[start + offset];
                        *at = (*at).max(*level);
                    }
                }
            }
        }
        // A break before the letter `at` (0-based) is between dotted[at] and dotted[at + 1].
        (1..n).filter(allowed).filter(|at| levels[at + 1] % 2 == 1).collect()
    }
}

/// Builds the trie of the patterns (after `hypher`'s `TrieBuilder`).
struct TrieBuilder {
    root: usize,
    nodes: Vec<Node>,
    levels: Vec<(usize, u8)>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
struct Node {
    trans: Vec<u8>,
    targets: Vec<usize>,
    levels: Option<(usize, usize)>,
}

/// The levels of a state are at most this far apart in bytes, and the area of the levels ends
/// before this offset: the limits of the serialized form.
const MAX_LEVEL_DISTANCE: usize = 24;
const MAX_LEVEL_OFFSET: usize = 4096;
const MAX_LEVELS: usize = 15;

impl TrieBuilder {
    fn new() -> Self {
        Self { root: 0, nodes: vec![Node::default()], levels: Vec::new() }
    }

    /// Inserts a pattern like `.a1bc2d`.
    fn insert(&mut self, pattern: &str) -> Result<(), String> {
        let mut state = 0;
        let mut distance = 0;
        let mut levels = Vec::new();
        for byte in pattern.bytes() {
            if byte.is_ascii_digit() {
                if distance > MAX_LEVEL_DISTANCE {
                    return Err(format!("the pattern {pattern} has levels too far apart"));
                }
                levels.push((distance, byte - b'0'));
                distance = 0;
            } else {
                let len = self.nodes.len();
                let node = &mut self.nodes[state];
                if let Some(index) = node.trans.iter().position(|known| *known == byte) {
                    state = node.targets[index];
                } else {
                    node.trans.push(byte);
                    node.targets.push(len);
                    state = len;
                    self.nodes.push(Node::default());
                }
                distance += 1;
            }
        }
        if levels.len() > MAX_LEVELS {
            return Err(format!("the pattern {pattern} has too many levels"));
        }
        // The levels are shared with an equal run of those already there, or go on from the end
        // of the area where it ends with their start.
        let len = self.levels.len();
        let offset = (0..=len)
            .find(|offset| {
                let tail = &self.levels[*offset..];
                tail.starts_with(&levels) || levels.starts_with(tail)
            })
            .unwrap_or(len);
        if offset + levels.len() > len {
            self.levels.extend_from_slice(&levels[len - offset..]);
        }
        self.nodes[state].levels = Some((offset, levels.len()));
        Ok(())
    }

    /// Merges equal subtrees.
    fn compress(&mut self) {
        let mut map = HashMap::new();
        let mut merged = Vec::new();
        self.root = self.compress_node(0, &mut map, &mut merged);
        self.nodes = merged;
    }

    fn compress_node(&self, node: usize, map: &mut HashMap<Node, usize>, merged: &mut Vec<Node>) -> usize {
        let mut node = self.nodes[node].clone();
        for target in node.targets.iter_mut() {
            *target = self.compress_node(*target, map, merged);
        }
        *map.entry(node.clone()).or_insert_with(|| {
            merged.push(node);
            merged.len() - 1
        })
    }

    /// The serialized automaton of `assets/*.trie`: a little-endian root offset counted from
    /// after it, the levels, then the states.
    fn encode(&self) -> Result<Vec<u8>, String> {
        let start = 4 + self.levels.len();
        if start > MAX_LEVEL_OFFSET {
            return Err("the levels of the patterns are too many for the format".to_string());
        }
        let size = |node: &Node, stride: usize| {
            1 + usize::from(node.trans.len() >= 31)
                + 2 * usize::from(node.levels.is_some())
                + (1 + stride) * node.trans.len()
        };
        // Addresses with the widest targets first: the targets only get closer once the strides
        // are known.
        let mut estimates = Vec::with_capacity(self.nodes.len());
        let mut addr = start;
        for node in &self.nodes {
            estimates.push(addr);
            addr += size(node, 3);
        }
        let mut addrs = Vec::with_capacity(self.nodes.len());
        let mut strides = Vec::with_capacity(self.nodes.len());
        let mut addr = start;
        for (index, node) in self.nodes.iter().enumerate() {
            let mut stride = 1;
            for target in &node.targets {
                stride = stride.max(bytes_for(estimates[*target] as isize - estimates[index] as isize)?);
            }
            addrs.push(addr);
            strides.push(stride);
            addr += size(node, stride);
        }

        let mut data = Vec::with_capacity(addr);
        // Counted from after the root offset, as the reader of this crate takes it.
        data.extend_from_slice(&to_u32(addrs[self.root] - 4)?.to_le_bytes());
        for &(distance, level) in &self.levels {
            data.push(distance as u8 * 10 + level);
        }
        for ((node, &addr), &stride) in self.nodes.iter().zip(&addrs).zip(&strides) {
            if node.trans.len() > 255 {
                return Err("a state has too many transitions".to_string());
            }
            let header =
                (u8::from(node.levels.is_some()) << 7) | ((stride as u8) << 5) | node.trans.len().min(31) as u8;
            data.push(header);
            if node.trans.len() >= 31 {
                data.push(node.trans.len() as u8);
            }
            if let Some((offset, len)) = node.levels {
                let offset = 4 + offset;
                data.push((offset >> 4) as u8);
                data.push((((offset & 15) << 4) | len) as u8);
            }
            data.extend_from_slice(&node.trans);
            for target in &node.targets {
                let delta = addrs[*target] as isize - addr as isize;
                match stride {
                    1 => data.push(delta as i8 as u8),
                    2 => data.extend_from_slice(&(delta as i16).to_be_bytes()),
                    _ => {
                        let biased = (delta + (1 << 23)) as usize;
                        data.extend_from_slice(&[(biased >> 16) as u8, (biased >> 8) as u8, biased as u8]);
                    }
                }
            }
        }
        debug_assert_eq!(data.len(), addr);
        Ok(data)
    }
}

/// The bytes a signed distance takes: 1, 2 or 3.
fn bytes_for(distance: isize) -> Result<usize, String> {
    if i8::try_from(distance).is_ok() {
        Ok(1)
    } else if i16::try_from(distance).is_ok() {
        Ok(2)
    } else if (-(1 << 23)..(1 << 23)).contains(&distance) {
        Ok(3)
    } else {
        Err("the patterns are too large for the format".to_string())
    }
}
