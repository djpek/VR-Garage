//! The background worker: keeps the picture of what's running up to date and
//! carries out the buttons.

use crate::probe::{self, Headset, Health, Install, Preset};
use crate::settings::{Settings, Streamer};
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Cmd {
    Refresh,
    UsbLink,
    StartStreamer,
    StopStreamer,
    StartSteamVr,
    StopSteamVr,
    Launch(String, String),
    /// launch after making sure the right streamer is up
    LaunchWith(String, String, Streamer),
    HeadsetWake,
    HeadsetReboot,
    HeadsetOpenApp,
    AlvrPreset(Preset),
    /// the whole sequence: link, streamer, wait for the headset, game
    RaceNight,
    Settings(Settings),
    Quit,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub time: String,
    pub text: String,
    pub bad: bool,
}

#[derive(Clone, Default)]
pub struct State {
    pub headset: Headset,
    pub link_ok: bool,
    pub alvr: Install,
    pub wivrn: Install,
    pub alvr_running: bool,
    pub wivrn_running: bool,
    pub steamvr_installed: bool,
    pub steamvr_running: bool,
    pub lmu_running: bool,
    pub openvr: String,
    pub health: Health,
    pub alvr_session: bool,
    pub log_from: String,
    pub log: Vec<String>,
    pub lines: VecDeque<Line>,
    pub busy: String,
    pub demo: bool,
    pub refreshed: Option<Instant>,
}

pub struct Control {
    pub state: Arc<Mutex<State>>,
    tx: Sender<Cmd>,
}

impl Control {
    pub fn start(s: Settings, demo: bool, notify: Arc<dyn Fn() + Send + Sync>) -> Control {
        let state = Arc::new(Mutex::new(State { demo, ..Default::default() }));
        let (tx, rx) = channel();
        let st = state.clone();
        std::thread::spawn(move || run(s, demo, st, rx, notify));
        Control { state, tx }
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
}

fn now() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

struct W {
    s: Settings,
    demo: bool,
    state: Arc<Mutex<State>>,
    notify: Arc<dyn Fn() + Send + Sync>,
    demo_t0: Instant,
}

impl W {
    fn say(&self, text: impl Into<String>, bad: bool) {
        let mut g = self.state.lock().unwrap();
        g.lines.push_back(Line { time: now(), text: text.into(), bad });
        while g.lines.len() > 300 {
            g.lines.pop_front();
        }
        drop(g);
        (self.notify)();
    }
    fn busy(&self, what: &str) {
        self.state.lock().unwrap().busy = what.into();
        (self.notify)();
    }
    fn wivrn(&self) -> bool {
        self.s.streamer == Streamer::Wivrn
    }
    fn streamer_cmd(&self, st: &State) -> String {
        if self.wivrn() {
            if self.s.wivrn_cmd.trim().is_empty() { st.wivrn.cmd.clone() } else { self.s.wivrn_cmd.clone() }
        } else if self.s.alvr_cmd.trim().is_empty() {
            st.alvr.cmd.clone()
        } else {
            self.s.alvr_cmd.clone()
        }
    }

