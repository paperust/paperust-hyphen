//! Hyphenation.
//!
//! A word can break at explicit hyphens and at the points found by Liang patterns of the book's
//! language. Port of `lib/Hyphenation` of the C++ firmware; the pattern tries come from the
//! `hypher` project and were exported once from the C++ sources (`assets/*.trie`, frozen).
//! `tests/breaks.rs` compares the results with frozen break points of the C++ library.
//!
//! Languages that are not built in can come from pattern files ([`PatternFile`], the format in
//! the module [`file`]), which a program reads from wherever it keeps them and hands over with
//! [`Hyphenator::with_patterns`].

mod chars;
pub mod file;
mod liang;

use std::sync::Arc;

use chars::{Codepoint, collect_codepoints, is_alphabetic, is_explicit_hyphen, trim_punctuation_and_footnote};
pub use file::{PatternError, PatternFile};
use liang::Patterns;

/// Default minimum number of letters before and after a break.
const DEFAULT_MIN_PREFIX: usize = 2;
const DEFAULT_MIN_SUFFIX: usize = 2;

/// A point where a word may be broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Break {
    /// Byte offset of the first byte after the break.
    pub byte_offset: usize,
    /// True if a hyphen must be drawn at the end of the line; false if the word already has one.
    pub inserts_hyphen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    Latin,
    Cyrillic,
}

/// Patterns and rules of one language.
struct Language {
    tag: &'static str,
    trie: &'static [u8],
    script: Script,
    min_prefix: usize,
    min_suffix: usize,
}

macro_rules! trie {
    ($lang:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/", $lang, ".trie")).as_slice()
    };
}

const fn language(tag: &'static str, trie: &'static [u8], script: Script) -> Language {
    Language { tag, trie, script, min_prefix: DEFAULT_MIN_PREFIX, min_suffix: DEFAULT_MIN_SUFFIX }
}

static LANGUAGES: [Language; 7] = [
    Language { min_prefix: 3, min_suffix: 3, ..language("en", trie!("en"), Script::Latin) },
    language("fr", trie!("fr"), Script::Latin),
    language("de", trie!("de"), Script::Latin),
    language("ru", trie!("ru"), Script::Cyrillic),
    language("es", trie!("es"), Script::Latin),
    language("it", trie!("it"), Script::Latin),
    language("uk", trie!("uk"), Script::Cyrillic),
];

/// Three-letter ISO 639-2 codes and their two-letter equivalents: those of the built-in
/// languages, then those of the languages that hyph-utf8 has patterns for under a two-letter
/// tag.
const ISO_639: [(&str, &str); 50] = [
    ("eng", "en"),
    ("fra", "fr"),
    ("fre", "fr"),
    ("deu", "de"),
    ("ger", "de"),
    ("rus", "ru"),
    ("spa", "es"),
    ("ita", "it"),
    ("ukr", "uk"),
    ("afr", "af"),
    ("bel", "be"),
    ("bul", "bg"),
    ("cat", "ca"),
    ("ces", "cs"),
    ("cze", "cs"),
    ("cym", "cy"),
    ("wel", "cy"),
    ("dan", "da"),
    ("ell", "el"),
    ("gre", "el"),
    ("est", "et"),
    ("eus", "eu"),
    ("baq", "eu"),
    ("fin", "fi"),
    ("gle", "ga"),
    ("glg", "gl"),
    ("hrv", "hr"),
    ("hun", "hu"),
    ("hye", "hy"),
    ("arm", "hy"),
    ("isl", "is"),
    ("ice", "is"),
    ("lat", "la"),
    ("lit", "lt"),
    ("lav", "lv"),
    ("nld", "nl"),
    ("dut", "nl"),
    ("nob", "nb"),
    ("nno", "nn"),
    ("nor", "no"),
    ("pol", "pl"),
    ("por", "pt"),
    ("ron", "ro"),
    ("rum", "ro"),
    ("slk", "sk"),
    ("slo", "sk"),
    ("slv", "sl"),
    ("srp", "sr"),
    ("swe", "sv"),
    ("tur", "tr"),
];

