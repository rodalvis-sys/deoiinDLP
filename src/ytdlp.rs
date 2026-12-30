use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const BROWSER_LABELS: &[&str] = &[
    "Ninguno",
    "Firefox",
    "Brave",
    "Chrome",
    "Chromium",
    "Edge",
    "Opera",
    "Vivaldi",
    "Whale",
];

pub fn browser_key(index: u32) -> Option<&'static str> {
    match index {
        1 => Some("firefox"),
        2 => Some("brave"),
        3 => Some("chrome"),
        4 => Some("chromium"),
        5 => Some("edge"),
        6 => Some("opera"),
        7 => Some("vivaldi"),
        8 => Some("whale"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    BestMp4,
    Video1080,
    Video720,
    Video480,
    Video360,
    Mp3_192,
    Mp3_320,
    M4a,
    Opus,
    Flac,
}

impl Preset {
    pub const LABELS: &'static [&'static str] = &[
        "Mejor video (MP4)",
        "Video 1080p",
        "Video 720p",
        "Video 480p",
        "Video 360p",
        "Audio MP3 192 kbps",
        "Audio MP3 320 kbps",
        "Audio M4A (mejor)",
        "Audio Opus (mejor)",
        "Audio FLAC",
    ];

    pub fn from_index(index: u32) -> Self {
        match index {
            1 => Self::Video1080,
            2 => Self::Video720,
            3 => Self::Video480,
            4 => Self::Video360,
            5 => Self::Mp3_192,
            6 => Self::Mp3_320,
            7 => Self::M4a,
            8 => Self::Opus,
            9 => Self::Flac,
            _ => Self::BestMp4,
        }
    }

    pub fn label(self) -> &'static str {
        Self::LABELS[self as usize]
    }

    pub fn is_audio(self) -> bool {
        matches!(
            self,
            Self::Mp3_192 | Self::Mp3_320 | Self::M4a | Self::Opus | Self::Flac
        )
    }

    pub fn args(self) -> Vec<String> {
        let list: &[&str] = match self {
            Self::BestMp4 => &[
                "-f",
                "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/bv*+ba/b",
                "--merge-output-format",
                "mp4",
            ],
            Self::Video1080 => &[
                "-f",
                "bestvideo*[height<=1080]+bestaudio/best[height<=1080]/best",
                "--merge-output-format",
                "mp4",
            ],
            Self::Video720 => &[
                "-f",
                "bestvideo*[height<=720]+bestaudio/best[height<=720]/best",
                "--merge-output-format",
                "mp4",
            ],
            Self::Video480 => &[
                "-f",
                "bestvideo*[height<=480]+bestaudio/best[height<=480]/best",
                "--merge-output-format",
                "mp4",
            ],
            Self::Video360 => &[
                "-f",
                "bestvideo*[height<=360]+bestaudio/best[height<=360]/best",
                "--merge-output-format",
                "mp4",
            ],
            Self::Mp3_192 => &[
                "-x",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "192K",
            ],
            Self::Mp3_320 => &[
                "-x",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "320K",
            ],
            Self::M4a => &["-x", "--audio-format", "m4a", "--audio-quality", "0"],
            Self::Opus => &["-x", "--audio-format", "opus", "--audio-quality", "0"],
            Self::Flac => &["-x", "--audio-format", "flac", "--audio-quality", "0"],
        };
        list.iter().map(|s| (*s).to_string()).collect()
    }
}

#[derive(Clone, Debug)]
pub struct ProgressUpdate {
    pub status: String,
    pub downloaded: Option<f64>,
    pub total: Option<f64>,
    pub speed: Option<f64>,
    pub eta: Option<f64>,
}

pub fn parse_progress(line: &str) -> Option<ProgressUpdate> {
    let rest = line.strip_prefix("DEOIIN;")?;
    let parts: Vec<&str> = rest.split(';').collect();
    if parts.len() < 6 {
        return None;
    }
    let num = |value: &str| -> Option<f64> {
        let value = value.trim();
        if value.is_empty() || value == "NA" || value == "None" {
            None
        } else {
            value.parse::<f64>().ok()
        }
    };
    let total = num(parts[2]).or_else(|| num(parts[3]));
    Some(ProgressUpdate {
        status: parts[0].trim().to_string(),
        downloaded: num(parts[1]),
        total,
        speed: num(parts[4]),
        eta: num(parts[5]),
    })
}

