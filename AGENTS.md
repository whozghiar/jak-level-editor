# Agents working on Jak Level Editor

This file is for any AI agent that changes this repository. The skills in `.agents/skills/` (linked
into `.claude/skills/` by `yarn skills:link`) tell how to build, test, write texts and take
pictures; this file tells what every change must leave behind.

## Every change leaves three things

A change to a feature (added, fixed, changed or removed) is done only when:

1. **The docs say it.** Every page that shows the feature tells what it does now: `README.md`,
   `docs/install.md` (installing, the games), `docs/user-guide.md`, `docs/level-editor.md`,
   `docs/mcp.md` (the MCP tools), `docs/architecture.md` (how it works). English only: the
   documentalist skill.
2. **The pictures show it.** The captures and GIFs of the feature are made again:
   `python tools/capture_docs.py --only <feature>` (the doc-captures skill) and
   `python tools/feature_gifs.py`. Look at every picture before keeping it.
3. **The changelog has it.** One line under `## Unreleased` in `CHANGELOG.md`, in the user's words,
   under Added, Changed, Fixed or Removed.

## Both ways the editor runs

The editor runs on its own and inside the OpenGOAL Launcher, which starts it with
`--default-library=<folder>` and `--game-install=<game>=<folder>`. A change to the games installed,
the preferences, the library, the command line or the window is checked both ways: the engine's
tests (`cargo test -p jak-level-editor-core`), then `python tools/smoke_hosts.py --editor <exe>`,
which starts the built editor standalone and as the Launcher does.

## Before every push: green locally

Run what the GitHub workflows run, and push only when everything passes:

```bash
npx yarn ci      # Lint (rustfmt, Prettier, svelte-check), the engine's and MCP server's tests, the interface's build
```

A formatting failure is fixed with `cargo fmt --all` and `npx yarn format`.

## Releases carry their changelog

The Release workflow takes the release's notes from the `## Unreleased` section of `CHANGELOG.md`,
renames that section after the version, and stops when the section is empty. Write it before
starting a release: [RELEASING.md](RELEASING.md).