/// Whether `tag` is a language as pattern files name it: 2 to 8 ASCII lower-case letters, the
/// rule of the header of a pattern file. Such a tag is safe as a file name and as a word of a
/// line of text (no separator, dot, space or line break).
pub fn is_valid_tag(tag: &str) -> bool {
    (2..=file::MAX_TAG_LEN).contains(&tag.len()) && tag.bytes().all(|byte| byte.is_ascii_lowercase())
}

/// The language a tag names, as pattern files are named: its primary subtag in lower case,
/// a three-letter ISO 639-2 code of a language with a two-letter one as that (`pt-BR` and `por`
/// are `pt`, `DE_at` is `de`). Empty unless the primary subtag is 2 to 8 ASCII letters
/// ([`is_valid_tag`]), so that a result that is not empty is safe as a file name: `../x`,
/// `a b`, `pl=x` and `pl\nfoo` give nothing.
pub fn normalize_language(tag: &str) -> String {
    let primary: String = tag.chars().take_while(|c| *c != '-' && *c != '_').map(|c| c.to_ascii_lowercase()).collect();
    if !is_valid_tag(&primary) {
        return String::new();
    }
    ISO_639.iter().find(|(long, _)| *long == primary).map_or(primary, |(_, short)| (*short).to_string())
}

/// The tags whose pattern files can hyphenate the language `language` ([`normalize_language`]),
/// in the order to try them: the language itself, then for Norwegian the other written forms
/// (Bokmål `nb`, Nynorsk `nn` and `no`, whose patterns are the same in hyph-utf8). None for a
/// language that is not a valid tag ([`is_valid_tag`]): every tag given is safe as a file name.
pub fn pattern_tags(language: &str) -> impl Iterator<Item = &str> {
    let others: &[&'static str] = match language {
        "nb" => &["no", "nn"],
        "nn" => &["no", "nb"],
        "no" => &["nb", "nn"],
        _ => &[],
    };
    is_valid_tag(language).then_some(language).into_iter().chain(others.iter().copied())
}

/// Whether the patterns of `language` ([`normalize_language`]) are built in, so that no
/// pattern file is needed for it.
pub fn is_built_in(language: &str) -> bool {
    LANGUAGES.iter().any(|built_in| built_in.tag == language)
}

impl Language {
    fn is_letter(&self, cp: u32) -> bool {
        match self.script {
            Script::Latin => chars::is_latin_letter(cp),
            Script::Cyrillic => chars::is_cyrillic_letter(cp),
        }
    }

    fn to_lower(&self, cp: u32) -> u32 {
        match self.script {
            Script::Latin => chars::to_lower_latin(cp),
            Script::Cyrillic => chars::to_lower_cyrillic(cp),
        }
    }

    /// Indexes of the code points before which the patterns allow a break.
    fn break_indexes(&self, cps: &[Codepoint]) -> Vec<usize> {
        let Some(patterns) = Patterns::new(self.trie) else { return Vec::new() };
        liang::break_indexes(
            cps,
            &patterns,
            |cp| self.is_letter(cp),
            |cp| self.to_lower(cp),
            self.min_prefix,
            self.min_suffix,
        )
    }
}

/// Where the patterns of a [`Hyphenator`] come from.
#[derive(Clone, Default)]
enum Source {
    #[default]
    None,
    BuiltIn(&'static Language),
    File(Arc<PatternFile>),
}

impl Source {
    /// Letters kept before and after a break.
    fn min_letters(&self) -> (usize, usize) {
        match self {
            Source::None => (DEFAULT_MIN_PREFIX, DEFAULT_MIN_SUFFIX),
            Source::BuiltIn(language) => (language.min_prefix, language.min_suffix),
            Source::File(file) => file.min_letters(),
        }
    }

    fn break_indexes(&self, cps: &[Codepoint]) -> Vec<usize> {
        match self {
            Source::None => Vec::new(),
            Source::BuiltIn(language) => language.break_indexes(cps),
            Source::File(file) => file.break_indexes(cps),
        }
    }

    /// Whether the word is one of the exceptions of a pattern file.
    fn is_exception(&self, cps: &[Codepoint]) -> bool {
        matches!(self, Source::File(file) if file.is_exception(cps))
    }

