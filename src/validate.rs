use crate::schema::{Schema, VarType};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub var: String,
    pub message: String,
}

pub fn check_type(ty: &VarType, value: &str) -> Result<(), String> {
    match ty {
        VarType::String => Ok(()),
        VarType::Int => {
            let chars_ok = !value.is_empty()
                && value.bytes().iter().enumerate().all(|(i, &b)| {
                    b.is_ascii_digit() || (i == 0 && (b == b'+' || b == b'-'))
                });
            if chars_ok && value.parse::<i64>().is_ok() {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected int", value))
            }
        }
        VarType::Bool => match value.to_lowercase().as_str() {
            "true" | "false" | "1" | "0" | "yes" | "no" => Ok(()),
            _ => Err(format!("invalid value {:?}: expected bool", value)),
        },
        VarType::Url => {
            let (scheme, rest) = value
                .split_once("://")
                .ok_or_else(|| format!("invalid value {:?}: expected url", value))?;
            let scheme_ok = !scheme.is_empty()
                && scheme
                    .chars()
                    .next()
                    .map(char::is_ascii_alphabetic)
                    .unwrap_or(false)
                && scheme.chars().all(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')
                });
            if !scheme_ok
                || rest.is_empty()
                || value.contains(char::is_whitespace)
            {
                return Err(format!("invalid value {:?}: expected url", value));
            }
            let authority_end = rest
                .find(|c| c == '/' || c == '?' || c == '#')
                .unwrap_or(rest.len());
            let authority = &rest[..authority_end];
            if authority.is_empty() {
                return Err(format!("invalid value {:?}: expected url", value));
            }

            if authority.matches('@').count() > 1 {
                return Err(format!("invalid value {:?}: expected url", value));
            }

            let host_part = match authority.rfind('@') {
                Some(0) => {
                    return Err(format!("invalid value {:?}: expected url", value))
                }
                Some(i) => &authority[i + 1..],
                None => authority,
            };
            if host_part.is_empty() {
                return Err(format!("invalid value {:?}: expected url", value));
            }

            let (host, port, ipv6) = if let Some(after_bracket) = host_part.strip_prefix('[') {
                let close = match after_bracket.find(']') {
                    Some(i) if i > 0 => i,
                    _ => return Err(format!("invalid value {:?}: expected url", value)),
                };
                let host = &after_bracket[..close];
                let remainder = &after_bracket[close + 1..];
                let port = if remainder.is_empty() {
                    ""
                } else if let Some(stripped) = remainder.strip_prefix(':') {
                    if stripped.is_empty() {
                        return Err(format!("invalid value {:?}: expected url", value));
                    }
                    stripped
                } else {
                    return Err(format!("invalid value {:?}: expected url", value));
                };
                if !host.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
                    || !host.contains(':')
                {
                    return Err(format!("invalid value {:?}: expected url", value));
                }
                (host, port, true)
            } else if let Some(colon) = host_part.rfind(':') {
                let host = &host_part[..colon];
                let port = &host_part[colon + 1..];
                if host.is_empty() || host.contains(':') || port.is_empty() {
                    return Err(format!("invalid value {:?}: expected url", value));
                }
                (host, port, false)
            } else {
                (host_part, "", false)
            };

            if host.is_empty() || !valid_host(host, ipv6) {
                return Err(format!("invalid value {:?}: expected url", value));
            }
            if !port.is_empty() {
                if !port.bytes().all(u8::is_ascii_digit) {
                    return Err(format!("invalid value {:?}: expected url", value));
                }
                let n: u32 = port
                    .parse()
                    .map_err(|_| format!("invalid value {:?}: expected url", value))?;
                if !(1..=65535).contains(&n) {
                    return Err(format!("invalid value {:?}: expected url", value));
                }
            }
            Ok(())
        }
        VarType::Port => {
            if value.is_empty() || !value.bytes().all(u8::is_ascii_digit) {
                return Err(format!("invalid value {:?}: expected port (1-65535)", value));
            }
            let n: u32 = value
                .parse()
                .map_err(|_| format!("invalid value {:?}: expected port (1-65535)", value))?;
            if (1..=65535).contains(&n) {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected port (1-65535)", value))
            }
        }
        VarType::Float => {
            if value.is_empty()
                || value.contains(char::is_whitespace)
                || value.contains('_')
                || !value.parse::<f64>().map(|n| n.is_finite()).unwrap_or(false)
            {
                return Err(format!("invalid value {:?}: expected float", value));
            }
            Ok(())
        }
        VarType::Email => {
            if value.is_empty() || value.contains(char::is_whitespace) {
                return Err(format!("invalid value {:?}: expected email", value));
            }
            let parts: Vec<&str> = value.split('@').collect();
            if parts.len() != 2 {
                return Err(format!("invalid value {:?}: expected email", value));
            }
            let (local, domain) = (parts[0], parts[1]);
            if local.is_empty() || domain.is_empty() {
                return Err(format!("invalid value {:?}: expected email", value));
            }
            if local.starts_with('.')
                || local.ends_with('.')
                || local.contains("..")
                || domain.starts_with('.')
                || domain.ends_with('.')
                || domain.contains("..")
                || !domain.contains('.')
            {
                return Err(format!("invalid value {:?}: expected email", value));
            }
            for label in domain.split('.') {
                if label.is_empty()
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-')
                {
                    return Err(format!("invalid value {:?}: expected email", value));
                }
            }
            Ok(())
        }
        VarType::Uuid => {
            if value.len() != 36 {
                return Err(format!("invalid value {:?}: expected uuid", value));
            }
            let bytes = value.as_bytes();
            for (i, &b) in bytes.iter().enumerate() {
                let hyphen_position = matches!(i, 8 | 13 | 18 | 23);
                if hyphen_position {
                    if b != b'-' {
                        return Err(format!("invalid value {:?}: expected uuid", value));
                    }
                } else if !b.is_ascii_hexdigit() {
                    return Err(format!("invalid value {:?}: expected uuid", value));
                }
            }
            Ok(())
        }
        VarType::Host => {
            if value.is_empty() || value.contains(char::is_whitespace) {
                return Err(format!("invalid value {:?}: expected host", value));
            }
            if value.parse::<std::net::IpAddr>().is_ok() {
                return Ok(());
            }
            if valid_host(value, false) {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected host", value))
            }
        }
        VarType::Ip => {
            if value.parse::<std::net::IpAddr>().is_ok() {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected ip", value))
            }
        }
        VarType::Ipv4 => {
            if value.parse::<std::net::Ipv4Addr>().is_ok() {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected ipv4", value))
            }
        }
        VarType::Ipv6 => {
            if value.parse::<std::net::Ipv6Addr>().is_ok() {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected ipv6", value))
            }
        }
        VarType::Path => {
            if value.is_empty() || value.contains('\0') {
                Err(format!("invalid value {:?}: expected path", value))
            } else {
                Ok(())
            }
        }
        VarType::Date => {
            if is_date(value) {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected date", value))
            }
        }
        VarType::Time => {
            if is_time(value) {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected time", value))
            }
        }
        VarType::Datetime => {
            if is_datetime(value) {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected datetime", value))
            }
        }
        VarType::Duration => {
            if is_duration(value) {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected duration", value))
            }
        }
        VarType::Semver => {
            if is_semver(value) {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected semver", value))
            }
        }
        VarType::Json => {
            if is_json(value) {
                Ok(())
            } else {
                Err(format!("invalid value {:?}: expected json", value))
            }
        }
    }
}

