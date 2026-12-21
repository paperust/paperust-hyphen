//! Pattern files against Liang's algorithm run straight on the TeX patterns: for the languages
//! whose sources are in `patterns/source`, every word of a list, every exception and random
//! words of the letters of the language break where TeX breaks them. The pattern files of
//! `patterns/` are what the converter makes of those sources today.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use paperust_hyphen::{Hyphenator, PatternFile};
use paperust_hyphen_convert::{Patterns, Reference, convert, tex};

/// The languages of `patterns/source` and the word list of each, if it has one.
const LANGUAGES: [(&str, Option<&str>); 7] = [
    ("pl", Some("words-pl.txt")),
    ("nl", Some("words-nl.txt")),
    ("pt", Some("words-pt.txt")),
    ("da", None),
    ("et", None),
    ("lt", None),
    ("sl", None),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn source(tag: &str) -> Patterns {
    let source = tex::read_tex(&repository().join(format!("patterns/source/hyph-{tag}.tex"))).unwrap();
    assert_eq!(source.tag.as_deref(), Some(tag));
    Patterns {
        tag: tag.to_string(),
        min_letters: source.min_letters.unwrap(),
        patterns: source.patterns,
        exceptions: source.exceptions,
    }
}

/// The break points of `word` by the hyphenator, as the number of letters before each.
fn file_breaks(hyphenator: &Hyphenator, word: &str) -> Vec<usize> {
    hyphenator
        .break_offsets(word.as_bytes(), false)
        .iter()
        .map(|info| word[..info.byte_offset].chars().count())
        .collect()
}

/// A small deterministic generator (xorshift).
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }
}

/// Words of the letters of the patterns: random runs of the letters of random patterns, so that
/// many of them match.
fn random_words(patterns: &Patterns, count: usize, seed: u64) -> Vec<String> {
    let pieces: Vec<String> = patterns
        .patterns
        .iter()
        .map(|pattern| pattern.chars().filter(|c| c.is_alphabetic()).collect::<String>())
        .filter(|piece| !piece.is_empty())
        .collect();
    let mut random = Random(seed);
    (0..count)
        .map(|_| {
            let mut word = String::new();
            let parts = 1 + random.below(4);
            for _ in 0..parts {
                word.push_str(&pieces[random.below(pieces.len())]);
            }
            word.chars().take(30).collect()
        })
        .collect()
}

#[test]
fn pattern_files_break_as_tex_does() {
    for (tag, list) in LANGUAGES {
        let patterns = source(tag);
        let bytes = convert(&patterns).unwrap();
        let hyphenator = Hyphenator::with_patterns(Arc::new(PatternFile::parse(bytes).unwrap()));
        assert_eq!(hyphenator.language(), Some(tag));

        let mut words: Vec<String> = Vec::new();
        if let Some(list) = list {
            let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata").join(list));
            words.extend(tex::parse_list(&text.unwrap()));
        }
        words.extend(patterns.exceptions.iter().map(|word| word.replace('-', "")));
        words.extend(random_words(
            &patterns,
            3000,
            0x9e37_79b9_7f4a_7c15 ^ tag.len() as u64 ^ u64::from(tag.as_bytes()[0]),
        ));
        let reference = Reference::new(&patterns);
        let mut broken = 0;
        for word in &words {
            for shown in [word.clone(), word.to_uppercase(), capitalised(word)] {
                let expected = reference.breaks(&shown);
                assert_eq!(file_breaks(&hyphenator, &shown), expected, "{tag}: {shown}");
                broken += usize::from(!expected.is_empty());
            }
        }
        // The words exercise the patterns: most of them break.
        assert!(broken * 2 > words.len() * 3, "{tag}: {broken} of {} words break", words.len() * 3);
    }
}

fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[test]
fn some_words_break_where_a_reader_expects() {
    let cases = [
        ("pl", "przedsiębiorstwo", "przed-się-bior-stwo"),
        ("pl", "gdzieniegdzie", "gdzie-nie-gdzie"),
        ("nl", "aandachtstrekker", "aan-dachts-trek-ker"),
        ("nl", "ziekenhuis", "zie-ken-huis"),
        ("pt", "desenvolvimento", "de-sen-vol-vi-mento"),
        ("pt", "hardware", "hard-ware"),
    ];
    for (tag, word, expected) in cases {
        let hyphenator =
            Hyphenator::with_patterns(Arc::new(PatternFile::parse(convert(&source(tag)).unwrap()).unwrap()));
        let mut shown = String::new();
        let mut last = 0;
        for info in hyphenator.break_offsets(word.as_bytes(), false) {
            shown.push_str(&word[last..info.byte_offset]);
            shown.push('-');
            last = info.byte_offset;
        }
        shown.push_str(&word[last..]);
        assert_eq!(shown, expected, "{tag}");
    }
}

