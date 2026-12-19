use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::*;

pub const MAX_VIDEO_PIXELS: u64 = 32 * 1024 * 1024;

/// Long edge of the physical panel. A square capacity lets the sender rotate.
/// Identifiers: DeviceKit mapToDevice. Panel sizes: https://iosref.com/res
pub fn native_side(model: &str) -> Option<u64> {
    let (family, number) = model.split_once(',')?;
    let n: u8 = number.parse().ok()?;
    Some(match (family, n) {
        ("iPhone3", 1..=3) | ("iPhone4", 1) => 960,
        ("iPhone5", 1..=4) | ("iPhone6", 1..=2) | ("iPhone8", 4) => 1136,
        ("iPhone7", 2)
        | ("iPhone8", 1)
        | ("iPhone9", 1 | 3)
        | ("iPhone10", 1 | 4)
        | ("iPhone12", 8)
        | ("iPhone14", 6) => 1334,
        ("iPhone7", 1) | ("iPhone8", 2) | ("iPhone9", 2 | 4) | ("iPhone10", 2 | 5) => 1920,
        ("iPhone10", 3 | 6) | ("iPhone11", 2) | ("iPhone12", 3) => 2436,
        ("iPhone11", 4 | 6) | ("iPhone12", 5) => 2688,
        ("iPhone11", 8) | ("iPhone12", 1) => 1792,
        ("iPhone13", 1) | ("iPhone14", 4) => 2340,
        ("iPhone13", 2 | 3) | ("iPhone14", 2 | 5 | 7) | ("iPhone17", 5) | ("iPhone18", 5) => 2532,
        ("iPhone13", 4) | ("iPhone14", 3 | 8) => 2778,
        ("iPhone15", 2 | 4) | ("iPhone16", 1) | ("iPhone17", 3) => 2556,
        ("iPhone15", 3 | 5) | ("iPhone16", 2) | ("iPhone17", 4) => 2796,
        ("iPhone17", 1) | ("iPhone18", 1 | 3) | ("iPhone19", 2) => 2622,
        ("iPhone17", 2) | ("iPhone18", 2) | ("iPhone19", 3 | 7) => 2868,
        ("iPhone18", 4) => 2736,
        ("iPad2", 1..=7) => 1024,
        ("iPad3", 1..=6)
        | ("iPad4", 1..=9)
        | ("iPad5", 1..=4)
        | ("iPad6", 3 | 4 | 11 | 12)
        | ("iPad7", 5 | 6)
        | ("iPad11", 1 | 2) => 2048,
        ("iPad7", 11 | 12) | ("iPad11", 6 | 7) | ("iPad12", 1 | 2) => 2160,
        ("iPad7", 3 | 4) | ("iPad11", 3 | 4) => 2224,
        ("iPad14" | "iPad16", 1 | 2) => 2266,
        ("iPad13", 1 | 2 | 16..=19) | ("iPad14" | "iPad16", 8 | 9) | ("iPad15", 3 | 4 | 7 | 8) => {
            2360
        }
        ("iPad8", 1..=4 | 9 | 10) | ("iPad13", 4..=7) | ("iPad14", 3 | 4) => 2388,
        ("iPad16", 3 | 4) | ("iPad17", 1 | 2) => 2420,
        ("iPad6", 7 | 8)
        | ("iPad7", 1 | 2)
        | ("iPad8", 5..=8 | 11 | 12)
        | ("iPad13", 8..=11)
        | ("iPad14", 5 | 6 | 10 | 11)
        | ("iPad15", 5 | 6)
        | ("iPad16", 10 | 11) => 2732,
        ("iPad16", 5 | 6) | ("iPad17", 3 | 4) => 2752,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoMode {
    #[default]
    Auto,
    Gpu,
    Cpu,
}
impl VideoMode {
    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Gpu,
            2 => Self::Cpu,
            _ => Self::Auto,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Gpu => "gpu",
            Self::Cpu => "cpu",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Settings {
    pub path: PathBuf,
    values: BTreeMap<String, String>,
}
impl Settings {
    pub fn load(path: PathBuf) -> io::Result<Self> {
        let text = match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let mut values = BTreeMap::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.starts_with(['#', ';', '[']) {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                values.insert(k.trim().into(), v.trim().into());
            }
        }
        Ok(Self { path, values })
    }
    pub fn name(&self) -> String {
        let name = self
            .values
            .get("receiver_name")
            .map(String::as_str)
            .unwrap_or("AirBridge");
        if name.is_empty() || name.len() > 50 || name.contains(['.', '\\', '\0', '\r', '\n']) {
            "AirBridge".into()
        } else {
            name.into()
        }
    }
    pub fn number(&self, key: &str, default: u32, min: u32, max: u32) -> u32 {
        self.values
            .get(key)
            .and_then(|s| s.parse().ok())
            .filter(|n| (min..=max).contains(n))
            .unwrap_or(default)
    }
    pub fn flag(&self, key: &str, default: bool) -> bool {
        self.values.get(key).map(|s| s == "1").unwrap_or(default)
    }
    pub fn signed(&self, key: &str) -> Option<i32> {
        self.values.get(key)?.parse().ok()
    }
    pub fn text(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }
    pub fn set(&mut self, k: &str, v: impl ToString) {
        self.values.insert(k.into(), v.to_string());
    }
    pub fn video_mode(&self) -> VideoMode {
        match self.text("video_mode") {
            Some("gpu") => VideoMode::Gpu,
            Some("cpu") => VideoMode::Cpu,
            None if !self.flag("mirror_hwaccel", true) => VideoMode::Cpu,
            _ => VideoMode::Auto,
        }
    }
    pub fn max_fps(&self) -> u32 {
        self.number("max_fps", 60, 1, 60)
    }
    pub fn theme_mode(&self) -> u8 {
        match self.values.get("theme_mode").map(String::as_str) {
            Some("light") => 1,
            Some("dark") => 2,
            _ => 0,
        }
    }
    pub fn manual_resolution(&self) -> (u32, u32) {
        let size = (
            self.number("mirror_width", 1920, 320, 8192),
            self.number("mirror_height", 1080, 320, 8192),
        );
        // The initial port wrote this square as a default, before exposing Auto.
        if self.auto_resolution() && size == (2622, 2622) {
            (1920, 1080)
        } else if u64::from(size.0) * u64::from(size.1) > MAX_VIDEO_PIXELS {
            // Preserve the aspect ratio of oversized settings from older versions.
            let k = (MAX_VIDEO_PIXELS as f64 / (f64::from(size.0) * f64::from(size.1))).sqrt();
            (
                (f64::from(size.0) * k) as u32,
                (f64::from(size.1) * k) as u32,
            )
        } else {
            size
        }
    }
    pub fn auto_resolution(&self) -> bool {
        self.flag("mirror_auto_resolution", true)
    }
    pub fn resolution(&self) -> (u32, u32) {
        // A generous square works for both orientations without claiming to know
        // the sender's native screen. AirPlay chooses the actual stream size.
        if self.auto_resolution() {
            (4096, 4096)
        } else {
            self.manual_resolution()
        }
    }
    pub fn save(&self) -> io::Result<()> {
        let text = self
            .values
            .iter()
            .map(|(k, v)| format!("{k}={v}\n"))
            .collect::<String>();
        atomic_write(&self.path, text.as_bytes())
    }
}
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        let from = crate::platform::wide(tmp.as_os_str());
        let to = crate::platform::wide(path.as_os_str());
        // Replace atomically; keep the old settings intact if the commit fails.
        if unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn identity(path: &Path) -> io::Result<[u8; 32]> {
    match fs::read(path) {
        Ok(data) => data.try_into().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid receiver identity; original file preserved",
            )
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let mut seed = [0; 32];
            getrandom::getrandom(&mut seed).map_err(|e| io::Error::other(e.to_string()))?;
            atomic_write(path, &seed)?;
            Ok(seed)
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_uses_known_panel_sizes() {
        assert_eq!(native_side("iPhone18,3"), Some(2622));
        assert_eq!(native_side("iPad17,4"), Some(2752));
        assert_eq!(native_side("iPad14,2"), Some(2266));
        assert_eq!(native_side("iPhone99,1"), None);
    }
    #[test]
    fn automatic_defaults_replace_only_the_legacy_square() {
        let mut s = Settings {
            path: PathBuf::new(),
            values: BTreeMap::new(),
        };
        assert_eq!(s.theme_mode(), 0);
        assert_eq!(s.manual_resolution(), (1920, 1080));
        s.set("mirror_width", 2622);
        s.set("mirror_height", 2622);
        assert_eq!(s.manual_resolution(), (1920, 1080));
        assert_eq!(s.resolution(), (4096, 4096));
        s.set("mirror_auto_resolution", 0);
        assert_eq!(s.resolution(), (2622, 2622));
        s.set("mirror_width", 8192);
        s.set("mirror_height", 8192);
        assert_eq!(s.resolution(), (5792, 5792));
        s.set("mirror_height", 4096);
        assert_eq!(s.resolution(), (8192, 4096));
    }
    #[test]
    fn video_modes_and_legacy_settings() {
        let mut s = Settings::load(PathBuf::new()).unwrap();
        s.set("max_fps", 120);
        assert_eq!(s.max_fps(), 60);
        assert_eq!(s.video_mode(), VideoMode::Auto);
        s.set("mirror_hwaccel", 0);
        assert_eq!(s.video_mode(), VideoMode::Cpu);
        for mode in [VideoMode::Auto, VideoMode::Gpu, VideoMode::Cpu] {
            s.set("video_mode", VideoMode::from_index(mode as usize).key());
            assert_eq!(s.video_mode(), mode);
        }
    }
    #[test]
    fn automatic_resolution_defaults_on_and_preserves_manual_limits() {
        let mut s = Settings {
            path: PathBuf::new(),
            values: BTreeMap::new(),
        };
        s.set("mirror_width", 1440);
        s.set("mirror_height", 3200);
        assert!(s.auto_resolution());
        assert_eq!(s.resolution(), (4096, 4096));
        s.set("mirror_auto_resolution", "0");
        assert_eq!(s.resolution(), (1440, 3200));
        s.set("mirror_auto_resolution", "1");
        assert_eq!(s.resolution(), (4096, 4096));
        assert_eq!(s.values.get("mirror_width").unwrap(), "1440");
        assert!(u64::from(s.resolution().0) * u64::from(s.resolution().1) <= 32 * 1024 * 1024);
    }
    #[test]
    fn settings_preserve_unknown_keys_and_validate_numbers() {
        let path =
            std::env::temp_dir().join(format!("airbridge-settings-{}.ini", std::process::id()));
        fs::write(
            &path,
            "\u{feff}receiver_name=Тест\nmax_fps=-1\nfuture_key=hello=world\n",
        )
        .unwrap();
        let s = Settings::load(path.clone()).unwrap();
        assert_eq!(s.name(), "Тест");
        assert_eq!(s.number("max_fps", 60, 1, 60), 60);
        s.save().unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("future_key=hello=world")
        );
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn corrupt_identity_is_never_silently_replaced() {
        let path = std::env::temp_dir().join(format!("airbridge-identity-{}", std::process::id()));
        fs::write(&path, b"bad").unwrap();
        assert!(identity(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"bad");
        fs::remove_file(path).unwrap();
    }
}