    /// A letter that an explicit hyphen can stand after or before: of the Latin and Cyrillic
    /// letters, or of the letters of a pattern file.
    fn is_alphabetic(&self, cp: u32) -> bool {
        is_alphabetic(cp) || matches!(self, Source::File(file) if file.is_letter(cp))
    }
}

/// Finds break points of words in one language, or with explicit hyphens only when the language
/// is unknown.
#[derive(Clone, Default)]
pub struct Hyphenator {
    source: Source,
}

impl Hyphenator {
    /// A hyphenator without language patterns.
    pub const fn new() -> Self {
        Self { source: Source::None }
    }

    /// Selects patterns by a language tag such as `en`, `en-US`, `rus` or `DE_at`. An unknown or
    /// empty tag, or one of a language that is not built in, selects no patterns.
    pub fn for_language(tag: &str) -> Self {
        let primary = normalize_language(tag);
        match LANGUAGES.iter().find(|language| language.tag == primary) {
            Some(language) => Self { source: Source::BuiltIn(language) },
            None => Self::new(),
        }
    }

    /// The patterns of a pattern file.
    pub fn with_patterns(patterns: Arc<PatternFile>) -> Self {
        Self { source: Source::File(patterns) }
    }

    /// The tag of the selected language: two letters for a built-in one, the tag of the pattern
    /// file for one from a file.
    pub fn language(&self) -> Option<&str> {
        match &self.source {
            Source::None => None,
            Source::BuiltIn(language) => Some(language.tag),
            Source::File(file) => Some(file.tag()),
        }
    }

    /// Whether the patterns come from a pattern file.
    pub fn is_from_file(&self) -> bool {
        matches!(self.source, Source::File(_))
    }

    /// Break points of a word in ascending order.
    ///
    /// With `include_fallback`, a word without any break point may be broken between any two
    /// code points that respect the minimum prefix and suffix; the layout uses this for words
    /// wider than the line.
    pub fn break_offsets(&self, word: &[u8], include_fallback: bool) -> Vec<Break> {
        if word.is_empty() {
            return Vec::new();
        }
        let mut cps = collect_codepoints(word);
        trim_punctuation_and_footnote(&mut cps);
        let offset_at = |index: usize| cps.get(index).or(cps.last()).map_or(0, |cp| cp.byte_offset);

        // A hyphen between two letters is a break point; a soft hyphen needs a visible one.
        let mut breaks: Vec<Break> = (1..cps.len().saturating_sub(1))
            .filter(|&i| {
                is_explicit_hyphen(cps[i].value)
                    && self.source.is_alphabetic(cps[i - 1].value)
                    && self.source.is_alphabetic(cps[i + 1].value)
            })
            .map(|i| Break { byte_offset: cps[i + 1].byte_offset, inserts_hyphen: cps[i].value == chars::SOFT_HYPHEN })
            .collect();

        if !breaks.is_empty() {
            if matches!(self.source, Source::None) {
                return breaks;
            }
            // Patterns also apply to the segments between the explicit hyphens.
            let mut segment_start = 0;
            for i in 0..=cps.len() {
                if i == cps.len() || is_explicit_hyphen(cps[i].value) {
                    for index in self.source.break_indexes(&cps[segment_start..i]) {
                        breaks.push(Break { byte_offset: offset_at(segment_start + index), inserts_hyphen: true });
                    }
                    segment_start = i + 1;
                }
            }
            // Stable sort and dedup keep the explicit break when both kinds meet at one offset.
            breaks.sort_by_key(|info| info.byte_offset);
            breaks.dedup_by_key(|info| info.byte_offset);
            return breaks;
        }

        let mut indexes = self.source.break_indexes(&cps);
        // A word of the exceptions of a pattern file breaks only where they say, never by the
        // fallback: an exception without breaks is a word never to break, as in TeX.
        if include_fallback && indexes.is_empty() && !self.source.is_exception(&cps) {
            let (min_prefix, min_suffix) = self.source.min_letters();
            indexes = (min_prefix..).take_while(|index| index + min_suffix <= cps.len()).collect();
        }
        indexes.into_iter().map(|index| Break { byte_offset: offset_at(index), inserts_hyphen: true }).collect()
    }
}
