//! Finding out what's installed, what's running, and what the headset says.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub fn has(cmd: &str) -> bool {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file())).unwrap_or(false)
}

/// Runs a command with a time limit; returns stdout (stderr folded in on failure).
pub fn run(cmd: &str, args: &[&str], limit: Duration) -> Result<String, String> {
    let mut child = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{cmd}: {e}"))?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > limit => {
                let _ = child.kill();
                return Err(format!("{cmd} took too long"));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(text)
    } else {
        Err(format!("{}{}", text, String::from_utf8_lossy(&out.stderr)).trim().to_string())
    }
}

pub fn running(pattern: &str) -> bool {
    run("pgrep", &["-f", pattern], Duration::from_secs(2)).map(|o| !o.trim().is_empty()).unwrap_or(false)
}

fn flatpak_has(id: &str) -> bool {
    has("flatpak") && run("flatpak", &["info", id], Duration::from_secs(4)).is_ok()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Install {
    pub found: bool,
    /// how to start it
    pub cmd: String,
    pub note: String,
}

/// Where ALVR is: the tarball's `alvr_dashboard`, or the flatpak.
pub fn find_alvr() -> Install {
    if has("alvr_dashboard") {
        return Install { found: true, cmd: "alvr_dashboard".into(), note: "alvr_dashboard on PATH".into() };
    }
    let home = dirs::home_dir().unwrap_or_default();
    for p in [home.join("alvr/bin/alvr_dashboard"), home.join(".local/bin/alvr_dashboard"), home.join("Applications/alvr/bin/alvr_dashboard"), PathBuf::from("/opt/alvr/bin/alvr_dashboard")] {
        if p.is_file() {
            return Install { found: true, cmd: p.to_string_lossy().into(), note: p.to_string_lossy().into() };
        }
    }
    if let Ok(rd) = std::fs::read_dir(&home) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if n.starts_with("alvr") && e.path().is_dir() {
                let p = e.path().join("bin/alvr_dashboard");
                if p.is_file() {
                    return Install { found: true, cmd: p.to_string_lossy().into(), note: p.to_string_lossy().into() };
                }
            }
        }
    }
    if flatpak_has("com.valvesoftware.Steam.Utility.alvr") {
        return Install { found: true, cmd: "flatpak run --command=alvr_dashboard com.valvesoftware.Steam".into(), note: "Steam flatpak's ALVR".into() };
    }
    Install { found: false, cmd: String::new(), note: "not found: put alvr_dashboard on your PATH or set the command below".into() }
}

pub fn find_wivrn() -> Install {
    if has("wivrn-dashboard") {
        return Install { found: true, cmd: "wivrn-dashboard".into(), note: "wivrn-dashboard on PATH".into() };
    }
    if has("wivrn-server") {
        return Install { found: true, cmd: "wivrn-server".into(), note: "wivrn-server on PATH".into() };
    }
    if flatpak_has("io.github.wivrn.wivrn") {
        return Install { found: true, cmd: "flatpak run io.github.wivrn.wivrn".into(), note: "WiVRn flatpak".into() };
    }
    Install { found: false, cmd: String::new(), note: "not found".into() }
}

pub fn steamvr_installed() -> bool {
    let home = dirs::home_dir().unwrap_or_default();
    [home.join(".steam/debian-installation/steamapps/common/SteamVR"), home.join(".steam/steam/steamapps/common/SteamVR"), home.join(".local/share/Steam/steamapps/common/SteamVR")].iter().any(|p| p.is_dir())
}

