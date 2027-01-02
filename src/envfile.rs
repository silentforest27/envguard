use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn parse_dotenv(text: &str) -> Result<BTreeMap<String, String>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Accept LF, CRLF, and lone CR line endings uniformly.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.lines().collect();
    let mut map = BTreeMap::new();
    let mut i = 0;
    while i < lines.len() {
        let raw = lines[i];
        let trimmed_line = raw.trim();
        if trimmed_line.is_empty() || trimmed_line.starts_with('#') {
            i += 1;
            continue;
        }

        // Detect `export` using the untrimmed line so whitespace after the
        // keyword is not lost before we can tell whether it separates the
        // keyword from the rest of the line.
        let mut line = trimmed_line;
        let leading_trimmed = raw.trim_start();
        if let Some(rest) = leading_trimmed.strip_prefix("export") {
            // `export` is only a directive when it forms a complete word,
            // i.e. when it is followed by whitespace or by the end of the
            // line. A bare `export` (with or without trailing whitespace)
            // is an export-only line and is skipped.
            let is_word_boundary = rest.is_empty() || rest.starts_with(char::is_whitespace);
            if is_word_boundary {
                let after = rest.trim_start();
                // `export` is only a directive when whitespace separates it from
                // the rest of the line. Lines that become blank or comments after
                // removing that prefix are skipped, just like top-level blank and
                // comment lines.
                if after.trim().is_empty() || after.trim_start().starts_with('#') {
                    i += 1;
                    continue;
                }
                line = after.trim();
                if line.is_empty() || line.starts_with('#') {
                    i += 1;
                    continue;
                }
            }
        }
        let (key, value_raw) = line
            .split_once('=')
            .ok_or_else(|| format!("line {}: missing '='", i + 1))?;
        let key = key.trim();
        if key.is_empty() {
            return Err(format!("line {}: empty key", i + 1));
        }

        let first_char = value_raw.trim().chars().next();
        let (value, next_i) = if matches!(first_char, Some('\'') | Some('"')) {
            parse_quoted_value(&lines, i, value_raw, i + 1)?
        } else {
            let value = parse_value(value_raw, i + 1)?;
            (value, i + 1)
        };

        map.insert(key.to_string(), value);
        i = next_i;
    }
    Ok(map)
}

pub fn load_dotenv(path: &Path) -> Result<BTreeMap<String, String>, String> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    parse_dotenv(&text).map_err(|e| format!("{}: {}", path.display(), e))
}

fn parse_value(input: &str, lineno: usize) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }

    // A leading '#' is a comment only when whitespace preceded it in the
    // original, untrimmed value. Otherwise it is part of the value.
    if trimmed.starts_with('#') && input.len() > input.trim_start().len() {
        return Ok(String::new());
    }

    let first = trimmed.chars().next().unwrap();
    if first == '\'' {
        let rest = &trimmed[1..];
        let (content, closed) = scan_single_segment(rest);
        let idx = closed.ok_or_else(|| {
            format!("line {}: unterminated single-quoted value", lineno)
        })?;
        let trailing_raw = &rest[idx + 1..];
        let trailing = trailing_raw.trim();
        if !trailing.is_empty() {
            let leading = trailing_raw.trim_start();
            // An inline comment after a quoted value must be introduced by
            // whitespace, just like an unquoted inline comment.
            if !(leading.starts_with('#') && trailing_raw.len() > leading.len()) {
                return Err(format!(
                    "line {}: unexpected trailing data after quoted value",
                    lineno
                ));
            }
        }
        Ok(content)
    } else if first == '"' {
        let mut result = String::new();
        let mut chars = trimmed[1..].chars();
        let mut closed = false;
        let mut trailing_raw = String::new();

        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => result.push('\n'),
                    Some('t') => result.push('\t'),
                    Some('r') => result.push('\r'),
                    Some('"') => result.push('"'),
                    Some(x) if x == '\\' => result.push('\\'),
                    Some(other) => {
                        result.push('\\');
                        result.push(other);
                    }
                    None => {
                        return Err(format!("line {}: unterminated escape in quoted value", lineno))
                    }
                }
            } else if c == '"' {
                closed = true;
                trailing_raw = chars.collect();
                break;
            } else {
                result.push(c);
            }
        }

        if !closed {
            return Err(format!("line {}: unterminated double-quoted value", lineno));
        }
        let trailing = trailing_raw.trim();
        if !trailing.is_empty() {
            let leading = trailing_raw.trim_start();
            if !(leading.starts_with('#') && trailing_raw.len() > leading.len()) {
                return Err(format!(
                    "line {}: unexpected trailing data after quoted value",
                    lineno
                ));
            }
        }
        Ok(result)
    } else {
        let mut cut = None;
        for (i, c) in trimmed.char_indices() {
            if c == '#' && i > 0 {
                if trimmed[..i].chars().last().map(char::is_whitespace).unwrap_or(false) {
                    cut = Some(i);
                    break;
                }
            }
        }
        let value = match cut {
            Some(i) => trimmed[..i].trim(),
            None => trimmed,
        };
        Ok(value.to_string())
    }
}

