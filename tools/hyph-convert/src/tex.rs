//! Reading the pattern files of hyph-utf8: `hyph-<lang>.tex` with its header, its `\patterns`
//! and `\hyphenation` lists and `\input` of another file, and the plain lists `.pat.txt` and
//! `.hyp.txt`, one pattern or exception per line.

use std::path::Path;

/// What a source file gives the converter.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Source {
    /// The `tag` of the `language` of the header.
    pub tag: Option<String>,
    /// The `hyphenmins` of the header: those for `typesetting`, else those for `generation`.
    pub min_letters: Option<(u8, u8)>,
    pub patterns: Vec<String>,
    pub exceptions: Vec<String>,
}

/// Reads a `.tex` file at `path`, following `\input` of a file in the same folder.
pub fn read_tex(path: &Path) -> Result<Source, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut source = parse_header(&text);
    let mut body = Source::default();
    parse_body(&text, &mut body, &mut |name| {
        let included = path.with_file_name(name);
        let text = std::fs::read_to_string(&included).map_err(|error| format!("{}: {error}", included.display()))?;
        Ok(text)
    })?;
    source.patterns = body.patterns;
    source.exceptions = body.exceptions;
    Ok(source)
}

/// The tag and the minimum letters of the header of a `.tex` file: the `% key: value` lines
/// before the first line that is not a comment.
pub fn parse_header(text: &str) -> Source {
    let mut source = Source::default();
    // The path of keys to the line, by indent.
    let mut keys: Vec<(usize, String)> = Vec::new();
    let mut typesetting = (None, None);
    let mut generation = (None, None);
    for line in text.lines() {
        let Some(line) = line.strip_prefix('%') else { break };
        let indent = line.len() - line.trim_start().len();
        let Some((key, value)) = line.trim().split_once(':') else { continue };
        let (key, value) = (key.trim().trim_start_matches("- ").to_string(), value.trim().trim_matches(['"', '\'']));
        while keys.last().is_some_and(|(at, _)| *at >= indent) {
            keys.pop();
        }
        let path: Vec<&str> = keys.iter().map(|(_, key)| key.as_str()).collect();
        let number = value.parse::<u8>().ok();
        match (path.as_slice(), key.as_str()) {
            (["language"], "tag") if source.tag.is_none() => source.tag = Some(value.to_string()),
            (["hyphenmins", "typesetting"], "left") => typesetting.0 = number,
            (["hyphenmins", "typesetting"], "right") => typesetting.1 = number,
            (["hyphenmins", "generation"], "left") => generation.0 = number,
            (["hyphenmins", "generation"], "right") => generation.1 = number,
            _ => {}
        }
        if value.is_empty() {
            keys.push((indent, key));
        }
    }
    source.min_letters = match (typesetting, generation) {
        ((Some(left), Some(right)), _) | (_, (Some(left), Some(right))) => Some((left, right)),
        _ => None,
    };
    source
}

/// The patterns and exceptions of the body of a `.tex` file: the words of `\patterns{…}` and
/// `\hyphenation{…}`, without `%` comments; `\input name` reads the file `include(name)`.
pub fn parse_body(
    text: &str,
    source: &mut Source,
    include: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Result<(), String> {
    #[derive(Clone, Copy)]
    enum List {
        None,
        Patterns,
        Exceptions,
    }
    let mut list = List::None;
    for line in text.lines() {
        let line = line.split('%').next().unwrap_or("");
        let mut rest = line.trim();
        while !rest.is_empty() {
            if let List::None = list {
                if let Some(after) = rest.strip_prefix("\\patterns{") {
                    (list, rest) = (List::Patterns, after);
                } else if let Some(after) = rest.strip_prefix("\\hyphenation{") {
                    (list, rest) = (List::Exceptions, after);
                } else if let Some(name) = rest.strip_prefix("\\input ") {
                    let name = name.trim();
                    let text = include(name)?;
                    parse_body(&text, source, include)?;
                    rest = "";
                } else {
                    // Other commands (`\message`, `\endinput`) and text outside the lists.
                    if rest.starts_with("\\endinput") {
                        return Ok(());
                    }
                    rest = "";
                }
                continue;
            }
            let end = rest.find(|c: char| c == '}' || c.is_whitespace()).unwrap_or(rest.len());
            let word = &rest[..end];
            if !word.is_empty() {
                match list {
                    List::Patterns => source.patterns.push(word.to_string()),
                    List::Exceptions => source.exceptions.push(word.to_string()),
                    List::None => {}
                }
            }
            rest = &rest[end..];
            if let Some(after) = rest.strip_prefix('}') {
                list = List::None;
                rest = after;
            }
            rest = rest.trim_start();
        }
    }
    Ok(())
}

/// The words of a plain list, one per line, without `%` comments.
pub fn parse_list(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.split('%').next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEX: &str = "% title: Hyphenation patterns for Testish
% language:
%     name: Testish
%     tag: \"tt\"
% hyphenmins:
%     generation:
%         left: 1
%         right: 2
%     typesetting:
%         left: 2
%         right: 3
% texlive:
%     message: hello
%
\\patterns{ % comment
.a1b
2bc. a3c
}
\\hyphenation{%
ab-ca
}
\\endinput
\\patterns{ zz1 }
";

    #[test]
    fn reads_the_header_and_the_lists() {
        let mut source = parse_header(TEX);
        assert_eq!(source.tag.as_deref(), Some("tt"));
        assert_eq!(source.min_letters, Some((2, 3)), "typesetting before generation");
        parse_body(TEX, &mut source, &mut |_| Err("no input".into())).unwrap();
        assert_eq!(source.patterns, [".a1b", "2bc.", "a3c"]);
        assert_eq!(source.exceptions, ["ab-ca"]);
    }

    #[test]
    fn follows_input() {
        let mut source = Source::default();
        parse_body("\\input other.tex\n", &mut source, &mut |name| {
            assert_eq!(name, "other.tex");
            Ok("\\patterns{a1b}".to_string())
        })
        .unwrap();
        assert_eq!(source.patterns, ["a1b"]);
    }

    #[test]
    fn reads_plain_lists() {
        assert_eq!(parse_list("a1b\n\n% x\n2bc % y\n"), ["a1b", "2bc"]);
    }
}
