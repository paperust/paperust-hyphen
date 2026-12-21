#![no_main]

use std::sync::Arc;

use libfuzzer_sys::fuzz_target;
use paperust_hyphen::file::{HEADER_LEN, Header, checksum};
use paperust_hyphen::{Hyphenator, PatternFile};

// A pattern file from the card: arbitrary bytes after a byte of switches that, so that the
// fuzzer gets past the checks of the header, set the length field to the length (bit 0) and the
// checksum to that of the bytes (bit 1). A file that parses hyphenates the words found in its
// own bytes and a few fixed ones, with and without the fallback: the breaks are in ascending
// order and inside the word, and reading the file through `read` agrees with `parse`.
fuzz_target!(|data: &[u8]| {
    let Some((&switches, bytes)) = data.split_first() else { return };
    let mut bytes = bytes.to_vec();
    if switches & 1 != 0 && bytes.len() >= 20 {
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        bytes[16..20].copy_from_slice(&len.to_le_bytes());
    }
    if switches & 2 != 0 && bytes.len() >= HEADER_LEN {
        let sum = checksum(&bytes[HEADER_LEN..]);
        bytes[20..24].copy_from_slice(&sum.to_le_bytes());
    }
    let header = Header::parse(&bytes);
    let read = PatternFile::read(&mut bytes.as_slice(), bytes.len() as u64, 1 << 20);
    let Ok(file) = PatternFile::parse(bytes.clone()) else {
        assert!(read.is_err());
        return;
    };
    assert!(read.is_ok());
    assert_eq!(header.as_ref().ok(), Some(file.header()));
    assert_eq!(file.len(), bytes.len());
    let hyphenator = Hyphenator::with_patterns(Arc::new(file));
    let fixed: [&[u8]; 4] = [b"hyphenation", "przedsi\u{119}biorstwo".as_bytes(), b"ab-cd", b"a"];
    let words = bytes[HEADER_LEN..].split(|byte| *byte == 0 || byte.is_ascii_whitespace()).take(256);
    for word in words.chain(fixed) {
        for fallback in [false, true] {
            let breaks = hyphenator.break_offsets(word, fallback);
            assert!(breaks.windows(2).all(|pair| pair[0].byte_offset < pair[1].byte_offset));
            assert!(breaks.iter().all(|info| info.byte_offset > 0 && info.byte_offset < word.len()));
        }
    }
});
