// Everything shown as output on the page is real. Files from tests/ are imported as raw
// text, so the site always shows what the compiler prints today. Transcripts that can't be
// imported (terminal runs) are copied from real runs, noted beside each one.
import bookingsYaml from "../../tests/fixtures/bookings.yaml?raw";
import clinicYaml from "../../tests/fixtures/clinic.yaml?raw";
import bookingsExplain from "../../tests/golden/bookings.explain.txt?raw";
import clinicExplain from "../../tests/golden/clinic.explain.txt?raw";
import bookingsSql from "../../tests/golden/bookings.sql?raw";
import bookingsContext from "../../tests/golden/bookings.context.txt?raw";
import finledgerYaml from "../../tests/fixtures/finledger.yaml?raw";
import finledgerExplain from "../../tests/golden/finledger.explain.txt?raw";
import finledgerTs from "../../tests/golden/finledger.ts?raw";

export type Line = { text: string; tone?: "cmd" | "dim" | "ok" | "bad" | "info" };

/** The hero run: the bookings example, validated, compiled, then tested on a local Supabase
 * (`supabase test db`, 2026-11-04). The validate hint is cut short and the repeated note in
 * `compile` is shown as "…"; the test file path is shortened from the absolute one. */
export const heroRun: Line[] = [
  { text: "npx svetra validate svetra.yaml", tone: "cmd" },
  { text: "svetra.yaml:2:9: info SVT009: No `auth` section, so Supabase's defaults apply: passwords of 6 characters, and no email confirmation.", tone: "info" },
  { text: "  hint: Add `auth: { sign_in: [email] }` for safe defaults…", tone: "dim" },
  { text: "svetra.yaml is valid (0 warnings).", tone: "ok" },
  { text: "npx svetra compile svetra.yaml", tone: "cmd" },
  { text: "…", tone: "dim" },
  { text: "wrote supabase/schemas/svetra.sql" },
  { text: "wrote src/svetra.gen.ts" },
  { text: "wrote supabase/tests/svetra.test.sql" },
  { text: "supabase test db", tone: "cmd" },
  { text: "supabase/tests/svetra.test.sql .. ok" },
  { text: "All tests successful." },
  { text: "Files=1, Tests=87" },
  { text: "Result: PASS", tone: "ok" },
];

/** `supabase test db` after adding a policy that lets everyone read bookings (2026-11-04). */
export const leakRun: Line[] = [
  { text: `create policy leak on public.booking for select to authenticated using (true);`, tone: "cmd" },
  { text: "supabase test db", tone: "cmd" },
  { text: `# Failed test 57: "alice can't see Booking b"`, tone: "bad" },
  { text: "#         have: allowed", tone: "dim" },
  { text: "#         want: denied", tone: "dim" },
  { text: `# Failed test 64: "bob can't see Booking a"`, tone: "bad" },
  { text: `# Failed test 81: "staff at Location a can't see Booking b"`, tone: "bad" },
  { text: "# Looks like you failed 3 tests of 87" },
  { text: "Result: FAIL", tone: "bad" },
];

/** `svetra init` in an empty folder, with the 0.4.0 release build (2026-11-09). */
export const agentRun: Line[] = [
  { text: "npx -y svetra init", tone: "cmd" },
  { text: "wrote .claude/skills/svetra/SKILL.md (the Svetra skill)" },
  { text: "added the svetra server to .mcp.json" },
  { text: "wrote svetra.yaml (a starting point: notes that only their author can see)" },
  { text: "Next: open your agent in this folder and describe the app you want.", tone: "ok" },
];

/** The policies section of the compiled schema. */
const policies = bookingsSql.slice(bookingsSql.indexOf("-- Policies"));

/** The sign-in part of `svetra explain` for the clinic example. */
const signingIn = clinicExplain.slice(clinicExplain.indexOf("Signing in"), clinicExplain.indexOf("\nWho can see"));

/** The `transfer` hole: its declaration, what `explain` says about it, and the typed call. */
const hole = [
  finledgerYaml.slice(finledgerYaml.indexOf("holes:")).trimEnd(),
  finledgerExplain.slice(finledgerExplain.indexOf("Custom code")).trimEnd(),
  finledgerTs.slice(finledgerTs.indexOf("/** Calls the `transfer` hole.")).trimEnd(),
].join("\n\n");

export const outputs = [
  { id: "yaml", label: "svetra.yaml", text: bookingsYaml.trimEnd() },
  { id: "explain", label: "explain", text: bookingsExplain.slice(bookingsExplain.indexOf("Who can see")).trimEnd() },
  { id: "sql", label: "SQL", text: policies.trimEnd() },
  { id: "context", label: "context", text: bookingsContext.trimEnd() },
  { id: "hole", label: "custom code", text: hole },
  { id: "auth", label: "sign-in", text: `${clinicYaml.slice(clinicYaml.indexOf("auth:"), clinicYaml.indexOf("entities:")).trimEnd()}\n\n${signingIn.trimEnd()}` },
];

