//! Pattern files: the patterns of a language that is not built in, read from a file.
//!
//! A pattern file (`.hyph`) holds what the built-in languages keep in code and in
//! `assets/*.trie`: the language tag, the minimum number of letters before and after a break,
//! the letters of the language with their lower case, the Liang patterns as the same automaton
//! as the built-in tries, and a list of exceptions, words with their break points given whole.
//! All integers are little-endian.
//!
//! | Offset | Size | Field |
//! |---|---|---|
//! | 0 | 4 | magic `PHYP` |
//! | 4 | 1 | version, 1 |
//! | 5 | 1 | letters kept before a break (1 to 15) |
//! | 6 | 1 | letters kept after a break (1 to 15) |
//! | 7 | 1 | flags, 0 |
//! | 8 | 8 | language tag: 2 to 8 ASCII lower-case letters, padded with zero bytes |
//! | 16 | 4 | length of the file |
//! | 20 | 4 | 32-bit FNV-1a of the bytes after the header ([`checksum`]) |
//! | 24 | 8 | offset and length of the letters |
//! | 32 | 8 | offset and length of the automaton |
//! | 40 | 8 | offset and length of the exceptions |
//! | 48 | 4 | number of exceptions |
//! | 52 | 4 | reserved, 0 |
//!
//! - Letters: 8 bytes each, a code point and its lower case (`u32` each), in ascending order of
//!   the code point, each once. A word with a character not in the list gets no pattern breaks.
//! - Automaton: the format of `assets/*.trie` (a `u32` root offset, then the states; see
//!   `liang.rs`), over the UTF-8 bytes of the lower-case letters.
//! - Exceptions: a `u32` offset for each, from the start of the section, then the entries: the
//!   length of the word in bytes (`u8`), the word in lower case as UTF-8, the number of break
//!   points (`u8`) and each as the number of letters before it (`u8`, ascending). Words in
//!   ascending byte order, each once. An exception replaces the patterns for its word; the
//!   minimum letters before and after a break apply to it too.
//!
//! [`PatternFile::parse`] checks everything before the file is used: the header, the length, the
//! checksum, every section within the file, the order of the letters and of the exceptions. The
//! automaton is read in place as the built-in tries are, every read bounds-checked.

use std::io::{self, Read};

use crate::chars::Codepoint;
use crate::liang;

/// The first bytes of a pattern file.
pub const MAGIC: [u8; 4] = *b"PHYP";
/// The version of the format this crate reads and writes.
pub const VERSION: u8 = 1;
/// The size of the header.
pub const HEADER_LEN: usize = 56;
/// The longest language tag.
pub const MAX_TAG_LEN: usize = 8;
/// The largest number of letters kept before or after a break.
pub const MAX_MIN_LETTERS: u8 = 15;

/// What is wrong with a pattern file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternError {
    /// Shorter than its header or than its header says.
    Truncated,
    /// Longer than its header says, or than the caller allows.
    TooLarge,
    /// Not a pattern file.
    BadMagic,
    /// A version of the format this crate does not read.
    UnsupportedVersion(u8),
    /// The bytes after the header do not match the checksum.
    Checksum,
    /// A field or a section is out of its bounds or out of order.
    Malformed(&'static str),
    /// The memory for the file could not be reserved.
    OutOfMemory,
    /// The file could not be read.
    Io(io::ErrorKind),
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PatternError::Truncated => f.write_str("the file is truncated"),
            PatternError::TooLarge => f.write_str("the file is too large"),
            PatternError::BadMagic => f.write_str("not a pattern file"),
            PatternError::UnsupportedVersion(version) => write!(f, "pattern file version {version} is not supported"),
            PatternError::Checksum => f.write_str("the checksum does not match"),
            PatternError::Malformed(what) => write!(f, "malformed pattern file: {what}"),
            PatternError::OutOfMemory => f.write_str("no memory for the patterns"),
            PatternError::Io(kind) => write!(f, "cannot read the file: {kind}"),
        }
    }
}

impl std::error::Error for PatternError {}

/// The 32-bit FNV-1a hash of `bytes`: the checksum of a pattern file.
pub fn checksum(bytes: &[u8]) -> u32 {
    let mut checksum = Checksum::new();
    checksum.update(bytes);
    checksum.value()
}

