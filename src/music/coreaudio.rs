use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{title_hint, Analyzer, Groove, Reading, Votes, FPS};
use crate::win::SystemTap;

/// The listening thread: hears the speakers through a system audio tap, keeps judging it until
/// told to stop. Before macOS 14.2 there is no tap and the pet only dances when told to.
pub(super) fn listen(stop: &AtomicBool, out: &Mutex<Reading>) {
    let mut tap: Option<SystemTap> = None;
    let mut retry = Instant::now();
    let mut device_t = Instant::now();
    let mut ana = Analyzer::new(48_000);
    let mut votes = Votes::new();
    let mut fed = Instant::now();
    let mut last = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        if tap.is_none() && now >= retry {
            tap = SystemTap::open();
            retry = now + Duration::from_secs(if tap.is_some() { 3 } else { 30 });
        }
        if device_t.elapsed() > Duration::from_secs(10) {
            device_t = now;
            if tap.as_ref().is_some_and(|t| !t.still_default()) {
                tap = None;
                retry = now;
            }
        }
        // Opened before the app had made any sound, the tap could not leave the app out.
        if tap.as_ref().is_some_and(|t| !t.without_own) && crate::sound::audible() {
            tap = None;
            retry = now + Duration::from_secs(2);
            ana = Analyzer::new(ana.rate);
        }
        if let Some(t) = tap.as_ref().filter(|t| t.rate != ana.rate) {
            ana = Analyzer::new(t.rate);
        }
        let got = tap.as_ref().map_or(0, |t| {
            t.drain(|s| {
                for &x in s {
                    ana.push(x);
                }
            })
        });
        if got > 0 {
            fed = now;
        } else if now - fed > Duration::from_millis(200) {
            ana.silence(((now - last).as_secs_f32() * FPS) as usize);
        }
        last = now;
        votes.tick(&ana, now, out, player_title);
        // The tap buffers about a second, so waking 25 times a second loses nothing.
        let quiet = ana.peak < 0.001;
        ana.peak = 0.0;
        std::thread::sleep(Duration::from_millis(if tap.is_none() || quiet { 100 } else { 40 }));
    }
}

/// The style hinted by the song Spotify or Music is playing. Asked through JavaScript for
/// Automation, which neither starts an app that is closed nor fails when one is missing.
fn player_title() -> Option<Groove> {
    const SCRIPT: &str = r#"var out = [];
["Spotify", "Music"].forEach(function (n) {
  try {
    var a = Application(n);
    if (a.running() && a.playerState() == "playing") {
      var t = a.currentTrack();
      out.push(t.name() + " " + t.artist() + " " + (n == "Music" ? t.genre() : ""));
    }
  } catch (e) {}
});
out.join("\n");"#;
    let res = std::process::Command::new("/usr/bin/osascript").args(["-l", "JavaScript", "-e", SCRIPT]).output().ok()?;
    let text = String::from_utf8_lossy(&res.stdout);
    text.lines().find_map(title_hint)
}