export const install = [
  { id: "npx", label: "npx", cmd: "npx svetra --version", note: "Node 18+, on macOS, Linux and Windows. The first run downloads the release binary and checks its SHA-256." },
  { id: "npm", label: "npm", cmd: "npm install --save-dev svetra", note: "Pins the version per project, so the whole team and CI use the same one; then run npx svetra. For your PATH instead: npm install -g svetra." },
  { id: "cargo", label: "cargo", cmd: "cargo install svetra", note: "Rust 1.88+, from crates.io." },
  { id: "curl", label: "curl", cmd: "curl -fsSL https://raw.githubusercontent.com/555aaditya/Svetra/main/install.sh | sh", note: "macOS and Linux. Checks the download's SHA-256 before installing." },
];

export const features = [
  { title: "24 checks before anything is written", body: "A table the API can reach with no rule, money stored as a float, weak sign-in settings. Each with a line, a column and a fix, or as JSON for your agent.", code: "SVT001  Order is exposed through the API but has no policy." },
  { title: "Roles and teams", body: "Global roles like admin, or scoped ones like staff at one location, checked by a locked-down function the API can't reach.", code: "when: \"has_role('staff', location)\"" },
  { title: "Access tests", body: "Every person × action × row, as real users, never the service key. Expected results come from svetra.yaml, not from the SQL Svetra wrote.", code: "ok 57 - alice can't see Booking b" },
  { title: "Sign-in and second factors", body: "Safe defaults in supabase/config.toml, only Svetra's own keys touched. Roles marked mfa: true only count after an authenticator app.", code: "admin: { mfa: true }" },
  { title: "Plain English", body: "svetra explain says who can see and change what, including what nobody can do. A test fails if it ever says \"RLS\".", code: "Nobody can see bookings any other way." },
  { title: "Custom code, fenced in", body: "Logic a rule can't express, like a money transfer, runs as a Postgres function whose own role reaches only the tables it declares. Svetra decides who may call it, and the access tests prove both.", code: "when: \"source.owner == auth.user\"" },
];

export const roadmap = [
  { when: "Nov 3", what: "Format, validator, compiler, explain, graph, context", done: true },
  { when: "Nov 4", what: "Roles and teams · v0.1.0 · access tests in v0.2.0", done: true },
  { when: "Nov 5", what: "Sign-in settings and second factors in v0.3.0 · npm", done: true },
  { when: "Nov 7", what: "In your agent: svetra mcp, the Claude Code skill and svetra init · custom code as guarded Postgres functions, in v0.4.0", done: true },
  { when: "Nov 13", what: "Access tests checked by breaking the database 197 ways: four kinds of gap found and closed, in v0.4.1", done: true },
  { when: "Nov 16", what: "Holes can give people roles, so people can start teams and invite others; and a fix so logged-out visitors can't call holes meant for signed-in people, in v0.4.2", done: true },
  { when: "Nov 16", what: "svetra view: who can see and change what, on one page, checked by the access tests; every release tested on a real Supabase, in v0.5.0", done: true },
  { when: "Nov 16", what: "Change safely: svetra plan says what a change does to the data and to who can see what, and renames keep their data, in v0.6.0", done: true },
  { when: "Nov 16", what: "svetra check: find the tables anyone can read, open policies, and views that skip row-level security in an app you already have, in v0.7.0", done: true },
  { when: "Nov 18", what: "A policy says what an update turns a row into (check), and restrictive policies narrow others; an agent that needed four hand-written functions now needs none, in v0.8.0", done: true },
  { when: "Nov 20", what: "svetra check separates a contact form that anyone may add to from a table anyone may change, and explains policies written for the backend, after an audit on 300 public repos, in v0.8.1", done: true },
  { when: "Nov 21", what: "The generated tests try an owner who also holds a role, and an owner and a reference changed together: a gap the mutation study had misjudged, found with a Z3 model of the policies, now caught on a real Supabase, in v0.8.2", done: true },
  { when: "Nov 22", what: "svetra doctor checks a project folder for leaked keys and a database for open data; infer reads profile tables and role checks and can verify its draft; audit: true records who did what; two generator gaps an outside app exposed are closed, in v0.8.3", done: true },
  { when: "Nov 24", what: "Holes can run on a schedule (a pg_cron job) or when a row changes (a trigger, with loop checks); svetra patch makes checked edits to the design; a GitHub Action runs svetra plan on pull requests; doctor reads sign-in settings and storage buckets, in v0.8.4", done: true },
  { when: "Nov 28", what: "Another service can call your app: a webhook hole runs through a generated Edge Function that checks the sender's signature, answers a repeat delivery once, and never holds the secret in your files; holes can refuse bad input with require and make a repeated call do its work once with a retry key, in v0.8.5", done: true },
  { when: "Dec 1", what: "Works with Supabase CLI 3.4: compile edits the config.jsonc it now writes, and the docs name the diff command that still reads your schema; a guide for people trying Svetra, and a registry entry so agents can find the MCP server, in v0.8.6", done: true },
  { when: "Next", what: "A recorded design conversation · svetra view: an interactive map of who can see what", done: false },
  { when: "Early 2027", what: "Measured: tokens and safety with and without Svetra · how many broken rules the access tests catch", done: false },
  { when: "Later", what: "Existing apps: svetra infer and svetra check · safe changes with svetra plan", done: false },
];
