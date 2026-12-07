//! Level > Try in the game (F5): the level, built, played in the game the user installed, without
//! installing or compiling the game. Calls (api.rs): game_installs, set_game_install,
//! test_in_game, game_test_state, stop_game_test. The game is the level's (LevelSettings::game):
//! Jak 1's and Jak II's levels are tried alone (their export has no object, zone or level linked).
//!
//! Only the game's official programs run: gk and goalc of the installation; the editor gives them
//! their inputs and drives them. A try, on a worker (job "game_test"):
//!   1. the document exported as the level "jle-test" (DGO JLT.DGO) to <library>/cache/game-test/<game>/work/
//!   2. goalc, started once and kept, learns the game's types by compiling its engine (about 20 s),
//!      in a project of its own, <library>/cache/game-test/<game>/goalc/: links to the installation's
//!      sources, disc and art, its own out/, a copy of the decompiler's configuration whose
//!      inputs.jsonc lists only the DGOs holding the level's art groups (the builder reads no other)
//!   3. goalc builds the level as the game's project builds a custom level (game.gp's
//!      build-custom-level and custom-level-cgo, the level linked into the project's custom_assets),
//!      its code compiled first (the behaviors set in the editor)
//!   4. the DGO and the .fr3 put next to the game's files: the only files written into the installed
//!      game, taken out again when the try stops
//!   5. gk started (again: a level after another in one gk can show nothing), goalc connected to it,
//!      the level declared to the running game (its level-load-info, as the export writes it for
//!      level-info.gc) and the player started at its start point
//!
//! A document replacing a level of the game is tried in its place: the game's definition of that
//! level given the try's DGO (its nickname), the player started at the game's continue point
//! showing it nearest to the document's start. The levels its doors load (og_behavior.open.loads)
//! that were exported (<library>/exports/[<group>/]<project>/custom_assets/<game>/levels/<name>/) are built with it
//! and declared too, so that the doors load them.
//!
//! gk listens on port 8114 for Jak 3 whatever its --port says: another game holding it would get
//! the commands, so a try refuses to start then.

