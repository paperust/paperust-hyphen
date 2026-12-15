"""Deterministic lorem ipsum text in many scripts for the test books and word lists.

The only copy: paperust-formats/tools/gen_books.py imports it from the paperust-hyphen checkout
next to it (or PAPERUST_HYPHEN_DIR), with tools/prose.py.

Every word comes from a fixed vocabulary of meaningless words (transliterations of the classic
Latin lorem ipsum and invented syllables), picked by a SHA-256 hash of the language, a seed and
the position. No `random`, no `hash()`: the output is byte-stable across runs and Python versions.

    words(lang, count, seed)       `count` words
    long_words(lang, count, seed)  long invented words, built from syllables (for hyphenation)
    sentence(lang, seed, count)    a capitalised sentence of `count` words with the end mark of the script
    paragraph(lang, seed, count)   `count` sentences
    title(lang, seed, count)       a capitalised title without an end mark

Languages: la (Latin), ru (Cyrillic), uk (Cyrillic with Ukrainian letters), de, en, es, fr, it
(long words only, for the hyphenation tries), zh, ja, ko, ar, he, hi, th, pseudo (accented Latin
pseudo-localisation) and emoji (Latin words mixed with emoji sequences).
"""

import hashlib

# The classic lorem ipsum vocabulary, with the long words of its later paragraphs.
LATIN = (
    "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore "
    "et dolore magna aliqua enim ad minim veniam quis nostrud exercitation ullamco laboris nisi aliquip "
    "ex ea commodo consequat duis aute irure in reprehenderit voluptate velit esse cillum fugiat nulla "
    "pariatur excepteur sint occaecat cupidatat non proident sunt culpa qui officia deserunt mollit anim "
    "id est laborum perspiciatis unde omnis iste natus error accusantium doloremque laudantium totam rem "
    "aperiam eaque ipsa quae ab illo inventore veritatis quasi architecto beatae vitae dicta explicabo "
    "nemo voluptatem quia voluptas aspernatur aut odit fugit consequuntur magni dolores eos ratione "
    "sequi nesciunt neque porro quisquam dolorem adipisci numquam eius modi tempora incidunt"
).split()
LATIN_LONG = (
    "exercitationem necessitatibus reprehenderit voluptatibus consequuntur dignissimos praesentium "
    "perspiciatis accusantium doloremque laudantium architecto consectetur"
).split()

# Lorem ipsum spelt in Cyrillic letters, with invented words for the letters it lacks
# (ё ж щ ъ ы ь э ю я й).
CYRILLIC = (
    "лорем ипсум долор сит амет консектетур адиписцинг элит сед до эиусмод темпор инцидидунт ут лаборе "
    "эт долоре магна аликуа эним ад миним вениам квис ноструд экзерцитацион улламко лаборис ниси "
    "аликвип экс эа коммодо консекват дуис ауте ируре ин вольуптате велит эссе циллум фугиат нулла "
    "париатур экзцептеур синт оккаекат купидатат нон проидент сунт кульпа куи оффициа дезерунт моллит "
    "аним ид эст лаборум ёжиум щуптам въюсто хьярум цыфэлю жюрем йолус шэйпам чьюнта бэзъят"
).split()
CYRILLIC_LONG = (
    "экзерцитатионем нецесситатибус репрехендерит вольуптатибус консеквунтур дигниссимосъ "
    "праесентиумщь перспициатисжё аккузантиюмэ долоремквэйю"
).split()

# The same with the letters of Ukrainian (і ї є ґ), which language detection looks for.
UKRAINIAN = (
    "лорем іпсум долор сіт амет консектетур адіпісцінґ еліт сед до еіусмод темпор інцідідунт ут лаборе "
    "ет долоре маґна аліква енім ад мінім веніам квіс ностру єксерцітат уллямко лаборіс нісі їпсо "
    "ґалюм єтрум їліта"
).split()
UKRAINIAN_LONG = (
    "єксерцітаціонем нецессітатібусї репрегендерітґ волюптатібусє консеквунтурї діґніссімосє"
).split()

# Syllables of invented long words for the hyphenation patterns of each language.
SYLLABLES = {
    "en": "lo rem ip sum dol or tion al iza coun ter rev o lu ary ex tra ord in ari ly com pre hen si bil".split(),
    "de": "lo rem ip sum dol schaft ungs keit über grö ßen trä ger straß ver sich erung kapi tän dampf".split(),
    "fr": "lo rem ip sum é lè ve ment ç œu tion nel con sti tu gar çon dol âme".split(),
    "es": "lo rem ip sum ñan dú ó lo go rri na la rin dol ción enc fa lo gra".split(),
    "it": "lo rem ip sum ci tà per ché vo lis si me vol men te dol pre ci".split(),
    "ru": "ло рем ип сум дол ор при ме ча тэль нось ти пэр ео сви дэ щу жю ёл ьва ъя".split(),
    "uk": "ло рем їп сум дол єв ґан від по ві да льн іст ши ний ї є ґу".split(),
}

