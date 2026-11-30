//! A project on disk: `svetra.yaml` and the files `compile` reads and writes next to it.
//! Shared by the CLI and the MCP server, so both behave the same.

use crate::diag::Diagnostic;
use std::collections::HashMap;
use std::path::Path;

/// Supabase's own config file, where `compile` sets only the sign-in keys it owns.
pub const CONFIG: &str = "supabase/config.toml";

/// The config file Supabase CLI 3.4 and later write. When both exist the CLI uses this one and
/// ignores `config.toml`.
pub const CONFIG_JSONC: &str = "supabase/config.jsonc";

/// The config file in use under `dir`, with its format: `config.jsonc` when there is one (the
/// CLI prefers it), else `config.toml`. `None` when neither exists.
pub fn config_file(dir: &Path) -> Option<(&'static str, crate::compile::config::Format)> {
    use crate::compile::config::Format;
    if dir.join(CONFIG_JSONC).is_file() {
        Some((CONFIG_JSONC, Format::Jsonc))
    } else if dir.join(CONFIG).is_file() {
        Some((CONFIG, Format::Toml))
    } else {
        None
    }
}

/// The migration `compile` writes so `supabase db reset` loads the schema on any Supabase CLI,
/// whether or not its declarative-schema support works. Same SQL as `supabase/schemas/svetra.sql`.
pub const BOOTSTRAP_MIGRATION: &str = "supabase/migrations/00000000000000_svetra.sql";

/// Whether `compile` may write [`BOOTSTRAP_MIGRATION`]: only while it is the one migration in the
/// project. Once any other migration exists, the schema has shipped through them, and a second
/// copy of every table would make `supabase db reset` fail.
fn bootstrap_allowed(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir.join("supabase/migrations")) else {
        return true;
    };
    entries.filter_map(Result::ok).all(|e| {
        let name = e.file_name();
        let name = name.to_string_lossy();
        !name.ends_with(".sql") || BOOTSTRAP_MIGRATION.ends_with(name.as_ref())
    })
}

/// What a `compile` run did, or with `check`, what it found out of date.
#[derive(Debug, Default)]
pub struct Compiled {
    /// Hole bodies written as stubs because they didn't exist yet.
    pub stubs: Vec<String>,
    /// Generated files written.
    pub written: Vec<String>,
    /// The sign-in settings in the config file were changed.
    pub config_updated: bool,
    /// The file has an `auth` section, but there's no `supabase/config.toml` or `config.jsonc`
    /// to apply it to.
    pub no_config: bool,
    /// The config file that was read, and written when `config_updated`: `supabase/config.toml`
    /// or `supabase/config.jsonc`. Empty when there is none.
    pub config_file: String,
    /// Warnings and info from validation.
    pub notes: Vec<Diagnostic>,
    /// With `check`: each out-of-date file, or `<config file> (<key> is …)`.
    pub stale: Vec<String>,
}

#[derive(Debug)]
pub enum Failure {
    /// The file couldn't be read: a usage problem, not a design problem.
    Read(String),
    /// Validation errors: nothing was written.
    Invalid(Vec<Diagnostic>),
    /// A file couldn't be written.
    Write(String),
    /// Hand-written hole bodies that would make the generated SQL invalid: the body file's path and
    /// what is wrong with it (SVT032). Nothing was written.
    HoleBodies(Vec<(String, Diagnostic)>),
}

/// Write to a temporary file in the same folder, then rename, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("svetra-tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)
}

pub fn read(file: &Path) -> Result<String, Failure> {
    std::fs::read_to_string(file)
        .map_err(|e| Failure::Read(format!("cannot read {}: {e}", file.display())))
}

