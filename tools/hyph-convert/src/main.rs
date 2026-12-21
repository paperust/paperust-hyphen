//! `hyph-convert`: converts TeX hyphenation patterns to a pattern file of paperust-hyphen.
//!
//! ```sh
//! hyph-convert hyph-pl.tex -o pl.hyph
//! hyph-convert --tag cs --left 2 --right 3 hyph-cs.pat.txt hyph-cs.hyp.txt -o cs.hyph
//! ```
//!
//! A `.tex` file of hyph-utf8 gives its patterns, its exceptions, its tag (the primary subtag of
//! `language: tag`) and the minimum letters (`hyphenmins`, those for typesetting). A `.pat.txt`
//! file gives patterns, a `.hyp.txt` file exceptions, one per line; then `--tag` is needed, and
//! the minimum letters are 2 and 2 unless given.

use std::path::PathBuf;
use std::process::ExitCode;

use paperust_hyphen_convert::{Patterns, convert, tex};

const USAGE: &str = "usage: hyph-convert [--tag TAG] [--left N] [--right N] INPUT... -o OUTPUT
  INPUT: hyph-<lang>.tex, or hyph-<lang>.pat.txt and hyph-<lang>.hyp.txt";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("hyph-convert: {error}\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<String, String> {
    let (mut tag, mut left, mut right, mut output) = (None, None, None, None);
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--tag" => tag = Some(value()?),
            "--left" => left = Some(value()?.parse::<u8>().map_err(|error| format!("--left: {error}"))?),
            "--right" => right = Some(value()?.parse::<u8>().map_err(|error| format!("--right: {error}"))?),
            "-o" | "--output" => output = Some(PathBuf::from(value()?)),
            "-h" | "--help" => return Ok(USAGE.to_string()),
            _ if arg.starts_with('-') => return Err(format!("unknown option {arg}")),
            _ => inputs.push(PathBuf::from(arg)),
        }
    }
    let output = output.ok_or("no output (-o)")?;
    if inputs.is_empty() {
        return Err("no input".to_string());
    }
    let mut patterns =
        Patterns { tag: String::new(), min_letters: (2, 2), patterns: Vec::new(), exceptions: Vec::new() };
    let (mut found_tag, mut found_mins) = (None, None);
    for input in &inputs {
        let name = input.file_name().and_then(|name| name.to_str()).unwrap_or("");
        if name.ends_with(".tex") {
            let source = tex::read_tex(input)?;
            found_tag = found_tag.or(source.tag);
            found_mins = found_mins.or(source.min_letters);
            patterns.patterns.extend(source.patterns);
            patterns.exceptions.extend(source.exceptions);
        } else {
            let text = std::fs::read_to_string(input).map_err(|error| format!("{}: {error}", input.display()))?;
            if name.ends_with(".hyp.txt") {
                patterns.exceptions.extend(tex::parse_list(&text));
            } else {
                patterns.patterns.extend(tex::parse_list(&text));
            }
        }
    }
    let tag = tag.or(found_tag).ok_or("no tag: give --tag")?;
    patterns.tag = paperust_hyphen::normalize_language(&tag);
    let mins = found_mins.unwrap_or((2, 2));
    patterns.min_letters = (left.unwrap_or(mins.0), right.unwrap_or(mins.1));
    if patterns.patterns.is_empty() {
        return Err("no patterns in the input".to_string());
    }
    let bytes = convert(&patterns)?;
    // What is written reads back.
    paperust_hyphen::PatternFile::parse(bytes.clone()).map_err(|error| format!("the result does not read: {error}"))?;
    std::fs::write(&output, &bytes).map_err(|error| format!("{}: {error}", output.display()))?;
    Ok(format!(
        "{}: {} patterns, {} exceptions, letters kept {} and {}, {} bytes",
        output.display(),
        patterns.patterns.len(),
        patterns.exceptions.len(),
        patterns.min_letters.0,
        patterns.min_letters.1,
        bytes.len()
    ))
}