    fn refresh(&self) {
        if self.demo {
            let t = self.demo_t0.elapsed().as_secs();
            let mut g = self.state.lock().unwrap();
            g.headset = Headset { adb: true, plugged: true, authorized: true, model: "Quest 2".into(), battery: Some(81), alvr_app: Some(true), wivrn_app: Some(true), note: String::new() };
            g.link_ok = t > 6;
            g.alvr = Install { found: true, cmd: "alvr_dashboard".into(), note: "~/alvr/bin/alvr_dashboard".into() };
            g.wivrn = Install { found: true, cmd: "wivrn-dashboard".into(), note: "WiVRn flatpak".into() };
            g.alvr_running = t > 12;
            g.steamvr_installed = true;
            g.steamvr_running = t > 18;
            g.lmu_running = t > 30;
            g.openvr = "SteamVR".into();
            g.health = Health { usb_speed: "5000".into(), usb_autosuspend: Some(true), governor: "powersave".into(), lmu_launch_options: Some("PRESSURE_VESSEL_FILESYSTEMS_RW=$XDG_RUNTIME_DIR/wivrn/comp_ipc %command%".into()) };
            g.alvr_session = true;
            g.log_from = "demo".into();
            g.log = vec!["[INFO] Dashboard started".into(), "[INFO] Client connected: Quest 2 (127.0.0.1)".into(), "[INFO] Streaming at 72 Hz, 180 Mbps".into()];
            g.refreshed = Some(Instant::now());
            return;
        }
        let headset = probe::headset();
        let link_ok = headset.authorized && probe::usb_link_ok(self.wivrn());
        let alvr = probe::find_alvr();
        let wivrn = probe::find_wivrn();
        let alvr_running = probe::running("alvr_dashboard|alvr_streamer|alvr_launcher");
        let wivrn_running = probe::running("wivrn-server|wivrn-dashboard");
        let steamvr_running = probe::running("vrserver|vrmonitor|vrcompositor");
        let lmu_running = probe::running("Le Mans Ultimate.exe");
        let openvr = probe::openvr_runtime();
        let (log_from, log) = probe::log_tail(self.wivrn(), 14);
        let health = probe::health();
        let alvr_session = probe::alvr_session_path().exists();
        let mut g = self.state.lock().unwrap();
        g.health = health;
        g.alvr_session = alvr_session;
        g.headset = headset;
        g.link_ok = link_ok;
        g.alvr = alvr;
        g.wivrn = wivrn;
        g.alvr_running = alvr_running;
        g.wivrn_running = wivrn_running;
        g.steamvr_installed = probe::steamvr_installed();
        g.steamvr_running = steamvr_running;
        g.lmu_running = lmu_running;
        g.openvr = openvr;
        g.log_from = log_from;
        g.log = log;
        g.refreshed = Some(Instant::now());
    }

    fn usb_link(&self) -> bool {
        if self.demo {
            self.say("USB link up on ports 9943, 9944 (demo)", false);
            return true;
        }
        let h = self.state.lock().unwrap().headset.clone();
        if !h.adb {
            self.say("adb isn't installed. Run: sudo apt install adb", true);
            return false;
        }
        if !h.plugged {
            self.say("No headset on the cable. Plug it in and try again.", true);
            return false;
        }
        if !h.authorized {
            self.say("The headset hasn't allowed this PC yet. Put it on and tick \"Allow USB debugging\".", true);
            return false;
        }
        match probe::usb_link(self.wivrn()) {
            Ok(m) => {
                self.say(m, false);
                true
            }
            Err(e) => {
                self.say(format!("Couldn't set up the USB link: {e}"), true);
                false
            }
        }
    }

    fn start_streamer(&self) -> bool {
        let st = self.state.lock().unwrap().clone();
        let other_running = if self.wivrn() { st.alvr_running } else { st.wivrn_running };
        if other_running {
            self.say(if self.wivrn() { "ALVR is running; stopping it first so the two don't fight." } else { "WiVRn is running; stopping it first so SteamVR goes back to its own runtime." }, false);
            if !self.demo {
                probe::stop(if self.wivrn() { "alvr_dashboard|alvr_streamer|alvr_launcher" } else { "wivrn-server|wivrn-dashboard" });
                std::thread::sleep(Duration::from_millis(1500));
            }
        }
        let cmd = self.streamer_cmd(&st);
        if cmd.is_empty() {
            self.say(format!("{} isn't installed, or I can't find it. Set its command in Settings.", if self.wivrn() { "WiVRn" } else { "ALVR" }), true);
            return false;
        }
        if self.demo {
            self.say(format!("Starting {} (demo)", if self.wivrn() { "WiVRn" } else { "ALVR" }), false);
            return true;
        }
        match probe::launch(&cmd) {
            Ok(()) => {
                self.say(format!("Started {}: {cmd}", if self.wivrn() { "WiVRn" } else { "ALVR" }), false);
                true
            }
            Err(e) => {
                self.say(format!("Couldn't start it: {e}"), true);
                false
            }
        }
    }

