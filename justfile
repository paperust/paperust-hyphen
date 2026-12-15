# paperust-hyphen: hyphenation with Liang patterns.
# Host recipes run inside `nix develop`.

default:
    @just --list

# Format, lint and test.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

test:
    cargo test --workspace

# Regenerate testdata/hyphen/words.txt (byte-stable: CI can diff it).
words:
    python3 tools/gen_hyphen_words.py