fn valid_host(host: &str, ipv6: bool) -> bool {
    if ipv6 {
        if let Some(last_colon) = host.rfind(':') {
            let tail = &host[last_colon + 1..];
            if tail.contains('.') {
                let octets: Vec<&str> = tail.split('.').collect();
                if octets.len() != 4 {
                    return false;
                }
                for octet in octets {
                    if octet.is_empty()
                        || octet.len() > 3
                        || !octet.bytes().all(u8::is_ascii_digit)
                        || (octet.len() > 1 && octet.starts_with('0'))
                    {
                        return false;
                    }
                    if octet.parse::<u8>().is_err() {
                        return false;
                    }
                }
            }
        }
        host.parse::<std::net::Ipv6Addr>().is_ok()
    } else if host.split('.').count() == 4
        && host.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        if host
            .split('.')
            .any(|octet| octet.len() > 1 && octet.starts_with('0'))
        {
            return false;
        }
        host.parse::<std::net::Ipv4Addr>().is_ok()
    } else {
        if host.is_empty() {
            return false;
        }
        let host = host.strip_suffix('.').unwrap_or(host);
        if host.is_empty() || host.len() > 253 {
            return false;
        }

        let labels: Vec<&str> = host.split('.').collect();
        if labels.len() == 4
            && labels
                .iter()
                .all(|label| !label.is_empty() && label.bytes().all(u8::is_ascii_digit))
        {
            if labels
                .iter()
                .any(|octet| octet.len() > 1 && octet.starts_with('0'))
            {
                return false;
            }
            return host.parse::<std::net::Ipv4Addr>().is_ok();
        }

        for label in labels {
            if label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return false;
            }
        }
        true
    }
}

