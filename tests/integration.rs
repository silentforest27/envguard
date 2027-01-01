use std::fs;
use std::process::Command;

fn tmpdir(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("envguard-it-{}", name));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn missing_required_fails() {
    let dir = tmpdir("missing");
    fs::write(dir.join(".env.schema"), "API_KEY required string\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("API_KEY"));
}

#[test]
fn valid_with_defaults_and_print() {
    let dir = tmpdir("valid");
    fs::write(dir.join(".env.schema"), "PORT optional port 8080\nDB required url\n").unwrap();
    fs::write(dir.join(".env"), "DB=https://example.com/db\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .arg("--print")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("PORT=8080"));
    assert!(stdout.contains("DB=https://example.com/db"));
}

#[test]
fn invalid_type_fails() {
    let dir = tmpdir("invalid");
    fs::write(dir.join(".env.schema"), "PORT optional port 8080\n").unwrap();
    fs::write(dir.join(".env"), "PORT=notanumber\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("PORT"));
}

#[test]
fn required_default_is_rejected() {
    let dir = tmpdir("required-default");
    fs::write(dir.join(".env.schema"), "FOO required string default\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("default"));
}

#[test]
fn schema_option_equals_form() {
    let dir = tmpdir("equals");
    fs::write(dir.join(".env.schema"), "PORT optional port 8080\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg(format!("--schema={}", dir.join(".env.schema").display()))
        .arg(format!("--env={}", dir.join(".env").display()))
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("envguard "));
}

#[test]
fn json_success() {
    let dir = tmpdir("json-success");
    fs::write(dir.join(".env.schema"), "PORT optional port 8080\nDB required url\n").unwrap();
    fs::write(dir.join(".env"), "DB=https://example.com/db\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .arg("--json")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"ok\":true"));
    assert!(stdout.contains("\"PORT\":\"8080\""));
    assert!(stdout.contains("\"DB\":\"https://example.com/db\""));
}

#[test]
fn json_failure() {
    let dir = tmpdir("json-failure");
    fs::write(dir.join(".env.schema"), "API_KEY required string\nPORT optional port 8080\n").unwrap();
    fs::write(dir.join(".env"), "PORT=abc\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .arg("--json")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"ok\":false"));
    assert!(stdout.contains("\"var\":\"API_KEY\""));
    assert!(stdout.contains("\"var\":\"PORT\""));
}

#[test]
fn strict_rejects_undeclared_env_variable() {
    let dir = tmpdir("strict-reject");
    fs::write(dir.join(".env.schema"), "FOO optional string\n").unwrap();
    fs::write(dir.join(".env"), "FOO=bar\nBAR=baz\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .arg("--strict")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("BAR"));
    assert!(stderr.contains("not declared in schema"));
}

#[test]
fn strict_accepts_declared_env_variable() {
    let dir = tmpdir("strict-accept");
    fs::write(dir.join(".env.schema"), "FOO optional string\n").unwrap();
    fs::write(dir.join(".env"), "FOO=bar\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .arg("--strict")
        .output()
        .unwrap();
    assert!(out.status.success());
}

#[test]
fn multiple_env_files_merge() {
    let dir = tmpdir("multiple-env");
    fs::write(dir.join(".env.schema"), "FOO optional string\nBAR optional string\n").unwrap();
    fs::write(dir.join("base.env"), "FOO=from-base\nBAR=from-base\n").unwrap();
    fs::write(dir.join("override.env"), "BAR=from-override\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join("base.env"))
        .arg("--env")
        .arg(dir.join("override.env"))
        .arg("--print")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("FOO=from-base"));
    assert!(stdout.contains("BAR=from-override"));
}

#[test]
fn quiet_success_suppresses_success_message() {
    let dir = tmpdir("quiet-success");
    fs::write(dir.join(".env.schema"), "PORT optional port 8080\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .arg("--quiet")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("all variables valid"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.is_empty());
}

#[test]
fn single_quoted_trailing_backslash_preserved() {
    let dir = tmpdir("single-quoted-trailing-backslash");
    fs::write(dir.join(".env.schema"), "FOO optional string\n").unwrap();
    fs::write(dir.join(".env"), "FOO='C:\\foo\\'\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_envguard"))
        .arg("--schema")
        .arg(dir.join(".env.schema"))
        .arg("--env")
        .arg(dir.join(".env"))
        .arg("--print")
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("FOO=C:\\foo\\"), "stdout: {}", stdout);
}
