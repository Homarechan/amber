use std::env;

#[derive(PartialEq, PartialOrd)]
pub enum Level {
    Error = 1,
    Warn = 2,
    Info = 3,
    Debug = 4,
}

impl Level {
    pub fn from_str(s: &str) -> Option<Level> {
        match s.to_lowercase().as_str() {
            "error" => Some(Level::Error),
            "warn" | "warning" => Some(Level::Warn),
            "info" => Some(Level::Info),
            "debug" => Some(Level::Debug),
            _ => None,
        }
    }
}

fn current_level() -> Level {
    if let Ok(v) = env::var("AMBER_LOG") {
        if let Some(l) = Level::from_str(&v) {
            return l;
        }
    }
    Level::Error
}

pub fn error(msg: &str) {
    if current_level() >= Level::Error {
        eprintln!("[ERROR] {}", msg);
    }
}

pub fn warn(msg: &str) {
    if current_level() >= Level::Warn {
        eprintln!("[WARN] {}", msg);
    }
}

pub fn info(msg: &str) {
    if current_level() >= Level::Info {
        eprintln!("[INFO] {}", msg);
    }
}

pub fn debug(msg: &str) {
    if current_level() >= Level::Debug {
        eprintln!("[DEBUG] {}", msg);
    }
}
