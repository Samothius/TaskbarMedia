//! 3-band system equalizer backed by EqualizerAPO (config include file, hot-reloaded by EAPO).

use std::fs;
use std::path::PathBuf;

const INCLUDE_NAME: &str = "TaskbarMedia-EQ.txt";
const INCLUDE_LINE: &str = "Include: TaskbarMedia-EQ.txt";

pub struct Eq {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub available: bool,
    pub failed: bool,
    dir: PathBuf,
}

impl Eq {
    pub fn new(bass: f32, mid: f32, treble: f32) -> Self {
        let dir = PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into()))
            .join("EqualizerAPO")
            .join("config");
        let available = dir.join("config.txt").is_file();
        Self {
            bass: bass.clamp(-12.0, 12.0),
            mid: mid.clamp(-12.0, 12.0),
            treble: treble.clamp(-12.0, 12.0),
            available,
            failed: false,
            dir,
        }
    }

    pub fn gains(&self) -> [f32; 3] {
        [self.bass, self.mid, self.treble]
    }

    pub fn set(&mut self, band: usize, db: f32) {
        let db = db.clamp(-12.0, 12.0);
        match band {
            0 => self.bass = db,
            1 => self.mid = db,
            2 => self.treble = db,
            _ => {}
        }
    }

    pub fn reset(&mut self) {
        self.bass = 0.0;
        self.mid = 0.0;
        self.treble = 0.0;
    }

    fn body(&self) -> String {
        let max = self.bass.max(self.mid).max(self.treble).max(0.0);
        let mut s = String::new();
        s.push_str("# Taskbar Media equalizer - generated file, edits are overwritten.\r\n");
        s.push_str(&format!("Preamp: {:.1} dB\r\n", -max));
        s.push_str(&format!("Filter 1: ON LS Fc 110 Hz Gain {:.1} dB Q 0.707\r\n", self.bass));
        s.push_str(&format!("Filter 2: ON PK Fc 1000 Hz Gain {:.1} dB Q 1.000\r\n", self.mid));
        s.push_str(&format!("Filter 3: ON HS Fc 9000 Hz Gain {:.1} dB Q 0.707\r\n", self.treble));
        s
    }

    /// Writes the include file and makes sure config.txt includes it (once).
    pub fn apply(&mut self) -> bool {
        if !self.available {
            return false;
        }
        let cfg_path = self.dir.join("config.txt");
        let inc_path = self.dir.join(INCLUDE_NAME);
        let ok_inc = fs::write(&inc_path, self.body()).is_ok();
        if !ok_inc {
            self.failed = true;
            return false;
        }
        if let Ok(cfg) = fs::read_to_string(&cfg_path) {
            let has = cfg.to_lowercase().contains(&INCLUDE_LINE.to_lowercase());
            if !has {
                let backup = self.dir.join("config.txt.tbm-backup");
                if !backup.exists() {
                    let _ = fs::write(&backup, &cfg);
                }
                // The include goes before the first "Device:" line so it applies to every output.
                let new_cfg = format!("{}\r\n{}", INCLUDE_LINE, cfg);
                if fs::write(&cfg_path, new_cfg).is_err() {
                    self.failed = true;
                    return false;
                }
            }
        }
        self.failed = false;
        true
    }
}
