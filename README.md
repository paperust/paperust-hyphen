# paperust-hyphen

Hyphenation at explicit hyphens and by Liang patterns, built in for seven languages and from pattern files for others.

The hyphenation layer of [Paperust](https://github.com/paperust/paperust), an independent firmware
for Xteink e-paper readers. Given a word and the language of the book, it returns the byte offsets
where the word may break at the end of a line.
[paperust-layout](https://github.com/paperust/paperust-layout) calls it while filling lines and
picks the language of TXT and Markdown files from their first 4 KiB
(`paperust_text::detect_language`); for EPUB and FB2 books it takes the language that
[paperust-formats](https://github.com/paperust/paperust-formats) reads from their metadata and
emits as an event.

## Features

- `Hyphenator::for_language` selects patterns by a language tag: `en`, `fr`, `de`, `ru`, `es`,
  `it` and `uk`, also as ISO 639-2 codes (`eng`, `fra`/`fre`, `deu`/`ger`, `rus`, `spa`, `ita`,
  `ukr`) and with a region (`en-US`, `DE_at`); case is ignored. An unknown or empty tag, like
  `Hyphenator::new()`, selects no patterns, so only explicit hyphens break.
- `Hyphenator::break_offsets(word, include_fallback)` returns `Break { byte_offset,
  inserts_hyphen }` in ascending order:
  - explicit hyphens between two letters (`-`, the soft hyphen U+00AD, the Unicode hyphens and
    dashes U+2010..U+2015 and a few other separators); a soft hyphen needs a drawn hyphen, a visible
    one does not;
  - Liang pattern breaks, also in the segments between explicit hyphens;
  - with `include_fallback`, a word without any break point may break between any two code points,
    for words wider than the line.
- Liang patterns as compact tries in `assets/*.trie` (the serialized automaton of the `hypher`
  project), compiled into the binary with `include_bytes!`. At least 2 letters stay before and after
  a break, 3 for English.
- Other languages from pattern files (`.hyph`, [Pattern files](#pattern-files)):
  `PatternFile::read` or `PatternFile::parse` checks a file and keeps it as it is, and
  `Hyphenator::with_patterns` hyphenates with it, by its letters, its minimum letters before and
  after a break and its exceptions (a word of the exceptions breaks only where they say, never by
  the fallback for words wider than a line: one without breaks is never broken, as in TeX). The
  program decides where the files come from; `normalize_language` turns a book's tag into the name
  of a file (`pt-BR` and `por` are `pt`, `nob` is `nb`; empty unless the primary subtag is 2 to 8
  ASCII letters, `is_valid_tag`, so that a name it gives is safe in a path and in a line of text),
  `pattern_tags` gives the files to try for it (Norwegian `nb`, `nn` and `no` stand in for each
  other) and `is_built_in` says when no file is needed.
- Words are prepared as the patterns expect them: punctuation and quotes around the word and a
  trailing footnote reference such as `[12]` are trimmed, Latin letters followed by a combining
  accent are composed, and letters are lowercased for Latin or Cyrillic. A word with a character
  outside the script of the language gets no pattern breaks.

## Limits and security

- A word that does not fit `MAX_WORD_CHARS` (70) characters or `MAX_WORD_BYTES` (160) bytes in
  lower case, with the dots that mark its ends, gets no pattern breaks (`src/liang.rs`; the buffer
  sizes of the PapyriX code the results are compared with). Explicit hyphens still break it.
- Words are `&[u8]` decoded leniently by `paperust_text::Codepoints`; broken UTF-8 does not panic.
- Every read of the trie is bounds-checked (`get` and checked offsets); a damaged state ends the
  search with no breaks.
- A pattern file is checked whole before it is used: its magic, version, length, checksum, minimum
  letters, tag, every section within the file, its letters and exceptions in order and its break
  points within their words; anything else is a `PatternError`. `PatternFile::read` takes a limit
  and reserves the memory first (`try_reserve_exact`), so a file too large fails instead of
  aborting. Its automaton is read in place with the same bounds-checked reader as the built-in
  tries. The fuzz target `pattern_file` (`just fuzz`) feeds it arbitrary bytes.
- `unsafe_code = "forbid"` for the whole workspace (`[workspace.lints]` in `Cargo.toml`).

## Usage

```rust
use paperust_hyphen::{Break, Hyphenator};

let hyphenator = Hyphenator::for_language("en-US");
assert_eq!(hyphenator.language(), Some("en"));
for Break { byte_offset, inserts_hyphen } in hyphenator.break_offsets(b"consectetur", false) {
    println!("break before byte {byte_offset}, draw a hyphen: {inserts_hyphen}");
}

// Without patterns only explicit hyphens break; the word already shows its hyphen.
let breaks = Hyphenator::new().break_offsets(b"well-known", false);
assert_eq!(breaks, [Break { byte_offset: 5, inserts_hyphen: false }]);
```

A language from a pattern file, read by the program from wherever it keeps them:

```rust
use std::sync::Arc;
use paperust_hyphen::{Hyphenator, PatternFile, is_built_in, normalize_language};

let language = normalize_language("pl-PL");
assert!(!is_built_in(&language));
let bytes = std::fs::read(format!("patterns/{language}.hyph")).unwrap();
let hyphenator = Hyphenator::with_patterns(Arc::new(PatternFile::parse(bytes).unwrap()));
assert_eq!(hyphenator.language(), Some("pl"));
```

## Pattern files

A pattern file holds what a built-in language keeps in code: the language tag, the minimum
letters before and after a break, the letters of the language with their lower case, the Liang
patterns as the automaton of the built-in tries, and the exceptions (words with their breaks given
whole). Version 1 of the format, with its header of 56 bytes and a 32-bit FNV-1a checksum, is
described in `src/file.rs` (`checksum`, and `Checksum` for bytes that come in pieces, so that a
program can tell a changed file through a small buffer). The automaton is read in place: a file takes its own size in memory
and nothing more (Dutch 64 KiB, Polish 16 KiB, Portuguese 1 KiB).

`tools/hyph-convert` (`cargo run -p paperust-hyphen-convert --bin hyph-convert`, a host tool, not
part of the library) converts the TeX patterns of [hyph-utf8](https://github.com/hyphenation/tex-hyphen):

```sh
hyph-convert hyph-pl.tex -o pl.hyph   # tag, minimum letters (hyphenmins for typesetting),
                                      # patterns and exceptions from the file
hyph-convert --tag cs --left 2 --right 3 hyph-cs.pat.txt hyph-cs.hyp.txt -o cs.hyph
```

It builds the trie of the patterns with equal subtrees merged, as the `hypher` project does, and
checks that its result reads back. Its tests compare the files with Liang's algorithm run straight
on the TeX patterns (exceptions and minimum letters included).

`patterns/` holds converted files of the languages whose patterns may be shipped under a
permissive licence, with their sources in `patterns/source` (hyph-utf8 tag `CTAN-2024.12.31`,
commit `29e003ea905f6740a0d66e114db9f60b26d07516`), each under its own licence as stated in the
header of its source:

| File | Language | Version of the patterns | Licence | Size |
|---|---|---|---|---|
| `da.hyph` | Danish | 2011-01-11, Frank Jensen | LPPL 1.3 or MIT, MIT taken | 6,291 |
| `et.hyph` | Estonian | 2004-2015, Enn Saar | MIT or LPPL 1.3, MIT taken | 19,267 |
| `lt.hyph` | Lithuanian | 1992, Sigitas Tolušis, Yannis Haralambous | MIT | 7,156 |
| `nl.hyph` | Dutch | 1.1 (1996), Piet Tutelaers | MIT | 65,802 |
| `pl.hyph` | Polish | 3.0a (1995), Hanna Kołodziejska, Bogusław Jackowski, Marek Ryćko | MIT | 16,459 |
| `pt.hyph` | Portuguese | 1.3 (2015), Pedro J. de Rezende, J. Joao Dias Almeida | BSD 3-clause | 1,030 |
| `sl.hyph` | Slovenian | 2.3 (1990), Matjaž Vrečko | LPPL 1 or MIT, MIT taken | 6,120 |

The patterns of other languages are not in this repository; convert them from hyph-utf8 for your
own use under their licences: Czech and Slovak (GPL 2 or later), Hungarian (MPL 1.1, GPL 2 or
LGPL 2.1), Latvian (LGPL 2.1 or GPL 2), Catalan, Croatian, Swedish and Turkish (LPPL), Norwegian
`nb`/`nn` (permissive, with the notice to keep), Finnish and Romanian (no clear licence). The
ignored test `every_hyph_utf8_language_breaks_as_tex_does` checks all of them against TeX with a
hyph-utf8 checkout (`HYPH_UTF8_TEX=…/patterns/tex`).

## Building and testing

All tools come from the Nix dev shell (`flake.nix`).

```sh
nix develop -c just check   # cargo fmt --check, clippy -D warnings, tests
nix develop -c just test    # tests only
nix develop -c just words   # regenerate testdata/hyphen/words.txt
nix develop -c just fuzz 60 # fuzz the reader of pattern files for 60 seconds
PAPERUST_BLESS=1 nix develop -c cargo test -p paperust-hyphen-convert   # rewrite patterns/*.hyph
```

The other Paperust libraries are git dependencies on `github.com/paperust/*`. To build this
crate, check out every library repository next to this one (Cargo loads every patch, so all of
them must be present) and run `nix develop -c just siblings` once in the
[paperust](https://github.com/paperust/paperust) checkout. It installs the shared Cargo
configuration as `.cargo/config.toml` in the parent directory, which patches the git
dependencies to the sibling checkouts and sets the test-data directories that tests read from
other repositories. See [Development setup](https://github.com/paperust/paperust#development-setup)
and [Library repositories](https://paperust-site.paperust.workers.dev/developers/building/#library-repositories).

The tests of this crate read only the data of this repository; none of the `PAPERUST_*_DIR`
variables is used.

`tools/hyph-convert/tests/round_trip.rs` converts the seven sources of `patterns/source` and
hyphenates, in lower case, upper case and capitalised, the words of the lists of Polish, Dutch and
Portuguese, every exception and 3000 random words made of pieces of the patterns of each language:
every break must be where Liang's algorithm on the TeX patterns puts it. It also checks the minimum
letters, that the files of `patterns/` are what the converter makes, and that bad input is
refused.

CI (`.github/workflows/check.yaml`) checks out every library repository and `tools/siblings` of
the firmware repository next to this one (with the `SIBLINGS_TOKEN` secret), installs the shared
configuration and runs `nix develop -c just check`.

## Test data

| Input | Golden | Produced by | Compared in |
|---|---|---|---|
| - | `assets/*.trie` | the pattern tries of `lib/Hyphenation` | every test, through `include_bytes!` |
| `testdata/hyphen/words.txt` (309 words) | `testdata/golden/hyphen/breaks.txt` | `lib/Hyphenation` | `tests/breaks.rs` |
| `patterns/source/hyph-*.tex`, `tools/hyph-convert/testdata/words-*.txt` | Liang's algorithm on the TeX patterns | `Reference` of the converter | `tools/hyph-convert/tests/round_trip.rs` |
| `patterns/source/hyph-*.tex` | `patterns/*.hyph` | `hyph-convert` | `tools/hyph-convert/tests/round_trip.rs` |

`tests/breaks.rs` hyphenates every word in 12 language settings (none, the seven languages, `EN-us`,
`rus`, `ger` and the unknown `xx`), with and without the fallback, and compares the 7416 lines with
the golden.

The tries and the break points are frozen: they were made once by a C++ oracle on the code of
[PapyriX](https://github.com/bigbag/papyrix-reader) (its program is in the history of this
repository) and are now the project's own snapshots, with no generator in the tree (architecture
review, D2). A change that alters the output updates them on purpose.

The word list comes from `tools/gen_hyphen_words.py` (`just words`, byte-stable, sorted by code
point): the words of the lorem ipsum sentences in `tools/prose.py`, long lorem words for every
language with patterns in plain, capitalised and upper case (`tools/lorem.py`), and edge cases
(punctuation, digits, apostrophes, soft and non-breaking hyphens, dashes, footnote references,
scripts without patterns). This repository holds the only copy of `tools/lorem.py` and
`tools/prose.py`: `tools/gen_books.py` of paperust-formats imports them from the paperust-hyphen
checkout next to it (or `PAPERUST_HYPHEN_DIR`), so the reference books and the word list stay in
step. After changing them, run `just words` here, update the break points on purpose, and
regenerate the books there.

## Paperust dependencies

- [paperust-text](https://github.com/paperust/paperust-text) (normal dependency): UTF-8 decoding of
  words.

Used by [paperust-layout](https://github.com/paperust/paperust-layout) and by
[paperust-app](https://github.com/paperust/paperust/tree/main/crates/paperust-app), which reads
the pattern files from the card.

## Documentation

- [Architecture: repositories](https://paperust-site.paperust.workers.dev/developers/architecture/#repositories)
- [Features: reading](https://paperust-site.paperust.workers.dev/features/#reading)
- [Settings: reading](https://paperust-site.paperust.workers.dev/guides/settings/#reading)
- [Hyphenation patterns](https://paperust-site.paperust.workers.dev/guides/hyphenation/) (installing
  pattern files on the card, converting other languages)
- [Compared with other firmwares: book formats and layout](https://paperust-site.paperust.workers.dev/differences/#book-formats-and-layout)
- [Verification: snapshots](https://paperust-site.paperust.workers.dev/developers/verification/#snapshots)
- [Verification: fuzzing](https://paperust-site.paperust.workers.dev/developers/verification/#fuzzing)
- [Building: library repositories](https://paperust-site.paperust.workers.dev/developers/building/#library-repositories)

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. It contains code derived from PapyriX
(https://github.com/bigbag/papyrix-reader, MIT, Copyright (c) 2026 Pavel Liashkov); see
[NOTICE](NOTICE).
