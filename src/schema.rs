use crate::validate::check_type;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarType {
    String,
    Int,
    Bool,
    Url,
    Port,
    Float,
    Email,
    Uuid,
    Host,
    Ip,
    Ipv4,
    Ipv6,
    Path,
    Date,
    Time,
    Datetime,
    Duration,
    Semver,
    Json,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarSpec {
    pub name: String,
    pub required: bool,
    pub ty: VarType,
    pub default: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    pub vars: Vec<VarSpec>,
}

impl Schema {
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        // Accept LF, CRLF, and lone CR line endings uniformly.
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut vars = Vec::new();
        let mut seen = BTreeSet::new();
        for (lineno, raw) in text.lines().enumerate() {
            let line = raw.trim();
            let line = strip_inline_comment(line).trim();
            if line.is_empty() {
                continue;
            }

            // Parse the first three whitespace-delimited fields while retaining
            // the remainder of the line verbatim as the default value. This keeps
            // intentional spaces in defaults such as JSON values.
            let mut cursor = 0usize;
            let mut tokens: Vec<&str> = Vec::with_capacity(3);
            for _ in 0..3 {
                while cursor < line.len() {
                    let c = line[cursor..].chars().next().unwrap();
                    if !c.is_whitespace() {
                        break;
                    }
                    cursor += c.len_utf8();
                }
                if cursor >= line.len() {
                    break;
                }
                let start = cursor;
                while cursor < line.len() {
                    let c = line[cursor..].chars().next().unwrap();
                    if c.is_whitespace() {
                        break;
                    }
                    cursor += c.len_utf8();
                }
                tokens.push(&line[start..cursor]);
            }

            if tokens.len() < 3 {
                return Err(format!(
                    "line {}: expected at least 3 fields (name required|optional type [default])",
                    lineno + 1
                ));
            }

            let name = tokens[0].to_string();
            if !is_valid_name(&name) {
                return Err(format!(
                    "line {}: invalid variable name '{}'",
                    lineno + 1,
                    name
                ));
            }
            if !seen.insert(name.clone()) {
                return Err(format!("line {}: duplicate variable '{}'", lineno + 1, name));
            }
            let required = match tokens[1] {
                "required" => true,
                "optional" => false,
                other => {
                    return Err(format!(
                        "line {}: expected 'required' or 'optional', got '{}'",
                        lineno + 1,
                        other
                    ))
                }
            };
            let ty = match tokens[2] {
                "string" | "str" | "text" => VarType::String,
                "int" | "integer" | "i32" | "i64" => VarType::Int,
                "bool" | "boolean" => VarType::Bool,
                "url" | "uri" => VarType::Url,
                "port" => VarType::Port,
                "float" | "number" | "double" | "decimal" | "f32" | "f64" => VarType::Float,
                "email" | "mail" | "email_address" | "email-address" => VarType::Email,
                "uuid" | "guid" => VarType::Uuid,
                "host" | "hostname" | "domain" | "domain_name" | "domain-name" => VarType::Host,
                "ip" | "ipaddr" | "ip_address" | "ip-address" | "ipaddress" => VarType::Ip,
                "ipv4" | "ip4" | "v4" => VarType::Ipv4,
                "ipv6" | "ip6" | "v6" => VarType::Ipv6,
                "path" | "file" | "filepath" | "file_path" | "file-path" | "pathbuf" => VarType::Path,
                "date" | "iso_date" | "isodate" => VarType::Date,
                "time" | "iso_time" | "isotime" => VarType::Time,
                "datetime" | "date_time" | "timestamp" | "iso_datetime" | "isodatetime" | "rfc3339" => {
                    VarType::Datetime
                }
                "duration" | "dur" => VarType::Duration,
                "semver" | "version" => VarType::Semver,
                "json" | "json_value" | "jsonvalue" => VarType::Json,
                other => {
                    return Err(format!("line {}: unknown type '{}'", lineno + 1, other))
                }
            };

            while cursor < line.len() {
                let c = line[cursor..].chars().next().unwrap();
                if !c.is_whitespace() {
                    break;
                }
                cursor += c.len_utf8();
            }
            let default_value = line[cursor..].trim().to_string();
            let default = if !default_value.is_empty() {
                if required {
                    return Err(format!(
                        "line {}: default value not allowed for required variable '{}'",
                        lineno + 1,
                        name
                    ));
                }
                if let Err(e) = check_type(&ty, &default_value) {
                    return Err(format!(
                        "line {}: invalid default value for '{}': {}",
                        lineno + 1,
                        name,
                        e
                    ));
                }
                Some(default_value)
            } else {
                None
            };

            vars.push(VarSpec {
                name,
                required,
                ty,
                default,
            });
        }
        Ok(Schema { vars })
    }

    pub fn from_file(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
        Self::parse(&text).map_err(|e| format!("{}: {}", path.display(), e))
    }
}

