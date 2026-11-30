# Try Svetra: a guide for testers

Svetra is early, and the most useful thing anyone can give it is 30 to 45 minutes of trying it on something real and saying where it was confusing or broke. This page is everything you need.

## What you are testing

You describe an app to your coding agent. Svetra turns the agent's design into locked-down database rules, writes tests that run as real users, and explains in plain English who can see what. It can also read an app you already have and tell you what is open.

The question we want answered: **can you tell, in plain words, who can see what in your app, and do you trust it?**

## What you need

- Node 18 or newer (`node --version`).
- A coding agent: Claude Code, Cursor, Codex or similar.
- Docker, only if you want the real-database proof (`svetra check --migrations` and the generated access tests use it). Everything else works without it.

## Pick one

**An app you already have on Supabase.** Run one command in the app's folder:

```sh
npx svetra check --migrations
```

It builds your `supabase/migrations` in a throwaway Docker database and lists what is open, in plain English with the fix. Nothing leaves your machine, and it never touches your real project.

If you would rather point it at a database, `npx svetra check --db <connection string>` runs one read-only query and never writes. Use a connection string with read access to the catalogs, never the one with your admin password in a shared place. No `psql`? `npx svetra check --print-query` prints the query; run it in the Supabase SQL editor, save the one JSON value it returns, and pass that file with `--snapshot`.

Want a draft of the design the app already has? `npx svetra infer`, then `npx svetra doctor` for a pre-launch checklist.

**A new idea.** In an empty folder:

```sh
npx svetra init        # the skill, the MCP server and a starter svetra.yaml, for Claude Code
```

Open your agent there and describe the app in a sentence or two, in plain words. For example: *a habit tracker where friends can see each other's streaks but not each other's notes.* Or start from a template with `npx svetra new`.

Then ask it, or run, `npx svetra explain` and `npx svetra view`, and see if you can answer "who can see my notes?" without reading any code.

## Things worth trying

1. Change something by talking: *add comments, and only friends can comment.* Run `npx svetra plan`. Did it tell you whose access changed?
2. Break it on purpose: *make notes visible to everyone.* Did `plan` stop and say so?
3. Run `npx svetra doctor` before you would call it done.

## Tell us what happened

Any of these is fine:

- File an [**I tried it**](https://github.com/555aaditya/Svetra/issues/new?template=tried_it.md) report.
- Post in [Discussions](https://github.com/555aaditya/Svetra/discussions).
- Say it out loud on a call, if we arranged one.

The most useful reports name the exact line or moment you got stuck and what you expected. "It worked" is useful too.

## What we do with it

- We never ask for passwords, keys or production credentials. If you are offered the chance to paste one, don't.
- We ask before quoting you, and you can choose your name, a handle or anonymous.
- You can stop at any time.
- A bug you hit gets fixed, and we tell you when it is.
