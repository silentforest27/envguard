use envguard::{load_dotenv, validate, resolved_values};
use std::collections::BTreeMap;
use std::process;

fn print_help() {
    println!("envguard - validate environment variables against a schema");
    println!();
    println!("Usage: envguard [--schema FILE] [--env FILE]... [--print] [--json] [--strict] [--quiet]");
    println!();
    println!("  --schema FILE   schema file (default .env.schema)");
    println!("  --env FILE      env file (default .env; missing file is ok; may be repeated)");
    println!("  --print         print resolved values");
    println!("  --json          print machine-readable JSON result");
    println!("  --strict        reject variables in the env file not declared in the schema");
    println!("  --quiet, -q     suppress the success message");
    println!("  --version       print version and exit");
    println!("  -h, --help      show this help");
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut schema_path = String::from(".env.schema");
    let mut env_paths: Vec<String> = Vec::new();
    let mut print = false;
    let mut json = false;
    let mut strict = false;
    let mut quiet = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--schema" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("envguard: --schema requires a value");
                    process::exit(2);
                }
                if args[i].is_empty() {
                    eprintln!("envguard: --schema requires a non-empty value");
                    process::exit(2);
                }
                schema_path = args[i].clone();
            }
            arg if arg.starts_with("--schema=") => {
                let value = arg["--schema=".len()..].to_string();
                if value.is_empty() {
                    eprintln!("envguard: --schema requires a non-empty value");
                    process::exit(2);
                }
                schema_path = value;
            }
            "--env" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("envguard: --env requires a value");
                    process::exit(2);
                }
                if args[i].is_empty() {
                    eprintln!("envguard: --env requires a non-empty value");
                    process::exit(2);
                }
                env_paths.push(args[i].clone());
            }
            arg if arg.starts_with("--env=") => {
                let value = arg["--env=".len()..].to_string();
                if value.is_empty() {
                    eprintln!("envguard: --env requires a non-empty value");
                    process::exit(2);
                }
                env_paths.push(value);
            }
            "--print" => print = true,
            "--json" => json = true,
            "--strict" => strict = true,
            "--quiet" | "-q" => quiet = true,
            "--version" => {
                println!("envguard {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "-h" | "--help" => {
                print_help();
                return;
            }
            other => {
                eprintln!("envguard: unknown argument '{}'", other);
                process::exit(2);
            }
        }
        i += 1;
    }

    if env_paths.is_empty() {
        env_paths.push(String::from(".env"));
    }

    let schema = match envguard::Schema::from_file(std::path::Path::new(&schema_path)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("envguard: {}", e);
            process::exit(2);
        }
    };

    let mut dotenv: BTreeMap<String, String> = BTreeMap::new();
    for env_path in &env_paths {
        let parsed = match load_dotenv(std::path::Path::new(env_path)) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("envguard: {}", e);
                process::exit(2);
            }
        };
        for (key, value) in parsed {
            dotenv.insert(key, value);
        }
    }
    let mut env: BTreeMap<String, String> = dotenv.clone();
    for (k, v) in std::env::vars() {
        env.insert(k, v);
    }

    let mut issues = validate(&schema, &env);
    if strict {
        for key in dotenv.keys() {
            if !schema.vars.iter().any(|var| var.name == *key) {
                issues.push(envguard::Issue {
                    var: key.clone(),
                    message: "not declared in schema".to_string(),
                });
            }
        }
    }
    if json {
        let mut values = String::from("{");
        let rv = resolved_values(&schema, &env);
        for (idx, (name, val)) in rv.iter().enumerate() {
            if idx > 0 {
                values.push(',');
            }
            values.push('"');
            values.push_str(&json_escape(name));
            values.push_str("\":");
            match val {
                Some(v) => {
                    values.push('"');
                    values.push_str(&json_escape(v));
                    values.push('"');
                }
                None => values.push_str("null"),
            }
        }
        values.push('}');

        let mut issues_json = String::from("[");
        for (idx, issue) in issues.iter().enumerate() {
            if idx > 0 {
                issues_json.push(',');
            }
            issues_json.push_str(&format!(
                "{{\"var\":\"{}\",\"message\":\"{}\"}}",
                json_escape(&issue.var),
                json_escape(&issue.message)
            ));
        }
        issues_json.push(']');

        println!(
            "{{\"ok\":{},\"issues\":{},\"values\":{}}}",
            issues.is_empty(),
            issues_json,
            values
        );
    } else if print {
        for (name, val) in resolved_values(&schema, &env) {
            match val {
                Some(v) => println!("{}={}", name, v),
                None => println!("{}=<unset>", name),
            }
        }
    }
    if issues.is_empty() {
        if !print && !json && !quiet {
            println!("envguard: all variables valid");
        }
        process::exit(0);
    } else {
        if !json {
            for issue in &issues {
                eprintln!("{}: {}", issue.var, issue.message);
            }
        }
        process::exit(1);
    }
}
