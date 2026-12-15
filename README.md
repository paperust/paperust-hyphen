# paperust-hyphen

Hyphenation for an e-reader: breaks at explicit hyphens and by Liang patterns for English, German,
French, Spanish, Italian, Russian and Ukrainian. Part of the [Paperust] firmware; the break points
match the C++ hyphenation library of the [PapyriX] firmware.

## Features

- Liang patterns as compact tries in `assets/*.trie`, exported from the C++ firmware (the patterns
  come from the `hypher` project).
- Explicit and soft hyphens, words with digits, apostrophes and mixed scripts.

The crate builds on `std` and has no `unsafe` code (`unsafe_code = "forbid"`).

## Dependencies

Other Paperust repositories, as git dependencies (a tag or rev is pinned when they are published):
[paperust-text](https://github.com/paperust/paperust-text).

## Checked against PapyriX code

| Golden | Produced by | Compared in |
|---|---|---|
| `testdata/golden/hyphen/breaks.txt` and `assets/*.trie` | `lib/Hyphenation` of the C++ firmware on `testdata/hyphen/words.txt` (`tools/oracle/hyphen`) | `tests/breaks.rs` |

Goldens are generated, never edited by hand: `just oracle` builds the program in `tools/oracle`
against the C++ sources of [papyrix-reader][PapyriX] (next to this repository, or `PAPYRIX_CPP`) in
a Linux container (`docker/oracle.Dockerfile`) and rewrites them.

The word list comes from `tools/gen_hyphen_words.py` (`just words`, byte-stable). It is lorem
ipsum from `tools/lorem.py` plus the sentences of the reference books in `tools/prose.py`. This
repository holds the only copy of both modules: `tools/gen_books.py` of paperust-formats imports
them from the paperust-hyphen checkout next to it (or `PAPERUST_HYPHEN_DIR`), so the books and the
word list stay in step.

## Development

To build against local checkouts, place the Paperust repositories side by side and put the shared
Cargo configuration in their parent directory. Cargo loads every patch, so every library repository
must be checked out:

```text
<root>/.cargo/config.toml   [patch."https://github.com/paperust/<repo>"] -> <root>/<repo>, [env] test-data dirs
<root>/paperust-hyphen/     this repository
<root>/paperust-*/          the other library repositories
<root>/papyrix-reader/      the C++ sources, for the oracle
```

The firmware repository ([paperust](https://github.com/paperust/paperust)) keeps that file in
`tools/siblings/config.toml` and installs it with `just siblings`; CI copies it from a checkout of
that repository. Until the repositories are published, `Cargo.lock` must hold the patched packages;
without it Cargo first tries to fetch the GitHub URLs.

```sh
nix develop -c just check   # fmt, clippy -D warnings, tests
nix develop -c just words   # regenerate testdata/hyphen/words.txt
just oracle                 # regenerate the tries and the reference breaks (Docker)
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option. It contains code derived from the PapyriX firmware (MIT, Copyright (c) 2026 Pavel
Liashkov); see [NOTICE](NOTICE).

[PapyriX]: https://github.com/bigbag/papyrix-reader
[Paperust]: https://github.com/paperust/paperust
