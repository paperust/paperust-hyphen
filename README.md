# paperust-hyphen

Hyphenation at explicit hyphens and by Liang patterns for seven languages.

The hyphenation layer of [Paperust](https://github.com/paperust/paperust), an independent firmware
for Xteink e-paper readers. Given a word and the language of the book, it returns the byte offsets
where the word may break at the end of a line.
[paperust-layout](https://github.com/paperust/paperust-layout) calls it while filling lines and
picks the language of TXT and Markdown files from their first 4 KiB
(`paperust_text::detect_language`); [paperust-formats](https://github.com/paperust/paperust-formats)
picks it from the language in the metadata of EPUB and FB2 books.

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

## Building and testing

All tools come from the Nix dev shell (`flake.nix`).

```sh
nix develop -c just check   # cargo fmt --check, clippy -D warnings, tests
nix develop -c just test    # tests only
nix develop -c just words   # regenerate testdata/hyphen/words.txt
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

CI (`.github/workflows/check.yaml`) checks out every library repository and `tools/siblings` of
the firmware repository next to this one (with the `SIBLINGS_TOKEN` secret), installs the shared
configuration and runs `nix develop -c just check`.

## Test data

| Input | Golden | Produced by | Compared in |
|---|---|---|---|
| - | `assets/*.trie` | the pattern tries of `lib/Hyphenation` | every test, through `include_bytes!` |
| `testdata/hyphen/words.txt` (309 words) | `testdata/golden/hyphen/breaks.txt` | `lib/Hyphenation` | `tests/breaks.rs` |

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

Used by [paperust-layout](https://github.com/paperust/paperust-layout) and
[paperust-formats](https://github.com/paperust/paperust-formats).

## Documentation

- [Architecture: repositories](https://paperust-site.paperust.workers.dev/developers/architecture/#repositories)
- [Features: reading](https://paperust-site.paperust.workers.dev/features/#reading)
- [Settings: reading](https://paperust-site.paperust.workers.dev/guides/settings/#reading)
- [Compared with other firmwares: book formats and layout](https://paperust-site.paperust.workers.dev/differences/#book-formats-and-layout)
- [Verification: snapshots](https://paperust-site.paperust.workers.dev/developers/verification/#snapshots)
- [Building: library repositories](https://paperust-site.paperust.workers.dev/developers/building/#library-repositories)

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. It contains code derived from PapyriX
(https://github.com/bigbag/papyrix-reader, MIT, Copyright (c) 2026 Pavel Liashkov); see
[NOTICE](NOTICE).