fn is_leap_year(year: u32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn is_date(value: &str) -> bool {
    if value.len() != 10 {
        return false;
    }
    let b = value.as_bytes();
    if b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    for i in [0usize, 1, 2, 3, 5, 6, 8, 9] {
        if !b[i].is_ascii_digit() {
            return false;
        }
    }
    let year = value[0..4].parse::<u32>().unwrap();
    let month = value[5..7].parse::<u32>().unwrap();
    let day = value[8..10].parse::<u32>().unwrap();
    if month == 0 || month > 12 || day == 0 {
        return false;
    }
    let max_day = match month {
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    day <= max_day
}

fn valid_tz_offset(value: &str) -> bool {
    if value == "Z" {
        return true;
    }
    if value.is_empty() {
        return false;
    }
    let (sign, rest) = value.split_at(1);
    if sign != "+" && sign != "-" {
        return false;
    }
    match rest.len() {
        2 => rest.bytes().all(u8::is_ascii_digit) && rest.parse::<u8>().map(|h| h <= 23).unwrap_or(false),
        4 => {
            if !rest.bytes().all(u8::is_ascii_digit) {
                return false;
            }
            let hour = rest[0..2].parse::<u8>().unwrap_or(255);
            let minute = rest[2..4].parse::<u8>().unwrap_or(255);
            hour <= 23 && minute <= 59
        }
        5 => {
            if rest.as_bytes()[2] != b':' {
                return false;
            }
            let hour = rest[0..2].parse::<u8>().unwrap_or(255);
            let minute = rest[3..5].parse::<u8>().unwrap_or(255);
            hour <= 23 && minute <= 59
        }
        _ => false,
    }
}

fn is_time(value: &str) -> bool {
    if value.is_empty() || value.contains(char::is_whitespace) {
        return false;
    }
    let mut base_end = value.len();
    let mut tz = "";
    if value.ends_with('Z') {
        base_end = value.len() - 1;
        tz = "Z";
    } else if let Some(pos) = value[8..].find(|c| c == '+' || c == '-') {
        let pos = pos + 8;
        base_end = pos;
        tz = &value[pos..];
    }
    let base = &value[..base_end];
    if base.len() < 8 {
        return false;
    }
    let b = base.as_bytes();
    if b[2] != b':' || b[5] != b':' {
        return false;
    }
    let hh = &base[0..2];
    let mm = &base[3..5];
    let ss = &base[6..8];
    if !hh.bytes().all(u8::is_ascii_digit)
        || !mm.bytes().all(u8::is_ascii_digit)
        || !ss.bytes().all(u8::is_ascii_digit)
    {
        return false;
    }
    let hour = hh.parse::<u8>().unwrap_or(255);
    let minute = mm.parse::<u8>().unwrap_or(255);
    let second = ss.parse::<u8>().unwrap_or(255);
    if hour > 23 || minute > 59 || second > 59 {
        return false;
    }
    if base.len() > 8 {
        if b[8] != b'.' {
            return false;
        }
        let frac = &base[9..];
        if frac.is_empty() || !frac.bytes().all(u8::is_ascii_digit) {
            return false;
        }
    }
    if !tz.is_empty() && !valid_tz_offset(tz) {
        return false;
    }
    true
}

fn is_datetime(value: &str) -> bool {
    if value.is_empty() || value.contains(char::is_whitespace) && !value.contains(' ') {
        // Allow a single separating space between date and time.
    }
    if value.len() < 19 {
        return false;
    }
    let sep = value.as_bytes()[10];
    if sep != b'T' && sep != b't' && sep != b' ' {
        return false;
    }
    let date = &value[..10];
    let time = &value[11..];
    is_date(date) && is_time(time)
}

fn is_duration(value: &str) -> bool {
    if value.is_empty() || value.contains(char::is_whitespace) {
        return false;
    }
    let chars: Vec<char> = value.chars().collect();
    let mut i = 0;
    let mut seen_unit = false;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            return false;
        }
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i < chars.len() && chars[i] == '.' {
            i += 1;
            if i >= chars.len() || !chars[i].is_ascii_digit() {
                return false;
            }
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
        }
        let unit_start = i;
        if i < chars.len() && chars[i] == 'm' && i + 1 < chars.len() && chars[i + 1] == 's' {
            i += 2;
        } else if i < chars.len() && matches!(chars[i], 's' | 'm' | 'h' | 'd' | 'w') {
            i += 1;
        } else {
            return false;
        }
        if unit_start == i {
            return false;
        }
        seen_unit = true;
    }
    seen_unit
}