impl std::str::FromStr for Schema {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

fn strip_inline_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    let mut escape = false;

    for (i, c) in line.char_indices() {
        if in_double {
            if escape {
                escape = false;
                continue;
            }
            if c == '\\' {
                escape = true;
                continue;
            }
            if c == '"' {
                in_double = false;
            }
            continue;
        }

        if in_single {
            if c == '\'' {
                // Match the single-quoted scanner in envfile.rs: a backslash
                // escapes a quote only when an odd number of backslashes
                // precede it and another quote follows. Otherwise a trailing
                // run of backslashes is preserved and this quote closes the
                // value.
                let mut backslashes = 0usize;
                let mut j = i;
                while j > 0 {
                    let prev = line[..j].chars().last().unwrap();
                    if prev == '\\' {
                        backslashes += 1;
                        j -= prev.len_utf8();
                    } else {
                        break;
                    }
                }
                let later_quote = line[i + c.len_utf8()..].contains('\'');
                if !(backslashes % 2 == 1 && later_quote) {
                    in_single = false;
                }
            }
            continue;
        }

        let previous = line[..i].chars().last();
        let at_boundary = i == 0 || previous.map(char::is_whitespace).unwrap_or(false);
        match c {
            '\'' if at_boundary => in_single = true,
            '"' => in_double = true,
            '#' if at_boundary => return &line[..i],
            _ => {}
        }
    }

    line
}

fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic() {
        let s = Schema::parse("DATABASE_URL required url\nPORT optional port 8080\n").unwrap();
        assert_eq!(s.vars.len(), 2);
        assert!(s.vars[0].required);
        assert_eq!(s.vars[1].default.as_deref(), Some("8080"));
    }

    #[test]
    fn from_str_trait() {
        let s: Schema = "FOO optional string\nBAR required int\n".parse().unwrap();
        assert_eq!(s.vars.len(), 2);
        assert_eq!(s.vars[0].name, "FOO");
        assert!(s.vars[1].required);
    }

    #[test]
    fn ignores_comments_and_blanks() {
        let s = Schema::parse("# c\n\nFOO optional string\n").unwrap();
        assert_eq!(s.vars.len(), 1);
    }

    #[test]
    fn strips_inline_comments() {
        let s = Schema::parse("PORT optional port 8080 # default port\nFOO optional string bar # trailing\n").unwrap();
        assert_eq!(s.vars.len(), 2);
        assert_eq!(s.vars[0].default.as_deref(), Some("8080"));
        assert_eq!(s.vars[1].default.as_deref(), Some("bar"));
    }

    #[test]
    fn preserves_spaces_in_defaults() {
        let s = Schema::parse("MSG optional string hello   world\n").unwrap();
        assert_eq!(s.vars[0].default.as_deref(), Some("hello   world"));
    }

    #[test]
    fn quoted_default_keeps_inline_hash() {
        let s = Schema::parse("MSG optional string \"a # b\" # trailing\n").unwrap();
        assert_eq!(s.vars[0].default.as_deref(), Some("\"a # b\""));
    }

    #[test]
    fn single_quoted_default_with_escaped_quote() {
        let s = Schema::parse(r"MSG optional string 'it\'s' # trailing").unwrap();
        assert_eq!(s.vars[0].default.as_deref(), Some(r"'it\'s'"));
    }

    #[test]
    fn single_quoted_default_trailing_backslash_strips_inline_comment() {
        let s = Schema::parse(r"MSG optional string 'C:\foo\' # trailing").unwrap();
        assert_eq!(s.vars[0].default.as_deref(), Some(r"'C:\foo\'"));
    }

    #[test]
    fn json_default_preserves_inline_hash() {
        let s = Schema::parse(r##"META optional json {"msg":"a # b"} # trailing"##).unwrap();
        assert_eq!(s.vars.len(), 1);
        assert_eq!(s.vars[0].default.as_deref(), Some(r##"{"msg":"a # b"}"##));
    }

    #[test]
    fn duplicate_errors() {
        let r = Schema::parse("FOO optional string\nFOO optional string\n");
        assert!(r.is_err());
    }

    #[test]
    fn unknown_type_errors() {
        let r = Schema::parse("FOO optional floaty\n");
        assert!(r.is_err());
    }

    #[test]
    fn too_few_fields_errors() {
        let r = Schema::parse("FOO optional\n");
        assert!(r.is_err());
    }

    #[test]
    fn required_default_errors() {
        let r = Schema::parse("FOO required string default\n");
        assert!(r.is_err());
    }

    #[test]
    fn strips_byte_order_mark() {
        let s = Schema::parse("\u{feff}FOO optional string\n").unwrap();
        assert_eq!(s.vars.len(), 1);
        assert_eq!(s.vars[0].name, "FOO");
    }

    #[test]
    fn invalid_name_errors() {
        assert!(Schema::parse("1FOO optional string\n").is_err());
        assert!(Schema::parse("FOO-BAR optional string\n").is_err());
    }

    #[test]
    fn invalid_type_default_errors() {
        assert!(Schema::parse("PORT optional port not-a-port\n").is_err());
        assert!(Schema::parse("FLAG optional bool definitely\n").is_err());
        assert!(Schema::parse("N optional int x\n").is_err());
        assert!(Schema::parse("URL optional url example.com\n").is_err());
        assert!(Schema::parse("F optional float not-a-float\n").is_err());
        assert!(Schema::parse("E optional email not-an-email\n").is_err());
        assert!(Schema::parse("U optional uuid not-a-uuid\n").is_err());
        assert!(Schema::parse("H optional host not a host\n").is_err());
        assert!(Schema::parse("I optional ip not-an-ip\n").is_err());
        assert!(Schema::parse("P optional path \u{0}\n").is_err());
        assert!(Schema::parse("D optional date not-a-date\n").is_err());
        assert!(Schema::parse("T optional time not-a-time\n").is_err());
        assert!(Schema::parse("DT optional datetime not-a-datetime\n").is_err());
        assert!(Schema::parse("DU optional duration not-a-duration\n").is_err());
        assert!(Schema::parse("S optional semver not-a-semver\n").is_err());
        assert!(Schema::parse("J optional json not-json\n").is_err());
    }

    #[test]
    fn valid_type_default_accepted() {
        let s = Schema::parse(
            "PORT optional port 8080\nFLAG optional bool false\nN optional int 42\nURL optional url https://example.com/path\nF optional float 3.14\nE optional email user@example.com\nU optional uuid 123e4567-e89b-12d3-a456-426614174000\nH optional host example.com\nI optional ip 127.0.0.1\nV4 optional ipv4 127.0.0.1\nV6 optional ipv6 ::1\nP optional path /tmp/envguard\nD optional date 2024-02-29\nT optional time 23:59:59\nDT optional datetime 2024-01-01T00:00:00Z\nDU optional duration 1h30m\nS optional semver 1.2.3-rc.1+build.5\nJ optional json {\"ok\":true}\n",
        )
        .unwrap();
        assert_eq!(s.vars.len(), 18);
    }

    #[test]
    fn type_name_aliases_accepted() {
        let s = Schema::parse(
            "A optional boolean false\n\
             B optional integer 1\n\
             C optional number 1.5\n\
             D optional uri https://example.com\n\
             E optional guid 123e4567-e89b-12d3-a456-426614174000\n\
             F optional domain example.com\n\
             G optional file /tmp/envguard\n\
             H optional str text\n\
             I optional mail user@example.com\n",
        )
        .unwrap();
        assert_eq!(s.vars.len(), 9);
    }
}