/// The checksum of a pattern file ([`checksum`]) over bytes that come in pieces, as from a file
/// read through a small buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checksum(u32);

impl Checksum {
    pub const fn new() -> Self {
        Self(0x811c_9dc5)
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |hash, byte| (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193));
    }

    pub const fn value(self) -> u32 {
        self.0
    }
}

impl Default for Checksum {
    fn default() -> Self {
        Self::new()
    }
}

/// The header of a pattern file, checked on its own: what names the file for a cache before it
/// is read whole ([`PatternFile::parse`] checks the rest).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    tag: [u8; MAX_TAG_LEN],
    /// Letters kept before and after a break.
    pub min_prefix: u8,
    pub min_suffix: u8,
    /// The length of the file.
    pub len: u32,
    /// The checksum of the bytes after the header.
    pub checksum: u32,
    letters: (u32, u32),
    trie: (u32, u32),
    exceptions: (u32, u32),
    exception_count: u32,
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    // The header is checked to be HEADER_LEN bytes before any field is read.
    let mut word = [0; 4];
    word.copy_from_slice(&bytes[at..at + 4]);
    u32::from_le_bytes(word)
}

impl Header {
    /// The header at the start of `bytes`, at least [`HEADER_LEN`] of them.
    pub fn parse(bytes: &[u8]) -> Result<Self, PatternError> {
        let header = bytes.get(..HEADER_LEN).ok_or(PatternError::Truncated)?;
        if header[..4] != MAGIC {
            return Err(PatternError::BadMagic);
        }
        if header[4] != VERSION {
            return Err(PatternError::UnsupportedVersion(header[4]));
        }
        let (min_prefix, min_suffix) = (header[5], header[6]);
        if !(1..=MAX_MIN_LETTERS).contains(&min_prefix) || !(1..=MAX_MIN_LETTERS).contains(&min_suffix) {
            return Err(PatternError::Malformed("minimum letters"));
        }
        if header[7] != 0 || u32_at(header, 52) != 0 {
            return Err(PatternError::Malformed("reserved fields"));
        }
        let mut tag = [0; MAX_TAG_LEN];
        tag.copy_from_slice(&header[8..16]);
        let len = tag.iter().position(|byte| *byte == 0).unwrap_or(MAX_TAG_LEN);
        let name = std::str::from_utf8(&tag[..len]).unwrap_or("");
        if !crate::is_valid_tag(name) || tag[len..].iter().any(|byte| *byte != 0) {
            return Err(PatternError::Malformed("language tag"));
        }
        let pair = |at: usize| (u32_at(header, at), u32_at(header, at + 4));
        Ok(Self {
            tag,
            min_prefix,
            min_suffix,
            len: u32_at(header, 16),
            checksum: u32_at(header, 20),
            letters: pair(24),
            trie: pair(32),
            exceptions: pair(40),
            exception_count: u32_at(header, 48),
        })
    }

    /// The language tag, such as `pl`.
    pub fn tag(&self) -> &str {
        let len = self.tag.iter().position(|byte| *byte == 0).unwrap_or(MAX_TAG_LEN);
        // Checked to be ASCII letters by `parse`.
        std::str::from_utf8(&self.tag[..len]).unwrap_or("")
    }
}

/// The patterns of one language read from a pattern file, kept as the file is.
#[derive(Debug)]
pub struct PatternFile {
    header: Header,
    data: Box<[u8]>,
}

/// A section of the file as a range of its bytes, checked to be within it.
fn section(data: &[u8], (offset, len): (u32, u32), what: &'static str) -> Result<std::ops::Range<usize>, PatternError> {
    let start = usize::try_from(offset).map_err(|_| PatternError::Malformed(what))?;
    let end = start.checked_add(usize::try_from(len).map_err(|_| PatternError::Malformed(what))?);
    match end {
        Some(end) if start >= HEADER_LEN && end <= data.len() => Ok(start..end),
        _ => Err(PatternError::Malformed(what)),
    }
}

