# GitHub Actions workflows

This page explains the three workflows of [`.github/workflows/`](../.github/workflows/): what each
one checks, when it runs, and how to run the same checks on your computer before you push. To make
a release, follow [RELEASING.md](../RELEASING.md).

A **workflow** is a list of jobs, written in a YAML file, that GitHub runs on its own computers.
These computers are the *runners*: Windows, Linux and macOS machines started for the run and thrown
away after it. The runs are in the **Actions** tab of the repository. A green tick next to a commit
means every workflow passed. A red cross means one failed: click it, then the job, to read its log.

| Workflow | File | Runs | Answers |
|---|---|---|---|
| **Lint** | [`lint.yaml`](../.github/workflows/lint.yaml) | at every push on any branch, on every pull request, by hand | is the code written in the expected form? |
| **Build** | [`build.yaml`](../.github/workflows/build.yaml) | the same | does it build and pass its tests on Windows, Linux and macOS? |
| **Release** | [`release.yaml`](../.github/workflows/release.yaml) | by hand, with `patch`, `minor` or `major` | the next version `vX.Y.Z`, tagged, and its installers and zips in a draft release |

Lint and Build run side by side, independently. A formatting mistake does not hide whether the code
builds, and the other way round.

## Lint

Two jobs, on Linux:

| Job | What it runs | Fails when | Fix it with |
|---|---|---|---|
| **Rust formatting** | `cargo fmt --all --check` | a Rust file is not formatted as `rustfmt.toml` says (2 spaces) | `cargo fmt --all` |
| **Interface (formatting, types)** | `yarn install --frozen-lockfile`, `yarn check-format`, `yarn typecheck` | `yarn.lock` does not match `package.json`; a file is not formatted as Prettier wants; svelte-check finds a type error | `npx yarn install`, `npx yarn format`, the error's file and line |

Prettier, a code formatter, checks the interface (`ui/`, `src/`), `src-tauri/`, these workflows and
the configuration files at the root. [`.prettierignore`](../.prettierignore) leaves everything
else alone: the Rust code, the game data and the prefabs' recipes (`data/`), the translations, the
docs, the tools and the library. svelte-check checks
the types of the TypeScript code and the Svelte components: a wrong property, a missing argument, a
call the engine does not have.

Two failures, and what they mean:

- *Rust formatting*: `Diff in .../crates/core/src/editor/groups.rs:42:`, followed by the lines as
  they are and as rustfmt wants them. The code is right; only its layout differs. Run
  `cargo fmt --all` and commit the result.
- *Interface*: `ui/components/panels/GroupsPanel.svelte:40:12 Error: Argument of type '"selec"' is
  not assignable to parameter of type 'CallName'`. A call's name is misspelled; `ui/lib/api.ts`
  lists the right ones.

## Build

One job, **Editor**, runs on Windows, Linux and macOS (an Apple Silicon Mac). It sets
`fail-fast: false`, so a failure on one system does not stop the others. The job:

1. installs Rust (stable) and Node.js 22, and on Linux the system packages a Tauri application
   needs (webkit2gtk and others). The Rust build is cached between runs
   ([`Swatinem/rust-cache`](https://github.com/Swatinem/rust-cache)), so a run does not compile
   every dependency again;
2. runs `cargo test -p jak-level-editor-core -p jak-level-editor-mcp`, the tests of the engine and
   of the MCP server. The runners have no game, so the tests that read extracted levels skip
   themselves;
3. runs `yarn install --frozen-lockfile`, then `yarn tauri build --no-bundle`. This builds the
   interface (with Vite) and the program, but no installers: only a release makes them.

## Release

It runs by hand only, and it never publishes anything: it makes a draft release that you check,
then publish yourself. [RELEASING.md](../RELEASING.md) gives the steps, how the version is counted
and the list of files in the draft. The workflow has two jobs:

1. **Version and draft release** (Linux) counts the next version from the repository's tags and
   writes it into `package.json`, `Cargo.toml`, `Cargo.lock` and `src-tauri/tauri.conf.json`. It
   reads the `## Unreleased` section of `CHANGELOG.md` (it stops there when the section is empty)
   and renames it after the version. It checks that the three versions match, commits the files to
   the branch, tags that commit and pushes both at once. Then it creates the draft release on that
   tag, the changelog's section as its notes. Only one release runs at a time (`concurrency: release`), because two would take the
   same number.
2. **Build** (`windows-x64`, `linux-x64` and `macos-universal`):
   - builds the editor and its installers with
     [`tauri-apps/tauri-action`](https://github.com/tauri-apps/tauri-action) and
     `src-tauri/tauri.release.conf.json`, which lists the kinds of installers. On macOS the app is
     signed ad hoc (`signingIdentity: "-"`), because there is no Apple developer account. The
     action uploads the installers to the draft;
   - builds the MCP server, `cargo build --release -p jak-level-editor-mcp`;
   - on macOS, makes each program a single one for Apple Silicon and Intel
     (`universal-apple-darwin`). The action's `--target` does it for the editor; the MCP server is
     built twice and the two are joined by `lipo`;
   - makes the two zips and uploads them with `gh release upload --clobber`, so a job run again
     replaces them.

   On Windows, `RUSTFLAGS=-C target-feature=+crt-static` puts the C runtime inside the programs.
   They then run on a Windows without the Visual C++ redistributable.

The workflow has the permission `contents: write`, to push the version's commit and its tag,
create the release and upload to it. It uses the run's own token, so there is no secret to set up.
Its commit and tag start no other workflow, because GitHub does not run workflows for what a run's
own token pushes.

## The same checks on your computer

| Workflow | Commands, from the repository's folder |
|---|---|
| Lint | `npx yarn lint` (`cargo fmt --all --check`, `npx yarn check-format`, `npx yarn typecheck`) |
| Build | `cargo test -p jak-level-editor-core -p jak-level-editor-mcp`, `npx yarn tauri build --no-bundle` |
| Release | `npx yarn tauri build --config src-tauri/tauri.release.conf.json` (on Windows with `RUSTFLAGS=-C target-feature=+crt-static`) |

`npx yarn ci` runs Lint, the tests of Build and the interface's build in one command. Run it before
every push and push only when it passes: a red workflow on GitHub is a round trip you could have
saved.

## Changing a workflow

- The files are YAML, formatted by Prettier like the interface (`npx yarn format`).
- Try a change on your branch: push it (Lint and Build run on every branch), or click **Run
  workflow** in the Actions tab.
- Keep the editor's tests runnable without the game. GitHub's runners have none, and the game's
  files must never be in the repository.
