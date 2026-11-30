---
name: svetra
description: Design and change a Supabase app through svetra.yaml, the one file that decides its data, who can see and change what, roles, sign-in, and where custom code goes. Use whenever the person wants to add or change tables, fields, access rules, roles or teams, sign-in or two-factor settings, or server-side logic in a project that has svetra.yaml, and to answer "who can see X?".
---

<!-- Written by `svetra init`, and replaced each time it runs. Edit svetra.yaml, not this file. -->

# Svetra

This project's data layer is designed in `svetra.yaml`. Svetra checks it, compiles it into Postgres with row-level security on every table, TypeScript and Zod types, sign-in settings and access tests, and explains it in plain English. **You design with the person; Svetra makes it safe; you build the rest.**

Use the `svetra` MCP tools (`validate`, `compile`, `explain`, `context`, `graph`, `plan`, `patch`, `check`, `doctor`). If they aren't available, run the same commands with `npx -y svetra <command>`; add `--json` to `validate`.

## The loop

1. **Design first.** Turn the request into a change to `svetra.yaml`: entities, fields, policies, roles, `auth`, and holes only for logic that a policy can't express. Ask at most three questions, each with a recommended default, and only when the answer changes the design.
   - **A new design:** write the file.
   - **A change to one that exists:** call `context` and note its `revision`, then send the change with the `patch` tool (`npx -y svetra patch --expected-revision <rev>` with the edits on stdin): `set`, `remove` and `rename` on dot-separated paths such as `entities.Booking.fields.notes`. It applies all or nothing, keeps comments and order, and validates the result. Read its answer: show every **destructive** and **wider** line to the person before going on. On `conflict`, the file changed since you read it: call `context` again and redo the edits. A `rename` also writes `was`, but it doesn't rewrite references to the old name: `set` each one in the same call, after the rename.
2. **Validate after every edit.** Fix every error using its `remediation.hint` before doing anything else. Never move on with errors. Warnings and info are worth reading: they usually point at a real gap.
3. **Plan a change** to an app that already exists (`svetra.yaml` is committed in git): call `plan` before compiling.
   - Tell the person every **destructive** line (data that would be deleted) and every **wider** line (people who'd see or change more), in their words.
   - Get their explicit yes in this conversation, then run `npx -y svetra plan --accept <kinds>`. Never accept on their behalf.
   - A rename is `was: <old name>` on the renamed entity or field, never a removal and an addition: that deletes every value.
4. **Compile.** Never edit what Svetra generates:
   - `supabase/schemas/svetra.sql`
   - `src/svetra.gen.ts`
   - `supabase/tests/svetra.test.sql`
   - the sign-in keys Svetra sets in `supabase/config.toml`

   Change `svetra.yaml` and compile again instead.
5. **Write only hole bodies,** in `supabase/holes/<name>.sql` (PL/pgSQL), **as statements only**: Svetra writes the `begin` and `end` around them, so never wrap the body in its own `begin … end`, and end every statement with `;`. A body that is a whole function makes `compile` refuse it (SVT032). Inputs are `p_<input>`, and `p_caller` is the signed-in person's id. A hole can touch only the entities in its `reads` and `writes`, and its `when` already decides who may call it, so don't repeat that check in the body. To let people join a team or start one, give the hole `grants: [<role>]` and insert into `"svetra"."role_grants"` in the body; never grant roles from app code. For work that must run on a clock (clean up, expire, summarise), use `kind: schedule` with `schedule: "<five-field cron, UTC>"` and no `input`, `output`, `as` or `when`: there is no caller, `p_caller` is `null`, and the body must be safe to run twice and to run late. Nobody can call it from the app, and there is nothing for `src/svetra.gen.ts` to call. To react to a row changing (record, notify, keep two things consistent), use `kind: trigger` with `on: <Entity>`, `events: [insert|update|delete]` and optionally `when` (bare fields mean the row after the change; `old.<field>` the row before, for `[update]` only; no `auth.user`, no other entity). The body gets `p_old`, `p_new` (null on the side that has no row) and `p_caller`, runs as the hole's own role in the same transaction (a body that raises undoes the person's change, so keep it short), and must not write the entity it fires on or one whose trigger hole writes back (`SVT038`).
6. **Explain.** Call `explain` and tell the person what changed in their words: who can see and change what, and "Before going live" when there is one. Never paste SQL at them.
7. **Prove it.** If a local Supabase is running, run `supabase db reset` (it loads the migration `compile` wrote) and then `supabase test db`, which runs the access tests as real users. Report failures exactly as they are. If `compile` says it couldn't apply the sign-in settings, tell the person which settings to set by hand.