impl PatternFile {
    /// Checks the bytes of a pattern file and keeps them.
    pub fn parse(data: impl Into<Box<[u8]>>) -> Result<Self, PatternError> {
        let data = data.into();
        let header = Header::parse(&data)?;
        match usize::try_from(header.len).map(|len| len.cmp(&data.len())) {
            Ok(std::cmp::Ordering::Equal) => {}
            Ok(std::cmp::Ordering::Greater) | Err(_) => return Err(PatternError::Truncated),
            Ok(std::cmp::Ordering::Less) => return Err(PatternError::TooLarge),
        }
        if checksum(&data[HEADER_LEN..]) != header.checksum {
            return Err(PatternError::Checksum);
        }
        let file = Self { header, data };
        file.check_letters()?;
        file.check_trie()?;
        file.check_exceptions()?;
        Ok(file)
    }

    /// Reads a pattern file of `len` bytes from `reader`, at most `max_len` of them: the memory
    /// is reserved first, so that a file too large for the heap fails rather than aborts.
    pub fn read(reader: &mut dyn Read, len: u64, max_len: usize) -> Result<Self, PatternError> {
        let len = usize::try_from(len).ok().filter(|len| *len <= max_len).ok_or(PatternError::TooLarge)?;
        if len < HEADER_LEN {
            return Err(PatternError::Truncated);
        }
        let mut data = Vec::new();
        data.try_reserve_exact(len).map_err(|_| PatternError::OutOfMemory)?;
        reader.take(len as u64).read_to_end(&mut data).map_err(|error| PatternError::Io(error.kind()))?;
        if data.len() < len {
            return Err(PatternError::Truncated);
        }
        Self::parse(data)
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The language tag, such as `pl`.
    pub fn tag(&self) -> &str {
        self.header.tag()
    }

    /// The bytes of the file.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    fn bytes(&self, range: (u32, u32)) -> &[u8] {
        // Every section is checked to be within the file by `parse`.
        section(&self.data, range, "").map_or(&[], |range| &self.data[range])
    }

    fn letters(&self) -> &[u8] {
        self.bytes(self.header.letters)
    }

    fn trie(&self) -> &[u8] {
        self.bytes(self.header.trie)
    }

    fn exceptions(&self) -> &[u8] {
        self.bytes(self.header.exceptions)
    }

    fn check_letters(&self) -> Result<(), PatternError> {
        let letters = &self.data[section(&self.data, self.header.letters, "letters")?];
        if !letters.len().is_multiple_of(8) {
            return Err(PatternError::Malformed("letters"));
        }
        let mut last = None;
        for entry in letters.as_chunks::<8>().0 {
            let (cp, lower) = (u32_at(entry, 0), u32_at(entry, 4));
            if char::from_u32(cp).is_none() || char::from_u32(lower).is_none() || last.is_some_and(|last| last >= cp) {
                return Err(PatternError::Malformed("letters"));
            }
            last = Some(cp);
        }
        Ok(())
    }

    fn check_trie(&self) -> Result<(), PatternError> {
        let trie = &self.data[section(&self.data, self.header.trie, "patterns")?];
        let root = trie.get(..4).map(|root| u32_at(root, 0)).ok_or(PatternError::Malformed("patterns"))?;
        if (root as usize).saturating_add(4) >= trie.len() {
            return Err(PatternError::Malformed("patterns"));
        }
        Ok(())
    }

    fn check_exceptions(&self) -> Result<(), PatternError> {
        let exceptions = &self.data[section(&self.data, self.header.exceptions, "exceptions")?];
        let count = self.header.exception_count as usize;
        if count.checked_mul(4).is_none_or(|index| index > exceptions.len()) {
            return Err(PatternError::Malformed("exceptions"));
        }
        let mut last: Option<&[u8]> = None;
        for index in 0..count {
            let (word, breaks) = exception(exceptions, index).ok_or(PatternError::Malformed("exceptions"))?;
            let letters = std::str::from_utf8(word).map_err(|_| PatternError::Malformed("exceptions"))?.chars().count();
            let ascending = breaks.windows(2).all(|pair| pair[0] < pair[1]);
            let within = breaks.iter().all(|at| (1..letters).contains(&usize::from(*at)));
            if word.is_empty() || !ascending || !within || last.is_some_and(|last| last >= word) {
                return Err(PatternError::Malformed("exceptions"));
            }
            last = Some(word);
        }
        Ok(())
    }