fn parse_quoted_value(
    lines: &[&str],
    start_idx: usize,
    first_value_raw: &str,
    lineno: usize,
) -> Result<(String, usize), String> {
    let trimmed = first_value_raw.trim();
    let quote = trimmed.chars().next().ok_or_else(|| {
        format!("line {}: expected quoted value", lineno)
    })?;

    if quote == '\'' {
        let rest = &trimmed[1..];
        let (content, closed) = scan_single_segment(rest);
        if let Some(idx) = closed {
            let trailing_raw = &rest[idx + 1..];
            validate_trailing(trailing_raw, lineno)?;
            return Ok((content, start_idx + 1));
        }

        let mut content = content;
        let mut j = start_idx + 1;
        while j < lines.len() {
            let line = lines[j];
            let (segment, closed) = scan_single_segment(line);
            content.push('\n');
            content.push_str(&segment);
            if let Some(idx) = closed {
                let trailing_raw = &line[idx + 1..];
                validate_trailing(trailing_raw, j + 1)?;
                return Ok((content, j + 1));
            }
            j += 1;
        }
        Err(format!("line {}: unterminated single-quoted value", lineno))
    } else if quote == '"' {
        let rest = &trimmed[1..];
        let (mut content, closed) = scan_double_segment(rest)?;
        if let Some(idx) = closed {
            let trailing_raw = &rest[idx + 1..];
            validate_trailing(trailing_raw, lineno)?;
            return Ok((content, start_idx + 1));
        }

        let mut j = start_idx + 1;
        while j < lines.len() {
            let line = lines[j];
            let (segment, closed) = scan_double_segment(line)?;
            content.push('\n');
            content.push_str(&segment);
            if let Some(idx) = closed {
                let trailing_raw = &line[idx + 1..];
                validate_trailing(trailing_raw, j + 1)?;
                return Ok((content, j + 1));
            }
            j += 1;
        }
        Err(format!("line {}: unterminated double-quoted value", lineno))
    } else {
        Err(format!("line {}: expected quoted value", lineno))
    }
}

fn scan_single_segment(input: &str) -> (String, Option<usize>) {
    let chars: Vec<(usize, char)> = input.char_indices().collect();
    let mut result = String::new();
    let mut i = 0;
    while i < chars.len() {
        let (idx, c) = chars[i];
        if c == '\\' {
            // Preserve the backslash literally. Whether it escapes a following
            // quote is decided when that quote is encountered, so that a run of
            // backslashes ending at the closing quote obeys the usual even/odd
            // rule instead of always consuming the quote.
            result.push('\\');
            i += 1;
            continue;
        }
        if c == '\'' {
            // A backslash escapes a quote when an odd number of backslashes
            // precede it. The closing quote is special: if no quote follows in
            // this segment, it cannot be an escaped quote, so every preceding
            // backslash is preserved with the value.
            let trailing_backslashes = result.chars().rev().take_while(|&ch| ch == '\\').count();
            let after = &input[idx + 1..];
            let later_quote = if trailing_is_comment_or_empty(after) {
                false
            } else {
                after.contains('\'')
            };
            if trailing_backslashes % 2 == 1 && later_quote {
                result.pop();
                result.push('\'');
                i += 1;
                continue;
            }
            return (result, Some(idx));
        }
        result.push(c);
        i += 1;
    }
    (result, None)
}

fn trailing_is_comment_or_empty(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return true;
    }
    let leading = input.trim_start();
    leading.starts_with('#') && input.len() > leading.len()
}

fn scan_double_segment(input: &str) -> Result<(String, Option<usize>), String> {
    let mut result = String::new();
    let mut chars = input.char_indices();
    while let Some((idx, c)) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some((_, 'n')) => result.push('\n'),
                Some((_, 't')) => result.push('\t'),
                Some((_, 'r')) => result.push('\r'),
                Some((_, '"')) => result.push('"'),
                Some((_, x)) if x == '\\' => result.push('\\'),
                Some((_, other)) => {
                    result.push('\\');
                    result.push(other);
                }
                None => {
                    result.push('\\');
                    return Ok((result, None));
                }
            }
        } else if c == '"' {
            return Ok((result, Some(idx)));
        } else {
            result.push(c);
        }
    }
    Ok((result, None))
}