/// Which OpenVR runtime Steam games will get: SteamVR, or xrizer/OpenComposite (set up by WiVRn).
pub fn openvr_runtime() -> String {
    let p = dirs::config_dir().unwrap_or_default().join("openvr/openvrpaths.vrpath");
    let Ok(t) = std::fs::read_to_string(&p) else { return "unknown (no openvrpaths.vrpath)".into() };
    let v: serde_json::Value = serde_json::from_str(&t).unwrap_or_default();
    let first = v.get("runtime").and_then(|r| r.as_array()).and_then(|a| a.first()).and_then(|x| x.as_str()).unwrap_or("");
    let l = first.to_lowercase();
    if l.contains("xrizer") {
        "xrizer (WiVRn's path)".into()
    } else if l.contains("opencomposite") {
        "OpenComposite (WiVRn's path)".into()
    } else if l.contains("steamvr") {
        "SteamVR".into()
    } else if first.is_empty() {
        "unknown".into()
    } else {
        first.to_string()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Headset {
    pub adb: bool,
    pub plugged: bool,
    pub authorized: bool,
    pub model: String,
    pub battery: Option<u8>,
    pub alvr_app: Option<bool>,
    pub wivrn_app: Option<bool>,
    pub note: String,
}

pub fn headset() -> Headset {
    let mut h = Headset { adb: has("adb"), ..Default::default() };
    if !h.adb {
        h.note = "adb isn't installed (sudo apt install adb)".into();
        return h;
    }
    let Ok(out) = run("adb", &["devices"], Duration::from_secs(6)) else {
        h.note = "adb didn't answer".into();
        return h;
    };
    for line in out.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 2 {
            continue;
        }
        h.plugged = true;
        match f[1] {
            "device" => h.authorized = true,
            "unauthorized" => h.note = "put the headset on and allow USB debugging".into(),
            "offline" => h.note = "headset is offline to adb: unplug and plug the cable".into(),
            other => h.note = format!("adb says: {other}"),
        }
        break;
    }
    if !h.plugged {
        h.note = "no headset on USB".into();
        return h;
    }
    if !h.authorized {
        return h;
    }
    h.model = run("adb", &["shell", "getprop", "ro.product.model"], Duration::from_secs(4)).map(|s| s.trim().to_string()).unwrap_or_default();
    h.battery = run("adb", &["shell", "dumpsys", "battery"], Duration::from_secs(4)).ok().and_then(|s| s.lines().find_map(|l| l.trim().strip_prefix("level:")).and_then(|v| v.trim().parse().ok()));
    if let Ok(pk) = run("adb", &["shell", "pm", "list", "packages"], Duration::from_secs(6)) {
        h.alvr_app = Some(pk.contains("alvr.client"));
        h.wivrn_app = Some(pk.contains("wivrn"));
    }
    h
}

/// The TCP ports each streamer uses over the cable.
pub fn usb_ports(wivrn: bool) -> &'static [u16] {
    if wivrn {
        &[9757]
    } else {
        &[9943, 9944]
    }
}

/// `adb reverse` so the headset app can reach the PC at 127.0.0.1.
pub fn usb_link(wivrn: bool) -> Result<String, String> {
    let mut done = vec![];
    for p in usb_ports(wivrn) {
        let spec = format!("tcp:{p}");
        run("adb", &["reverse", &spec, &spec], Duration::from_secs(6))?;
        done.push(p.to_string());
    }
    Ok(format!("USB link up on port{} {}", if done.len() > 1 { "s" } else { "" }, done.join(", ")))
}

pub fn usb_link_ok(wivrn: bool) -> bool {
    run("adb", &["reverse", "--list"], Duration::from_secs(4)).map(|o| usb_ports(wivrn).iter().all(|p| o.contains(&format!("tcp:{p}")))).unwrap_or(false)
}