#[test]
fn the_minimum_letters_hold() {
    let patterns = |min_letters| Patterns {
        tag: "xx".to_string(),
        min_letters,
        patterns: vec!["1a".to_string(), "1b".to_string()],
        exceptions: vec!["ab-ab-ab".to_string()],
    };
    for (min_letters, word, expected) in [
        ((1, 1), "aaaa", vec![1, 2, 3]),
        ((2, 1), "aaaa", vec![2, 3]),
        ((1, 3), "aaaa", vec![1]),
        ((3, 3), "aaaa", vec![]),
        ((1, 1), "ababab", vec![2, 4]),
        ((3, 2), "ababab", vec![4]),
        ((5, 5), "ababab", vec![]),
    ] {
        let patterns = patterns(min_letters);
        assert_eq!(Reference::new(&patterns).breaks(word), expected, "{min_letters:?} {word}");
        let hyphenator = Hyphenator::with_patterns(Arc::new(PatternFile::parse(convert(&patterns).unwrap()).unwrap()));
        assert_eq!(file_breaks(&hyphenator, word), expected, "{min_letters:?} {word}");
    }
}

#[test]
fn the_shipped_pattern_files_are_up_to_date() {
    for (tag, _) in LANGUAGES {
        let path = repository().join(format!("patterns/{tag}.hyph"));
        let shipped = std::fs::read(&path).unwrap_or_default();
        let made = convert(&source(tag)).unwrap();
        if std::env::var_os("PAPERUST_BLESS").is_some() {
            std::fs::write(&path, &made).unwrap();
        } else {
            assert!(
                shipped == made,
                "{} is not what the converter makes (PAPERUST_BLESS=1 to write it)",
                path.display()
            );
        }
    }
}

#[test]
fn bad_input_is_refused() {
    let base =
        Patterns { tag: "pl".to_string(), min_letters: (2, 2), patterns: vec!["a1b".to_string()], exceptions: vec![] };
    assert!(convert(&Patterns { tag: "p".to_string(), ..base.clone() }).is_err());
    assert!(convert(&Patterns { tag: "pl-pl".to_string(), ..base.clone() }).is_err());
    assert!(convert(&Patterns { min_letters: (0, 2), ..base.clone() }).is_err());
    assert!(convert(&Patterns { min_letters: (2, 16), ..base.clone() }).is_err());
    let far = format!("a1{}2b", "c".repeat(30));
    assert!(convert(&Patterns { patterns: vec![far], ..base.clone() }).is_err());
    assert!(convert(&base).is_ok());
}

/// Every `hyph-*.tex` of a hyph-utf8 checkout (`HYPH_UTF8_TEX`, its `patterns/tex` folder)
/// against TeX, for the languages whose sources are not in this repository:
/// `HYPH_UTF8_TEX=… cargo test --release -p paperust-hyphen-convert -- --ignored`.
#[test]
#[ignore = "needs a hyph-utf8 checkout"]
fn every_hyph_utf8_language_breaks_as_tex_does() {
    let dir = PathBuf::from(std::env::var_os("HYPH_UTF8_TEX").expect("HYPH_UTF8_TEX"));
    let mut names: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().path()).collect();
    names.sort();
    for path in names.iter().filter(|path| path.extension().is_some_and(|ext| ext == "tex")) {
        let Ok(source) = tex::read_tex(path) else { continue };
        let Some(tag) = source.tag.as_deref() else { continue };
        let tag = paperust_hyphen::normalize_language(tag);
        let patterns = Patterns {
            tag: tag.clone(),
            min_letters: source.min_letters.unwrap_or((2, 2)),
            patterns: source.patterns,
            exceptions: source.exceptions,
        };
        let bytes = match convert(&patterns) {
            Ok(bytes) => bytes,
            Err(error) => panic!("{}: {error}", path.display()),
        };
        let hyphenator = Hyphenator::with_patterns(Arc::new(PatternFile::parse(bytes.clone()).unwrap()));
        let reference = Reference::new(&patterns);
        let mut words: Vec<String> = patterns.exceptions.iter().map(|word| word.replace('-', "")).collect();
        words.extend(random_words(&patterns, 2000, 0x2545_f491_4f6c_dd1d));
        // Words with characters the reader takes for punctuation are trimmed by it, not by TeX.
        words.retain(|word| word.chars().all(char::is_alphabetic));
        for word in &words {
            assert_eq!(file_breaks(&hyphenator, word), reference.breaks(word), "{}: {word}", path.display());
        }
        println!("{}: {} bytes, {} words", path.display(), bytes.len(), words.len());
    }
}