    fn stop_streamer(&self) {
        if self.demo {
            self.say("Stopped the streamer (demo)", false);
            return;
        }
        probe::stop("alvr_dashboard|alvr_streamer|alvr_launcher|wivrn-server|wivrn-dashboard");
        self.say("Stopped the streamer.", false);
    }

    fn start_steamvr(&self) {
        if self.demo {
            self.say("Starting SteamVR (demo)", false);
            return;
        }
        match probe::launch(&self.s.steamvr_cmd) {
            Ok(()) => self.say("Asked Steam to start SteamVR.", false),
            Err(e) => self.say(format!("Couldn't start SteamVR: {e}"), true),
        }
    }

    fn launch(&self, name: &str, cmd: &str) {
        if self.demo {
            self.say(format!("Launching {name} (demo)"), false);
            return;
        }
        match probe::launch(cmd) {
            Ok(()) => self.say(format!("Launched {name}."), false),
            Err(e) => self.say(format!("Couldn't launch {name}: {e}"), true),
        }
    }

    fn wait_for(&self, what: &str, secs: u64, check: impl Fn(&State) -> bool) -> bool {
        self.busy(&format!("Waiting for {what}…"));
        let until = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < until {
            self.refresh();
            if check(&self.state.lock().unwrap()) {
                self.busy("");
                return true;
            }
            std::thread::sleep(Duration::from_millis(1500));
        }
        self.busy("");
        false
    }