/// Starts a program detached from this one.
pub fn launch(cmdline: &str) -> Result<(), String> {
    let cmdline = cmdline.trim();
    if cmdline.is_empty() {
        return Err("no command set".into());
    }
    Command::new("sh").arg("-c").arg(format!("exec {cmdline}")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn stop(pattern: &str) {
    let _ = run("pkill", &["-f", pattern], Duration::from_secs(3));
}

/// The last lines of whichever streamer log exists.
pub fn log_tail(wivrn: bool, lines: usize) -> (String, Vec<String>) {
    let home = dirs::home_dir().unwrap_or_default();
    let cands: Vec<PathBuf> = if wivrn {
        vec![home.join(".var/app/io.github.wivrn.wivrn/config/wivrn/wivrn.log"), home.join(".config/wivrn/wivrn.log"), home.join(".local/state/wivrn/wivrn.log")]
    } else {
        vec![home.join(".config/alvr/session_log.txt"), home.join(".config/alvr/crash_log.txt")]
    };
    for p in &cands {
        if let Ok(t) = std::fs::read_to_string(p) {
            let v: Vec<String> = t.lines().rev().take(lines).map(|s| s.chars().take(160).collect()).collect::<Vec<_>>().into_iter().rev().collect();
            return (p.to_string_lossy().into(), v);
        }
    }
    if wivrn && has("journalctl") {
        if let Ok(t) = run("journalctl", &["--user", "-u", "wivrn", "-n", &lines.to_string(), "--no-pager", "-o", "cat"], Duration::from_secs(4)) {
            if !t.trim().is_empty() {
                return ("journalctl --user -u wivrn".into(), t.lines().map(|s| s.to_string()).collect());
            }
        }
    }
    (String::new(), vec![])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ports_per_streamer() {
        assert_eq!(usb_ports(false), &[9943, 9944]);
        assert_eq!(usb_ports(true), &[9757]);
    }
    #[test]
    fn run_reports_failures_plainly() {
        assert!(run("definitely-not-a-program", &[], Duration::from_secs(1)).unwrap_err().contains("definitely-not-a-program"));
        assert_eq!(run("echo", &["hi"], Duration::from_secs(1)).unwrap().trim(), "hi");
        assert!(run("sleep", &["5"], Duration::from_millis(200)).unwrap_err().contains("too long"));
    }
    #[test]
    fn a_missing_headset_is_described() {
        let h = headset();
        if !h.adb {
            assert!(h.note.contains("adb"));
        } else {
            assert!(!h.note.is_empty() || h.plugged);
        }
    }
}

// ---------- PC and cable health ----------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    /// "5000M" (USB 3) or "480M" (USB 2) for the headset's port, if found
    pub usb_speed: String,
    pub usb_autosuspend: Option<bool>,
    pub governor: String,
    pub lmu_launch_options: Option<String>,
}


fn quest_bus_dev() -> Option<(String, String)> {
    let out = run("lsusb", &[], Duration::from_secs(3)).ok()?;
    let line = out.lines().find(|l| l.contains("ID 2833:"))?;
    let f: Vec<&str> = line.split_whitespace().collect();
    Some((f.get(1)?.to_string(), f.get(3)?.trim_end_matches(':').to_string()))
}

pub fn health() -> Health {
    let mut h = Health::default();
    if let Some((bus, dev)) = quest_bus_dev() {
        // sysfs has the speed directly: find the device with this busnum/devnum
        if let Ok(rd) = std::fs::read_dir("/sys/bus/usb/devices") {
            for e in rd.flatten() {
                let p = e.path();
                let b = std::fs::read_to_string(p.join("busnum")).unwrap_or_default();
                let d = std::fs::read_to_string(p.join("devnum")).unwrap_or_default();
                if b.trim().trim_start_matches('0') == bus.trim_start_matches('0') && d.trim().trim_start_matches('0') == dev.trim_start_matches('0') {
                    h.usb_speed = std::fs::read_to_string(p.join("speed")).unwrap_or_default().trim().to_string();
                    h.usb_autosuspend = std::fs::read_to_string(p.join("power/control")).ok().map(|c| c.trim() == "auto");
                    break;
                }
            }
        }
    }
    h.governor = std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor").unwrap_or_default().trim().to_string();
    h.lmu_launch_options = lmu_launch_options();
    h
}

/// What Steam will run LMU with (from localconfig.vdf), read only.
pub fn lmu_launch_options() -> Option<String> {
    let home = dirs::home_dir()?;
    for root in [home.join(".steam/debian-installation/userdata"), home.join(".steam/steam/userdata"), home.join(".local/share/Steam/userdata")] {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let p = e.path().join("config/localconfig.vdf");
            if let Ok(t) = std::fs::read_to_string(&p) {
                if let Some(o) = launch_options_in(&t, "2399420") {
                    return Some(o);
                }
            }
        }
    }
    None
}

