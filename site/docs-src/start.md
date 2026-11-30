# Get started

Svetra turns a small file, `svetra.yaml`, into a locked-down Supabase backend and the tests that prove it. You describe your app's data and who may see it. Svetra writes the database, the access rules and the checks.

## Install

Nothing to install. Run it with `npx`:

```sh
npx svetra --version
```

You need Node 18 or newer. To check or test against a real database you also need Docker and the Supabase CLI.

## Your first app, with an AI agent

```sh
mkdir my-app && cd my-app
npx svetra init
claude        # or any agent that supports MCP and skills
```

`init` writes a starter `svetra.yaml`, a skill that teaches your agent how Svetra works, and an MCP server entry. Then tell the agent what you want in one plain sentence, such as *a habit tracker where friends can see each other's streaks but not each other's notes*.

## Read your design without reading code

```sh
npx svetra explain     # plain English, in the terminal
npx svetra view        # one page with a table and a diagram
```

## Build it and prove it

```sh
supabase init && supabase start
npx svetra compile            # writes the database code, types and tests
supabase db reset             # applies it
supabase test db              # proves who can see what
```

## Change it safely

Ask your agent for a change, then run `npx svetra plan`. It stops and says whose access got wider before anything ships.

## Before you launch

```sh
npx svetra doctor
```

It never says "ready" while a part is unchecked.

## Pick a page

| I want to... | Read |
|---|---|
| Understand my design in plain words | [explain, graph and context](understand/) and [view](view/) |
| Start from a template | [new](new/) |
| Check an app I already have | [check](check/) |
| Draft a design from an existing database | [infer](infer/) |
| See what a change does before I ship it | [diff and plan](change/) and [patch](patch/) |
| Run the check in CI | [the GitHub Action](action/) |
| Work with an AI agent | [agents](agents/) |
| Prepare to launch | [doctor](doctor/) |
| Look up every `svetra.yaml` key | [the format](format/) |
| Know exactly what compile writes | [the compiler](compiler/) |