fn parse_size_token(token: &str) -> Option<f64> {
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    for (unit, factor) in [
        ("TiB", 1024f64.powi(4)),
        ("GiB", 1024f64.powi(3)),
        ("MiB", 1024f64.powi(2)),
        ("KiB", 1024f64),
        ("B", 1.0),
    ] {
        if let Some(number) = token.strip_suffix(unit) {
            return number.trim().parse::<f64>().ok().map(|value| value * factor);
        }
    }
    None
}

fn parse_eta_token(token: &str) -> Option<f64> {
    let mut total = 0.0;
    let mut number = String::new();
    let mut any_unit = false;
    for ch in token.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            number.push(ch);
        } else {
            let value: f64 = number.parse().ok()?;
            number.clear();
            let factor = match ch {
                'h' => 3600.0,
                'm' => 60.0,
                's' => 1.0,
                _ => return None,
            };
            total += value * factor;
            any_unit = true;
        }
    }
    if any_unit && number.is_empty() {
        Some(total)
    } else {
        None
    }
}

pub fn parse_aria2c_progress(line: &str) -> Option<ProgressUpdate> {
    let trimmed = line.trim();
    if !trimmed.starts_with("[#") {
        return None;
    }
    let close = trimmed.rfind(']')?;
    let inner = &trimmed[1..close];
    let mut tokens = inner.split_whitespace();
    let _gid = tokens.next()?;
    let ratio = tokens.next()?;
    let (left, right) = ratio.split_once('/')?;
    let downloaded = parse_size_token(left);
    let total_part = right.split('(').next().unwrap_or(right);
    let total = parse_size_token(total_part).filter(|value| *value > 0.0);
    let mut speed = None;
    let mut eta = None;
    for token in tokens {
        if let Some(value) = token.strip_prefix("DL:") {
            speed = parse_size_token(value);
        } else if let Some(value) = token.strip_prefix("ETA:") {
            eta = parse_eta_token(value);
        }
    }
    Some(ProgressUpdate {
        status: "downloading".to_string(),
        downloaded,
        total,
        speed,
        eta,
    })
}

pub fn human_bytes(bytes: f64) -> String {
    if !bytes.is_finite() || bytes < 0.0 {
        return "0 B".to_string();
    }
    let units = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value:.0} {}", units[unit])
    } else {
        format!("{value:.2} {}", units[unit])
    }
}

pub fn format_eta(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "--:--".to_string();
    }
    let total = seconds.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn split_extra_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut has_token = false;

    for c in input.chars() {
        if escaped {
            current.push(c);
            escaped = false;
            has_token = true;
            continue;
        }
        if c == '\\' && quote != Some('\'') {
            escaped = true;
            has_token = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                current.push(c);
            }
            has_token = true;
            continue;
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
            has_token = true;
        } else if c.is_whitespace() {
            if has_token {
                args.push(std::mem::take(&mut current));
                has_token = false;
            }
        } else {
            current.push(c);
            has_token = true;
        }
    }
    if escaped {
        current.push('\\');
    }
    if has_token {
        args.push(current);
    }
    args
}

pub fn command_exists(name: &str) -> bool {
    if let Some(path) = resolve_in_path(name) {
        return path.is_file();
    }
    false
}

pub fn resolve_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn resolve_yt_dlp() -> PathBuf {
    if let Some(path) = resolve_in_path("yt-dlp") {
        return path;
    }
    let mut candidates = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push(home.join(".local/bin/yt-dlp"));
        candidates.push(home.join("bin/yt-dlp"));
    }
    candidates.push(PathBuf::from("/usr/local/bin/yt-dlp"));
    candidates.push(PathBuf::from("/usr/bin/yt-dlp"));
    candidates.push(PathBuf::from("/snap/bin/yt-dlp"));

    candidates
        .into_iter()
        .find(|p| is_executable(p))
        .unwrap_or_else(|| PathBuf::from("yt-dlp"))
}