pub fn launch_options_in(vdf: &str, appid: &str) -> Option<String> {
    let key = format!("\"{appid}\"");
    let at = vdf.find(&key)?;
    let rest = &vdf[at..];
    let end = rest[1..].find("\n\t\t\t\t\t\"").map(|i| i + 1).unwrap_or(rest.len().min(4000));
    let block = &rest[..end.min(rest.len())];
    let lo = block.find("\"LaunchOptions\"")?;
    let after = &block[lo + "\"LaunchOptions\"".len()..];
    let q1 = after.find('"')?;
    let q2 = after[q1 + 1..].find('"')?;
    Some(after[q1 + 1..q1 + 1 + q2].replace("\\\"", "\""))
}

// ---------- headset actions over adb ----------

pub fn headset_wake() -> Result<(), String> {
    run("adb", &["shell", "input", "keyevent", "KEYCODE_WAKEUP"], Duration::from_secs(5)).map(|_| ())
}
pub fn headset_reboot() -> Result<(), String> {
    run("adb", &["reboot"], Duration::from_secs(5)).map(|_| ())
}
/// Opens the streamer's app on the headset.
pub fn headset_open_app(wivrn: bool) -> Result<(), String> {
    let pkgs = run("adb", &["shell", "pm", "list", "packages"], Duration::from_secs(6))?;
    let want = if wivrn { "wivrn" } else { "alvr.client" };
    let pkg = pkgs.lines().filter_map(|l| l.strip_prefix("package:")).find(|p| p.contains(want)).ok_or(format!("the {} app isn't on the headset", if wivrn { "WiVRn" } else { "ALVR" }))?.trim().to_string();
    run("adb", &["shell", "monkey", "-p", &pkg, "-c", "android.intent.category.LAUNCHER", "1"], Duration::from_secs(8)).map(|_| ())
}

// ---------- ALVR quality presets ----------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Preset {
    Smooth,
    Balanced,
    Sharp,
}

impl Preset {
    pub fn name(self) -> &'static str {
        match self {
            Preset::Smooth => "Smooth",
            Preset::Balanced => "Balanced",
            Preset::Sharp => "Sharp",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Preset::Smooth => "72 Hz, lower render scale, 150 Mbps. For a steady frame rate on the RX 6600.",
            Preset::Balanced => "72 Hz, native render scale, 250 Mbps over the cable.",
            Preset::Sharp => "72 Hz, 1.2x render scale, 350 Mbps. Only if Balanced holds 72 fps easily.",
        }
    }
    fn values(self) -> (f64, f64, u64) {
        match self {
            Preset::Smooth => (72.0, 0.8, 150),
            Preset::Balanced => (72.0, 1.0, 250),
            Preset::Sharp => (72.0, 1.2, 350),
        }
    }
}

pub fn alvr_session_path() -> PathBuf {
    dirs::config_dir().unwrap_or_default().join("alvr/session.json")
}