    /// The lower case of a letter of the language, `None` for any other character.
    fn lower(&self, cp: u32) -> Option<u32> {
        let letters = self.letters();
        let (mut low, mut high) = (0, letters.len() / 8);
        while low < high {
            let middle = (low + high) / 2;
            let entry = letters.get(middle * 8..middle * 8 + 8)?;
            match u32_at(entry, 0).cmp(&cp) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
                std::cmp::Ordering::Equal => return Some(u32_at(entry, 4)),
            }
        }
        None
    }

    /// Whether `cp` is a letter of the language.
    pub(crate) fn is_letter(&self, cp: u32) -> bool {
        self.lower(cp).is_some()
    }

    /// The break points of the exception for the word `key` (in lower case), if it is one.
    fn exception(&self, key: &[u8]) -> Option<&[u8]> {
        let exceptions = self.exceptions();
        let (mut low, mut high) = (0, self.header.exception_count as usize);
        while low < high {
            let middle = (low + high) / 2;
            let (word, breaks) = exception(exceptions, middle)?;
            match word.cmp(key) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
                std::cmp::Ordering::Equal => return Some(breaks),
            }
        }
        None
    }

    pub(crate) fn min_letters(&self) -> (usize, usize) {
        (usize::from(self.header.min_prefix), usize::from(self.header.min_suffix))
    }

    /// Indexes of the code points before which a break is allowed: those of the exception for
    /// the word if there is one, else those of the patterns.
    /// The word in lower case as the exceptions keep it, `None` if a character is no letter of
    /// the file.
    fn key(&self, cps: &[Codepoint]) -> Option<Vec<u8>> {
        let mut key = Vec::with_capacity(cps.len());
        for cp in cps {
            let lower = self.lower(cp.value).and_then(char::from_u32)?;
            key.extend_from_slice(lower.encode_utf8(&mut [0; 4]).as_bytes());
        }
        Some(key)
    }

    /// Whether the word is one of the exceptions.
    pub(crate) fn is_exception(&self, cps: &[Codepoint]) -> bool {
        self.key(cps).is_some_and(|key| self.exception(&key).is_some())
    }

    /// Exposes the bytes of the file as read, header included.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    pub(crate) fn break_indexes(&self, cps: &[Codepoint]) -> Vec<usize> {
        let (min_prefix, min_suffix) = self.min_letters();
        let Some(key) = self.key(cps) else { return Vec::new() };
        if let Some(breaks) = self.exception(&key) {
            return breaks
                .iter()
                .map(|at| usize::from(*at))
                .filter(|index| *index >= min_prefix && cps.len().saturating_sub(*index) >= min_suffix)
                .collect();
        }
        let Some(patterns) = liang::Patterns::new(self.trie()) else { return Vec::new() };
        liang::break_indexes(
            cps,
            &patterns,
            |cp| self.is_letter(cp),
            |cp| self.lower(cp).unwrap_or(cp),
            min_prefix,
            min_suffix,
        )
    }
}