# Phonetic spellings of lorem ipsum in Han characters: no Chinese meaning.
CHINESE = "洛伦 伊普苏姆 多洛尔 西特 阿梅特 康塞克特图尔 阿迪皮斯辛 埃利特 塞德 杜 埃尤斯莫德 坦泊 因西迪敦特 乌特 拉博雷".split()
# Katakana, hiragana and kanji chosen for their sounds.
JAPANESE = "ロレム いぷさむ 怒炉留 しっと アメット 根施句帝 あでぃぴ エリト 世度 いうすもど 天歩留 うと ラボレ".split()
KOREAN = "로렘 입숨 돌로르 싯 아멧 콘섹테투르 아디피싱 엘리트 세드 두 에이우스모드 템포르 인시디둔트 우트 라보레".split()
ARABIC = "لوريم إيبسوم دولار سيت أميت كونسيكتيتور أديبيسينغ إيليت سيد دو أيوسمود تيمبور لابوري ماجنا أليكوا".split()
HEBREW = "לורם איפסום דולור סיט אמט קונסקטורר אדיפיסינג אלית סד דו איוסמוד טמפור לבורה מגנה אליקווה".split()
HINDI = (
    "लोरेम इप्सम डोलर सिट अमेट कंसेक्टेटुर एडिपिसिंग एलिट सेड डू ईयुस्मॉड टेम्पोर लाबोरे मैग्ना".split()
)
# Thai spellings of lorem ipsum, with marks above and below the consonants and sara am.
THAI = "ลอเร็ม อิปซั้ม โดลอร์ ซิท อาเม็ต คอนเซ็กเทตูร์ อะดิปิสซิ่ง เอลี่ท เซ็ด ดุ เอียสโมด เท็มปอร์ ลาโบเร่ มักน่ำ".split()
EMOJI = ["😀", "📚", "👩‍💻", "🇺🇳", "👍🏽", "❤️", "🦀", "✨", "🧑‍🤝‍🧑", "☕"]

PSEUDO = str.maketrans(
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "åƀçðéƒĝĥîĵķļɱñöƥǫŕšţûṽŵẋýžÅƁÇÐÉƑĜĤÎĴĶĻṀÑÖƤǪŔŠŢÛṼŴẊÝŽ",
)

# (vocabulary, word separator, end mark, capitalise)
SCRIPTS = {
    "la": (LATIN, " ", ".", True),
    "ru": (CYRILLIC, " ", ".", True),
    "uk": (UKRAINIAN, " ", ".", True),
    "zh": (CHINESE, "", "。", False),
    "ja": (JAPANESE, "", "。", False),
    "ko": (KOREAN, " ", ".", False),
    "ar": (ARABIC, " ", ".", False),
    "he": (HEBREW, " ", ".", False),
    "hi": (HINDI, " ", "।", False),
    "th": (THAI, "", "", False),
    "pseudo": (LATIN, " ", ".", True),
    "emoji": (LATIN, " ", ".", True),
}
LONG = {"la": LATIN_LONG, "ru": CYRILLIC_LONG, "uk": UKRAINIAN_LONG}


def pick(items, lang, seed, index):
    """An item chosen by the hash of the language, the seed and the position."""
    digest = hashlib.sha256(f"{lang}:{seed}:{index}".encode()).digest()
    return items[int.from_bytes(digest[:4], "big") % len(items)]


def words(lang, count, seed):
    vocabulary = SCRIPTS[lang][0]
    out = [pick(vocabulary, lang, seed, i) for i in range(count)]
    if lang == "emoji":
        out = [
            w + pick(EMOJI, "emoji-mark", seed, i) if i % 3 == 1 else w
            for i, w in enumerate(out)
        ]
    return out


def long_words(lang, count, seed):
    """Long words: from the long vocabulary of the script, or invented from syllables (6 to 8)."""
    if lang in LONG:
        return [pick(LONG[lang], lang, f"long:{seed}", i) for i in range(count)]
    syllables = SYLLABLES[lang]
    out = []
    for i in range(count):
        size = (
            6
            + int.from_bytes(
                hashlib.sha256(f"{lang}:size:{seed}:{i}".encode()).digest()[:1], "big"
            )
            % 3
        )
        out.append(
            "".join(pick(syllables, lang, f"{seed}:{i}", j) for j in range(size))
        )
    return out


def capitalise(word):
    return word[:1].upper() + word[1:]


def join(lang, items, capital=True):
    _, separator, _, cased = SCRIPTS[lang]
    if cased and capital:
        items = [capitalise(items[0])] + items[1:]
    text = separator.join(items)
    if lang == "pseudo":
        text = "[" + text.translate(PSEUDO) + "]"
    return text


def sentence(lang, seed, count=8):
    text = join(lang, words(lang, count, seed))
    end = SCRIPTS[lang][2]
    return text[:-1] + end + "]" if lang == "pseudo" else text + end


def paragraph(lang, seed, count=3):
    separator = "" if lang in ("zh", "ja") else " "
    return separator.join(
        sentence(lang, f"{seed}.{i}", 6 + i % 5) for i in range(count)
    )


def title(lang, seed, count=2):
    _, _, _, cased = SCRIPTS[lang]
    items = words(lang, count, f"title:{seed}")
    if cased:
        items = [capitalise(w) for w in items]
    return join(lang, items)


def fill(lang, seed, template):
    """`template` with every `{w}` replaced by a word, `{W}` by a capitalised word and `{L}` by a
    long word: for sentences that must keep numbers, links and punctuation in place."""
    first, *pieces = template.split("{")
    out = [first]
    for index, piece in enumerate(pieces):
        kind, rest = piece[:1], piece[2:]
        if kind == "L":
            word = long_words(lang, 1, f"{seed}:{index}")[0]
        else:
            word = words(lang, 1, f"{seed}:{index}")[0]
            word = capitalise(word) if kind == "W" else word
        out.append(word + rest)
    return "".join(out)
