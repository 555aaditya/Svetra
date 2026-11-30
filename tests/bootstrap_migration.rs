//! `compile` writes the schema as a migration so `supabase db reset` loads it on any Supabase
//! CLI, and only while no other migration exists (docs/compiler.md).

use std::process::Command;

const DESIGN: &str = r#"svetra: "0.1"
system: App
entities:
  Profile:
    fields:
      id:    { type: uuid, primary: true }
      owner: { type: user, required: true, unique: true }
      name:  { type: text, required: true }
policies:
  own_profile:
    on: Profile
    allow: [select, insert, update]
    when: "owner == auth.user"
"#;

fn project(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("svetra-bootstrap-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("svetra.yaml"), DESIGN).unwrap();
    dir
}

fn compile(dir: &std::path::Path) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_svetra"))
        .arg("compile")
        .current_dir(dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

const MIGRATION: &str = "supabase/migrations/00000000000000_svetra.sql";

#[test]
fn compile_writes_the_schema_as_a_migration() {
    let dir = project("fresh");
    let stdout = compile(&dir);
    assert!(stdout.contains(&format!("wrote {MIGRATION}")), "{stdout}");
    let schema = std::fs::read_to_string(dir.join("supabase/schemas/svetra.sql")).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join(MIGRATION)).unwrap(),
        schema
    );
}

#[test]
fn compile_rewrites_its_own_migration_but_not_next_to_another() {
    let dir = project("other");
    compile(&dir);
    // Our own file alone: still rewritten on the next compile.
    std::fs::write(dir.join(MIGRATION), "stale").unwrap();
    compile(&dir);
    assert_ne!(
        std::fs::read_to_string(dir.join(MIGRATION)).unwrap(),
        "stale"
    );
    // Another migration: the schema has shipped through migrations, so ours is left alone.
    std::fs::write(
        dir.join("supabase/migrations/20260101000000_shipped.sql"),
        "-- shipped",
    )
    .unwrap();
    std::fs::write(dir.join(MIGRATION), "frozen").unwrap();
    let stdout = compile(&dir);
    assert!(!stdout.contains(MIGRATION), "{stdout}");
    assert_eq!(
        std::fs::read_to_string(dir.join(MIGRATION)).unwrap(),
        "frozen"
    );
}

#[test]
fn check_reports_a_stale_migration() {
    let dir = project("check");
    compile(&dir);
    std::fs::write(dir.join(MIGRATION), "edited").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_svetra"))
        .args(["compile", "--check"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains(&format!("out of date: {MIGRATION}")));
}

#[test]
fn a_unique_owner_skips_the_create_checks_it_would_fail_for_the_wrong_reason() {
    let dir = project("unique");
    compile(&dir);
    let tests = std::fs::read_to_string(dir.join("supabase/tests/svetra.test.sql")).unwrap();
    assert!(
        tests.contains("create Profile c: a column that must be unique"),
        "{tests}"
    );
    assert!(!tests.contains("'allowed', 'alice can create Profile c'"));
}

#[test]
fn config_jsonc_gets_the_settings_applied_alongside_the_migration() {
    let dir = project("jsonc");
    std::fs::write(
        dir.join("svetra.yaml"),
        DESIGN.replace("entities:", "auth:\n  sign_in: [email]\nentities:"),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("supabase")).unwrap();
    std::fs::write(dir.join("supabase/config.jsonc"), "{}").unwrap();
    let stdout = compile(&dir);
    assert!(
        stdout.contains("updated the settings in supabase/config.jsonc"),
        "{stdout}"
    );
    assert!(!stdout.contains("Run `supabase init`"), "{stdout}");
    let config = std::fs::read_to_string(dir.join("supabase/config.jsonc")).unwrap();
    assert!(
        config.contains("\"minimum_password_length\": 10"),
        "{config}"
    );
    assert!(
        dir.join("supabase/migrations/00000000000000_svetra.sql")
            .exists()
    );
}