## Rules

- **A role's scope is a column on the same row.** `has_role('friend', profile)` works when `profile` is a field of the entity the policy is on. A path through another entity (`habit.profile`) is refused, so give that entity its own column for the scope (for example a `profile` reference on a check-in) and tell the person the two must be kept equal.
- **Never** use the service role key in app code, and never turn row-level security off.
- **Never** weaken a rule to make a test pass. A failing access test means the design and the database disagree; find out which is wrong.
- **Prefer a policy over a hole, and a hole over app code,** for anything about who can see or change data. A change of state on a row (draft to submitted, submitted to approved) is a policy with a `check`, not a hole: `when` is the row as it is, `check` is the row after, and `restrictive: true` narrows other rules. "Can change only the status" is `only: [status]` on that policy, never a hand-written trigger: Svetra generates and tests the guard.
- **Another service that must call the app** (a payment provider, a form tool) is a hole with `kind: webhook`, never a hole with `as: anyone`. Write only the **name** of its secret (`secret: PAYMENTS_WEBHOOK_SECRET`) in `svetra.yaml`; if a key was pasted there, it is `SVT039`: tell the person to change that key at the sender, and give them the `supabase secrets set` and deploy steps from `explain`. Tell them a signed call can be sent again, and use `dedupe` when the sender names its events.
- **App code calls holes** through the typed functions in `src/svetra.gen.ts`, such as `transfer(supabase, input)`.
- **For an app that already exists,** call `check` with `migrations: true` (or `db`, `local`, `snapshot`) to see what is open to the internet. It needs no `svetra.yaml`; show the person each critical finding and its fix in their words.
- **Before telling anyone an app is ready to launch,** call `doctor` (with `migrations: true`, `db` or `local` when there is a database). It adds leaked keys, risky sign-in settings, public storage buckets and stale generated files to `check`'s findings. Fix every critical finding, show the person the warnings, and never say "ready" unless `ready` is true: a part listed in `not_checked` is not a clearance.
- **Read the design with `context`**, not by opening the generated files.
- **When asked "who can see X?",** call `explain` again and answer from its lines, even if you called it earlier. Never answer from memory: the file may have changed since.

## The format, briefly

```yaml
svetra: "0.1"
system: Bookings
auth:
  sign_in: [email, google]
roles:
  admin: { description: "Runs the business", mfa: true }
  staff: { description: "Works at one location", scope: Location }
entities:
  Location:
    fields:
      id:   { type: uuid, primary: true }
      name: { type: text, required: true }
  Booking:
    fields:
      id:       { type: uuid, primary: true }
      customer: { type: user, required: true }
      location: { type: ref, entity: Location, required: true }
policies:
  customers_see_own:  { on: Booking, allow: [select, insert], when: "customer == auth.user" }
  staff_manage_local: { on: Booking, allow: [select, update], when: "has_role('staff', location)" }
  admins_run_locations: { on: Location, allow: [select, insert, update], when: "has_role('admin')" }
  staff_see_location: { on: Location, allow: [select], when: "has_role('staff', id)" }
holes:
  cancel:
    kind: function
    input: { booking: Booking.id }
    writes: [Booking]
    when: "booking.customer == auth.user"
```

The full specification is at https://github.com/555aaditya/Svetra/tree/main/docs.
