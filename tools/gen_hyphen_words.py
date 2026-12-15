#!/usr/bin/env python3
"""Writes testdata/hyphen/words.txt: the words whose break points `just oracle hyphen` takes from
the C++ hyphenation library (testdata/golden/hyphen/breaks.txt).

The list holds the words of the reference books (tools/gen_books.py), long lorem words for every
language with patterns (crates/paperust-hyphen/assets) in plain, capitalised and upper case, and
tokens that test the edges: punctuation, digits, apostrophes, soft and non-breaking hyphens,
dashes, combining text and scripts without patterns. Sorted by code point, one per line;
byte-stable like the books.
"""

import sys
from pathlib import Path

sys.dont_write_bytecode = True  # no __pycache__ next to the generators
import gen_books  # noqa: E402
import lorem  # noqa: E402

LANGUAGES = ["de", "en", "es", "fr", "it", "ru", "uk"]

# Tokens around and inside words that the break finder must handle. U+00AD is a soft hyphen,
# U+2011 a non-breaking hyphen.
EDGES = [
    "--",
    "-a",
    ".",
    "1234567890",
    "ABCDEFGHIJ",
    "[12]",
    "a",
    "a-",
    "a[b]",
    "ab",
    "abc",
    "abc123def",
    "abcd",
    "x",
    "x[1",
    "…",
    "—",
    "“lorem”,",
    '"lorem,"',
    "11.12.2026.",
    "2026-12-11,",
    "3,14159",
    "https://example.org/a/very/long/path,",
    "lo­rem­ipsum",
    "consectetur­adipiscing­elitsedeiusmod",
    "lorem–ipsum",
    "lorem—ipsum",
    "lorem…ipsum",
    "lorem‑ipsum",
    "lorem‑ipsum‑dolor‑sit",
    "lorem-ipsum-dolor",
    "well-lorem",
    "lor'em",
    "l'ipsum",
    "O'Lorem",
    "lor'n'em",
    "lorem_ipsum_dolor",
    "lorem[12]",
    "lorem[12].",
    "lorem[3],",
    "lorem.",
    "lorem,",
    "lorem;",
    "Lorem",
    "LOREMIPSUMDOLOR",
    "Loremipsumdolor",
    "«Лорем»,",
    "«лорем»",
    "ЁЖИУМЩУПТАМ",
    "ёжиум",
    "їпсум",
    "ґалюм",
    "єтрум",
    "lorem洛伦ipsum",
    "洛伦伊普苏姆",
    "ロレムいぷさむ",
    "로렘입숨",
    "لوريم",
    "לורם",
    "लोरेम",
    "ลอเร็ม",
    "lörém",
    "ïpsüm—dölör",
    "ñåṽéŕ",
    "œlorem",
    "çéßlorem",
    "àèìòù",
    "consecteturadipiscingelitseddoeiusmodtemporincididuntutlaboreetdoloremagnaaliquautenim"
    "adminimveniamquisnostrudexercitationullamcolaborisnisiutaliquipexeacommodo",
]


def main():
    out = (
        Path(sys.argv[1])
        if len(sys.argv) > 1
        else Path(__file__).resolve().parents[1] / "testdata/hyphen/words.txt"
    )
    words = set(EDGES)
    for text in gen_books.EN + gen_books.RU:
        words.update(text.split())
    for language in LANGUAGES:
        for word in lorem.long_words(language, 8, "hyphen"):
            words.update([word, lorem.capitalise(word), word.upper()])
    for language in ["la", "ru", "uk"]:
        words.update(lorem.words(language, 12, "hyphen"))
    out.write_text("".join(f"{word}\n" for word in sorted(words)), encoding="utf-8")


if __name__ == "__main__":
    main()
