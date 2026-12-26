use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Streamer {
    Alvr,
    Wivrn,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub streamer: Streamer,
    /// re-run the USB port forwards every few seconds while the headset is plugged in
    pub keep_link: bool,
    /// commands, in case the defaults don't match how things are installed
    pub alvr_cmd: String,
    pub wivrn_cmd: String,
    pub steamvr_cmd: String,
    pub lmu_cmd: String,
    /// name, command, and which streamer it needs
    pub extra_apps: Vec<(String, String, Streamer)>,
    pub always_on_top: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            streamer: Streamer::Alvr,
            keep_link: true,
            alvr_cmd: String::new(),
            wivrn_cmd: String::new(),
            steamvr_cmd: "steam steam://rungameid/250820".into(),
            lmu_cmd: "steam steam://rungameid/2399420".into(),
            extra_apps: vec![("Beat Saber".into(), "steam steam://rungameid/620980".into(), Streamer::Alvr)],
            always_on_top: false,
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(d) = std::env::var("VRGARAGE_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("vr-garage")
}

impl Settings {
    pub fn path() -> PathBuf {
        config_dir().join("settings.json")
    }
    pub fn load() -> Settings {
        std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let p = Self::path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}
