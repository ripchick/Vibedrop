//! Guards against two problems that already happened once in this project: Russian text saved
//! with the wrong encoding, and new UI strings that were never translated.

use std::fs;
use std::path::{Path, PathBuf};
use vibedrop::lang;

fn rust_files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn source_files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("tests"), &mut files);
    files
}

/// Quoted literals of one line (enough for the mojibake check; literals here never span lines
/// except for a few help texts, which are still each on one line).
fn literals(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'"' {
            i += 1;
            continue;
        }
        let start = i + 1;
        i += 1;
        let mut escaped = false;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => {
                    escaped = true;
                    i += 1;
                }
                b'"' if !escaped => break,
                _ => {
                    escaped = false;
                    i += 1;
                }
            }
        }
        if i <= bytes.len() {
            out.push(&line[start..i]);
        }
        i += 1;
    }
    out
}

#[test]
fn russian_text_is_stored_as_utf8() {
    // Characters that appear in mojibake but never in ordinary Russian text.
    let rare = ['І', 'Ј', 'Ў', 'Ђ', 'Ѓ', 'Ѕ', 'Ї', 'є', 'ѕ', '°', '‹', '›'];
    for file in source_files() {
        // The detector's own list of suspicious characters would flag itself.
        if file.file_name().is_some_and(|n| n == "text_quality_tests.rs") {
            continue;
        }
        let text = fs::read_to_string(&file).expect("sources are UTF-8");
        for (line_no, line) in text.lines().enumerate() {
            for literal in literals(line) {
                if let Some(bad) = literal.chars().find(|c| *c == '\u{FFFD}' || rare.contains(c)) {
                    panic!("damaged text in {} line {}: {:?}", file.display(), line_no + 1, bad);
                }
                // Mojibake is mostly upper-case Cyrillic next to lower-case ("РѕСЋ"). Normal
                // Russian text has far more lower-case letters than upper-case ones.
                let upper = literal.chars().filter(|c| ('А'..='Я').contains(c)).count();
                let lower = literal.chars().filter(|c| ('а'..='я').contains(c)).count();
                // All-caps section headings are fine; mojibake mixes both cases.
                if lower > 0 && literal.chars().count() > 12 && upper > 3 && upper * 2 > lower {
                    panic!(
                        "suspicious Cyrillic case mix in {} line {}",
                        file.display(),
                        line_no + 1
                    );
                }
            }
        }
    }
}

/// The first string literal inside the parentheses following `lang::t(` / `lang::tx(`.
fn translated_key(text: &str, start: usize) -> Option<String> {
    let rest = &text[start..];
    let open = rest.find('(')?;
    let bytes = rest.as_bytes();
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return None;
                }
            }
            b'"' => {
                let begin = i + 1;
                i += 1;
                let mut escaped = false;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => {
                            escaped = true;
                            i += 1;
                        }
                        b'"' if !escaped => {
                            // Rust line continuations (`\` + newline + indentation) are not part
                            // of the string value; the dictionary uses the joined text.
                            let raw = &rest[begin..i];
                            let mut joined = String::new();
                            let mut chars = raw.chars().peekable();
                            while let Some(c) = chars.next() {
                                if c == '\\' {
                                    match chars.next() {
                                        // Line continuation: drop it and the indentation.
                                        Some('\r') => {
                                            if chars.peek() == Some(&'\n') {
                                                chars.next();
                                            }
                                            while chars.peek().is_some_and(|x| x.is_whitespace()) {
                                                chars.next();
                                            }
                                        }
                                        Some('\n') => {
                                            while chars.peek().is_some_and(|x| x.is_whitespace()) {
                                                chars.next();
                                            }
                                        }
                                        Some('"') => joined.push('"'),
                                        Some('\\') => joined.push('\\'),
                                        Some('n') => joined.push('\n'),
                                        Some('r') => joined.push('\r'),
                                        Some('t') => joined.push('\t'),
                                        Some('u') if chars.peek() == Some(&'{') => {
                                            chars.next();
                                            let mut hex = String::new();
                                            while let Some(&h) = chars.peek() {
                                                if h == '}' {
                                                    chars.next();
                                                    break;
                                                }
                                                hex.push(h);
                                                chars.next();
                                            }
                                            if let Ok(code) = u32::from_str_radix(&hex, 16) {
                                                if let Some(ch) = char::from_u32(code) {
                                                    joined.push(ch);
                                                }
                                            }
                                        }
                                        Some(other) => {
                                            joined.push('\\');
                                            joined.push(other);
                                        }
                                        None => joined.push('\\'),
                                    }
                                } else {
                                    joined.push(c);
                                }
                            }
                            return Some(joined);
                        }
                        _ => {
                            escaped = false;
                            i += 1;
                        }
                    }
                }
                return None;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[test]
fn all_static_ui_strings_have_a_russian_translation() {
    let mut missing: Vec<String> = Vec::new();
    let mut checked = 0usize;
    for file in source_files() {
        // This very test contains the search patterns as literals; scanning it would find itself.
        if file.file_name().is_some_and(|n| n == "text_quality_tests.rs") {
            continue;
        }
        let text = fs::read_to_string(&file).expect("sources are UTF-8");
        for needle in ["lang::t(", "lang::tx("] {
            let mut offset = 0;
            while let Some(found) = text[offset..].find(needle) {
                let start = offset + found;
                if let Some(key) = translated_key(&text, start) {
                    // Error descriptions are handled by lang::tx's phrase table, not the static
                    // dictionary; they are deliberately not part of this check.
                    if needle == "lang::t(" && !lang::has_ru(&key) {
                        missing.push(format!("{}: {}", file.display(), key));
                    }
                    checked += 1;
                }
                offset = start + needle.len();
            }
        }
    }
    assert!(checked > 100, "the scan found too few strings ({checked})");
    assert!(
        missing.is_empty(),
        "{} static strings have no Russian translation:\n{}",
        missing.len(),
        missing.join("\n")
    );
}
