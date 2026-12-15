"""The lorem ipsum sentences of the reference books, shared by two generators.

tools/gen_hyphen_words.py takes their words for testdata/hyphen/words.txt, and
paperust-formats/tools/gen_books.py writes them into the reference books (it imports this module
and tools/lorem.py from the paperust-hyphen checkout next to it). This repository holds the only
copy: change the sentences here and regenerate both the word list and the books.
"""

import lorem

# Lorem ipsum in the place of prose (tools/lorem.py): the sentences keep what the layout tests
# need, long words for hyphenation, numbers, links and punctuation that must stay with their words.
EN = [
    lorem.sentence("la", "en.1", 15),
    lorem.fill("la", "en.2", "{W} {w} {w} {L}, {w} {w} {L} {w} {L}, {w} {w} {w} {w} {L} {w}."),
    "Lorem ipsum.",
    lorem.fill(
        "la",
        "en.4",
        "{W} {w} 3.14159 {w} 2026-12-11, {w} {w} https://example.org/a/very/long/path, {w} "
        "{w} — {w}, “{w}”, {w}… — {w} {w} {w} {w}.",
    ),
]
# The long Cyrillic word that hostile/truncated.fb2 of paperust-formats is cut in.
RU_LONG = lorem.long_words("ru", 2, "ru.2")
RU = [
    lorem.sentence("ru", "ru.1", 13),
    lorem.fill("ru", "ru.2", "{W} {w} {L} {w}, {w} ") + f"{RU_LONG[0]} {lorem.words('ru', 1, 'ru.2.or')[0]} {RU_LONG[1]}, "
    + lorem.fill("ru", "ru.2.end", "{w} {w} {w} {w} {w}."),
    "Лорем ипсум.",
    lorem.fill("ru", "ru.4", "«{W}», {w} — {w} {w}… {w} {w} {w} {w}; {w} {w} {w} {w} 3,14159 {w} {w} {w} 11.12.2026."),
]
