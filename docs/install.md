# Install and set up Jak Level Editor

This guide takes you from nothing to a level of the game open in the editor and played in the game,
one step at a time. It needs no technical knowledge. Once it works, the
[user guide](user-guide.md) tells you everything the editor does.

## What you need

- **Your own copy of Jak 3**, installed on your computer with OpenGOAL: the
  [OpenGOAL Launcher](https://github.com/open-goal/launcher) installs it from your disc in a few
  clicks. The editor reads the levels from that installation; nothing of the game comes with it.
- Optional: **Jak II** and **Jak and Daxter**, installed the same way. Their buildings and decor go
  into your levels too, and you can make levels for them.
- A computer with Windows 10 or 11 (64-bit), Linux (64-bit) or macOS 12 or later, a graphics card of
  the last ten years, and about 4 GB of free disk for the game's levels.

## Step 1: get the editor

Choose one of the two ways. Both give the same editor, with the same settings.

### A. Inside the OpenGOAL Launcher (the easiest)

The [OpenGOAL Launcher with the Level Editor](https://github.com/whozghiar/open-goal-launcher)
installs the editor and keeps it up to date:

1. Open the Launcher's **Settings > Level Editor** and install the editor.
2. Click the **Level Editor** button to start it.

The Launcher tells the editor where your games are and where to keep your work: you have nothing to
set. When a newer editor is out, the Launcher shows a download icon in its header.

### B. On its own

1. Open the [releases page](https://github.com/whozghiar/jak-level-editor/releases) and download,
   under the latest release, the file for your computer:

   | Your computer | The file to take | Then |
   |---|---|---|
   | Windows | `..._x64-setup.exe` | run it: the editor installs for you alone, no administrator rights |
   | Linux | `..._amd64.AppImage` (or the `.deb`) | make the AppImage executable and start it |
   | macOS | `..._universal.dmg` | open it and drag the editor into Applications |
   | Any, without installing | `jak-level-editor-portable-<your system>.zip` | unzip it anywhere and start `jak-level-editor` |

2. Start **Jak Level Editor**.

> [!NOTE]
> On macOS, the first time, the system refuses to open the editor because Apple has not signed it.
> Open **System Settings > Privacy & Security** and click **Open Anyway** next to its name. After
> that it opens normally.

On Windows 10, if the window stays empty, update Microsoft Edge (the editor draws its window with
Edge's engine, WebView2) or install the
[WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Step 2: choose your library

Your **library** is the folder that holds the game's levels the editor reads, then your projects,
your exports and your prefabs.

- **The OpenGOAL Launcher is installed on your computer**: there is nothing to choose. The editor
  keeps its library in the Launcher's folder, in `jak-level-editor`, next to your games, whether the
  Launcher starts it or you do.
- **Without the Launcher**: the first time the editor starts, it asks where to keep it and suggests
  `Documents/Jak Level Editor`. Click **Confirm** to take it, or **Choose another folder...** to pick
  another.

![The first start: what the library holds, the folder the editor offers](captures/getting-started/welcome.png)

You can change it later in **File > Settings...**.

## Step 3: check that the editor finds your games

Open **File > Settings...** and look at **Games installed**. There is one line per game.

- **Installed with the OpenGOAL Launcher**: nothing to do. The editor finds them by itself, even
  when you started it on its own. Their line says **Found in the OpenGOAL Launcher.** (or **Given by
  the OpenGOAL Launcher.** when the Launcher started the editor).
- **Installed another way** (an OpenGOAL release you unzipped, a jak-project you built): click
  **One folder for all the games...** and choose the folder that holds them. Every game found in it
  takes it; the others keep theirs. For a game in a folder of its own, use **Choose...** on its
  line instead.

![File > Settings: the library, the language, the games installed, the assistant](captures/getting-started/settings.png)

The line under each game tells you where you stand:

| The line says | What it means |
|---|---|
| **OpenGOAL v0.3.9, ready.** (in green) | all is well: the editor can read its levels and play your levels in it |
| **Its levels can be extracted. To try levels in it:** and a reason (in amber) | the editor can read its levels, but the game cannot play yours yet: do what the reason says (usually, finish installing the game with OpenGOAL) |
| another message (in amber) | the folder is not right: the message says what is missing |
| **No folder** in place of a folder | the editor has not found this game: install it with the Launcher, or choose its folder |

## Step 4: read the game's levels

Before you can open a level, the editor reads your game's levels once, into your library: **File >
Extract game assets...**, then **Jak 3**. The window opens by itself the first time.

1. Check that the game and its folder are the ones from step 3.
2. Click **Extract all the levels**. It takes about half a minute on a recent disk, a few minutes on
   an older one.

![The extraction window after Jak 3's 272 levels were extracted](captures/getting-started/extraction.png)

Do the same for Jak II and Jak and Daxter if you have them. The extracted files come from your copy
of the game: keep them on your computer, and do not share them.

## Step 5: check that it all works

1. In the **Levels** tab (the map, on the left), type `cty` and choose a district of Haven City,
   for example `ctysluma` (the slums). Click **Load the level**: it appears as the game draws it.
2. Look at **Try (F5)** in the toolbar. Not grey, it can play your levels in the game; grey, point
   at it: its tooltip says what is missing.

You are ready. [Your first level, from A to Z](../README.md#your-first-level-from-a-to-z) builds a
small street step by step and plays it in the game with **F5**. Nothing is installed in your game:
the editor puts the level's files next to the game's while you try it, and takes them away when it
closes.

## When something goes wrong

| What you see | What to do |
|---|---|
| **No game here: choose the installation folder of the OpenGOAL Launcher...** | the folder chosen is not a game's: choose the folder you gave the Launcher when it installed the games, or an OpenGOAL release's folder |
| **The disc's files are missing (iso_data)...** | the game is not installed from your disc yet: finish installing it with OpenGOAL |
| **The game is not compiled yet (out)...** | the installation did not finish: open the Launcher and let it complete |
| **Try (F5)** stays grey | point at it: its tooltip says why (most often, the game's line in step 3) |
| The editor's window stays empty (Windows 10) | update Microsoft Edge, or install the WebView2 runtime (step 1) |
| macOS will not open the editor | **System Settings > Privacy & Security > Open Anyway** (step 1) |
| The Levels tab lists no level | the levels are not read yet: step 4 |