pub fn resolve_aria2c() -> Option<PathBuf> {
    if let Some(path) = resolve_in_path("aria2c") {
        return Some(path);
    }

    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("aria2c"));
            candidates.push(dir.join("bin").join("aria2c"));
            candidates.push(dir.join("../bin/aria2c"));
            candidates.push(dir.join("../../bin/aria2c"));
            candidates.push(dir.join("../lib/deoiindlp/aria2c"));
            candidates.push(dir.join("../lib/deoiinDLP/aria2c"));
        }
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("bin").join("aria2c"));

    candidates.into_iter().find(|p| is_executable(p))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

pub fn expanded_aria2c_path_env() -> Option<String> {
    let aria = resolve_aria2c()?;
    let parent = aria.parent()?;
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![parent.to_path_buf()];
    paths.extend(std::env::split_paths(&old_path));
    std::env::join_paths(paths)
        .ok()
        .map(|p| p.to_string_lossy().to_string())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloadRequest {
    pub urls: Vec<String>,
    pub destination: PathBuf,
    pub preset: Preset,
    pub cookies_file: Option<PathBuf>,
    pub cookies_browser: Option<String>,
    pub use_aria2c: bool,
    pub aria2c_connections: u32,
    pub sponsorblock: bool,
    pub subtitles: bool,
    pub thumbnail: bool,
    pub embed_metadata: bool,
    pub playlist: bool,
    pub sub_langs: String,
    pub format_override: Option<String>,
    pub extra_args: Vec<String>,
    pub title_file: PathBuf,
    pub path_file: PathBuf,
    pub meta_file: PathBuf,
    pub thumb_file: PathBuf,
    pub has_node: bool,
}

impl DownloadRequest {
    pub fn build_args(&self) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();

        args.extend([
            "-P".to_string(),
            self.destination.to_string_lossy().to_string(),
            "-o".to_string(),
            "%(title)s [%(id)s].%(ext)s".to_string(),
            "--newline".to_string(),
            "--no-force-overwrites".to_string(),
            "--continue".to_string(),
            "--progress-delta".to_string(),
            "0.5".to_string(),
            "--progress-template".to_string(),
            "DEOIIN;%(progress.status)s;%(progress.downloaded_bytes)s;%(progress.total_bytes)s;%(progress.total_bytes_estimate)s;%(progress.speed)s;%(progress.eta)s".to_string(),
            "--print-to-file".to_string(),
            "after_move:%(title)s".to_string(),
            self.title_file.to_string_lossy().to_string(),
            "--print-to-file".to_string(),
            "after_move:%(filepath)s".to_string(),
            self.path_file.to_string_lossy().to_string(),
            "--print-to-file".to_string(),
            "before_dl:DEOIINMETA|||%(title)s|||%(channel)s|||%(uploader)s".to_string(),
            self.meta_file.to_string_lossy().to_string(),
            "-o".to_string(),
            format!(
                "thumbnail:{}.%(ext)s",
                self.thumb_file.to_string_lossy()
            ),
            "--write-thumbnail".to_string(),
            "--convert-thumbnails".to_string(),
            "jpg".to_string(),
        ]);

        if !self.playlist {
            args.push("--no-playlist".to_string());
        }

        if let Some(file) = &self.cookies_file {
            args.push("--cookies".to_string());
            args.push(file.to_string_lossy().to_string());
        }
        if let Some(browser) = &self.cookies_browser {
            args.push("--cookies-from-browser".to_string());
            args.push(browser.clone());
        }

        if self.has_node {
            args.extend([
                "--js-runtimes".to_string(),
                "node".to_string(),
                "--remote-components".to_string(),
                "ejs:github".to_string(),
            ]);
        }

        args.extend(self.preset.args());

        if let Some(format) = &self.format_override {
            let format = format.trim();
            if !format.is_empty() {
                args.push("-f".to_string());
                args.push(format.to_string());
            }
        }

        if self.use_aria2c {
            args.extend([
                "--downloader".to_string(),
                "aria2c".to_string(),
                "--downloader-args".to_string(),
                format!(
                    "aria2c:-x {} -k 20M --summary-interval=1 --enable-color=false",
                    self.aria2c_connections.max(1)
                ),
                "--concurrent-fragments".to_string(),
                "8".to_string(),
            ]);
        }

        if self.sponsorblock {
            args.extend([
                "--sponsorblock-remove".to_string(),
                "sponsor,selfpromo,interaction".to_string(),
            ]);
        }

        if self.subtitles && !self.preset.is_audio() {
            let langs = if self.sub_langs.trim().is_empty() {
                "es.*,en.*".to_string()
            } else {
                self.sub_langs.trim().to_string()
            };
            args.extend([
                "--ignore-errors".to_string(),
                "--write-subs".to_string(),
                "--write-auto-subs".to_string(),
                "--sub-langs".to_string(),
                langs,
                "--convert-subs".to_string(),
                "srt".to_string(),
                "--embed-subs".to_string(),
            ]);
        }

        if self.thumbnail {
            args.push("--embed-thumbnail".to_string());
        }

        if self.embed_metadata {
            args.push("--embed-metadata".to_string());
        }

        args.extend(self.extra_args.iter().cloned());
        args.extend(self.urls.iter().cloned());
        args
    }

    pub fn build_thumbnail_args(&self) -> Vec<String> {
        let mut args = vec![
            "--skip-download".to_string(),
            "--write-thumbnail".to_string(),
            "--convert-thumbnails".to_string(),
            "jpg".to_string(),
            "-o".to_string(),
            format!(
                "thumbnail:{}.%(ext)s",
                self.thumb_file.to_string_lossy()
            ),
        ];
        if !self.playlist {
            args.push("--no-playlist".to_string());
        }
        if let Some(file) = &self.cookies_file {
            args.push("--cookies".to_string());
            args.push(file.to_string_lossy().to_string());
        }
        if let Some(browser) = &self.cookies_browser {
            args.push("--cookies-from-browser".to_string());
            args.push(browser.clone());
        }
        if self.has_node {
            args.extend([
                "--js-runtimes".to_string(),
                "node".to_string(),
                "--remote-components".to_string(),
                "ejs:github".to_string(),
            ]);
        }
        args.extend(self.urls.iter().cloned());
        args
    }
}