fn validate_trailing(trailing_raw: &str, lineno: usize) -> Result<(), String> {
    let trailing = trailing_raw.trim();
    if trailing.is_empty() {
        return Ok(());
    }
    let leading = trailing_raw.trim_start();
    if leading.starts_with('#') && trailing_raw.len() > leading.len() {
        Ok(())
    } else {
        Err(format!(
            "line {}: unexpected trailing data after quoted value",
            lineno
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_basic() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-test.env");
        let mut f = fs::File::create(&p).unwrap();
        writeln!(f, "FOO=bar").unwrap();
        writeln!(f, "# comment").unwrap();
        writeln!(f, r#"export BAZ="qux""#).unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("FOO").unwrap(), "bar");
        assert_eq!(m.get("BAZ").unwrap(), "qux");
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn missing_file_ok() {
        let p = std::env::temp_dir().join("envguard-nope.env");
        let _ = fs::remove_file(&p);
        let m = load_dotenv(&p).unwrap();
        assert!(m.is_empty());
    }

    #[test]
    fn export_with_extra_whitespace() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-export-whitespace.env");
        let mut f = fs::File::create(&p).unwrap();
        writeln!(f, "export   FOO=bar").unwrap();
        writeln!(f, "export{}BAZ=qux", char::from(9)).unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("FOO").unwrap(), "bar");
        assert_eq!(m.get("BAZ").unwrap(), "qux");
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn export_reveals_blank_or_comment() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-export-revealed.env");
        let mut f = fs::File::create(&p).unwrap();
        writeln!(f, "export   ").unwrap();
        writeln!(f, "export\t# comment").unwrap();
        writeln!(f, "export   FOO=bar").unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("FOO").unwrap(), "bar");
        assert_eq!(m.len(), 1);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn export_bare_token_is_skipped() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-export-bare.env");
        let mut f = fs::File::create(&p).unwrap();
        write!(f, "export").unwrap();
        writeln!(f, "FOO=bar").unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("FOO").unwrap(), "bar");
        assert_eq!(m.len(), 1);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn strips_byte_order_mark() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-bom.env");
        let mut f = fs::File::create(&p).unwrap();
        write!(f, "{}", char::from_u32(0xFEFF).unwrap()).unwrap();
        writeln!(f, "FOO=bar").unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("FOO").unwrap(), "bar");
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn export_prefix_requires_word_boundary() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-export-boundary.env");
        let mut f = fs::File::create(&p).unwrap();
        writeln!(f, "exportFOO=bar").unwrap();
        writeln!(f, "export BAR=baz").unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("exportFOO").unwrap(), "bar");
        assert_eq!(m.get("BAR").unwrap(), "baz");
        assert!(!m.contains_key("FOO"));
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn quoted_value_with_spaces() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-quoted-spaces.env");
        let mut f = fs::File::create(&p).unwrap();
        writeln!(f, r#"FOO="hello world""#).unwrap();
        writeln!(f, "BAR='x y'").unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("FOO").unwrap(), "hello world");
        assert_eq!(m.get("BAR").unwrap(), "x y");
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn unquoted_inline_comment() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-inline-comment.env");
        let mut f = fs::File::create(&p).unwrap();
        writeln!(f, "FOO=bar # comment").unwrap();
        writeln!(f, "BAZ=qux#notcomment").unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("FOO").unwrap(), "bar");
        assert_eq!(m.get("BAZ").unwrap(), "qux#notcomment");
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn leading_hash_comment_or_value() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-leading-hash.env");
        let mut f = fs::File::create(&p).unwrap();
        writeln!(f, "FOO= # comment").unwrap();
        writeln!(f, "BAR=#notcomment").unwrap();
        let m = load_dotenv(&p).unwrap();
        assert_eq!(m.get("FOO").unwrap(), "");
        assert_eq!(m.get("BAR").unwrap(), "#notcomment");
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn parse_dotenv_from_string() {
        let m = parse_dotenv("FOO=bar\nexport BAZ=\"qux\"\n").unwrap();
        assert_eq!(m.get("FOO").unwrap(), "bar");
        assert_eq!(m.get("BAZ").unwrap(), "qux");
    }

    #[test]
    fn parse_dotenv_strips_byte_order_mark() {
        let m = parse_dotenv("\u{feff}FOO=bar\n").unwrap();
        assert_eq!(m.get("FOO").unwrap(), "bar");
    }

    #[test]
    fn load_dotenv_parse_error_includes_path() {
        let dir = std::env::temp_dir();
        let p = dir.join("envguard-parse-error.env");
        let _ = fs::remove_file(&p);
        fs::write(&p, "FOO bar\n").unwrap();
        let err = load_dotenv(&p).unwrap_err();
        assert!(err.contains(p.to_str().unwrap()));
        assert!(err.contains("missing '='"));
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn single_quoted_preserves_backslashes_and_escaped_quotes() {
        let m = parse_dotenv("FOO='it\\'s and C:\\\\path'\n").unwrap();
        assert_eq!(m.get("FOO").unwrap(), "it's and C:\\\\path");
    }

    #[test]
    fn single_quoted_trailing_backslash_preserved() {
        let m = parse_dotenv("FOO='C:\\foo\\'\n").unwrap();
        assert_eq!(m.get("FOO").unwrap(), "C:\\foo\\");
    }
}