/// `svetra compile [FILE] [--check]` (docs/compiler.md).
pub fn compile(file: &Path, check: bool) -> Result<Compiled, Failure> {
    let src = read(file)?;
    let name = file.file_name().map_or_else(
        || file.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let dir = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut out = Compiled::default();
    let diags = crate::report::validate(&src);
    if crate::report::has_errors(&diags) {
        return Err(Failure::Invalid(diags));
    }
    // Hole bodies are yours: read each one, and write a stub only where there's none yet.
    let (doc, _) = crate::load::load(&src);
    let mut bodies = HashMap::new();
    for h in &doc.holes {
        let rel = format!("supabase/holes/{}.sql", h.name);
        match std::fs::read_to_string(dir.join(&rel)) {
            Ok(body) => {
                bodies.insert(h.name.clone(), body);
            }
            Err(_) if !check => {
                write_atomic(&dir.join(&rel), &crate::compile::sql::stub(&h.name))
                    .map_err(|e| Failure::Write(format!("cannot write {rel}: {e}")))?;
                out.stubs.push(rel);
            }
            Err(_) => {}
        }
    }
    let broken: Vec<(String, Diagnostic)> = doc
        .holes
        .iter()
        .filter_map(|h| {
            let body = bodies.get(&h.name)?;
            crate::compile::sql::body_problem(&h.name, body)
                .map(|d| (format!("supabase/holes/{}.sql", h.name), d))
        })
        .collect();
    if !broken.is_empty() {
        return Err(Failure::HoleBodies(broken));
    }
    let (outputs, notes) =
        crate::compile::compile_with(&src, &name, &bodies).map_err(Failure::Invalid)?;
    out.notes = notes;
    let mut outputs = outputs;
    if bootstrap_allowed(dir)
        && let Some(schema) = outputs
            .iter()
            .find(|o| o.path == "supabase/schemas/svetra.sql")
    {
        let contents = schema.contents.clone();
        outputs.push(crate::compile::Output {
            path: BOOTSTRAP_MIGRATION.into(),
            contents,
        });
    }
    // Sign-in settings go into Supabase's own config file, which Svetra edits but doesn't own.
    let found = config_file(dir);
    let config = match (crate::compile::config::wanted(&doc), found) {
        (false, _) => None,
        (true, Some((name, format))) => {
            let existing = std::fs::read_to_string(dir.join(name))
                .map_err(|e| Failure::Read(format!("cannot read {name}: {e}")))?;
            if format == crate::compile::config::Format::Jsonc
                && !crate::compile::jsonc::readable(&existing)
            {
                return Err(Failure::Read(format!(
                    "cannot read {name}: it is not a JSON object (comments are fine). Fix it, then run `svetra compile` again."
                )));
            }
            out.config_file = name.to_string();
            let settings = crate::compile::config::settings_in(format, &doc, &existing);
            Some((name, format, existing, settings))
        }
        (true, None) => {
            out.no_config = true;
            None
        }
    };
    if check {
        out.stale = outputs
            .iter()
            .filter(|o| {
                std::fs::read_to_string(dir.join(&o.path)).ok().as_deref()
                    != Some(o.contents.as_str())
            })
            .map(|o| o.path.clone())
            .collect();
        if let Some((name, format, existing, settings)) = &config {
            for d in crate::compile::config::differences_in(*format, existing, settings) {
                out.stale.push(format!("{name} ({d})"));
            }
        }
        return Ok(out);
    }
    for o in &outputs {
        write_atomic(&dir.join(&o.path), &o.contents)
            .map_err(|e| Failure::Write(format!("cannot write {}: {e}", o.path)))?;
        out.written.push(o.path.clone());
    }
    if let Some((name, format, existing, settings)) = config {
        let updated = crate::compile::config::apply_in(format, &existing, &settings)
            .ok_or_else(|| Failure::Write(format!("cannot update {name}")))?;
        if updated != existing {
            write_atomic(&dir.join(name), &updated)
                .map_err(|e| Failure::Write(format!("cannot write {name}: {e}")))?;
            out.config_updated = true;
        }
    }
    Ok(out)
}

/// The Svetra skill for Claude Code (docs/agents.md, The skill).
pub const SKILL: &str = include_str!("skill.md");

/// The `svetra.yaml` that `init` writes when there's none: one entity people own, its rule,
/// and safe sign-in settings.
pub const STARTER: &str = r#"# The design of your app. Your agent edits it with you; `svetra validate` checks every change.
# yaml-language-server: $schema=https://raw.githubusercontent.com/555aaditya/Svetra/main/schema/svetra.schema.json
svetra: "0.1"
system: App

auth:
  sign_in: [email]

entities:
  Note:
    fields:
      id:     { type: uuid, primary: true }
      author: { type: user, required: true }
      body:   { type: text, required: true }
    indexes:
      - [author]

policies:
  own_notes:
    on: Note
    allow: [select, insert, update, delete]
    when: "author == auth.user"
"#;

/// What `init` did, one line per file.
pub struct Initialised {
    pub lines: Vec<String>,
}

/// `svetra init [DIR]` (docs/agents.md): the skill, the MCP server entry, and a starter file.
pub fn init(dir: &Path) -> Result<Initialised, Failure> {
    let mut lines = Vec::new();
    let write = |rel: &str, contents: &str| {
        write_atomic(&dir.join(rel), contents)
            .map_err(|e| Failure::Write(format!("cannot write {rel}: {e}")))
    };
    write(".claude/skills/svetra/SKILL.md", SKILL)?;
    lines.push("wrote .claude/skills/svetra/SKILL.md (the Svetra skill)".to_string());

    // .mcp.json may list other servers: keep them, and add or update only `svetra`.
    let server = serde_json::json!({ "command": "npx", "args": ["-y", "svetra", "mcp"] });
    let path = dir.join(".mcp.json");
    let mut config = match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<serde_json::Value>(&text).map_err(|e| {
            Failure::Write(format!(
                ".mcp.json isn't valid JSON ({e}); fix it, or add the svetra server to it by hand"
            ))
        })?,
        Err(_) => serde_json::json!({}),
    };
    let Some(servers) = config
        .as_object_mut()
        .map(|o| {
            o.entry("mcpServers")
                .or_insert_with(|| serde_json::json!({}))
        })
        .and_then(|s| s.as_object_mut())
    else {
        return Err(Failure::Write(".mcp.json doesn't hold an object with `mcpServers`; add the svetra server to it by hand".into()));
    };
    let existed = servers.insert("svetra".into(), server).is_some();
    let pretty =
        serde_json::to_string_pretty(&config).map_err(|e| Failure::Write(e.to_string()))?;
    write(".mcp.json", &format!("{pretty}\n"))?;
    lines.push(
        if existed {
            "updated the svetra server in .mcp.json"
        } else {
            "added the svetra server to .mcp.json"
        }
        .to_string(),
    );

    if dir.join("svetra.yaml").exists() {
        lines.push("kept svetra.yaml (it's yours)".to_string());
    } else {
        write("svetra.yaml", STARTER)?;
        lines.push(
            "wrote svetra.yaml (a starting point: notes that only their author can see)"
                .to_string(),
        );
    }
    Ok(Initialised { lines })
}