pub fn yt_dlp_version() -> Option<String> {
    let output = Command::new(resolve_yt_dlp()).arg("--version").output().ok()?;
    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        None
    }
}

#[derive(Clone, Debug)]
pub struct FormatEntry {
    pub format_id: String,
    pub ext: String,
    pub resolution: String,
    pub fps: String,
    pub vcodec: String,
    pub acodec: String,
    pub filesize: String,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct FormatReport {
    pub title: String,
    pub uploader: String,
    pub duration: Option<f64>,
    pub entries: Vec<FormatEntry>,
}

pub fn analyze_formats(
    url: &str,
    cookies_file: Option<&Path>,
    cookies_browser: Option<&str>,
    extra_args: &[String],
    has_node: bool,
) -> Result<FormatReport, String> {
    let mut cmd = Command::new(resolve_yt_dlp());
    cmd.arg("--no-playlist").arg("-J");
    if let Some(file) = cookies_file {
        cmd.arg("--cookies").arg(file);
    }
    if let Some(browser) = cookies_browser {
        cmd.arg("--cookies-from-browser").arg(browser);
    }
    if has_node {
        cmd.args(["--js-runtimes", "node", "--remote-components", "ejs:github"]);
    }
    cmd.args(extra_args);
    cmd.arg(url);

    let output = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar yt-dlp: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = err.lines().rev().take(8).collect();
        let msg = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
        return Err(if msg.is_empty() {
            "yt-dlp no pudo analizar el enlace".to_string()
        } else {
            msg
        });
    }

    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("JSON inválido: {e}"))?;
    let title = value
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let uploader = value
        .get("uploader")
        .or_else(|| value.get("channel"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let duration = value.get("duration").and_then(|v| v.as_f64());

    let mut entries = Vec::new();
    if let Some(formats) = value.get("formats").and_then(|v| v.as_array()) {
        for f in formats {
            let s = |key: &str| -> String {
                f.get(key)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            let resolution = match s("resolution") {
                r if !r.is_empty() => r,
                _ => {
                    let w = f.get("width").and_then(|v| v.as_u64());
                    let h = f.get("height").and_then(|v| v.as_u64());
                    match (w, h) {
                        (Some(w), Some(h)) => format!("{w}x{h}"),
                        _ => "audio".to_string(),
                    }
                }
            };
            let fps = f
                .get("fps")
                .and_then(|v| v.as_f64())
                .map(|v| format!("{v:.0}"))
                .unwrap_or_default();
            let size = f
                .get("filesize")
                .and_then(|v| v.as_f64())
                .or_else(|| f.get("filesize_approx").and_then(|v| v.as_f64()))
                .map(human_bytes)
                .unwrap_or_default();
            entries.push(FormatEntry {
                format_id: s("format_id"),
                ext: s("ext"),
                resolution,
                fps,
                vcodec: s("vcodec"),
                acodec: s("acodec"),
                filesize: size,
                note: s("format_note"),
            });
        }
    }

    Ok(FormatReport {
        title,
        uploader,
        duration,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_line() {
        let line = "DEOIIN;downloading;1024;2048;NA;512;2.5";
        let p = parse_progress(line).unwrap();
        assert_eq!(p.status, "downloading");
        assert_eq!(p.downloaded, Some(1024.0));
        assert_eq!(p.total, Some(2048.0));
        assert_eq!(p.speed, Some(512.0));
        assert_eq!(p.eta, Some(2.5));
    }

    #[test]
    fn parses_estimate_and_na() {
        let line = "DEOIIN;downloading;NA;NA;1000;NA;NA";
        let p = parse_progress(line).unwrap();
        assert_eq!(p.downloaded, None);
        assert_eq!(p.total, Some(1000.0));
        assert_eq!(p.speed, None);
    }

    #[test]
    fn ignores_other_lines() {
        assert!(parse_progress("[download] something").is_none());
    }

    #[test]
    fn parses_aria2c_progress_line() {
        let line = "[#3b8557 144KiB/770KiB(18%) CN:1 DL:34KiB ETA:18s]";
        let p = parse_aria2c_progress(line).unwrap();
        assert_eq!(p.status, "downloading");
        assert_eq!(p.downloaded, Some(144.0 * 1024.0));
        assert_eq!(p.total, Some(770.0 * 1024.0));
        assert!((p.speed.unwrap() - 34.0 * 1024.0).abs() < 0.01);
        assert_eq!(p.eta, Some(18.0));
    }

    #[test]
    fn parses_aria2c_unknown_total_and_eta_minutes() {
        let unknown = "[#3b8557 0B/0B CN:1 DL:0B]";
        let p = parse_aria2c_progress(unknown).unwrap();
        assert_eq!(p.downloaded, Some(0.0));
        assert_eq!(p.total, None);
        assert_eq!(p.eta, None);

        let with_eta = "[#3b8557 1MiB/4MiB(25%) CN:4 DL:512KiB ETA:1m23s]";
        let p = parse_aria2c_progress(with_eta).unwrap();
        assert_eq!(p.downloaded, Some(1024.0 * 1024.0));
        assert_eq!(p.total, Some(4096.0 * 1024.0));
        assert_eq!(p.eta, Some(83.0));
        assert!(parse_aria2c_progress("[download] something").is_none());
    }

    #[test]
    fn splits_extra_args() {
        let args = split_extra_args("--write-description --output 'my file.%(ext)s' -f \"best[height<=720]\"");
        assert_eq!(
            args,
            vec![
                "--write-description".to_string(),
                "--output".to_string(),
                "my file.%(ext)s".to_string(),
                "-f".to_string(),
                "best[height<=720]".to_string()
            ]
        );
    }

    #[test]
    fn maps_browser_indexes() {
        assert_eq!(browser_key(0), None);
        assert_eq!(browser_key(2), Some("brave"));
        assert_eq!(browser_key(8), Some("whale"));
    }

    #[test]
    fn builds_args_with_cookies_and_aria2c() {
        let req = DownloadRequest {
            urls: vec!["https://youtu.be/test".to_string()],
            destination: PathBuf::from("/tmp"),
            preset: Preset::Mp3_192,
            cookies_file: Some(PathBuf::from("/tmp/c.txt")),
            cookies_browser: Some("firefox".to_string()),
            use_aria2c: true,
            aria2c_connections: 16,
            sponsorblock: true,
            subtitles: true,
            thumbnail: true,
            embed_metadata: true,
            playlist: true,
            sub_langs: "es.*,en.*".to_string(),
            format_override: Some("137+140".to_string()),
            extra_args: vec!["--sleep-interval".to_string(), "1".to_string()],
            title_file: PathBuf::from("/tmp/t"),
            path_file: PathBuf::from("/tmp/p"),
            meta_file: PathBuf::from("/tmp/m"),
            thumb_file: PathBuf::from("/tmp/th"),
            has_node: true,
        };
        let args = req.build_args();
        assert!(args.contains(&"--cookies".to_string()));
        assert!(args.contains(&"--cookies-from-browser".to_string()));
        assert!(args.contains(&"--downloader".to_string()));
        assert!(args.contains(&"aria2c".to_string()));
        assert!(args.contains(&"--sponsorblock-remove".to_string()));
        assert!(args.contains(&"--embed-metadata".to_string()));
        assert!(args.contains(&"137+140".to_string()));
        assert!(args.contains(&"--write-thumbnail".to_string()));
        assert!(args
            .iter()
            .any(|arg| arg == "thumbnail:/tmp/th.%(ext)s"));
        assert_eq!(args.last(), Some(&"https://youtu.be/test".to_string()));

        let thumb_args = req.build_thumbnail_args();
        assert!(thumb_args.contains(&"--skip-download".to_string()));
        assert!(thumb_args.contains(&"--write-thumbnail".to_string()));
        assert!(thumb_args
            .iter()
            .any(|arg| arg == "thumbnail:/tmp/th.%(ext)s"));
        assert!(!thumb_args.iter().any(|arg| arg == "--embed-thumbnail"));
        assert_eq!(
            thumb_args.last(),
            Some(&"https://youtu.be/test".to_string())
        );
    }

    #[test]
    fn video_preset_embeds_subtitles() {
        let req = DownloadRequest {
            urls: vec!["https://example.com/v".to_string()],
            destination: PathBuf::from("/tmp"),
            preset: Preset::BestMp4,
            cookies_file: None,
            cookies_browser: None,
            use_aria2c: false,
            aria2c_connections: 1,
            sponsorblock: false,
            subtitles: true,
            thumbnail: true,
            embed_metadata: true,
            playlist: false,
            sub_langs: "es,en".to_string(),
            format_override: None,
            extra_args: vec![],
            title_file: PathBuf::from("/tmp/t"),
            path_file: PathBuf::from("/tmp/p"),
            meta_file: PathBuf::from("/tmp/m"),
            thumb_file: PathBuf::from("/tmp/th"),
            has_node: false,
        };
        let args = req.build_args();
        assert!(args.contains(&"--ignore-errors".to_string()));
        assert!(args.contains(&"--write-subs".to_string()));
        assert!(args.contains(&"--embed-subs".to_string()));
        assert!(args.contains(&"es,en".to_string()));
        assert!(args.contains(&"--convert-subs".to_string()));
    }

    #[test]
    fn audio_preset_skips_subtitles() {
        let req = DownloadRequest {
            urls: vec!["https://example.com/v".to_string()],
            destination: PathBuf::from("/tmp"),
            preset: Preset::Mp3_192,
            cookies_file: None,
            cookies_browser: None,
            use_aria2c: false,
            aria2c_connections: 1,
            sponsorblock: false,
            subtitles: true,
            thumbnail: true,
            embed_metadata: true,
            playlist: false,
            sub_langs: "es,en".to_string(),
            format_override: None,
            extra_args: vec![],
            title_file: PathBuf::from("/tmp/t"),
            path_file: PathBuf::from("/tmp/p"),
            meta_file: PathBuf::from("/tmp/m"),
            thumb_file: PathBuf::from("/tmp/th"),
            has_node: false,
        };
        let args = req.build_args();
        assert!(!args.contains(&"--write-subs".to_string()));
        assert!(args.contains(&"--embed-metadata".to_string()));
    }
}