fn valid_core_number(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(u8::is_ascii_digit)
        && (value == "0" || !value.starts_with('0'))
}

fn valid_prerelease_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && if value.bytes().all(u8::is_ascii_digit) {
            value == "0" || !value.starts_with('0')
        } else {
            true
        }
}

fn valid_build_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_semver(value: &str) -> bool {
    if value.is_empty() || value.contains(char::is_whitespace) {
        return false;
    }
    let (core_and_pre, build) = match value.split_once('+') {
        Some((left, right)) => (left, Some(right)),
        None => (value, None),
    };
    if let Some(build) = build {
        if build.is_empty() || !build.split('.').all(valid_build_identifier) {
            return false;
        }
    }
    let (core, pre) = match core_and_pre.split_once('-') {
        Some((left, right)) => (left, Some(right)),
        None => (core_and_pre, None),
    };
    let core_parts: Vec<&str> = core.split('.').collect();
    if core_parts.len() != 3 || !core_parts.iter().all(|part| valid_core_number(part)) {
        return false;
    }
    if let Some(pre) = pre {
        if pre.is_empty() || !pre.split('.').all(valid_prerelease_identifier) {
            return false;
        }
    }
    true
}

struct JsonParser<'a> {
    chars: Vec<char>,
    pos: usize,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
            _marker: std::marker::PhantomData,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self) -> bool {
        self.skip_ws();
        if self.pos >= self.chars.len() {
            return false;
        }
        match self.chars[self.pos] {
            '{' => self.parse_object(),
            '[' => self.parse_array(),
            '"' => self.parse_string(),
            't' => self.parse_literal("true"),
            'f' => self.parse_literal("false"),
            'n' => self.parse_literal("null"),
            '-' | '+' | '0'..='9' => self.parse_number(),
            _ => false,
        }
    }

    fn parse_literal(&mut self, literal: &str) -> bool {
        let expected: Vec<char> = literal.chars().collect();
        if self.pos + expected.len() > self.chars.len() {
            return false;
        }
        if self.chars[self.pos..self.pos + expected.len()] != expected {
            return false;
        }
        self.pos += expected.len();
        true
    }

    fn parse_string(&mut self) -> bool {
        if self.pos >= self.chars.len() || self.chars[self.pos] != '"' {
            return false;
        }
        self.pos += 1;
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            if c == '"' {
                self.pos += 1;
                return true;
            }
            if c == '\\' {
                self.pos += 1;
                if self.pos >= self.chars.len() {
                    return false;
                }
                match self.chars[self.pos] {
                    '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' => self.pos += 1,
                    'u' => {
                        self.pos += 1;
                        for _ in 0..4 {
                            if self.pos >= self.chars.len()
                                || !self.chars[self.pos].is_ascii_hexdigit()
                            {
                                return false;
                            }
                            self.pos += 1;
                        }
                    }
                    _ => return false,
                }
            } else if (c as u32) < 0x20 {
                return false;
            } else {
                self.pos += 1;
            }
        }
        false
    }

    fn parse_number(&mut self) -> bool {
        let start = self.pos;
        if self.pos < self.chars.len() && (self.chars[self.pos] == '-' || self.chars[self.pos] == '+') {
            self.pos += 1;
        }
        let int_start = self.pos;
        while self.pos < self.chars.len() && self.chars[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos == int_start {
            return false;
        }
        if int_start == start + 1 && self.chars[start] == '0' && self.pos > int_start + 1 {
            // leading zero is invalid unless the integer is exactly 0
            // (handled below by checking the first digit run length)
        }
        // Reject leading zeros for multi-digit integers.
        if self.pos - int_start > 1 && self.chars[int_start] == '0' {
            return false;
        }
        if self.pos < self.chars.len() && self.chars[self.pos] == '.' {
            self.pos += 1;
            let frac_start = self.pos;
            while self.pos < self.chars.len() && self.chars[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return false;
            }
        }
        if self.pos < self.chars.len() && (self.chars[self.pos] == 'e' || self.chars[self.pos] == 'E') {
            self.pos += 1;
            if self.pos < self.chars.len() && (self.chars[self.pos] == '+' || self.chars[self.pos] == '-') {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.pos < self.chars.len() && self.chars[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return false;
            }
        }
        true
    }

    fn parse_array(&mut self) -> bool {
        if self.pos >= self.chars.len() || self.chars[self.pos] != '[' {
            return false;
        }
        self.pos += 1;
        self.skip_ws();
        if self.pos < self.chars.len() && self.chars[self.pos] == ']' {
            self.pos += 1;
            return true;
        }
        loop {
            if !self.parse_value() {
                return false;
            }
            self.skip_ws();
            if self.pos >= self.chars.len() {
                return false;
            }
            if self.chars[self.pos] == ',' {
                self.pos += 1;
                continue;
            }
            if self.chars[self.pos] == ']' {
                self.pos += 1;
                return true;
            }
            return false;
        }
    }

    fn parse_object(&mut self) -> bool {
        if self.pos >= self.chars.len() || self.chars[self.pos] != '{' {
            return false;
        }
        self.pos += 1;
        self.skip_ws();
        if self.pos < self.chars.len() && self.chars[self.pos] == '}' {
            self.pos += 1;
            return true;
        }
        loop {
            if !self.parse_string() {
                return false;
            }
            self.skip_ws();
            if self.pos >= self.chars.len() || self.chars[self.pos] != ':' {
                return false;
            }
            self.pos += 1;
            if !self.parse_value() {
                return false;
            }
            self.skip_ws();
            if self.pos >= self.chars.len() {
                return false;
            }
            if self.chars[self.pos] == ',' {
                self.pos += 1;
                self.skip_ws();
                continue;
            }
            if self.chars[self.pos] == '}' {
                self.pos += 1;
                return true;
            }
            return false;
        }
    }
}

fn is_json(value: &str) -> bool {
    let mut parser = JsonParser::new(value);
    if !parser.parse_value() {
        return false;
    }
    parser.skip_ws();
    parser.pos == parser.chars.len()
}

pub fn validate(schema: &Schema, env: &BTreeMap<String, String>) -> Vec<Issue> {
    let mut issues = Vec::new();
    for spec in &schema.vars {
        let val = env.get(&spec.name).cloned().or_else(|| spec.default.clone());
        match val {
            None => {
                if spec.required {
                    issues.push(Issue {
                        var: spec.name.clone(),
                        message: "missing required variable".to_string(),
                    });
                }
            }
            Some(v) => {
                if let Err(e) = check_type(&spec.ty, &v) {
                    issues.push(Issue {
                        var: spec.name.clone(),
                        message: e,
                    });
                }
            }
        }
    }
    issues
}

pub fn resolved_values(schema: &Schema, env: &BTreeMap<String, String>) -> Vec<(String, Option<String>)> {
    schema
        .vars
        .iter()
        .map(|s| {
            let v = env.get(&s.name).cloned().or_else(|| s.default.clone());
            (s.name.clone(), v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Schema;

    #[test]
    fn missing_required() {
        let s = Schema::parse("API_KEY required string").unwrap();
        let env = BTreeMap::new();
        let issues = validate(&s, &env);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].var, "API_KEY");
    }

    #[test]
    fn default_used() {
        let s = Schema::parse("PORT optional port 8080").unwrap();
        let env = BTreeMap::new();
        let issues = validate(&s, &env);
        assert!(issues.is_empty());
    }

    #[test]
    fn type_mismatch() {
        let s = Schema::parse("PORT optional port 8080").unwrap();
        let mut env = BTreeMap::new();
        env.insert("PORT".into(), "abc".into());
        let issues = validate(&s, &env);
        assert_eq!(issues.len(), 1);
    }

    #[test]
    fn bool_and_url_ok() {
        let s = Schema::parse(r#"D required url
B required bool"#).unwrap();
        let mut env = BTreeMap::new();
        env.insert("D".into(), "https://x/y".into());
        env.insert("B".into(), "true".into());
        assert!(validate(&s, &env).is_empty());
    }

    #[test]
    fn float_ok_and_invalid() {
        let s = Schema::parse("F required float").unwrap();
        for value in ["3.14", "-2.5", "1e3"] {
            let mut env = BTreeMap::new();
            env.insert("F".into(), value.into());
            assert!(validate(&s, &env).is_empty(), "{} should be valid", value);
        }
        for value in ["", "abc", "NaN", "inf", "1_000", "1_000.0"] {
            let mut env = BTreeMap::new();
            env.insert("F".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
    }

    #[test]
    fn email_ok_and_invalid() {
        let s = Schema::parse("E required email").unwrap();
        for value in ["user@example.com", "a.b+c@sub.example.co.uk", "x@y.io"] {
            let mut env = BTreeMap::new();
            env.insert("E".into(), value.into());
            assert!(validate(&s, &env).is_empty(), "{} should be valid", value);
        }
        for value in [
            "",
            "not-an-email",
            "missing-at",
            "a@@b.com",
            "@example.com",
            "user@",
            "user@example",
            "user@.com",
            "user@example.",
            "user@ex..com",
            "user name@example.com",
        ] {
            let mut env = BTreeMap::new();
            env.insert("E".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
    }

    #[test]
    fn uuid_ok_and_invalid() {
        let s = Schema::parse("U required uuid").unwrap();
        for value in [
            "123e4567-e89b-12d3-a456-426614174000",
            "00000000-0000-0000-0000-000000000000",
            "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(validate(&s, &env).is_empty(), "{} should be valid", value);
        }
        for value in [
            "",
            "123e4567-e89b-12d3-a456",
            "123e4567e89b12d3a456426614174000",
            "123e4567-e89b-12d3-a456-42661417400g",
            "123e4567-e89b-12d3-a456-426614174000-extra",
            "gggggggg-gggg-gggg-gggg-gggggggggggg",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
    }

    #[test]
    fn url_requires_scheme_and_nonempty_value() {
        let s = Schema::parse("U required url").unwrap();
        for value in [
            "://host",
            "http://",
            "not-a-url",
            "http://example.com/path with space",
            "http://:8080",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
        let mut env = BTreeMap::new();
        env.insert("U".into(), "https://example.com/path".into());
        assert!(validate(&s, &env).is_empty());
    }

    #[test]
    fn url_rejects_malformed_components() {
        let s = Schema::parse("U required url").unwrap();
        for value in [
            "http://example.com:",
            "http://example.com:abc",
            "http://example.com:0",
            "http://example.com:70000",
            "http://[::1",
            "http://[]",
            "http://example.com::80",
            "http://@example.com",
            "http://example.com@",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
        for value in [
            "http://example.com",
            "https://example.com/path",
            "http://[::1]:8080/path",
            "http://[::1]",
            "http://localhost:3000",
            "http://127.0.0.1:8080",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(validate(&s, &env).is_empty(), "{} should be valid", value);
        }
    }

    #[test]
    fn url_rejects_malformed_hosts() {
        let s = Schema::parse("U required url").unwrap();
        for value in [
            "http://example..com",
            "http://-example.com",
            "http://example-.com",
            "http://.example.com",
            "http://999.999.999.999",
            "http:///path",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
        for value in [
            "http://example.com.",
            "http://example.com",
            "http://a_b.example.com",
            "http://[::1]",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(validate(&s, &env).is_empty(), "{} should be valid", value);
        }
    }

    #[test]
    fn url_rejects_leading_zero_ip_literals() {
        let s = Schema::parse("U required url").unwrap();
        for value in [
            "http://01.2.3.4",
            "http://1.02.3.4",
            "http://[::ffff:01.2.3.4]",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
        for value in ["http://1.2.3.4", "http://[::ffff:1.2.3.4]"] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(validate(&s, &env).is_empty(), "{} should be valid", value);
        }
    }

    #[test]
    fn url_rejects_leading_zero_and_invalid_ipv4_with_trailing_dot() {
        let s = Schema::parse("U required url").unwrap();
        for value in [
            "http://01.2.3.4./path",
            "http://1.02.3.4./path",
            "http://999.999.999.999./path",
        ] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
        for value in ["http://1.2.3.4./path", "http://01.example.com./path"] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(validate(&s, &env).is_empty(), "{} should be valid", value);
        }
    }

    #[test]
    fn url_rejects_multiple_at_signs() {
        let s = Schema::parse("U required url").unwrap();
        let mut env = BTreeMap::new();
        env.insert("U".into(), "http://user@@example.com".into());
        assert!(!validate(&s, &env).is_empty());
    }

    #[test]
    fn url_rejects_invalid_scheme_chars() {
        let s = Schema::parse("U required url").unwrap();
        for value in ["http_://example.com", "a_b://example.com"] {
            let mut env = BTreeMap::new();
            env.insert("U".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{} should be invalid", value);
        }
    }

    #[test]
    fn host_ip_ok_and_invalid() {
        let s = Schema::parse("H required host\nI required ip\nV4 required ipv4\nV6 required ipv6").unwrap();
        for (ty, values) in [
            ("H", vec!["example.com", "a_b.example.com.", "127.0.0.1", "::1"]),
            ("I", vec!["127.0.0.1", "::1"]),
            ("V4", vec!["127.0.0.1"]),
            ("V6", vec!["::1"]),
        ] {
            for value in values {
                let mut env = BTreeMap::new();
                env.insert(ty.into(), value.into());
                assert!(validate(&s, &env).is_empty(), "{} {} should be valid", ty, value);
            }
        }
        for (ty, values) in [
            ("H", vec!["", "bad host", "999.999.999.999", "::ffff:01.2.3.4"]),
            ("I", vec!["", "example.com", "999.999.999.999"]),
            ("V4", vec!["", "::1", "999.999.999.999"]),
            ("V6", vec!["", "127.0.0.1"]),
        ] {
            for value in values {
                let mut env = BTreeMap::new();
                env.insert(ty.into(), value.into());
                assert!(!validate(&s, &env).is_empty(), "{} {} should be invalid", ty, value);
            }
        }
    }

    #[test]
    fn path_ok_and_invalid() {
        let s = Schema::parse("P required path").unwrap();
        let mut env = BTreeMap::new();
        env.insert("P".into(), "/tmp/envguard".into());
        assert!(validate(&s, &env).is_empty());
        for value in ["", "/tmp/env\0guard"] {
            let mut env = BTreeMap::new();
            env.insert("P".into(), value.into());
            assert!(!validate(&s, &env).is_empty(), "{:?} should be invalid", value);
        }
    }
}