    fn race_night(&self) {
        self.say("Race night: setting everything up.", false);
        self.refresh();
        if !self.usb_link() {
            self.say("Stopped: fix the headset link first.", true);
            return;
        }
        if !self.start_streamer() {
            return;
        }
        let wivrn = self.wivrn();
        if !self.wait_for("the streamer", 30, |s| if wivrn { s.wivrn_running } else { s.alvr_running }) {
            self.say("The streamer didn't come up in 30 s. Check its window or the log below.", true);
            return;
        }
        if !wivrn {
            if !self.wait_for("SteamVR", 60, |s| s.steamvr_running) {
                self.say("SteamVR hasn't started. ALVR usually starts it itself; if not, press Start SteamVR.", true);
                return;
            }
        }
        self.say("Put the headset on and open the streamer app in it; it should connect to 127.0.0.1 over the cable.", false);
        self.launch("Le Mans Ultimate", &self.s.lmu_cmd.clone());
        self.say("Done. Keep this window open: it re-makes the USB link if the cable blips.", false);
    }
}

fn run(s: Settings, demo: bool, state: Arc<Mutex<State>>, rx: Receiver<Cmd>, notify: Arc<dyn Fn() + Send + Sync>) {
    let mut w = W { s, demo, state, notify, demo_t0: Instant::now() };
    w.refresh();
    let mut next_refresh = Instant::now() + Duration::from_secs(4);
    let mut next_link = Instant::now() + Duration::from_secs(8);
    loop {
        match rx.recv_timeout(Duration::from_millis(400)) {
            Ok(Cmd::Quit) => return,
            Ok(Cmd::Refresh) => w.refresh(),
            Ok(Cmd::UsbLink) => {
                w.usb_link();
                w.refresh();
            }
            Ok(Cmd::StartStreamer) => {
                w.start_streamer();
            }
            Ok(Cmd::StopStreamer) => w.stop_streamer(),
            Ok(Cmd::StartSteamVr) => w.start_steamvr(),
            Ok(Cmd::StopSteamVr) => {
                if !demo {
                    probe::stop("vrmonitor|vrserver|vrcompositor|vrdashboard|vrwebhelper");
                }
                w.say("Stopped SteamVR.", false);
            }
            Ok(Cmd::Launch(name, cmd)) => w.launch(&name, &cmd),
            Ok(Cmd::LaunchWith(name, cmd, streamer)) => {
                if w.s.streamer != streamer {
                    w.s.streamer = streamer;
                    w.say(format!("{name} wants {}; switching.", if streamer == Streamer::Wivrn { "WiVRn" } else { "ALVR" }), false);
                }
                w.refresh();
                let up = { let g = w.state.lock().unwrap(); if w.wivrn() { g.wivrn_running } else { g.alvr_running } };
                if !up {
                    w.usb_link();
                    if w.start_streamer() {
                        let wv = w.wivrn();
                        w.wait_for("the streamer", 30, |s| if wv { s.wivrn_running } else { s.alvr_running });
                    }
                }
                w.launch(&name, &cmd);
            }
            Ok(Cmd::HeadsetWake) => match if demo { Ok(()) } else { probe::headset_wake() } {
                Ok(()) => w.say("Woke the headset.", false),
                Err(e) => w.say(format!("Couldn't wake it: {e}"), true),
            },
            Ok(Cmd::HeadsetReboot) => match if demo { Ok(()) } else { probe::headset_reboot() } {
                Ok(()) => w.say("Rebooting the headset. It takes about a minute; the USB link is re-made when it's back.", false),
                Err(e) => w.say(format!("Couldn't reboot it: {e}"), true),
            },
            Ok(Cmd::HeadsetOpenApp) => match if demo { Ok(()) } else { probe::headset_open_app(w.wivrn()) } {
                Ok(()) => w.say("Opened the streamer app on the headset.", false),
                Err(e) => w.say(format!("Couldn't open it: {e}"), true),
            },
            Ok(Cmd::AlvrPreset(p)) => {
                let running = w.state.lock().unwrap().alvr_running;
                if running && !demo {
                    w.say("Stop ALVR first: it writes its settings file on exit and would undo the change.", true);
                } else if demo {
                    w.say(format!("Applied the {} preset (demo).", p.name()), false);
                } else {
                    let path = probe::alvr_session_path();
                    match std::fs::read_to_string(&path).map_err(|e| format!("no ALVR settings yet ({e}); start ALVR once, close it, then try again")).and_then(|t| probe::apply_alvr_preset(&t, p)) {
                        Ok((text, changed)) => {
                            let bak = path.with_extension("json.before-vr-garage");
                            if !bak.exists() {
                                let _ = std::fs::copy(&path, &bak);
                            }
                            match std::fs::write(&path, text) {
                                Ok(()) => w.say(format!("ALVR set to {}: {}. Backup at {}.", p.name(), changed.join(", "), bak.display()), false),
                                Err(e) => w.say(format!("Couldn't write ALVR's settings: {e}"), true),
                            }
                        }
                        Err(e) => w.say(e, true),
                    }
                }
            }
            Ok(Cmd::RaceNight) => {
                w.busy("Race night…");
                w.race_night();
                w.busy("");
                w.refresh();
            }
            Ok(Cmd::Settings(s)) => w.s = s,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            Err(_) => {}
        }
        if Instant::now() >= next_refresh {
            next_refresh = Instant::now() + Duration::from_secs(4);
            w.refresh();
            (w.notify)();
        }
        // adb reverse is forgotten when the cable blips; quietly put it back
        if w.s.keep_link && Instant::now() >= next_link {
            next_link = Instant::now() + Duration::from_secs(10);
            let (plugged, ok) = {
                let g = w.state.lock().unwrap();
                (g.headset.authorized, g.link_ok)
            };
            if plugged && !ok && !demo {
                if let Ok(m) = probe::usb_link(w.wivrn()) {
                    w.say(format!("{m} (re-made after the cable dropped)"), false);
                }
            }
        }
    }
}