use std::io::{BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::assembly::{ExportWork, export_all};
use super::export::ExportResult;
use super::{Editor, Job, Notify};
use crate::i18n::tr;
use crate::io::game_export::{ContinueCheck, LevelExportOptions, check_points};
use crate::io::game_install::{
  GameInstall, art_group_dgos, copy_folder, disc_folder, find_extraction, find_install,
  game_version, launcher_installs, link_folder, read_jsonc,
};
use crate::math::Vec3;
use crate::prefs::Prefs;
use crate::{log_error, log_info, strf};

/// the level a try builds: a name of the game's (10 letters at most), its DGO's nickname
const NAME: &str = "jle-test";
const NICKNAME: &str = "jlt";
/// the games whose levels can be tried: the document's (LevelSettings::game)
const GAMES: [&str; 3] = ["jak1", "jak2", "jak3"];
/// the game whose tries bring the other levels of a project, the levels its doors and zones load,
/// the levels it replaces (what only Jak 3's export makes)
const TRIED: &str = "jak3";
/// gk's listener for Jak 3 (game/runtime.cpp: its --port is not read): the installation's gk is
/// used there only when no copy of it can listen elsewhere (gk_on_port)
const GAME_PORT: u16 = 8114;
/// the ports the tries' own gk listen on: the first free one from here
const PRIVATE_PORTS: std::ops::Range<u16> = 8130..8200;
const STEPS: usize = 6;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
  m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The programs the tries started and did not stop yet, by process id and name: stopped even while
/// a try holds them (the window closed during a try)
type Started = Arc<Mutex<Vec<(u32, &'static str)>>>;

/// A program the try started, its output (stdout and stderr) gathered by a thread
struct Program {
  child: Child,
  /// where it is listed until it stops
  started: Option<Started>,
  /// kept open: goalc quits at the end of its input
  _stdin: Option<ChildStdin>,
  out: Arc<Mutex<String>>,
  /// the bytes of its output dropped from the front of `out` (the last megabytes kept): marks are
  /// offsets into the whole output, which a long build drops past
  dropped: Arc<std::sync::atomic::AtomicUsize>,
}

impl Program {
  /// `log`: its output written there as it comes (what goalc and the game said, for a try that
  /// fails or a game still running)
  fn start(mut cmd: Command, log: PathBuf) -> Result<Self, String> {
    #[cfg(windows)]
    {
      use std::os::windows::process::CommandExt;
      cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console of its own (gk opens its window)
    }
    let (reader, writer) = std::io::pipe().map_err(|e| e.to_string())?;
    cmd
      .stdin(Stdio::piped())
      .stdout(writer.try_clone().map_err(|e| e.to_string())?)
      .stderr(writer);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    drop(cmd);
    let out = Arc::new(Mutex::new(String::new()));
    let o = out.clone();
    let dropped = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let d = dropped.clone();
    std::thread::spawn(move || {
      let mut r = BufReader::new(reader);
      let mut buf = [0u8; 8192];
      let mut file = std::fs::File::create(&log).ok();
      while let Ok(n) = r.read(&mut buf) {
        if n == 0 {
          break;
        }
        let text = strip_ansi(&String::from_utf8_lossy(&buf[..n]));
        if let Some(f) = &mut file {
          let _ = f.write_all(text.as_bytes());
        }
        let mut o = lock(&o);
        o.push_str(&text);
        // the last megabytes are enough
        if o.len() > 4 << 20 {
          let cut = o.len() - (2 << 20);
          let cut = (cut..o.len()).find(|&i| o.is_char_boundary(i)).unwrap_or(0);
          o.drain(..cut);
          d.fetch_add(cut, std::sync::atomic::Ordering::SeqCst);
        }
      }
    });
    Ok(Self {
      started: None,
      _stdin: child.stdin.take(),
      child,
      out,
      dropped,
    })
  }

  fn alive(&mut self) -> bool {
    matches!(self.child.try_wait(), Ok(None))
  }

  /// where its output ends, counted from its start
  fn len(&self) -> usize {
    let o = lock(&self.out);
    o.len() + self.dropped.load(std::sync::atomic::Ordering::SeqCst)
  }

  /// its output after `mark` (len), what is still kept of it
  fn since(&self, mark: usize) -> String {
    let o = lock(&self.out);
    let at = mark.saturating_sub(self.dropped.load(std::sync::atomic::Ordering::SeqCst));
    let at = (at.min(o.len())..o.len())
      .find(|&i| o.is_char_boundary(i))
      .unwrap_or(o.len());
    o[at..].to_string()
  }

  /// Waits until its output after `mark` holds one of `texts`: which one, else None (timeout, or
  /// it exited)
  fn wait_for(&mut self, mark: usize, texts: &[&str], timeout: Duration) -> Option<usize> {
    let end = Instant::now() + timeout;
    loop {
      let since = self.since(mark);
      if let Some(i) = texts.iter().position(|t| since.contains(t)) {
        return Some(i);
      }
      if Instant::now() > end || !self.alive() {
        return None;
      }
      std::thread::sleep(Duration::from_millis(50));
    }
  }

  fn kill(&mut self) {
    let _ = self.child.kill();
    let _ = self.child.wait();
    if let Some(s) = &self.started {
      let pid = self.child.id();
      lock(s).retain(|(p, _)| *p != pid);
    }
  }
}

// the colors of a terminal taken out (goalc writes them whatever its options)
fn strip_ansi(s: &str) -> String {
  let mut out = String::with_capacity(s.len());
  let mut chars = s.chars().peekable();
  while let Some(c) = chars.next() {
    if c != '\x1b' {
      out.push(c);
      continue;
    }
    if chars.peek() == Some(&'[') {
      chars.next();
      for c in chars.by_ref() {
        if c.is_ascii_alphabetic() {
          break;
        }
      }
    }
  }
  out
}

/// goalc, kept between tries: it learned the game's types once
struct Goalc {
  program: Program,
  /// its nREPL port (the forms it compiles come there)
  port: u16,
  /// the installation it compiles for
  data: String,
  /// the forms sent: each one's mark of the end
  evals: u64,
  /// what it printed for the last form (its errors included)
  last: String,
}

impl Goalc {
  /// Compiles `form` (run by the game when connected): what goalc printed for it, or the error it
  /// printed. Its prompt comes before its answers: a mark printed by goalc itself after the form
  /// (sent behind it: goos' `fmt`, flushed, unlike its `print`) says it is done.
  fn eval(&mut self, form: &str, timeout: Duration) -> Result<String, String> {
    self.evals += 1;
    let done = format!("jle-done-{}", self.evals);
    let mark = self.program.len();
    let mut s = TcpStream::connect(("127.0.0.1", self.port)).map_err(|e| e.to_string())?;
    for body in [form.to_string(), format!("(seval (fmt #t \"{done}\n\"))")] {
      let mut msg = (body.len() as u32).to_le_bytes().to_vec();
      msg.extend_from_slice(&10u32.to_le_bytes()); // an expression to evaluate
      msg.extend_from_slice(body.as_bytes());
      s.write_all(&msg).map_err(|e| e.to_string())?;
    }
    if self.program.wait_for(mark, &[&done], timeout).is_none() {
      return Err(strf!(
        tr("game_test.error.compiler_silent"),
        form_head(form)
      ));
    }
    drop(s);
    let answer = self.program.since(mark);
    let answer = answer.split(&done).next().unwrap_or_default().to_string();
    self.last = answer.clone();
    for bad in [
      "REPL Error",
      "Compilation Error",
      "-- Compilation Error! --",
    ] {
      if answer.contains(bad) {
        return Err(strf!(
          tr("game_test.error.compile"),
          form_head(form),
          last_lines(&answer, 8)
        ));
      }
    }
    Ok(answer)
  }

  /// The value of `form` in the game, as goalc prints it after its prompt ("gc> 1        #x1 ..."):
  /// its first word
  fn value(&mut self, form: &str) -> Result<String, String> {
    let a = self.eval(form, Duration::from_secs(20))?;
    Ok(
      a.lines()
        .filter_map(|l| l.trim_start().strip_prefix("gc> "))
        .filter_map(|l| l.split_whitespace().next())
        .next_back()
        .unwrap_or_default()
        .to_string(),
    )
  }

  fn connected(&self) -> bool {
    let o = lock(&self.program.out);
    o.rfind("gc> ") > o.rfind("g > ")
  }
}

#[cfg(test)]
mod make_tests {
  use super::*;

  #[test]
  fn a_parent_type_goalc_does_not_know_found_in_the_sources() {
    let a = "-- Compilation Error! --
Type Error: Type squad-control is unknown

Function:
top-level";
    assert_eq!(
      unknown_name(a).map(|n| n.0).as_deref(),
      Some("squad-control")
    );
    let g = "The symbol *race-state* was looked up as a global variable, but it does not exist.
Form:";
    let (name, ways) = unknown_name(g).unwrap();
    assert_eq!(
      (name.as_str(), ways.contains(&"define")),
      ("*race-state*", true)
    );
    assert_eq!(unknown_name("Successfully built all 3 targets"), None);
    for (said, name) in [
      (
        "Type Error: Type battlecontroller is not fully defined.",
        "battlecontroller",
      ),
      (
        "No method or function named bot-simple-check-too-far for type sig-atoll",
        "bot-simple-check-too-far",
      ),
    ] {
      assert_eq!(unknown_name(said).map(|n| n.0).as_deref(), Some(name));
    }
    let dir = crate::io::test_library::temp_dir("game-test-src");
    std::fs::create_dir_all(dir.join("levels/common")).unwrap();
    std::fs::write(
      dir.join("levels/common/squad-control-h.gc"),
      "(deftype squad-control (basic)
  ())",
    )
    .unwrap();
    std::fs::write(
      dir.join("levels/other.gc"),
      "(deftype squad-control-other (basic) ())",
    )
    .unwrap();
    std::fs::write(
      dir.join("levels/race.gc"),
      "(define *race-state* (new 'static 'race-state))",
    )
    .unwrap();
    assert_eq!(
      file_defining(&dir, "squad-control", &["deftype"], &[]).as_deref(),
      Some("squad-control-h")
    );
    assert_eq!(
      file_defining(&dir, "*race-state*", &["define"], &[]).as_deref(),
      Some("race")
    );
    assert_eq!(file_defining(&dir, "nothing", &["deftype"], &[]), None);
    let _ = std::fs::remove_dir_all(&dir);
  }
}

fn form_head(form: &str) -> String {
  form.chars().take(60).collect()
}

fn last_lines(text: &str, n: usize) -> String {
  let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
  lines[lines.len().saturating_sub(n)..].join("\n")
}

/// a port of this computer no one listens on
fn free_port() -> u16 {
  TcpListener::bind(("127.0.0.1", 0))
    .and_then(|l| l.local_addr())
    .map(|a| a.port())
    .unwrap_or(0)
}

/// gk listens for goalc on 8111 + the game's number (Jak 3: 8114) whatever its --port says
/// (game/runtime.cpp, deci2_runner: `DECI2_PORT - 1 + g_game_version`): two games, two tries, or a
/// try and another session's game, cannot run together. In gk's code that is `mov edi, 8111` then
/// `add edi, [g_game_version]` (bf af 1f 00 00 03 3d): a copy of the installation's gk with 8111
/// changed listens on `port` (the game numbered `version`: Jak 3 is 3). The copy goes to `dir`
/// (gk.exe, its name kept: a try stops its programs by name), made again when the installation's
/// changes; the installation is never written. None when its code is not that (another build).
pub fn gk_on_port(gk: &Path, version: u32, port: u16, dir: &Path) -> Option<PathBuf> {
  const K_LISTENER: [u8; 3] = [0xbf, 0xaf, 0x1f];
  const K_THEN: [u8; 4] = [0x00, 0x00, 0x03, 0x3d];
  let out = dir.join(gk.file_name()?);
  let stamp = dir.join("from.txt");
  let modified = |p: &Path| std::fs::metadata(p).ok().and_then(|m| m.modified().ok());
  let from = format!("{}|{:?}|{port}", gk.display(), modified(gk));
  if out.is_file() && std::fs::read_to_string(&stamp).is_ok_and(|s| s == from) {
    return Some(out);
  }
  let mut code = std::fs::read(gk).ok()?;
  let at: Vec<usize> = code
    .windows(7)
    .enumerate()
    .filter(|(_, w)| w[..3] == K_LISTENER && w[3..] == K_THEN)
    .map(|(i, _)| i + 1)
    .collect();
  // that instruction once, else not the gk this knows
  let [at] = at[..] else { return None };
  let base = (port as u32).checked_sub(version)?;
  code[at..at + 4].copy_from_slice(&base.to_le_bytes());
  std::fs::create_dir_all(dir).ok()?;
  std::fs::write(&out, code).ok()?;
  std::fs::write(&stamp, from).ok()?;
  Some(out)
}

/// The gk of a try and the port it listens on: a copy of the installation's on a free port of
/// PRIVATE_PORTS (never 8114: another session's game may come), else the installation's on its
/// own (8111 + the game's number: Jak 3's 8114)
fn game_program(install: &GameInstall, dir: &Path) -> (PathBuf, u16) {
  let version = GAMES
    .iter()
    .position(|g| *g == install.game)
    .map_or(3, |i| i as u32 + 1);
  let own_port = GAME_PORT - 3 + version as u16;
  if let Some(port) = PRIVATE_PORTS.clone().find(|&p| !port_taken(p))
    && let Some(gk) = gk_on_port(
      Path::new(&install.gk),
      version,
      port,
      &dir.join(format!("gk-{port}")),
    )
  {
    return (gk, port);
  }
  (PathBuf::from(&install.gk), own_port)
}

fn port_taken(port: u16) -> bool {
  TcpListener::bind(("0.0.0.0", port)).is_err() || TcpListener::bind(("127.0.0.1", port)).is_err()
}

/// What a try keeps between tries: goalc, the game started, the files put into the installed game
#[derive(Default)]
struct Session {
  goalc: Option<Goalc>,
  gk: Option<Program>,
  files: Vec<PathBuf>,
}

/// Kills the process `pid` if it is still `name` (a program a try started: its id may have gone to
/// another program since)
fn kill_started(pid: u32, name: &str) {
  let mut cmd = if cfg!(windows) {
    let mut c = Command::new("taskkill");
    c.args(["/F", "/FI"])
      .arg(format!("PID eq {pid}"))
      .arg("/FI")
      .arg(format!(
        "IMAGENAME eq {name}{}",
        std::env::consts::EXE_SUFFIX
      ));
    c
  } else {
    // its program (Linux: its name, macOS: its path)
    let comm = Command::new("ps")
      .args(["-p", &pid.to_string(), "-o", "comm="])
      .output()
      .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
      .unwrap_or_default();
    if std::path::Path::new(&comm).file_name() != Some(std::ffi::OsStr::new(name)) {
      return;
    }
    let mut c = Command::new("kill");
    c.args(["-9", &pid.to_string()]);
    c
  };
  #[cfg(windows)]
  {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
  }
  let _ = cmd.output();
}

impl Session {
  fn stop_game(&mut self) {
    if let Some(mut gk) = self.gk.take() {
      gk.kill();
    }
  }

  fn stop(&mut self) {
    self.stop_game();
    if let Some(mut g) = self.goalc.take() {
      // killed, not quit: goalc quitting resets the game it is connected to
      g.program.kill();
    }
    for f in self.files.drain(..) {
      let _ = std::fs::remove_file(f);
    }
  }
}

/// The tries of the editor (Editor::game_test)
#[derive(Default)]
pub struct GameTestState {
  session: Arc<Mutex<Session>>,
  /// the last try: the step it is at, why it failed, how long it took
  last: Arc<Mutex<Value>>,
  /// gk's version by its path, asked once
  versions: Arc<Mutex<std::collections::BTreeMap<String, String>>>,
  started: Started,
}

impl GameTestState {
  /// The game and goalc stopped, the files taken out, those a try is using too
  fn stop(&self) {
    lock(&self.session).stop();
    for (pid, name) in lock(&self.started).drain(..) {
      kill_started(pid, name);
    }
  }
}

impl Drop for GameTestState {
  fn drop(&mut self) {
    self.stop();
  }
}

/// Where a try works, by game: <library>/cache/game-test/<game>/ (crate::prefs::cache_dir)
fn test_dir(game: &str) -> PathBuf {
  crate::prefs::cache_dir().join("game-test").join(game)
}

impl Editor {
  /// The installation of `game` levels are tried in: the host's, else the one of the settings;
  /// `(folder, from the host, the installation or why not)`
  fn game_install(&self, game: &str) -> (String, bool, Result<GameInstall, &'static str>) {
    let (folder, from_host) = self.game_folder(game);
    if folder.is_empty() {
      return (folder, from_host, Err("game_install.error.none"));
    }
    let found = find_install(game, Path::new(&folder)).map(|mut i| {
      i.version = self.gk_version(&i.gk);
      i
    });
    (folder, from_host, found)
  }

  /// The folder of `game`'s installation (its levels extracted from it, tried in it): the host's,
  /// else the settings', else the one the OpenGOAL Launcher installed it in; and whether the host
  /// gave it
  pub(crate) fn game_folder(&self, game: &str) -> (String, bool) {
    match self.host.game_installs.get(game) {
      Some(f) => (f.to_string_lossy().into_owned(), true),
      None => (
        Prefs::get()
          .game_installs
          .get(game)
          .cloned()
          .or_else(|| launcher_installs().remove(game))
          .unwrap_or_default(),
        false,
      ),
    }
  }

  /// gk's version ("v0.3.9"), asked once
  pub(crate) fn gk_version(&self, gk: &str) -> String {
    lock(&self.game_test.versions)
      .entry(gk.to_string())
      .or_insert_with(|| game_version(gk))
      .clone()
  }

  /// The settings' list (game_installs): `[{game, folder, from_host, from_launcher, install, error,
  /// extract_error}]`: the installation to try levels in or why not (`from_launcher`: found where
  /// the OpenGOAL Launcher installed it, no folder chosen), why its levels cannot be extracted (keys
  /// of lang/*.json, "" when they can)
  pub fn game_installs(&self) -> Value {
    let chosen = Prefs::get().game_installs.clone();
    let list: Vec<Value> = GAMES
      .iter()
      .map(|g| {
        let (folder, from_host, found) = self.game_install(g);
        let from_launcher = !from_host && !folder.is_empty() && !chosen.contains_key(*g);
        let extract_error = if folder.is_empty() {
          "game_install.error.none"
        } else {
          find_extraction(g, Path::new(&folder))
            .err()
            .unwrap_or_default()
        };
        json!({
          "game": g,
          "folder": folder,
          "from_host": from_host,
          "from_launcher": from_launcher,
          "install": found.as_ref().ok(),
          "error": found.err().unwrap_or_default(),
          "extract_error": extract_error,
        })
      })
      .collect();
    json!(list)
  }

  /// The settings' folder of `game` (set_game_install; "" forgets it, the Launcher's found again);
  /// the host's comes first. The other games that folder holds (the OpenGOAL Launcher's folder
  /// holds the three) and that have none get it too. `game` "all": every game the folder holds
  /// (not the host's), the others kept.
  pub fn set_game_install(&mut self, game: &str, folder: &str) -> Result<Value, String> {
    if game == "all" {
      let held: Vec<&str> = GAMES
        .iter()
        .copied()
        .filter(|g| {
          !self.host.game_installs.contains_key(*g) && disc_folder(g, Path::new(folder)).is_some()
        })
        .collect();
      if held.is_empty() {
        return Err(tr("game_install.error.no_game_there").into());
      }
      self.save_prefs(|p| {
        for g in held {
          p.game_installs.insert(g.into(), folder.into());
        }
      });
      return Ok(self.game_installs());
    }
    if !GAMES.contains(&game) {
      return Err(format!("unknown game {game}"));
    }
    if self.host.game_installs.contains_key(game) {
      return Err(tr("game_install.from_host").into());
    }
    let others: Vec<&str> = GAMES
      .iter()
      .copied()
      .filter(|g| {
        *g != game
          && !folder.is_empty()
          && self.game_folder(g).0.is_empty()
          && disc_folder(g, Path::new(folder)).is_some()
      })
      .collect();
    self.save_prefs(|p| {
      if folder.is_empty() {
        p.game_installs.remove(game);
      } else {
        for g in others.iter().copied().chain([game]) {
          p.game_installs.insert(g.into(), folder.into());
        }
      }
    });
    Ok(self.game_installs())
  }

  /// What the toolbar and the menu show (game_test_state): `available` (a try can start), `reason`
  /// (why not: a key), `busy`, `running` (the game of the last try is open), `last` {step, error,
  /// seconds, done}
  pub fn game_test_state(&self) -> Value {
    // in the game the level is made for
    let (_, _, found) = self.game_install(self.scene.settings.game());
    let reason = if !self.document_open() {
      "game_test.reason.no_document"
    } else if let Err(e) = &found {
      e
    } else {
      ""
    };
    let running = lock(&self.game_test.session)
      .gk
      .as_mut()
      .is_some_and(Program::alive);
    json!({
      "available": reason.is_empty(),
      "reason": reason,
      "busy": self.busy("game_test"),
      "running": running,
      "last": *lock(&self.game_test.last),
    })
  }

  /// Stops the game of the tries and goalc, takes their files out of the installed game
  /// (stop_game_test; the interface calls it when the window closes)
  pub fn stop_game_test(&mut self) {
    self.game_test.stop();
  }

  /// The checkpoint selected, numbered from 1 as the export numbers them (the visible ones, in the
  /// document's order); None when the selection is not one
  fn selected_checkpoint(&mut self) -> Option<usize> {
    self.scene.begin_frame();
    let cache = self.scene.cache();
    self
      .scene
      .nodes
      .iter()
      .enumerate()
      .filter(|(i, n)| {
        n.kind == crate::scene::NodeKind::Actor
          && n.extras["etype"] == super::arrange::K_CHECKPOINT
          && cache.visible[*i]
      })
      .position(|(_, n)| n.id == self.primary && self.selection.contains(&n.id))
      .map(|k| k + 1)
  }

  /// Level > Try in the game (test_in_game): a try on a worker, its steps in jle:progress and
  /// game_test_state; Jak starts at the checkpoint selected, else at the level's start
  /// The game's continue point showing `level` nearest to `start` with the document's ground
  /// under it (a level replaced is tried from where the game starts the player near it; one over
  /// no ground drops Jak into the void), else the nearest
  fn replaced_continue(&mut self, level: &str, start: Vec3) -> Option<String> {
    let data = self.game_data()?;
    let shown = data
      .levels()
      .values()
      .flat_map(|l| &l.continues)
      // the city's continues show ctywide by its aliases (ctywide-ff, ctywide-kg...: the game's
      // `level-status?` loads ctywide for them)
      .filter(|c| {
        c.shows
          .iter()
          .any(|s| s == level || s.strip_prefix(level).is_some_and(|r| r.starts_with('-')))
      });
    self.scene.begin_frame();
    let checks = check_points(&self.scene, shown);
    start_continue(&checks, start).map(|c| c.name.clone())
  }

  /// The exports of the library: <library>/exports/<project>/, and those of a folder of projects
  /// (exports/<group>/<project>/)
  pub(crate) fn export_dirs(&self) -> Vec<PathBuf> {
    let list = |d: &Path| -> Vec<PathBuf> {
      let mut v: Vec<PathBuf> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
      v.sort();
      v
    };
    let mut out = Vec::new();
    for d in list(&Path::new(&self.library_root).join("exports")) {
      if d.join("custom_assets").is_dir() {
        out.push(d);
      } else {
        out.extend(
          list(&d)
            .into_iter()
            .filter(|s| s.join("custom_assets").is_dir()),
        );
      }
    }
    out
  }

  /// The levels the document's doors and zones load (og_behavior.loads, og_zone.loads) that were
  /// exported, and those the zones of these load in turn (their region scripts' want-load):
  /// (name, the export's folder holding custom_assets/<game>/levels/<name>/)
  fn linked_levels(&self) -> Vec<(String, PathBuf)> {
    let mut todo: Vec<String> = Vec::new();
    for n in &self.scene.nodes {
      if let Some(l) = n.extras["og_behavior"]["loads"].as_str() {
        todo.push(l.to_string());
      }
      if let Some(l) = n.extras["og_zone"]["loads"].as_str() {
        todo.extend(l.split_whitespace().map(str::to_string));
      }
    }
    let dirs = self.export_dirs();
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    while let Some(name) = todo.pop() {
      if name.is_empty() || seen.contains(&name) {
        continue;
      }
      seen.push(name.clone());
      let level_dir = |d: &PathBuf| {
        d.join("custom_assets")
          .join(TRIED)
          .join("levels")
          .join(&name)
      };
      let Some(at) = dirs
        .iter()
        .find(|d| level_dir(d).join("level-info.gc").is_file())
      else {
        continue;
      };
      // the levels its own zones load: in their scripts (`want-load`, older exports), or in the
      // level's code their scripts apply (`(jle-<name>-zone-levels '(<loads>) '(<unloads>))`)
      if let Ok(text) = std::fs::read_to_string(level_dir(at).join(format!("{name}.jsonc"))) {
        for part in text.split("(want-load ").skip(1) {
          let forms = part.split(')').take(8);
          for f in forms {
            if let Some(n) = f.trim_start_matches(' ').strip_prefix("(quote ") {
              todo.push(n.trim().to_string());
            }
          }
        }
      }
      let code = at
        .join("goal_src")
        .join("jak3")
        .join("levels")
        .join(&name)
        .join(format!("{name}-obs.gc"));
      if let Ok(text) = std::fs::read_to_string(code) {
        for part in text.split("-zone-levels '(").skip(1) {
          let loads = part.split(')').next().unwrap_or_default();
          todo.extend(loads.split_whitespace().map(str::to_string));
        }
      }
      out.push((name, at.clone()));
    }
    out
  }

  /// The levels added to the document that an export replaces (the slums opened where a new
  /// district starts): (the export's level, its folder, the level of the game it replaces), the
  /// latest export of each
  fn replaced_added_levels(&self) -> Vec<(String, PathBuf, String)> {
    let added: Vec<String> = self
      .document_levels()
      .iter()
      .filter(|l| l.role == super::levels::LevelRole::Added)
      .map(|l| l.name.clone())
      .collect();
    let mut found: Vec<(String, PathBuf, String, std::time::SystemTime)> = Vec::new();
    for dir in self.export_dirs() {
      let levels = dir.join("custom_assets").join(TRIED).join("levels");
      for lv in std::fs::read_dir(&levels).into_iter().flatten().flatten() {
        let info = lv.path().join("level-info.gc");
        let Ok(text) = std::fs::read_to_string(&info) else {
          continue;
        };
        // the export's own words (io/game_export/write.rs): ";; <name> replaces <level> in the game."
        let Some(first) = text.lines().next() else {
          continue;
        };
        let words: Vec<&str> = first.trim_start_matches(";;").split_whitespace().collect();
        let [name, "replaces", level, ..] = words[..] else {
          continue;
        };
        if !added.iter().any(|a| a == level) {
          continue;
        }
        let when = std::fs::metadata(&info)
          .and_then(|m| m.modified())
          .unwrap_or(std::time::UNIX_EPOCH);
        found.push((name.to_string(), dir.clone(), level.to_string(), when));
      }
    }
    found.sort_by(|a, b| b.3.cmp(&a.3));
    let mut out: Vec<(String, PathBuf, String)> = Vec::new();
    for (name, at, level, _) in found {
      if !out.iter().any(|o| o.2 == level) {
        out.push((name, at, level));
      }
    }
    out
  }

  pub fn test_in_game(&mut self) -> Result<(), String> {
    if self.busy("game_test") {
      return Err(tr("game_test.busy").into());
    }
    let groups = self.linked_groups();
    // a level for Jak 1 or Jak II: the document alone (its export leaves out what links levels)
    if groups.is_empty() || self.scene.settings.game() != TRIED {
      return self.try_document(Vec::new());
    }
    // a project of several levels: tried from the level of the selection, else from its first
    // level; the others exported again into the try's folder, with the options of their last
    // export, and built with it (in place of the level of the game they replace)
    let main = groups
      .iter()
      .copied()
      .find(|&g| self.selection.contains(&self.primary) && self.scene.is_ancestor(g, self.primary))
      .unwrap_or(groups[0]);
    let mut others = Vec::new();
    for g in groups.into_iter().filter(|&g| g != main) {
      let name = self
        .scene
        .find(g)
        .map(|n| n.name.clone())
        .unwrap_or_default();
      let folder = test_dir(TRIED).join("linked").join(&name);
      let _ = std::fs::remove_dir_all(&folder);
      let (work, o) = self.linked_export_work(g, &folder.to_string_lossy())?;
      others.push((work, o, folder));
    }
    let level = self.linked_scene(main);
    let kept = std::mem::replace(&mut self.scene, level);
    let tried = self.try_document(others);
    self.scene = kept;
    tried
  }

  /// The try of the document, `others` exported and built with it: (their export, its options,
  /// its folder)
  fn try_document(
    &mut self,
    others: Vec<(ExportWork, LevelExportOptions, PathBuf)>,
  ) -> Result<(), String> {
    // in the game the level is made for; what only Jak 3's export makes (levels replaced, linked)
    // is Jak 3's
    let game = self.scene.settings.game().to_string();
    let jak3 = game == TRIED;
    let (_, _, found) = self.game_install(&game);
    let install = found.map_err(|e| tr(e).to_string())?;
    // another game listening where goalc connects (only for the installation's gk itself, on
    // 8114): told now, nothing written
    let ours = lock(&self.game_test.session)
      .gk
      .as_mut()
      .is_some_and(Program::alive);
    let dir = test_dir(&game);
    let (gk, port) = game_program(&install, &dir);
    if !ours && port_taken(port) {
      return Err(strf!(tr("game_test.error.port_taken"), port));
    }
    // the document exported as the level of the tries, the Export window's options kept
    let work = dir.join("work");
    let mut o = self.default_export_options();
    o.name = NAME.into();
    o.nickname = NICKNAME.into();
    o.iso_name = "JLETEST".into();
    // a level of the game replaced: tried in its place (its region trees, its code, read by the
    // export from the level replaced)
    // its own, else the one its last export replaced (the Export window's choice)
    let replaces = if jak3 {
      self.level_replaces(0)
    } else {
      String::new()
    };
    o.replaces = replaces.clone();
    o.region_trees = Value::Null;
    o.folder = work.to_string_lossy().into_owned();
    o.start = self.export_start_point();
    // where Jak starts: at the checkpoint selected (its continue point, numbered as the export
    // numbers them), else at the level's start
    let from = match self.selected_checkpoint() {
      Some(k) if replaces.is_empty() => format!("{NAME}-checkpoint-{k}"),
      _ if replaces.is_empty() => format!("{NAME}-start"),
      // a level replaced: the game's continue point showing it nearest to the start
      _ => self
        .replaced_continue(&replaces, o.start)
        .ok_or_else(|| strf!(tr("game_test.error.no_continue"), &replaces))?,
    };
    let mut linked: Vec<(String, PathBuf)> = Vec::new();
    let mut in_place: Vec<(String, String)> = Vec::new();
    let mut works: Vec<ExportWork> = Vec::new();
    for (work, o, folder) in others {
      if !o.replaces.is_empty() {
        in_place.push((o.name.clone(), o.replaces.clone()));
      }
      linked.push((o.name, folder));
      works.push(work);
    }
    let (doors, added) = if jak3 {
      (self.linked_levels(), self.replaced_added_levels())
    } else {
      Default::default()
    };
    for l in doors {
      if !linked.iter().any(|x| x.0 == l.0) {
        linked.push(l);
      }
    }
    // the levels added to it that an export replaces: built and loaded in their place
    for (name, at, level) in added {
      if !linked.iter().any(|l| l.0 == name) && !in_place.iter().any(|p| p.1 == level) {
        linked.push((name.clone(), at));
        in_place.push((name, level));
      }
    }
    let kept = (self.export.options.clone(), self.export.level.clone());
    let ocean = jak3 && o.ocean == "city";
    let export = self.export_work(o);
    (self.export.options, self.export.level) = kept;
    works.push(Box::new(export?));
    let export = move || export_all(works);
    let _ = std::fs::remove_dir_all(work.join("custom_assets"));
    let _ = std::fs::remove_dir_all(work.join("goal_src"));
    *lock(&self.game_test.last) = json!({"step": "game_test.step.export", "done": false});
    let try_ = Try {
      install,
      dir,
      session: self.game_test.session.clone(),
      programs: self.game_test.started.clone(),
      last: self.game_test.last.clone(),
      notify: self.notify.clone(),
      started: Instant::now(),
      from,
      gk,
      port,
      replaces,
      ocean,
      linked,
      in_place,
      hour: self.weather.mood.hour,
    };
    self.run_job(
      "game_test",
      tr("game_test.title").into(),
      move || try_.run(export),
      |ed, (result, read): TryResult| {
        ed.export.originals.extend(read);
        let mut last = lock(&ed.game_test.last);
        match result {
          Ok(seconds) => {
            log_info!(tr("log.game_test_done"), format!("{seconds:.0}"));
            *last = json!({"step": "game_test.step.done", "seconds": seconds, "done": true});
          }
          Err(e) => {
            log_error!(tr("log.game_test_failed"), &e);
            last["error"] = json!(e);
            last["done"] = json!(true);
          }
        }
      },
    );
    Ok(())
  }
}

/// The models of the props of the levels built (their name, their export's folder: the custom_models
/// of their .jsonc, io/prop_actors.rs) copied into the project's
/// custom_assets/<game>/models/custom_levels/, where build-actor and the level builder read them.
/// Answers their names.
fn copy_prop_models(
  levels: impl Iterator<Item = (String, PathBuf)>,
  proj: &Path,
  game: &str,
) -> Result<Vec<String>, String> {
  let to = proj
    .join("custom_assets")
    .join(game)
    .join("models/custom_levels");
  let mut out: Vec<String> = Vec::new();
  for (name, at) in levels {
    let assets = at.join("custom_assets").join(game);
    let jsonc = read_jsonc(
      &assets
        .join("levels")
        .join(&name)
        .join(format!("{name}.jsonc")),
    )?;
    for m in jsonc["custom_models"].as_array().into_iter().flatten() {
      let Some(m) = m.as_str().filter(|m| !out.iter().any(|o| o == m)) else {
        continue;
      };
      std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
      let file = format!("{m}.glb");
      std::fs::copy(
        assets.join("models/custom_levels").join(&file),
        to.join(&file),
      )
      .map_err(|e| format!("{file}: {e}"))?;
      out.push(m.to_string());
    }
  }
  Ok(out)
}

/// What a try gives back: its time or why it failed, the levels the export read
type TryResult = (Result<f64, String>, Vec<(String, Arc<crate::scene::Scene>)>);

/// A try, on its worker
struct Try {
  install: GameInstall,
  dir: PathBuf,
  session: Arc<Mutex<Session>>,
  programs: Started,
  last: Arc<Mutex<Value>>,
  notify: Option<Notify>,
  started: Instant,
  /// the continue point Jak starts at
  from: String,
  /// the game program and the port it listens on (game_program)
  gk: PathBuf,
  port: u16,
  /// the level of the game the document replaces ("": a level of its own)
  replaces: String,
  /// Haven's sea drawn with it (the export's ocean): set on the level replaced too
  ocean: bool,
  /// the levels its doors load, exported before: (name, the export's folder)
  linked: Vec<(String, PathBuf)>,
  /// of `linked`, those replacing a level added to the document: (name, the level of the game)
  in_place: Vec<(String, String)>,
  /// the hour of the editor's game view, given to Jak 1's clock (it starts at midnight)
  hour: f32,
}

impl Try {
  fn started(&self, p: &mut Program, name: &'static str) {
    lock(&self.programs).push((p.child.id(), name));
    p.started = Some(self.programs.clone());
  }

  fn step(&self, n: usize, key: &str) {
    *lock(&self.last) = json!({"step": key, "done": false});
    if let Some(notify) = &self.notify {
      let job = Job {
        id: "game_test".into(),
        label: format!("{}: {}", tr("game_test.title"), tr(key)),
        done: n,
        total: STEPS,
        finished: false,
      };
      notify("jle:progress", json!(job));
    }
  }

  fn run(self, export: impl FnOnce() -> ExportResult) -> TryResult {
    // goalc and the game of the last try, out of the session while the try works (the interface
    // reads the session meanwhile)
    let (mut goalc, mut gk) = {
      let mut s = lock(&self.session);
      (s.goalc.take(), s.gk.take())
    };
    // the game of the last try gone (closed, crashed, or stopped after a try that failed): its
    // goalc, left connected to it, may never answer again (a make waited forever): a new one
    if !gk.as_mut().is_some_and(|p| p.alive())
      && let Some(mut g) = goalc.take()
    {
      g.program.kill();
    }
    let (r, goalc, read) = std::thread::scope(|scope| {
      // goalc learns the game's types while the level is exported and built
      let types = scope.spawn(|| self.goalc(goalc));
      self.step(0, "game_test.step.export");
      let (r, _, read) = export();
      let goalc = types.join().unwrap_or_else(|_| Err("goalc".into()));
      match (r, goalc) {
        (Ok(rep), Ok(mut g)) => {
          let r = self.play(&mut g, &mut gk, &rep.code_file);
          (r, Some(g), read)
        }
        (Ok(_), Err(e)) => (Err(e), None, read),
        (Err(e), g) => (Err(e), g.ok(), read),
      }
    });
    let mut s = lock(&self.session);
    s.goalc = goalc;
    s.gk = gk;
    if r.is_err() {
      s.stop_game();
    }
    (r.map(|()| self.started.elapsed().as_secs_f64()), read)
  }

  /// goalc for the installation, the game's types learned: the one kept, else a new one
  fn goalc(&self, kept: Option<Goalc>) -> Result<Goalc, String> {
    if let Some(mut g) = kept {
      if g.data == self.install.data && g.program.alive() {
        return Ok(g);
      }
      g.program.kill();
    }
    let proj = self.project()?;
    let port = free_port();
    let mut cmd = Command::new(&self.install.goalc);
    cmd
      .args(["-g", &self.install.game, "--proj-path"])
      .arg(&proj)
      .args([
        "-p",
        &port.to_string(),
        "--debug-port",
        &free_port().to_string(),
      ]);
    // what goalc says: <library>/cache/game-test/<game>/goalc.log
    let mut program = Program::start(cmd, self.dir.join("goalc.log"))?;
    self.started(&mut program, "goalc");
    if program
      .wait_for(0, &["Listening on"], Duration::from_secs(30))
      .is_none()
    {
      program.kill();
      return Err(strf!(
        tr("game_test.error.compiler_start"),
        last_lines(&program.since(0), 6)
      ));
    }
    let mut g = Goalc {
      program,
      port,
      data: self.install.data.clone(),
      evals: 0,
      last: String::new(),
    };
    // the engine compiled: goalc knows the game's types (a goalc of its own compiles everything
    // once, into its project's out/). A file using a global defined by a file out of its DGO
    // list's order (Jak 1's pad.gc, *pc-settings* of pckernel-impl.gc) has that file made first
    make(
      &mut g,
      "$OUT/obj/entity-debug.o",
      &proj.join("goal_src").join(&self.install.game),
    )?;
    Ok(g)
  }

  /// goalc's project, made again for another installation: links to the installed game's sources
  /// (goal_src), disc (iso_data) and art (decompiler_out/<game>/raw_obj, which the game's project
  /// copies the art groups from), a copy of the decompiler's configuration (its inputs.jsonc written
  /// for each try), its own out/ and custom_assets/
  fn project(&self) -> Result<PathBuf, String> {
    let proj = self.dir.join("goalc");
    let data = self.install.data();
    let game = &self.install.game;
    let marker = proj.join("installation.txt");
    let made_for = format!("{}\n2", self.install.data);
    if std::fs::read_to_string(&marker).ok().as_deref() != Some(made_for.as_str()) {
      let _ = std::fs::remove_file(&marker);
      let _ = std::fs::remove_dir_all(proj.join("out"));
      std::fs::create_dir_all(&proj).map_err(|e| e.to_string())?;
      for f in ["goal_src", "iso_data"] {
        link_folder(&proj.join(f), &data.join(f))?;
      }
      // a link to the installation's configuration before: taken out (not what it shows)
      let decompiler = proj.join("decompiler");
      if std::fs::read_link(&decompiler).is_ok()
        || std::fs::symlink_metadata(&decompiler).is_ok_and(|m| !m.is_dir())
      {
        link_folder(&decompiler, &data.join("decompiler"))?;
        std::fs::remove_dir(&decompiler).map_err(|e| e.to_string())?;
      }
      // the configuration copied (5 MB): the builder reads it from the project, and its list of DGOs
      // changes with each level
      let config = decompiler.join("config");
      copy_folder(
        &data.join("decompiler/config").join(game),
        &config.join(game),
      )?;
      // the other games' types, which the configuration names
      for other in ["jak1", "jak2"] {
        let from = data.join("decompiler/config").join(other);
        if other != game && from.is_dir() {
          link_folder(&config.join(other), &from)?;
        }
      }
      let art = proj.join("decompiler_out").join(game);
      std::fs::create_dir_all(art.join("textures")).map_err(|e| e.to_string())?;
      link_folder(
        &art.join("raw_obj"),
        &data.join("decompiler_out").join(game).join("raw_obj"),
      )?;
      std::fs::write(&marker, &made_for).map_err(|e| e.to_string())?;
    }
    // the game's assets: Jak 1's builder patches the common code's objects it reads from them
    // (game/assets/jak1/patches, its decompiler configuration's object_patches)
    if !proj.join("game").exists() && data.join("game").is_dir() {
      link_folder(&proj.join("game"), &data.join("game"))?;
    }
    // the folders the game's build writes into (its builder does not make them)
    for f in ["obj", "iso", "fr3"] {
      let _ = std::fs::create_dir_all(proj.join("out").join(game).join(f));
    }
    let _ = std::fs::create_dir_all(proj.join("custom_assets"));
    Ok(proj)
  }

  /// The level built by goalc as the game's project builds a custom level, its DGO and .fr3 put into
  /// the game, the game started on it (`gk`: the game of the last try, closed, then this one's)
  fn play(
    &self,
    goalc: &mut Goalc,
    gk: &mut Option<Program>,
    code_file: &str,
  ) -> Result<(), String> {
    let game = &self.install.game;
    let level = self
      .dir
      .join("work/custom_assets")
      .join(game)
      .join("levels")
      .join(NAME);
    let gd =
      std::fs::read_to_string(level.join(format!("{NAME}.gd"))).map_err(|e| e.to_string())?;
    self.step(1, "game_test.step.build");
    let proj = self.dir.join("goalc");
    // the level in the project, where the game's project looks for custom levels
    let levels = proj.join("custom_assets").join(game).join("levels");
    std::fs::create_dir_all(&levels).map_err(|e| e.to_string())?;
    link_folder(&levels.join(NAME), &level)?;
    // the levels its doors load, exported before: in the project too
    for (name, at) in &self.linked {
      link_folder(
        &levels.join(name),
        &at
          .join("custom_assets")
          .join(game)
          .join("levels")
          .join(name),
      )?;
    }
    // the builder reads the DGOs of inputs.jsonc: GAME.CGO (the common textures) and those holding
    // the level's art groups, as the game's own .gd files list them (all of them when one is not)
    let mut wanted: Vec<String> = Vec::new();
    let jsonc_files = std::iter::once(level.join(format!("{NAME}.jsonc"))).chain(
      self.linked.iter().map(|(name, at)| {
        at.join("custom_assets")
          .join(game)
          .join("levels")
          .join(name)
          .join(format!("{name}.jsonc"))
      }),
    );
    for f in jsonc_files {
      let jsonc = read_jsonc(&f)?;
      wanted.extend(
        jsonc["art_groups"]
          .as_array()
          .into_iter()
          .flatten()
          .filter_map(|v| v.as_str().map(String::from)),
      );
    }
    // the models of their props (io/prop_actors.rs): where build-actor and the level builder read
    // them, built before the DGOs
    let models = copy_prop_models(
      std::iter::once((NAME.to_string(), self.dir.join("work"))).chain(self.linked.iter().cloned()),
      &proj,
      game,
    )?;
    let inputs_file = |root: &Path| {
      root
        .join("decompiler/config")
        .join(game)
        .join("ntsc_v1/inputs.jsonc")
    };
    let mut inputs = read_jsonc(&inputs_file(&self.install.data()))?;
    if let Some(dgos) = art_group_dgos(&self.install, &wanted) {
      let mut names = vec!["CGO/GAME.CGO".to_string()];
      names.extend(dgos.into_iter().filter(|d| d != "CGO/GAME.CGO"));
      // Jak 1's sky: Sandover's, read from its DGO (io/game_export/other_games.rs)
      if game == "jak1" {
        names.push("DGO/VI1.DGO".into());
      }
      inputs["dgo_names"] = json!(names);
    }
    std::fs::write(
      inputs_file(&proj),
      serde_json::to_string_pretty(&inputs).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    // the game's project, then the level's steps, as the export's README adds them to game.gp: the
    // level, its code (the behaviors set in the editor, after the code of the game they derive
    // from: the .o files its DGO lists), its DGO
    let nick = NICKNAME.to_uppercase();
    let mut steps = format!(
      ";; the game's project and the level tried in Jak Level Editor\n\
       (load-file \"goal_src/{game}/game.gp\")\n\
       (build-custom-level \"{NAME}\")\n"
    );
    for m in &models {
      steps += &format!("(build-actor \"{m}\" :force-run #t)\n");
    }
    if !code_file.is_empty() {
      // after a file of the game's common code (Jak II's level code: its translucent surfaces)
      let common = format!("{}.o", crate::io::game_export::code_dependency(game));
      let deps: Vec<String> = std::iter::once(common.as_str())
        .chain(
          gd.split('"')
            .skip(1)
            .step_by(2)
            .filter(|f| f.ends_with(".o") && !f.ends_with("-obs.o")),
        )
        .map(|f| format!("\"$OUT/obj/{f}\""))
        .collect();
      steps += &format!(
        "(defstep :in \"{}\" :tool 'goalc :out '(\"$OUT/obj/{NAME}-obs.o\") :dep '({}))\n",
        code_file.replace('\\', "/"),
        deps.join(" ")
      );
    }
    steps += &format!("(custom-level-cgo \"{nick}.DGO\" \"{NAME}/{NAME}.gd\")\n");
    // the levels its doors load: built the same way, their code with them
    let mut linked_files: Vec<(String, String)> = Vec::new();
    for (name, at) in &self.linked {
      let lgd = at
        .join("custom_assets")
        .join(game)
        .join("levels")
        .join(name)
        .join(format!("{name}.gd"));
      let gd_text = std::fs::read_to_string(&lgd).map_err(|e| format!("{}: {e}", lgd.display()))?;
      let dgo = gd_text
        .split('"')
        .nth(1)
        .filter(|d| d.to_uppercase().ends_with(".DGO"))
        .map(str::to_uppercase)
        .ok_or_else(|| format!("{}: no DGO", lgd.display()))?;
      steps += &format!("(build-custom-level \"{name}\")\n");
      let code = at
        .join("goal_src")
        .join(game)
        .join("levels")
        .join(name)
        .join(format!("{name}-obs.gc"));
      if code.is_file() {
        steps += &format!(
          "(defstep :in \"{}\" :tool 'goalc :out '(\"$OUT/obj/{name}-obs.o\") :dep '(\"$OUT/obj/entity-debug.o\"))\n",
          code.to_string_lossy().replace('\\', "/")
        );
      }
      steps += &format!("(custom-level-cgo \"{dgo}\" \"{name}/{name}.gd\")\n");
      linked_files.push((dgo, format!("{name}.fr3")));
    }
    let project = proj.join(format!("{NAME}.gp"));
    std::fs::write(&project, steps).map_err(|e| e.to_string())?;
    goalc.eval(
      &format!(
        "(load-project \"{}\")",
        project.to_string_lossy().replace('\\', "/")
      ),
      Duration::from_secs(60),
    )?;
    let src = proj.join("goal_src").join(game);
    make(goalc, &format!("$OUT/obj/{NAME}.go"), &src)?;
    for m in &models {
      make(goalc, &format!("$OUT/obj/{m}-ag.go"), &src)?;
    }
    // its DGO: the level's code compiled, the game's code and art groups it lists (copied from the
    // game's art), packed
    self.step(2, "game_test.step.code");
    make(goalc, &format!("$OUT/iso/{nick}.DGO"), &src)?;
    for (name, _) in &self.linked {
      make(goalc, &format!("$OUT/obj/{name}.go"), &src)?;
    }
    for (dgo, _) in &linked_files {
      make(goalc, &format!("$OUT/iso/{dgo}"), &src)?;
    }
    // the game of the last try closed first: it reads the DGO
    if let Some(mut old) = gk.take() {
      old.kill();
    }
    self.step(3, "game_test.step.pack");
    let out = self.install.out();
    let built = proj.join("out").join(game);
    let mut files = vec![
      ("iso", format!("{nick}.DGO")),
      ("fr3", format!("{NAME}.fr3")),
    ];
    for (dgo, fr3) in &linked_files {
      files.push(("iso", dgo.clone()));
      files.push(("fr3", fr3.clone()));
    }
    {
      let mut s = lock(&self.session);
      for (dir, file) in &files {
        let put = out.join(dir).join(file);
        s.files.retain(|f| *f != put);
        s.files.push(put);
      }
    }
    for (dir, file) in &files {
      std::fs::copy(built.join(dir).join(file), out.join(dir).join(file))
        .map_err(|e| format!("{file}: {e}"))?;
    }
    // the levels' own sound banks (Jak 1's and Jak II's sounds of their zones, io/game_audio): in
    // the game's iso/ while it is tried, as the DGOs
    let linked_dirs = self.linked.iter().map(|(name, at)| {
      at.join("custom_assets")
        .join(game)
        .join("levels")
        .join(name)
    });
    for b in std::iter::once(level.clone())
      .chain(linked_dirs)
      .flat_map(|d| crate::io::game_audio::bank_files(&d))
    {
      let put = out.join("iso").join(b.file_name().unwrap_or_default());
      {
        let mut s = lock(&self.session);
        s.files.retain(|f| *f != put);
        s.files.push(put.clone());
      }
      std::fs::copy(&b, &put).map_err(|e| format!("{}: {e}", put.display()))?;
    }

    self.step(4, "game_test.step.start");
    if port_taken(self.port) {
      return Err(strf!(tr("game_test.error.port_taken"), self.port));
    }
    let mut cmd = Command::new(&self.gk);
    cmd
      .args(["--game", &self.install.game, "--proj-path"])
      .arg(self.install.data())
      .args(["--", "-boot", "-fakeiso", "-debug"]);
    let game = gk.insert(Program::start(cmd, self.dir.join("gk.log"))?);
    self.started(game, "gk");
    // its listener could not take the port (it says so before booting): another game has it.
    // Booted: "calling play-boot!" (Jak II, Jak 3), "calling play" (Jak 1)
    let booted = game.wait_for(
      0,
      &["calling play", "failed to bind"],
      Duration::from_secs(90),
    );
    let gk_out = game.since(0);
    match booted {
      _ if gk_out.contains("failed to bind") => {
        return Err(strf!(tr("game_test.error.port_taken"), self.port));
      }
      Some(_) => {}
      None => return Err(strf!(tr("game_test.error.game"), last_lines(&gk_out, 6))),
    }
    for _ in 0..20 {
      goalc.eval(
        &format!("(listen-to-target \"127.0.0.1\" {})", self.port),
        Duration::from_secs(15),
      )?;
      if goalc.connected() {
        break;
      }
      std::thread::sleep(Duration::from_millis(500));
    }
    if !goalc.connected() {
      return Err(tr("game_test.error.connect").into());
    }
    // the game booted (Jak there) before it is told anything
    wait_value(goalc, "(if *target* 1 0)", Duration::from_secs(90))?;

    self.step(5, "game_test.step.load");
    // a level's definition as the export writes it, declared to the running game
    let declare = |goalc: &mut Goalc, dir: &Path, name: &str| -> Result<(), String> {
      let info = std::fs::read_to_string(dir.join("level-info.gc")).map_err(|e| e.to_string())?;
      let define = info
        .find("(define ")
        .zip(info.find("(#when PC_PORT"))
        .map(|(a, b)| info[a..b].trim().to_string())
        .ok_or("level-info.gc")?;
      goalc.eval(&define, Duration::from_secs(60))?;
      goalc.eval(
        &format!("(cons! *level-load-list* '{name})"),
        Duration::from_secs(20),
      )?;
      Ok(())
    };
    if self.replaces.is_empty() {
      declare(goalc, &level, NAME)?;
    } else {
      // in place of the game's level: its definition loads the try's DGO (and draws Haven's sea)
      let r = &self.replaces;
      let ocean = if self.ocean {
        format!(" (set! (-> {r} ocean) '*ocean-map-city*)")
      } else {
        String::new()
      };
      goalc.eval(
        &format!("(begin (set! (-> {r} nickname) '{NICKNAME}){ocean})"),
        Duration::from_secs(20),
      )?;
    }
    for (name, at) in &self.linked {
      let dir = at
        .join("custom_assets")
        .join(&self.install.game)
        .join("levels")
        .join(name);
      if let Some((_, level)) = self.in_place.iter().find(|(n, _)| n == name) {
        // in place of the game's level: its definition loads that DGO
        let nick = read_jsonc(&dir.join(format!("{name}.jsonc")))?["nickname"]
          .as_str()
          .unwrap_or_default()
          .to_string();
        goalc.eval(
          &format!("(set! (-> {level} nickname) '{nick})"),
          Duration::from_secs(20),
        )?;
      } else {
        declare(goalc, &dir, name)?;
      }
    }
    if self.install.game == "jak1" {
      goalc.eval(&jak1_setup(self.hour), Duration::from_secs(20))?;
    } else {
      // the game's clock at the editor's hour: the level lit as the editor shows it (its lamps at
      // night)
      goalc.eval(&clock_at(self.hour), Duration::from_secs(20))?;
    }
    goalc.eval(
      &format!(
        "(start 'play (get-continue-by-name *game-info* \"{}\"))",
        self.from
      ),
      Duration::from_secs(30),
    )?;
    // the objects of the levels OpenGOAL's builder made are born whatever the game's option "PS2
    // actor visibility" says: it births only the objects whose bit is set in their level's
    // visibility, and such a level has none (its bits stay 0, its objects never come). A level for
    // Jak 1 or Jak II has no object (its export leaves them out)
    let jak3 = self.install.game == TRIED;
    if jak3 {
      goalc.eval(K_VISIBLE_OBJECTS, Duration::from_secs(20))?;
    }
    let shown = if self.replaces.is_empty() {
      NAME
    } else {
      self.replaces.as_str()
    };
    // Jak 3's level-status? takes a second argument, Jak 1's and Jak II's level-status none
    let status = if jak3 {
      format!("(level-status? *level* '{shown} #f)")
    } else {
      format!("(level-status *level* '{shown})")
    };
    wait_value(
      goalc,
      &format!("(if (= {status} 'active) 1 0)"),
      Duration::from_secs(120),
    )
  }
}

/// Where a try of a level replacing one of the game's starts: the continue point nearest to
/// `start` with ground under it, else the nearest
fn start_continue(checks: &[ContinueCheck], start: Vec3) -> Option<&ContinueCheck> {
  let d = |c: &ContinueCheck| crate::math::length(c.position - start);
  let nearest = |ok: bool| {
    checks
      .iter()
      .filter(|c| !ok || c.ok())
      .min_by(|a, b| d(a).total_cmp(&d(b)))
  };
  nearest(true).or_else(|| nearest(false))
}

/// Jak II's and Jak 3's clock at `hour` (their debug menu's way)
fn clock_at(hour: f32) -> String {
  let minutes = (hour.clamp(0.0, 23.99) * 60.0).round() as i32;
  format!(
    "(begin (send-event (ppointer->process *time-of-day*) 'change 'hour {} {}) 0)",
    minutes / 60,
    minutes % 60
  )
}

/// Jak 1 before Jak starts: its load boundaries (load-boundary-data.gc) taken away, lines of the
/// game's own world that load its levels when the camera crosses them, whatever level is shown: one
/// passes 6 m from the origin (`load village1 jungle`), and crossing it unloaded the level tried
/// (Jak fell through, the screen black, "outside of bsp"). Its clock at the editor's hour: it starts
/// at midnight when the game boots and runs a game hour a minute.
fn jak1_setup(hour: f32) -> String {
  format!(
    "(begin (set! *load-boundary-list* #f) (set-time-of-day {:.2}) 0)",
    hour.clamp(0.0, 23.99)
  )
}

/// Every frame, the visibility bits of the levels with no visibility data (the builder's) set, so
/// that their objects are born with the option "PS2 actor visibility" on (entity.gc's
/// actors-update checks `is-object-visible?` then); the objects' vis-id is 0
const K_VISIBLE_OBJECTS: &str = "(process-spawn-function process (lambda :behavior process ()   (loop (dotimes (i (-> *level* length)) (let ((lev (-> *level* level i)))   (when (and (= (-> lev status) 'active) (zero? (-> lev bsp visible-list-length)))   (let ((bits (the (pointer uint8) (-> lev vis-bits)))) (dotimes (k 16) (set! (-> bits k) #xff))))))   (suspend))) :name \"jle-visible\" :to *display-pool*)";

/// goalc makes `target` (a file of its project's outputs); an error when it does not say it built it.
/// The game's project gives each file of the game's code the files before it in its DGO's list as
/// dependencies, "slightly wrong" (game.gp): a file whose parent type is defined in another DGO's
/// list (Spargus' was-squad-control under the city's squad-control) stops the build when that file
/// was not compiled yet. The file of the game's sources (`src`) defining that type is made first,
/// then the target again (a few times at most).
fn make(goalc: &mut Goalc, target: &str, src: &Path) -> Result<(), String> {
  let mut made: Vec<String> = Vec::new();
  loop {
    let r = goalc.eval(&format!("(make \"{target}\")"), Duration::from_secs(600));
    // the file that failed is not the one to make first (a type it uses before defining it, which
    // another file declares)
    let mut skip = made.clone();
    skip.extend(
      goalc
        .last
        .split("Build failed on ")
        .nth(1)
        .and_then(|f| f.split(".gc").next())
        .and_then(|f| f.rsplit('/').next())
        .map(String::from),
    );
    let missing = unknown_name(&goalc.last)
      .and_then(|(name, ways)| file_defining(src, &name, ways, &skip))
      .filter(|_| made.len() < 32);
    match (r, missing) {
      (_, Some(file)) => {
        log_info!("game_test: %s first (it defines a parent type)", &file);
        goalc.eval(
          &format!("(make \"$OUT/obj/{file}.o\")"),
          Duration::from_secs(600),
        )?;
        made.push(file);
      }
      (Err(e), None) => return Err(e),
      (Ok(a), None) if !a.contains("Successfully built") => {
        return Err(strf!(tr("game_test.error.build"), last_lines(&a, 8)));
      }
      (Ok(_), None) => return Ok(()),
    }
  }
}

/// what goalc says it does not know, and the forms that define such a thing: a type ("Type
/// squad-control is unknown", Jak 1's "Type battlecontroller is not fully defined"), a global ("The
/// symbol *race-state* was looked up as a global variable, but it does not exist", "No method or
/// function named bot-simple-check-too-far for type sig-atoll")
fn unknown_name(answer: &str) -> Option<(String, &'static [&'static str])> {
  const TYPE: &[&str] = &["deftype", "declare-type"];
  const GLOBAL: &[&str] = &[
    "define",
    "define-perm",
    "defun",
    "defun-debug",
    "defbehavior",
  ];
  for (start, end, ways) in [
    ("Type Error: Type ", "is unknown", TYPE),
    ("Type Error: Type ", "is not fully defined", TYPE),
    ("No method or function named ", "for type", GLOBAL),
    (
      "The symbol ",
      "was looked up as a global variable, but it does not exist",
      GLOBAL,
    ),
  ] {
    let Some(at) = answer.find(start) else {
      continue;
    };
    let rest = &answer[at + start.len()..];
    let Some(name) = rest.split_whitespace().next() else {
      continue;
    };
    if rest[name.len()..].trim_start().starts_with(end) {
      return Some((name.to_string(), ways));
    }
  }
  None
}

/// the file (its name without .gc) of the game's sources under `src` that defines `t` with one of
/// the forms `ways`, but those of `skip`
fn file_defining(src: &Path, t: &str, ways: &[&str], skip: &[String]) -> Option<String> {
  let want: Vec<String> = ways
    .iter()
    .flat_map(|w| {
      [
        format!("({w} {t} "),
        format!(
          "({w} {t}
"
        ),
      ]
    })
    .collect();
  let mut dirs = vec![src.to_path_buf()];
  while let Some(d) = dirs.pop() {
    for e in std::fs::read_dir(&d).ok()?.flatten() {
      let p = e.path();
      if p.is_dir() {
        dirs.push(p);
      } else if p.extension().is_some_and(|x| x == "gc")
        && p
          .file_stem()
          .is_some_and(|s| !skip.iter().any(|k| s.to_string_lossy() == *k))
        && std::fs::read_to_string(&p)
          .is_ok_and(|text| want.iter().any(|w| text.contains(w.as_str())))
      {
        return p.file_stem().map(|s| s.to_string_lossy().into_owned());
      }
    }
  }
  None
}

/// Asks `form` until the game answers 1
fn wait_value(goalc: &mut Goalc, form: &str, timeout: Duration) -> Result<(), String> {
  let end = Instant::now() + timeout;
  while Instant::now() < end {
    if goalc.value(form)? == "1" {
      return Ok(());
    }
    if !goalc.connected() {
      return Err(tr("game_test.error.connect").into());
    }
    std::thread::sleep(Duration::from_millis(500));
  }
  Err(strf!(tr("game_test.error.timeout"), form_head(form)))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_replaced_level_starts_on_ground() {
    let cp = |name: &str, x: f32, ground: f32| ContinueCheck {
      name: name.into(),
      position: Vec3::new(x, 0.0, 0.0),
      ground,
    };
    let start = Vec3::default();
    // the nearest one floats over nothing: the farther one on the ground
    let checks = [cp("void", 1.0, f32::NAN), cp("ground", 50.0, 0.0)];
    assert_eq!(start_continue(&checks, start).unwrap().name, "ground");
    // none on the ground: the nearest all the same
    let checks = [cp("far", 50.0, f32::NAN), cp("near", 1.0, f32::NAN)];
    assert_eq!(start_continue(&checks, start).unwrap().name, "near");
    assert!(start_continue(&[], start).is_none());
  }

  #[test]
  fn a_gk_of_its_own_on_another_port() {
    // gk's code as it is built: the listener's port 8111 + the game's number
    let dir = std::env::temp_dir().join(format!("jle-gk-port-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let gk = dir.join("gk.exe");
    let listener = [0xbf, 0xaf, 0x1f, 0x00, 0x00, 0x03, 0x3d, 0x9d, 0x7b];
    let code = [&[0x90u8; 9][..], &listener[..], &[0xcc; 5][..]].concat();
    std::fs::write(&gk, &code).unwrap();
    let copy = gk_on_port(&gk, 3, 8131, &dir.join("gk-8131")).unwrap();
    let patched = std::fs::read(&copy).unwrap();
    // listens on 8131 for Jak 3; the installation's untouched; the copy named as it is
    assert_eq!(&patched[10..14], &(8131u32 - 3).to_le_bytes());
    assert_eq!(std::fs::read(&gk).unwrap(), code);
    assert_eq!(copy.file_name().unwrap(), "gk.exe");
    // made once: asked again, the same file
    assert_eq!(
      gk_on_port(&gk, 3, 8131, &dir.join("gk-8131")).unwrap(),
      copy
    );
    // another program (the instruction absent): none
    std::fs::write(&gk, [0x90u8; 20]).unwrap();
    assert!(gk_on_port(&gk, 3, 8132, &dir.join("gk-8132")).is_none());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_try_from_the_checkpoint_selected() {
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.new_document();
    let mut cps = Vec::new();
    for x in [0.0, 10.0] {
      assert!(ed.start_gameplay_placement("checkpoint", true));
      cps.push(
        ed.place_at(&crate::math::Mat4::translate(crate::math::Vec3::new(
          x, 0.0, 0.0,
        )))[0],
      );
    }
    ed.selection = [cps[1]].into_iter().collect();
    ed.primary = cps[1];
    assert_eq!(ed.selected_checkpoint(), Some(2));
    // its flag selected is not the checkpoint; nothing selected: the level's start
    ed.selection.clear();
    assert_eq!(ed.selected_checkpoint(), None);
  }

  #[test]
  fn a_folder_of_projects_exports_and_tries_together() {
    let root = std::env::temp_dir().join(format!("jle-try-group-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.library_root = root.to_string_lossy().into_owned();
    ed.new_document();
    // a project of projects/world/: its export in exports/world/
    let dir = root.join("projects").join("world").join("isle");
    std::fs::create_dir_all(&dir).unwrap();
    ed.project_path = dir.join("isle.glb").to_string_lossy().into_owned();
    assert_eq!(ed.project_group().as_deref(), Some("world"));
    let folder = ed.default_export_options().folder.replace('\\', "/");
    assert!(folder.ends_with("exports/world/isle"), "{folder}");
    // a zone loading a level exported there: built with the try
    let level = root
      .join("exports/world/beach/custom_assets")
      .join(TRIED)
      .join("levels/bch");
    std::fs::create_dir_all(&level).unwrap();
    std::fs::write(level.join("level-info.gc"), ";; bch").unwrap();
    assert!(ed.start_gameplay_placement("zone", true));
    let z = ed.place_at(&crate::math::Mat4::identity())[0];
    ed.set_zone(&serde_json::json!({"id": z, "loads": "ctywide-ff bch"}))
      .unwrap();
    let linked = ed.linked_levels();
    assert!(linked.len() == 1 && linked[0].0 == "bch" && linked[0].1.ends_with("beach"));
    // and the levels the zones of that level load (in its code)
    let code = root.join("exports/world/beach/goal_src/jak3/levels/bch");
    std::fs::create_dir_all(&code).unwrap();
    std::fs::write(
      code.join("bch-obs.gc"),
      "(defun jle-bch-zone-f0 ()
  (jle-bch-zone-levels '(ctywide-ff jgl) '(bch))
",
    )
    .unwrap();
    let level = root
      .join("exports/world/jungle/custom_assets")
      .join(TRIED)
      .join("levels/jgl");
    std::fs::create_dir_all(&level).unwrap();
    std::fs::write(level.join("level-info.gc"), ";; jgl").unwrap();
    let linked: Vec<String> = ed.linked_levels().into_iter().map(|l| l.0).collect();
    assert!(linked.contains(&"jgl".to_string()), "{linked:?}");
    let _ = std::fs::remove_dir_all(&root);
  }

  #[test]
  fn compiler_output_read() {
    assert_eq!(
      strip_ansi("\x1b[0m\x1b[1m\x1b[38;2;000;255;255mg > \x1b[0m[?2004h"),
      "g > [?2004h"
    );
    assert_eq!(
      last_lines("a\n\nb\nc\n", 2),
      "b\nc",
      "the last lines that say something"
    );
  }

  // a try needs a document and the game installed; it says why not (a key of lang/*.json)
  #[test]
  fn a_try_says_why_it_cannot_start() {
    let mut ed = Editor::new();
    let s = ed.game_test_state();
    assert_eq!(s["available"], false);
    assert_eq!(s["reason"], "game_test.reason.no_document");
    let installs = ed.game_installs();
    assert_eq!(installs.as_array().unwrap().len(), 3);
    let tmp = std::env::temp_dir().join(format!("jle-game-test-{}", std::process::id()));
    ed.host
      .game_installs
      .insert("jak3".into(), tmp.join("nowhere"));
    let jak3 = &ed.game_installs()[2];
    assert!(jak3["from_host"] == true && jak3["error"] == "game_install.error.no_folder");
    assert!(
      ed.set_game_install("jak3", "D:/elsewhere").is_err(),
      "the host's installation comes first"
    );
    assert!(ed.test_in_game().is_err());
  }

  // on its own, the editor finds the games where the OpenGOAL Launcher installed them; in the
  // Launcher, the folders it gives come first
  #[test]
  fn games_found_through_the_launcher_alone_or_in_it() {
    use crate::io::game_install::TEST_LAUNCHER;
    let tmp = std::env::temp_dir().join(format!("jle-launcher-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let settings = tmp.join("settings.json");
    let folder = tmp.join("OpenGOAL").to_string_lossy().replace('\\', "/");
    std::fs::write(
      &settings,
      format!(r#"{{"installationDir": "{folder}", "games": {{"jak1": {{"isInstalled": true}}}}}}"#),
    )
    .unwrap();
    TEST_LAUNCHER.with(|t| *t.borrow_mut() = Some(settings));
    let mut ed = Editor::new();
    let jak1 = &ed.game_installs()[0];
    assert_eq!(
      jak1["folder"],
      folder.as_str(),
      "standalone: the Launcher's folder"
    );
    assert_eq!(jak1["from_launcher"], true);
    assert_eq!(jak1["error"], "game_install.error.no_folder");
    // embedded in the Launcher: the folder it gives
    ed.host
      .game_installs
      .insert("jak1".into(), tmp.join("given"));
    let jak1 = &ed.game_installs()[0];
    assert!(jak1["from_host"] == true && jak1["from_launcher"] == false);
    // one folder for all: the games it holds take it, the host's and the others are kept
    let release = tmp.join("release");
    for g in ["jak1", "jak2"] {
      std::fs::create_dir_all(release.join("data/iso_data").join(g)).unwrap();
    }
    let r = release.to_string_lossy().replace('\\', "/");
    assert!(
      ed.set_game_install("all", &tmp.to_string_lossy()).is_err(),
      "no game there"
    );
    ed.set_game_install("all", &r).unwrap();
    let chosen = crate::prefs::Prefs::get().game_installs.clone();
    assert_eq!(chosen.get("jak2"), Some(&r), "held: chosen");
    assert!(!chosen.contains_key("jak1"), "the host's kept");
    assert!(chosen.get("jak3") != Some(&r), "not held: kept");
    crate::prefs::Prefs::get().game_installs.remove("jak2");
    TEST_LAUNCHER.with(|t| *t.borrow_mut() = None);
    let _ = std::fs::remove_dir_all(&tmp);
  }
}
