use serde_json::{Value, json};
use std::process::Command;
use svetra::inspect::{Severity, findings, query, redact};

fn leaky() -> Value {
    serde_json::from_str(include_str!("fixtures/check/leaky_app.json")).unwrap()
}

fn svetra(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_svetra"))
        .args(args)
        .output()
        .unwrap()
}

/// The snapshot was taken from tests/pg/check/leaky_app.sql applied to PostgreSQL 16 with the
/// Supabase stand-in; scripts/pg-check.sh takes it again and compares with the same golden file.
#[test]
fn every_planted_leak_is_found_and_matches_the_golden_file() {
    let out = svetra(&[
        "check",
        "--snapshot",
        "tests/fixtures/check/leaky_app.json",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(1), "critical findings exit 1");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        include_str!("golden/leaky_app.check.json")
    );
    let found: Vec<(&str, String)> = findings(&leaky())
        .into_iter()
        .map(|f| (f.kind, f.object))
        .collect();
    for (kind, object) in [
        ("rls_off", "public.orders"),
        ("open_write", "public.comments"),
        ("view_bypass", "public.user_emails"),
        ("view_bypass", "public.order_totals"),
        ("open_read", "public.posts"),
        ("signed_in_write", "public.notes"),
        ("user_metadata", "public.notes"),
        ("definer_function", "public.make_admin(target uuid)"),
        ("mutable_search_path", "public.make_admin(target uuid)"),
        ("no_policy", "public.audit"),
    ] {
        assert!(
            found.iter().any(|(k, o)| *k == kind && o == object),
            "{kind} on {object}: {found:?}"
        );
    }
    assert!(
        found.iter().all(|(_, o)| !o.contains("private_stuff")),
        "unreachable tables aren't reported"
    );
}

#[test]
fn severities_follow_the_spec() {
    let all = findings(&leaky());
    let sev = |kind: &str, object: &str| {
        all.iter()
            .find(|f| f.kind == kind && f.object == object)
            .unwrap()
            .severity
    };
    assert_eq!(sev("rls_off", "public.orders"), Severity::Critical);
    assert_eq!(sev("view_bypass", "public.user_emails"), Severity::Critical);
    assert_eq!(sev("view_bypass", "public.order_totals"), Severity::Warning);
    assert_eq!(
        sev("definer_function", "public.make_admin(target uuid)"),
        Severity::Warning
    );
    // Most severe first.
    assert!(all.windows(2).all(|w| w[0].severity <= w[1].severity));
}

#[test]
fn a_function_only_signed_in_people_can_call_is_a_note() {
    let snap = json!({ "tables": [], "policies": [], "views": [], "functions": [
        { "schema": "public", "name": "transfer", "args": "", "security_definer": true, "search_path_set": true,
          "anon_execute": false, "authenticated_execute": true }
    ]});
    let f = findings(&snap);
    assert_eq!(f.len(), 1);
    assert_eq!(
        (f[0].kind, f[0].severity),
        ("definer_function", Severity::Info)
    );
}

#[test]
fn roles_as_a_postgres_array_literal_count_too() {
    let snap = json!({ "tables": [], "views": [], "functions": [], "policies": [
        { "schema": "public", "table": "t", "name": "p", "permissive": "PERMISSIVE", "roles": "{public}",
          "cmd": "SELECT", "using": "true", "check": null }
    ]});
    assert_eq!(findings(&snap)[0].kind, "open_read");
}

#[test]
fn the_query_only_reads() {
    let q = query(&["public".into(), "api".into()]);
    assert!(q.starts_with("select json_build_object("));
    assert!(!q.contains(';'), "one statement");
    for word in [
        "insert into",
        "update ",
        "delete from",
        "create ",
        "drop ",
        "alter ",
        "grant ",
        "truncate",
    ] {
        assert!(!q.to_lowercase().contains(word), "{word}");
    }
    assert!(q.contains("in ('public', 'api')"));
}