/// The starter designs `svetra new` writes (docs/new.md): name, one-line description, file.
pub const TEMPLATES: [(&str, &str, &str); 5] = [
    (
        "notes",
        "A private to-do list: each person sees only their own items",
        include_str!("templates/notes.yaml"),
    ),
    (
        "blog",
        "A blog: anyone can read posts, only the author can write them",
        include_str!("templates/blog.yaml"),
    ),
    (
        "bookings",
        "Customers book a slot; staff run one location; admins run everything",
        include_str!("templates/bookings.yaml"),
    ),
    (
        "teams",
        "Teams of people who share tasks; only members see their team's tasks",
        include_str!("templates/teams.yaml"),
    ),
    (
        "approvals",
        "Write a document, send it to a reviewer who approves or rejects it",
        include_str!("templates/approvals.yaml"),
    ),
];

/// Why `new` wrote nothing.
#[derive(Debug)]
pub enum NewFailure {
    /// No template with that name.
    Unknown(String),
    /// `svetra.yaml` is already there.
    Exists,
    /// The folder or file couldn't be written.
    Write(String),
}

/// `svetra new <template> [DIR]` (docs/new.md): write `svetra.yaml` from a template, never
/// over an existing one. Returns the template's description.
pub fn new_project(name: &str, dir: &Path) -> Result<&'static str, NewFailure> {
    let Some((_, about, body)) = TEMPLATES.iter().find(|t| t.0 == name) else {
        return Err(NewFailure::Unknown(name.to_string()));
    };
    let target = dir.join("svetra.yaml");
    if target.exists() {
        return Err(NewFailure::Exists);
    }
    write_atomic(&target, body)
        .map_err(|e| NewFailure::Write(format!("cannot write {}: {e}", target.display())))?;
    Ok(about)
}
