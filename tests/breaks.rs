//! Compares break points with the C++ hyphenation library for every word in
//! `testdata/hyphen/words.txt` and every language (a frozen snapshot of the C++ library).

use std::fmt::Write as _;

use paperust_hyphen::Hyphenator;

const LANGUAGES: [&str; 12] = ["none", "en", "ru", "de", "fr", "es", "it", "uk", "EN-us", "rus", "ger", "xx"];

fn testdata(path: &str) -> String {
    let full = format!("{}/testdata/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&full).unwrap_or_else(|error| panic!("cannot read {full}: {error}"))
}

#[test]
fn breaks_match_cpp_library() {
    let words = testdata("hyphen/words.txt");
    let words: Vec<&str> = words.lines().filter(|line| !line.is_empty()).collect();
    let mut actual = String::new();
    for language in LANGUAGES {
        let hyphenator = Hyphenator::for_language(if language == "none" { "" } else { language });
        for fallback in [false, true] {
            for word in &words {
                write!(actual, "{language} {} {word} =>", u8::from(fallback)).unwrap();
                for info in hyphenator.break_offsets(word.as_bytes(), fallback) {
                    write!(actual, " {}:{}", info.byte_offset, u8::from(info.inserts_hyphen)).unwrap();
                }
                actual.push('\n');
            }
        }
    }

    let golden = testdata("golden/hyphen/breaks.txt");
    let mismatches: Vec<_> = actual.lines().zip(golden.lines()).filter(|(a, g)| a != g).take(5).collect();
    assert!(mismatches.is_empty(), "differs from the C++ library (rust, c++): {mismatches:#?}");
    assert_eq!(actual.lines().count(), golden.lines().count());
}

#[test]
fn language_tags_are_normalised() {
    assert_eq!(Hyphenator::for_language("EN-us").language(), Some("en"));
    assert_eq!(Hyphenator::for_language("ger").language(), Some("de"));
    assert_eq!(Hyphenator::for_language("ukr_UA").language(), Some("uk"));
    assert_eq!(Hyphenator::for_language("xx").language(), None);
    assert_eq!(Hyphenator::for_language("").language(), None);
}

#[test]
fn languages_are_normalised_for_pattern_files() {
    use paperust_hyphen::{is_built_in, normalize_language, pattern_tags};
    assert_eq!(normalize_language("pt-BR"), "pt");
    assert_eq!(normalize_language("POL"), "pl");
    assert_eq!(normalize_language("nl_BE"), "nl");
    assert_eq!(normalize_language("cze"), "cs");
    assert_eq!(normalize_language("nob"), "nb");
    assert_eq!(normalize_language(""), "");
    // Only a primary subtag of 2 to 8 letters names a language: the result is a safe file name.
    for hostile in ["../x", "a b", "pl\nfoo=1", "pl=x", "x", "abcdefghi", "p.l", "pl/x", "ś", " pl"] {
        assert_eq!(normalize_language(hostile), "", "{hostile:?}");
        assert_eq!(pattern_tags(hostile).count(), 0, "{hostile:?}");
    }
    assert_eq!(normalize_language("pl-PL\nfoo"), "pl", "only the primary subtag counts");
    assert!(paperust_hyphen::is_valid_tag("pl") && !paperust_hyphen::is_valid_tag("PL"));
    assert_eq!(pattern_tags("nb").collect::<Vec<_>>(), ["nb", "no", "nn"]);
    assert_eq!(pattern_tags("no").collect::<Vec<_>>(), ["no", "nb", "nn"]);
    assert_eq!(pattern_tags("pl").collect::<Vec<_>>(), ["pl"]);
    assert!(is_built_in("en") && is_built_in("uk") && !is_built_in("pl") && !is_built_in(""));
    // A language that is not built in selects no patterns by its tag alone.
    assert_eq!(Hyphenator::for_language("pl-PL").language(), None);
}