/// The word and the break points of the exception `index` of the section `exceptions`.
fn exception(exceptions: &[u8], index: usize) -> Option<(&[u8], &[u8])> {
    let at = exceptions.get(index * 4..index * 4 + 4).map(|offset| u32_at(offset, 0))? as usize;
    let len = usize::from(*exceptions.get(at)?);
    let word = exceptions.get(at + 1..at + 1 + len)?;
    let count = usize::from(*exceptions.get(at + 1 + len)?);
    let breaks = exceptions.get(at + 2 + len..at + 2 + len + count)?;
    Some((word, breaks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Hyphenator;

    /// A pattern file without patterns (an automaton of a root without transitions), with the
    /// letters `a` to `z` and `ł`, and `exceptions` (word, break points) in order.
    fn file(exceptions: &[(&str, &[u8])]) -> Vec<u8> {
        let mut letters = Vec::new();
        let mut pairs: Vec<(u32, u32)> = ('a'..='z').map(|c| (c as u32, c as u32)).collect();
        pairs.extend(('A'..='Z').map(|c| (c as u32, c.to_ascii_lowercase() as u32)));
        pairs.extend([(0x141, 0x142), (0x142, 0x142)]);
        pairs.sort_unstable();
        for (cp, lower) in pairs {
            letters.extend_from_slice(&cp.to_le_bytes());
            letters.extend_from_slice(&lower.to_le_bytes());
        }
        let trie = [0, 0, 0, 0, 0];
        let (mut index, mut entries) = (Vec::new(), Vec::new());
        for (word, breaks) in exceptions {
            index.extend_from_slice(&((exceptions.len() * 4 + entries.len()) as u32).to_le_bytes());
            entries.push(word.len() as u8);
            entries.extend_from_slice(word.as_bytes());
            entries.push(breaks.len() as u8);
            entries.extend_from_slice(breaks);
        }
        let exceptions_bytes = [index, entries].concat();
        let (letters_at, trie_at) = (HEADER_LEN, HEADER_LEN + letters.len());
        let exceptions_at = trie_at + trie.len();
        let len = exceptions_at + exceptions_bytes.len();
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&[VERSION, 2, 2, 0]);
        out.extend_from_slice(b"pl\0\0\0\0\0\0");
        out.extend_from_slice(&(len as u32).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        for (at, size) in [(letters_at, letters.len()), (trie_at, trie.len()), (exceptions_at, exceptions_bytes.len())]
        {
            out.extend_from_slice(&(at as u32).to_le_bytes());
            out.extend_from_slice(&(size as u32).to_le_bytes());
        }
        out.extend_from_slice(&(exceptions.len() as u32).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&letters);
        out.extend_from_slice(&trie);
        out.extend_from_slice(&exceptions_bytes);
        seal(&mut out);
        out
    }

    /// Sets the checksum of a file after a change.
    fn seal(bytes: &mut [u8]) {
        let sum = checksum(&bytes[HEADER_LEN..]);
        bytes[20..24].copy_from_slice(&sum.to_le_bytes());
    }

    fn breaks(file: &PatternFile, word: &str) -> Vec<usize> {
        let hyphenator = Hyphenator::with_patterns(std::sync::Arc::new(PatternFile::parse(file.data.clone()).unwrap()));
        hyphenator.break_offsets(word.as_bytes(), false).iter().map(|info| info.byte_offset).collect()
    }

    #[test]
    fn reads_the_header() {
        let file = PatternFile::parse(file(&[])).unwrap();
        assert_eq!(file.tag(), "pl");
        assert_eq!(file.min_letters(), (2, 2));
        assert_eq!(file.header().len as usize, file.len());
        assert!(file.is_letter(u32::from('Ł')) && !file.is_letter(u32::from('ü')));
    }

    #[test]
    fn exceptions_replace_the_patterns_within_the_minimum_letters() {
        let file = PatternFile::parse(file(&[("gdzie", &[1, 3]), ("nigdy", &[2]), ("pół", &[1, 2])])).unwrap();
        // `g-dz-ie`: the break after one letter is within the two kept.
        assert_eq!(breaks(&file, "gdzie"), [3]);
        assert_eq!(breaks(&file, "NIGDY,"), [2], "in any case, without the punctuation around it");
        assert_eq!(breaks(&file, "Pół"), Vec::<usize>::new());
        assert_eq!(breaks(&file, "nigdzie"), Vec::<usize>::new(), "no patterns, no exception");
        // Letters of the file stand around an explicit hyphen.
        let hyphenator = Hyphenator::with_patterns(std::sync::Arc::new(file));
        let explicit = hyphenator.break_offsets("ł-ł".as_bytes(), false);
        assert_eq!(explicit.iter().map(|info| info.byte_offset).collect::<Vec<_>>(), [3]);
        assert_eq!(hyphenator.language(), Some("pl"));
        assert!(hyphenator.is_from_file());
    }

    #[test]
    fn an_exception_without_breaks_is_never_broken() {
        let hyphenator = Hyphenator::with_patterns(std::sync::Arc::new(
            PatternFile::parse(file(&[("abcdefgh", &[]), ("gdzie", &[3])])).unwrap(),
        ));
        let offsets = |word: &str, fallback: bool| {
            hyphenator.break_offsets(word.as_bytes(), fallback).iter().map(|info| info.byte_offset).collect::<Vec<_>>()
        };
        assert_eq!(offsets("abcdefgh", true), Vec::<usize>::new(), "no fallback for a word never to break");
        assert_eq!(offsets("ABCDEFGH.", true), Vec::<usize>::new());
        assert_eq!(offsets("gdzie", true), [3], "the breaks of an exception, no others");
        // A word that is no exception still gets the fallback where no pattern breaks it.
        assert_eq!(offsets("abcdefg", true), [2, 3, 4, 5]);
        assert_eq!(offsets("abcdefg", false), Vec::<usize>::new());
    }

    #[test]
    fn refuses_damaged_files() {
        let good = file(&[("nigdy", &[2])]);
        assert!(PatternFile::parse(good.clone()).is_ok());
        let parse = |bytes: Vec<u8>| PatternFile::parse(bytes).unwrap_err();
        assert_eq!(parse(good[..HEADER_LEN - 1].to_vec()), PatternError::Truncated);
        assert_eq!(parse(good[..good.len() - 1].to_vec()), PatternError::Truncated);
        assert_eq!(parse([good.as_slice(), &[0]].concat()), PatternError::TooLarge);
        let changed = |at: usize, value: u8, sealed: bool| {
            let mut bytes = good.clone();
            bytes[at] = value;
            if sealed {
                seal(&mut bytes);
            }
            PatternFile::parse(bytes).unwrap_err()
        };
        assert_eq!(changed(0, b'X', false), PatternError::BadMagic);
        assert_eq!(changed(4, 2, false), PatternError::UnsupportedVersion(2));
        assert_eq!(changed(5, 0, false), PatternError::Malformed("minimum letters"));
        assert_eq!(changed(6, 16, false), PatternError::Malformed("minimum letters"));
        assert_eq!(changed(7, 1, false), PatternError::Malformed("reserved fields"));
        assert_eq!(changed(9, b'L', false), PatternError::Malformed("language tag"));
        assert_eq!(changed(11, b'x', false), PatternError::Malformed("language tag"), "no letter after the padding");
        assert_eq!(changed(HEADER_LEN, 0xff, false), PatternError::Checksum);
        // Sections out of the file, letters out of order, exceptions out of bounds.
        assert_eq!(changed(29, 0xff, true), PatternError::Malformed("letters"));
        assert_eq!(changed(HEADER_LEN, b'b', true), PatternError::Malformed("letters"));
        assert_eq!(changed(37, 0xff, true), PatternError::Malformed("patterns"));
        assert_eq!(changed(48, 9, true), PatternError::Malformed("exceptions"));
        let exception_word = good.len() - 1 - 1 - 5;
        assert_eq!(changed(exception_word - 1, 50, true), PatternError::Malformed("exceptions"));
        assert_eq!(changed(good.len() - 1, 5, true), PatternError::Malformed("exceptions"), "a break past the word");
    }

    #[test]
    fn the_checksum_takes_its_bytes_in_pieces() {
        let bytes = file(&[("nigdy", &[2])]);
        let mut pieces = Checksum::new();
        for piece in bytes.chunks(7) {
            pieces.update(piece);
        }
        assert_eq!(pieces.value(), checksum(&bytes));
        assert_eq!(checksum(b""), 0x811c_9dc5);
        assert_eq!(checksum(b"a"), 0xe40c_292c, "FNV-1a");
    }

    #[test]
    fn reads_within_a_limit() {
        let good = file(&[]);
        let read = |max_len: usize, len: u64| PatternFile::read(&mut good.as_slice(), len, max_len);
        assert!(read(good.len(), good.len() as u64).is_ok());
        assert_eq!(read(good.len() - 1, good.len() as u64).unwrap_err(), PatternError::TooLarge);
        assert_eq!(read(usize::MAX, good.len() as u64 + 1).unwrap_err(), PatternError::Truncated);
        assert_eq!(read(usize::MAX, 3).unwrap_err(), PatternError::Truncated);
    }
}