#[test]
fn passwords_are_never_printed() {
    assert_eq!(
        redact("postgresql://postgres:s3cret@db.x.supabase.co:5432/postgres"),
        "postgresql://postgres:***@db.x.supabase.co:5432/postgres"
    );
    assert_eq!(
        redact("postgresql://localhost/db"),
        "postgresql://localhost/db"
    );
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(svetra(&["check"]).status.code(), Some(2));
    let bad = std::env::temp_dir().join(format!("svetra-bad-snapshot-{}.json", std::process::id()));
    std::fs::write(&bad, "not json").unwrap();
    assert_eq!(
        svetra(&["check", "--snapshot", bad.to_str().unwrap()])
            .status
            .code(),
        Some(2)
    );
    let q = svetra(&["check", "--print-query"]);
    assert_eq!(q.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&q.stdout).starts_with("select json_build_object("));
}

#[test]
fn an_open_insert_is_a_warning_not_a_critical_write() {
    let policy = |roles: Value, cmd: &str| {
        json!({ "tables": [], "views": [], "functions": [], "policies": [
            { "schema": "public", "table": "contact", "name": "p", "permissive": "PERMISSIVE",
              "roles": roles, "cmd": cmd, "using": null, "check": "true" }
        ]})
    };
    let f = findings(&policy(json!(["anon"]), "INSERT"));
    assert_eq!(
        (f[0].kind, f[0].severity),
        ("open_insert", Severity::Warning)
    );
    assert!(f[0].message.contains("add rows"), "{}", f[0].message);
    // An open insert for signed-in people is ordinary: nothing to report.
    assert!(findings(&policy(json!(["authenticated"]), "INSERT")).is_empty());
}

#[test]
fn a_policy_named_for_the_backend_gets_the_service_role_wording() {
    let policy = |name: &str, roles: Value| {
        json!({ "tables": [], "views": [], "functions": [], "policies": [
            { "schema": "public", "table": "sessions", "name": name, "permissive": "PERMISSIVE",
              "roles": roles, "cmd": "ALL", "using": "true", "check": "true" }
        ]})
    };
    // Same kind and severity either way; only the explanation and the fix change.
    let f = findings(&policy("Service role manages sessions", json!(["public"])));
    assert_eq!(
        (f[0].kind, f[0].severity),
        ("open_write", Severity::Critical)
    );
    assert!(
        f[0].message.contains("no `to service_role`"),
        "{}",
        f[0].message
    );
    assert!(f[0].fix.starts_with("Delete the policy"), "{}", f[0].fix);
    let g = findings(&policy("anyone_edits", json!(["public"])));
    assert_eq!(
        (g[0].kind, g[0].severity),
        ("open_write", Severity::Critical)
    );
    assert!(!g[0].message.contains("service role"), "{}", g[0].message);
    assert!(g[0].fix.starts_with("Replace `true`"), "{}", g[0].fix);
    // Signed-in people: the same wording on the warning.
    let h = findings(&policy("System can manage", json!(["authenticated"])));
    assert_eq!(h[0].kind, "signed_in_write");
    assert!(h[0].fix.starts_with("Delete the policy"));
    // Listing service_role among the roles is not given the wording, and not reported alone.
    assert!(
        findings(&policy(
            "Service role manages sessions",
            json!(["service_role"])
        ))
        .is_empty()
    );
    let k = findings(&policy(
        "Service role manages sessions",
        json!(["service_role", "anon"]),
    ));
    assert!(!k[0].message.contains("no `to service_role`"));
}

/// PostgreSQL rejects `alter view` on a materialized view, and it has no `security_invoker`, so
/// the advice for one must be to revoke access.
#[test]
fn a_materialized_view_is_told_to_revoke_not_to_alter_view() {
    let view = |materialized: bool| {
        json!({ "tables": [], "policies": [], "functions": [], "views": [
            { "schema": "public", "name": "mv", "materialized": materialized,
              "security_invoker": false, "anon_select": true, "authenticated_select": true,
              "definition": "select 1" }
        ]})
    };
    let f = findings(&view(true));
    assert_eq!(f.len(), 1);
    assert!(
        f[0].message.contains("materialized view"),
        "{}",
        f[0].message
    );
    assert!(
        f[0].fix
            .starts_with("revoke select on public.mv from public, anon, authenticated"),
        "{}",
        f[0].fix
    );
    assert!(!f[0].fix.contains("alter view"), "{}", f[0].fix);
    assert!(
        findings(&view(false))[0]
            .fix
            .starts_with("alter view public.mv")
    );
}
