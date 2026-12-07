# Making a release

A release is a GitHub release with the editor built for Windows, Linux and macOS. The **Release**
workflow (`.github/workflows/release.yaml`) builds it and leaves it as a **draft**, a release that
is not public yet. You start the workflow, check the draft, then publish it by hand. What each job
of the workflow does is in [workflows.md](docs/workflows.md#release).

## 1. Write the changelog

The release's notes are the `## Unreleased` section of [CHANGELOG.md](CHANGELOG.md): what the
release adds, changes, fixes and removes, in the users' words. Every change adds its line there as
it is made; before releasing, read the section through and complete it. The workflow renames it
after the version (`## vX.Y.Z (date)`), starts a new empty `## Unreleased` above it, and makes it
the draft's notes. It stops before building anything when the section is empty.

## 2. Choose what the release changes

Versions are written `vX.Y.Z`. You never type the number: the workflow counts it from the last
release's tag. The first release is **v1.0.0**. After that, you choose what the release changes:

| Choice | When | After v1.2.3 |
|---|---|---|
| `patch` | fixes only | v1.2.4 |
| `minor` | new features; what worked still works | v1.3.0 |
| `major` | something that worked no longer does, for example a project or a prefab made before no longer opens, or a tool of the MCP server changes its arguments | v2.0.0 |

## 3. Run the workflow

Open **Actions > Release > Run workflow**, pick the branch to release (`master-dev`) and your
choice. The workflow then:

1. reads the last `vX.Y.Z` tag of the repository and counts the next version;
2. writes it into `package.json`, `Cargo.toml` (every crate takes it from there), `Cargo.lock` and
   `src-tauri/tauri.conf.json` (the installers' version);
3. names the `## Unreleased` section of `CHANGELOG.md` after it;
4. commits these files to the branch as *chore: release vX.Y.Z* (by github-actions[bot]), tags that
   commit and pushes both;
5. builds the release from that tag, its notes the changelog's section.

Then `git pull` your branch: the workflow's commit is not on your computer yet.

> [!WARNING]
> Never tag by hand. A tag you push yourself starts nothing, and the next release counts from it.

The tag of a published release never moves, because the OpenGOAL Launcher's users download its
portable zip by that tag. To fix a wrong release, make the next version. If a release is still a
draft and must be built again from another commit, delete the draft and its tag
(`git push origin :vX.Y.Z`). The next run takes the same number again.

To try a build without releasing, use the **Build** workflow: it builds the editor at every push
([workflows.md](docs/workflows.md#build)). Only a release makes the installers.

## 4. Check the draft

The workflow takes 20 to 30 minutes. The draft then appears under **Releases**, marked *Draft*. It
holds these files for each platform, `windows-x64`, `linux-x64` and `macos-universal` (one program
for both Apple Silicon and Intel Macs):

| File | What it is |
|---|---|
| `Jak.Level.Editor_X.Y.Z_x64-setup.exe` | Windows installer (NSIS, for the current user, no administrator rights) |
| `Jak.Level.Editor_X.Y.Z_x64_en-US.msi` | Windows installer (MSI, for all users) |
| `jak-level-editor_X.Y.Z_amd64.deb`, `Jak.Level.Editor_X.Y.Z_amd64.AppImage` | Linux packages |
| `Jak.Level.Editor_X.Y.Z_universal.dmg` | macOS disk image: drag its app into Applications |
| `jak-level-editor-portable-<platform>.zip` | the editor without installing, the file the OpenGOAL Launcher downloads. At its root: `jak-level-editor` (`.exe` on Windows), `lang/` and `data/`. Unzip it anywhere and run `jak-level-editor`. |
| `jak-level-editor-mcp-<platform>.zip` | the MCP server, for an AI assistant (optional). Put it next to the editor's program: it starts the editor it finds there. |

Then try it:

1. Download the portable zip of your system and start the editor.
2. Open **File > Extract game assets...**. It must find the Jak 3 you installed with OpenGOAL: its
   version and its levels, in green.
3. On macOS, try the `.dmg` too. Its app is signed ad hoc, not by Apple, because there is no Apple
   developer account. The first opening needs **System Settings > Privacy & Security > Open
   Anyway**, as [the user guide](docs/user-guide.md#download-it) tells its users.

Read its notes: they are the changelog's section. A fix to them goes into `CHANGELOG.md` too.

## 5. Publish

**Edit** the draft, then **Publish release**. The OpenGOAL Launcher downloads
`https://github.com/whozghiar/jak-level-editor/releases/download/vX.Y.Z/jak-level-editor-portable-<platform>.zip`.
That link works only once the release is published: a draft's files cannot be downloaded.

If one platform failed, click **Re-run failed jobs** on the workflow's run. The files already
uploaded are replaced.

## 6. The OpenGOAL Launcher

There is nothing to do in the launcher: it reads this repository's releases. At its next start,
each launcher compares the latest published release with the editor version it has active. When the
release is newer, it shows a download icon in its header, and its *Settings > Level Editor*
downloads the release's `jak-level-editor-portable-<platform>.zip`. This is why every release must
hold the portable zips of `windows-x64`, `linux-x64` and `macos-universal`.