/// Sets a value at the first place one of these dotted paths exists.
fn set_first(v: &mut serde_json::Value, paths: &[&str], value: serde_json::Value) -> Option<String> {
    for path in paths {
        let mut cur = &mut *v;
        let parts: Vec<&str> = path.split('.').collect();
        let mut ok = true;
        for (i, p) in parts.iter().enumerate() {
            if i == parts.len() - 1 {
                if cur.get(*p).is_some() {
                    cur[*p] = value.clone();
                    return Some(path.to_string());
                }
                ok = false;
            } else {
                match cur.get_mut(*p) {
                    Some(n) => cur = n,
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
        }
        if !ok {
            continue;
        }
    }
    None
}

/// Applies a preset to ALVR's session file. Returns what it changed.
pub fn apply_alvr_preset(text: &str, preset: Preset) -> Result<(String, Vec<String>), String> {
    let mut v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("couldn't read ALVR's session.json: {e}"))?;
    let (fps, scale, mbps) = preset.values();
    let mut changed = vec![];
    if let Some(p) = set_first(&mut v, &["session_settings.video.preferred_fps", "session_settings.video.refresh_rate"], serde_json::json!(fps)) {
        changed.push(format!("{fps:.0} Hz ({p})"));
    }
    // ALVR 20: bitrate.mode is an enum: {"variant":"ConstantMbps","ConstantMbps":100}
    let mut bit = false;
    if let Some(m) = v.pointer_mut("/session_settings/video/bitrate/mode") {
        if m.is_object() {
            m["variant"] = serde_json::json!("ConstantMbps");
            m["ConstantMbps"] = serde_json::json!(mbps);
            bit = true;
        }
    }
    if !bit {
        if let Some(p) = set_first(&mut v, &["session_settings.video.bitrate.ConstantMbps", "session_settings.video.encode_bitrate_mbps"], serde_json::json!(mbps)) {
            changed.push(format!("{mbps} Mbps ({p})"));
        }
    } else {
        changed.push(format!("{mbps} Mbps constant"));
    }
    // render resolution as a scale of the headset's native
    if let Some(r) = v.pointer_mut("/session_settings/video/transcoding_view_resolution") {
        if r.is_object() {
            r["variant"] = serde_json::json!("Scale");
            r["Scale"] = serde_json::json!(scale);
            changed.push(format!("render scale {scale}"));
        }
    }
    if let Some(r) = v.pointer_mut("/session_settings/video/emulated_headset_view_resolution") {
        if r.is_object() {
            r["variant"] = serde_json::json!("Scale");
            r["Scale"] = serde_json::json!(scale);
        }
    }
    if changed.is_empty() {
        return Err("this ALVR version's settings don't look like the ones I know; set bitrate and resolution in ALVR's own dashboard".into());
    }
    Ok((serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?, changed))
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn reads_launch_options_out_of_a_vdf() {
        let vdf = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"2399420\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"PRESSURE_VESSEL_FILESYSTEMS_RW=$XDG_RUNTIME_DIR/wivrn/comp_ipc %command%\"\n\t\t\t\t\t\t\"cloud\"\n\t\t\t\t\t\t{\n\t\t\t\t\t\t}\n\t\t\t\t\t}\n\t\t\t\t\t\"250820\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"other\"\n\t\t\t\t\t}\n";
        assert_eq!(launch_options_in(vdf, "2399420").unwrap(), "PRESSURE_VESSEL_FILESYSTEMS_RW=$XDG_RUNTIME_DIR/wivrn/comp_ipc %command%");
        assert_eq!(launch_options_in(vdf, "250820").unwrap(), "other");
        assert!(launch_options_in(vdf, "999").is_none());
    }

    #[test]
    fn alvr_preset_edits_the_known_shape_and_refuses_unknown_ones() {
        let session = r#"{"session_settings":{"video":{"preferred_fps":90.0,"bitrate":{"mode":{"variant":"Adaptive","Adaptive":{"saturation_multiplier":0.95}}},"transcoding_view_resolution":{"variant":"Absolute","Absolute":{"width":2144,"height":1888}}}}}"#;
        let (out, changed) = apply_alvr_preset(session, Preset::Balanced).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["session_settings"]["video"]["preferred_fps"], 72.0);
        assert_eq!(v["session_settings"]["video"]["bitrate"]["mode"]["variant"], "ConstantMbps");
        assert_eq!(v["session_settings"]["video"]["bitrate"]["mode"]["ConstantMbps"], 250);
        assert_eq!(v["session_settings"]["video"]["transcoding_view_resolution"]["variant"], "Scale");
        assert_eq!(changed.len(), 3, "{changed:?}");
        assert!(apply_alvr_preset(r#"{"something":1}"#, Preset::Smooth).is_err());
        assert!(apply_alvr_preset("nope", Preset::Smooth).is_err());
    }
}
