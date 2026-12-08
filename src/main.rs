#![forbid(unsafe_code)]
//! SigmaOS-screen-recorder CLI — recording session plans + recorder state.
//!
//! Sessions persist at $XDG_DATA_HOME/sigmaos/recorder.json.
//! Actual capture is delegated to the compositor/ffmpeg layer; this CLI
//! manages the session registry and recorder state machine.
//!
//! Commands: list, add, remove, state, start, stop, pause, resume.

use sigmaos_screen_recorder::{
    RecordingSession, RecordingState, ScreenRecorderEngine, ScreenRegion,
};
use std::path::PathBuf;
use std::process::exit;

fn db_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("sigmaos/recorder.json");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/share/sigmaos/recorder.json");
    }
    PathBuf::from("/tmp/sigmaos-recorder.json")
}

fn usage() -> ! {
    eprintln!("Usage: sigmaos-screen-recorder <command> [args]");
    eprintln!("Commands:");
    eprintln!("  list                                  List recording sessions");
    eprintln!("  add <id> <name> <x> <y> <w> <h> [--cursor] [--zoom] [--camera]");
    eprintln!("  remove <id>");
    eprintln!("  state                                 Show recorder state");
    eprintln!("  start | stop | pause | resume          Control recorder state");
    exit(2);
}

fn state_str(s: &RecordingState) -> &'static str {
    match s {
        RecordingState::Idle => "idle",
        RecordingState::Recording => "recording",
        RecordingState::Paused => "paused",
        RecordingState::Stopped => "stopped",
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    let path = db_path();
    let mut eng = ScreenRecorderEngine::load(&path).unwrap_or_else(|e| {
        eprintln!("sigmaos-screen-recorder: {e}");
        exit(1);
    });
    let mut dirty = false;

    match args[0].as_str() {
        "list" => {
            let sessions = eng.sessions();
            if sessions.is_empty() {
                println!("(no sessions)");
            }
            for s in sessions {
                println!(
                    "{}  {}  region={}x{}+{}+{}{}{}{}",
                    s.id,
                    s.name,
                    s.region.width,
                    s.region.height,
                    s.region.x,
                    s.region.y,
                    if s.synthetic_cursor { " cursor" } else { "" },
                    if s.auto_zoom { " zoom" } else { "" },
                    if s.camera_bubble { " camera" } else { "" }
                );
            }
        }
        "add" => {
            let id = args.get(1).map(String::as_str).unwrap_or_else(|| usage());
            let name = args.get(2).map(String::as_str).unwrap_or_else(|| usage());
            let x: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
            let y: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
            let w: u32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(0);
            let h: u32 = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(0);
            let sess = RecordingSession {
                id: id.to_string(),
                name: name.to_string(),
                region: ScreenRegion {
                    id: id.to_string(),
                    x,
                    y,
                    width: w,
                    height: h,
                },
                synthetic_cursor: args.iter().any(|a| a == "--cursor"),
                auto_zoom: args.iter().any(|a| a == "--zoom"),
                camera_bubble: args.iter().any(|a| a == "--camera"),
            };
            match eng.add_session(sess) {
                Ok(()) => {
                    dirty = true;
                    println!("added {id}");
                }
                Err(e) => {
                    eprintln!("sigmaos-screen-recorder: {e}");
                    exit(1);
                }
            }
        }
        "remove" => {
            let id = args.get(1).map(String::as_str).unwrap_or_else(|| usage());
            if eng.remove_session(id) {
                dirty = true;
                println!("removed {id}");
            } else {
                eprintln!("sigmaos-screen-recorder: no session {id:?}");
                exit(1);
            }
        }
        "state" => println!("{}", state_str(&eng.get_state())),
        "start" => {
            eng.start();
            println!("recording");
        }
        "stop" => {
            eng.stop();
            println!("stopped");
        }
        "pause" => {
            eng.pause();
            println!("paused");
        }
        "resume" => {
            eng.start();
            println!("recording");
        }
        _ => usage(),
    }

    if dirty {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = eng.save(&path) {
            eprintln!("sigmaos-screen-recorder: failed to save: {e}");
            exit(1);
        }
    }
}
