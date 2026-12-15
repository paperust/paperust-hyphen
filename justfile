# paperust-hyphen: hyphenation with Liang patterns.
# Host recipes run inside `nix develop`; the C++ oracle runs in Docker.

# The directory that holds this checkout and the other Paperust repositories (see README.md).
siblings := env("PAPERUST_SIBLINGS", parent_directory(justfile_directory()))
cpp_dir := env("PAPYRIX_CPP", siblings / "papyrix-reader")

default:
    @just --list

# Format, lint and test.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

test:
    cargo test --workspace

# Regenerate testdata/hyphen/words.txt (byte-stable: CI can diff it); `just oracle` then remakes the breaks.
words:
    python3 tools/gen_hyphen_words.py

# C++ oracle in a Linux container (see tools/oracle/oracle.sh). The C++ sources are papyrix-reader
# next to this repository, or PAPYRIX_CPP.
oracle *args="hyphen":
    docker build -q -t paperust-hyphen-oracle -f docker/oracle.Dockerfile docker
    docker run --rm \
      -v "{{justfile_directory()}}":/work/repo \
      -v "{{cpp_dir}}":/work/papyrix-reader:ro \
      -e PAPYRIX_CPP=/work/papyrix-reader \
      paperust-hyphen-oracle tools/oracle/oracle.sh {{args}}
