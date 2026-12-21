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


# cargo-fuzz wants nightly; RUSTC_BOOTSTRAP lets the stable rustc of the dev shell take its flags.
# Without a sanitizer: the crate has no unsafe code, the fuzzer looks for panics, hangs and
# memory growth. The target `pattern_file` reads arbitrary bytes as a pattern file from the card
# and hyphenates with it; the pattern files of patterns/ seed it, after a byte of switches that
# keeps their length and checksum fields in step with the mutations. New inputs go to
# fuzz/corpus/<target>, findings to fuzz/artifacts/<target>, logs to fuzz/logs.
# Fuzz for SECONDS (`just fuzz 60`).
fuzz seconds="300":
    #!/usr/bin/env sh
    set -e
    cd fuzz
    mkdir -p logs corpus/pattern_file seeds/pattern_file
    for file in ../patterns/*.hyph; do { printf '\003'; cat "$file"; } > "seeds/pattern_file/$(basename "$file")"; done
    RUSTC_BOOTSTRAP=1 cargo fuzz run -s none pattern_file corpus/pattern_file seeds/pattern_file -- \
      -max_total_time={{seconds}} -rss_limit_mb=256 -timeout=10 > logs/pattern_file.log 2>&1 || status=1
    printf '%-16s %s\n' pattern_file "$(grep -E '^Done|^SUMMARY|panicked' logs/pattern_file.log | head -1)"
    exit ${status:-0}
