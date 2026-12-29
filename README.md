# envguard

`envguard` is a small, dependency-free Rust CLI and library that validates
environment variables against a declarative schema before your application
starts. It catches missing required variables and type mismatches early,
loads values from a `.env` file, and applies defaults.

## Features

- Required and optional variables
- Type checking: `string`, `int`, `bool`, `url`, `port`, `float`, `email`, `uuid`, `host`, `ip`, `port`, `float`, `email`, `uuid`, `host`, `ip`, `ipv4`, `ipv6`, `path`, `date`, `time`, `datetime`, `duration`, `semver`, `json` (common aliases such as `str`, `text`, `boolean`, `integer`, `number`, `uri`, `guid`, `mail`, `domain`, and `file` are also accepted)
- Default values for optional variables
- Default values are type-checked when the schema is parsed
- Loads `.env` files (with optional `export` prefix and quoted values)
- Process environment overrides `.env` values
- Clear diagnostics and non-zero exit code on failure
- Usable as a library (`envguard` crate) or as a CLI
- Optional machine-readable JSON output (`--json`)

## Schema format

One variable per line, whitespace-separated fields:

```
# name required|optional type [default]
DATABASE_URL required url
PORT optional port 8080
DEBUG optional bool false
API_KEY required string
MAX_RETRIES optional int 3
THRESHOLD optional float 0.5
CONTACT_EMAIL optional email ops@example.com
REQUEST_ID optional uuid 123e4567-e89b-12d3-a456-426614174000
HOST optional host example.com
ADDRESS optional ip 127.0.0.1
CONFIG_PATH optional path /etc/envguard/config.toml
START_DATE optional date 2024-01-01
START_TIME optional time 09:30:00
STARTED_AT optional datetime 2024-01-01T09:30:00Z
TIMEOUT optional duration 30s
VERSION optional semver 1.2.3
METADATA optional json {"ok":true}
```

Lines starting with `#` and blank lines are ignored. Inline comments (a `#`
preceded by whitespace) are also ignored. Duplicate variable names
are rejected.

The `host` type accepts a hostname or IP address. The `ip` type accepts an
IPv4 or IPv6 address; `ipv4` and `ipv6` restrict the accepted family. Common
aliases such as `hostname`, `ipaddr`, `ip4`, and `ip6` are also accepted.

The `path` type accepts a nonempty filesystem path string. It rejects strings
containing a NUL byte.

The `date` type accepts an ISO 8601 calendar date (`YYYY-MM-DD`). The `time`
type accepts `HH:MM:SS` with an optional fractional part and timezone offset.
The `datetime` type accepts an ISO 8601 date and time separated by `T` or a
space. The `duration` type accepts Go-style durations such as `30s`, `5m`,
`1h30m`, or `500ms`. The `semver` type accepts semantic version strings.
The `json` type accepts a JSON value.

## Usage

Create a schema file (default `.env.schema`) and optionally a `.env` file:

```
# .env.schema
DATABASE_URL required url
PORT optional port 8080
```

```
# .env
DATABASE_URL=https://example.com/db
```

Run:

```
envguard
```

On success:

```
envguard: all variables valid
```

On failure (exit code 1):

```
PORT: invalid value "abc": expected port (1-65535)
API_KEY: missing required variable
```

### Options

```
envguard [--schema FILE] [--env FILE]... [--print] [--json] [--strict] [--quiet]
```

- `--schema FILE`  schema file (default `.env.schema`)
- `--env FILE`     env file (default `.env`; missing file is not an error); may be specified more than once, with later files overriding earlier ones
- `--print`        print resolved values (name=value or name=<unset>)
- `--json`         print a machine-readable JSON object with `ok`, `issues`, and `values`
- `--strict`       reject variables present in the env file but not declared in the schema
- `--quiet, -q`    suppress the success message
- `--version`      print version and exit
- `-h, --help`     show help

### Library usage

```rust
use envguard::{Schema, validate, load_dotenv, parse_dotenv};
use std::collections::BTreeMap;

let schema = Schema::parse("PORT optional port 8080\n").unwrap();
let mut env = BTreeMap::new();
env.insert("PORT".into(), "9090".into());
let issues = validate(&schema, &env);
assert!(issues.is_empty());

let parsed = parse_dotenv("PORT=9090\n").unwrap();
assert_eq!(parsed.get("PORT").map(String::as_str), Some("9090"));
```

## Build and test

```
cargo build
cargo test
```

No external dependencies are required.
