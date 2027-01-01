use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

pub const REQUIRED_PYTHON_MODULES: [&str; 2] = ["mutagen", "secretstorage"];
pub const EXTRA_PYTHON_MODULES: [&str; 7] = [
    "certifi",
    "websockets",
    "brotli",
    "Cryptodome",
    "requests",
    "urllib3",
    "yt_dlp_ejs",
];
const PYTHON_MODULES: [&str; 9] = [
    "mutagen",
    "secretstorage",
    "certifi",
    "websockets",
    "brotli",
    "Cryptodome",
    "requests",
    "urllib3",
    "yt_dlp_ejs",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YtDlpOrigin {
    Pipx,
    System,
    Standalone,
    Unknown,
}

impl YtDlpOrigin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pipx => "pipx",
            Self::System => "sistema",
            Self::Standalone => "autocontenido",
            Self::Unknown => "desconocido",
        }
    }

    pub fn is_pipx(self) -> bool {
        matches!(self, Self::Pipx)
    }
}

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExistingFilePolicy {
    #[default]
    Skip,
    Overwrite,
}

impl ExistingFilePolicy {
    pub const LABELS: &'static [&'static str] = &[
        "Saltar si el archivo existente es válido",
        "Sobrescribir y volver a descargar",
    ];

    pub fn from_index(index: u32) -> Self {
        match index {
            1 => Self::Overwrite,
            _ => Self::Skip,
        }
    }

    pub fn index(self) -> u32 {
        match self {
            Self::Skip => 0,
            Self::Overwrite => 1,
        }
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
    Video1440,
    Video2160,
    BestMkv,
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
        "Video 1440p",
        "Video 2160p",
        "Mejor video (MKV)",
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
            10 => Self::Video1440,
            11 => Self::Video2160,
            12 => Self::BestMkv,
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

    pub fn expected_extensions(self) -> &'static [&'static str] {
        match self {
            Self::BestMp4
            | Self::Video1080
            | Self::Video720
            | Self::Video480
            | Self::Video360
            | Self::Video1440
            | Self::Video2160 => &["mp4", "mkv", "webm"],
            Self::BestMkv => &["mkv"],
            Self::Mp3_192 | Self::Mp3_320 => &["mp3"],
            Self::M4a => &["m4a"],
            Self::Opus => &["opus", "ogg"],
            Self::Flac => &["flac"],
        }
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
            Self::Video1440 => &[
                "-f",
                "bestvideo*[height<=1440]+bestaudio/best[height<=1440]/best",
                "--merge-output-format",
                "mp4",
            ],
            Self::Video2160 => &[
                "-f",
                "bestvideo*[height<=2160]+bestaudio/best[height<=2160]/best",
                "--merge-output-format",
                "mp4",
            ],
            Self::BestMkv => &[
                "-f",
                "bestvideo*+bestaudio/best",
                "--merge-output-format",
                "mkv",
            ],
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

pub fn tool_runs(name: &str, args: &[&str]) -> bool {
    Command::new(name)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn tool_runs_path(path: &Path, args: &[&str]) -> bool {
    Command::new(path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn ffmpeg_available() -> bool {
    tool_runs("ffmpeg", &["-version"])
}

pub fn ffprobe_available() -> bool {
    tool_runs("ffprobe", &["-version"])
}

pub fn media_file_is_valid(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() == 0 {
        return false;
    }
    if !ffprobe_available() {
        // Without ffprobe we can only verify that the file is not empty.
        return true;
    }
    let output = match Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_type",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .output()
    {
        Ok(output) => output,
        Err(_) => return false,
    };
    if !output.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    if !text.contains("codec_type=") {
        return false;
    }
    if let Some(duration) = text
        .lines()
        .find_map(|line| line.strip_prefix("duration="))
    {
        if let Ok(seconds) = duration.trim().parse::<f64>() {
            if seconds <= 0.0 {
                return false;
            }
        }
    }
    true
}

pub fn parse_node_version(output: &str) -> Option<(u32, u32, u32)> {
    let version = output.trim().trim_start_matches('v');
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts
        .next()
        .map(|part| part.split('-').next().unwrap_or(part))
        .unwrap_or("0")
        .parse()
        .ok()?;
    Some((major, minor, patch))
}

pub fn node_supported() -> bool {
    let output = match Command::new("node").arg("--version").output() {
        Ok(output) if output.status.success() => output,
        _ => return false,
    };
    parse_node_version(&String::from_utf8_lossy(&output.stdout))
        .map(|version| version >= (22, 0, 0))
        .unwrap_or(false)
}

pub fn aria2c_available() -> bool {
    resolve_aria2c()
        .map(|path| tool_runs_path(&path, &["--version"]))
        .unwrap_or(false)
}

static YT_DLP_HELP: Mutex<Option<Option<String>>> = Mutex::new(None);

fn load_yt_dlp_help_text() -> Option<String> {
    Command::new(resolve_yt_dlp())
        .arg("--help")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
        .filter(|text| !text.trim().is_empty())
}

fn with_yt_dlp_help<T>(f: impl FnOnce(Option<&str>) -> T) -> T {
    let mut guard = YT_DLP_HELP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none() {
        *guard = Some(load_yt_dlp_help_text());
    }
    f(guard.as_ref().and_then(|help| help.as_deref()))
}

pub fn invalidate_yt_dlp_help_cache() {
    let mut guard = YT_DLP_HELP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = None;
}

fn help_supports_option(help: &str, option: &str) -> bool {
    let with_equals = format!("{option}=");
    help.split_whitespace()
        .any(|token| token == option || token.starts_with(&with_equals))
}

pub fn yt_dlp_supports_option(option: &str) -> bool {
    with_yt_dlp_help(|help| help.map(|help| help_supports_option(help, option)).unwrap_or(false))
}

pub fn yt_dlp_missing_capabilities() -> Vec<&'static str> {
    ["--progress-delta", "--js-runtimes", "--remote-components"]
        .into_iter()
        .filter(|option| !yt_dlp_supports_option(option))
        .collect()
}

fn push_js_runtime_args(args: &mut Vec<String>, has_node: bool) {
    if !has_node {
        return;
    }
    if yt_dlp_supports_option("--js-runtimes") {
        args.push("--js-runtimes".to_string());
        args.push("node".to_string());
    }
    if yt_dlp_supports_option("--remote-components") {
        args.push("--remote-components".to_string());
        args.push("ejs:github".to_string());
    }
}

fn append_js_runtime_args(cmd: &mut Command, has_node: bool) {
    if !has_node {
        return;
    }
    if yt_dlp_supports_option("--js-runtimes") {
        cmd.args(["--js-runtimes", "node"]);
    }
    if yt_dlp_supports_option("--remote-components") {
        cmd.args(["--remote-components", "ejs:github"]);
    }
}

fn script_interpreter(path: &Path) -> Option<PathBuf> {
    let mut file = File::open(path).ok()?;
    let mut buffer = [0u8; 512];
    let read = file.read(&mut buffer).ok()?;
    let head = &buffer[..read];
    if !head.starts_with(b"#!") {
        return None;
    }
    let line_end = head
        .iter()
        .position(|&byte| byte == b'\n')
        .unwrap_or(head.len());
    let line = String::from_utf8_lossy(&head[2..line_end]);
    let mut parts = line.split_whitespace();
    let program = parts.next()?;
    let candidate = if program == "env" || program.ends_with("/env") {
        resolve_in_path(parts.next()?)?
    } else {
        PathBuf::from(program)
    };
    is_executable(&candidate).then_some(candidate)
}

pub fn yt_dlp_interpreter() -> Option<PathBuf> {
    let executable = resolve_yt_dlp();
    let canonical = std::fs::canonicalize(&executable).unwrap_or(executable);
    script_interpreter(&canonical)
}

pub fn yt_dlp_origin() -> YtDlpOrigin {
    let executable = resolve_yt_dlp();
    let canonical = std::fs::canonicalize(&executable).unwrap_or(executable);
    let canonical_text = canonical.to_string_lossy();
    if canonical_text.contains("/pipx/venvs/") {
        return YtDlpOrigin::Pipx;
    }
    if let Some(interpreter) = script_interpreter(&canonical) {
        let text = interpreter.to_string_lossy();
        if text.contains("/pipx/") {
            return YtDlpOrigin::Pipx;
        }
        if text.starts_with("/usr/") {
            return YtDlpOrigin::System;
        }
        return YtDlpOrigin::Unknown;
    }
    if canonical_text.starts_with("/usr/") {
        return YtDlpOrigin::System;
    }
    if canonical.is_file() {
        return YtDlpOrigin::Standalone;
    }
    YtDlpOrigin::Unknown
}

fn module_probe_script(modules: &str) -> String {
    format!(
        "import importlib.util, json\nmods = {modules}\nout = {{}}\nfor m in mods:\n    try:\n        out[m] = importlib.util.find_spec(m) is not None\n    except Exception:\n        out[m] = False\nprint(json.dumps(out))\n"
    )
}

pub fn yt_dlp_module_status() -> Option<HashMap<&'static str, bool>> {
    let interpreter = yt_dlp_interpreter()?;
    let modules = format!("{PYTHON_MODULES:?}");
    let script = module_probe_script(&modules);
    let output = Command::new(interpreter)
        .arg("-c")
        .arg(script)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let mut status = HashMap::new();
    for module in PYTHON_MODULES {
        status.insert(
            module,
            value
                .get(module)
                .and_then(|item| item.as_bool())
                .unwrap_or(false),
        );
    }
    Some(status)
}

pub fn module_outdated_capabilities_warning() -> Option<String> {
    let missing = yt_dlp_missing_capabilities();
    if missing.is_empty() {
        None
    } else {
        Some(format!("actualiza yt-dlp (faltan {})", missing.join(", ")))
    }
}

pub fn module_is_python(name: &str) -> bool {
    PYTHON_MODULES.contains(&name)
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

fn default_localized_metadata() -> bool {
    true
}

pub const DEFAULT_OUTPUT_TEMPLATE: &str = "%(title)s [%(id)s].%(ext)s";
pub const CHAPTER_OUTPUT_TEMPLATE: &str =
    "%(title)s [%(id)s] - %(section_number)02d - %(section_title)s.%(ext)s";

fn default_output_template() -> String {
    DEFAULT_OUTPUT_TEMPLATE.to_string()
}

pub fn parse_timestamp_seconds(value: &str) -> Option<f64> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let parts: Vec<&str> = value.split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let mut seconds = 0.0f64;
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() {
            return None;
        }
        if !part.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return None;
        }
        let number: f64 = part.parse().ok()?;
        if !number.is_finite() || number < 0.0 {
            return None;
        }
        if index + 1 < parts.len() && number.fract() != 0.0 {
            return None;
        }
        if index > 0 && parts.len() == 3 && number >= 60.0 {
            return None;
        }
        if index > 0 && number >= 60.0 && parts.len() == 2 {
            return None;
        }
        let multiplier = match parts.len() - 1 - index {
            0 => 1.0,
            1 => 60.0,
            2 => 3600.0,
            _ => return None,
        };
        seconds += number * multiplier;
    }
    Some(seconds)
}

pub fn build_download_section(start: &str, end: &str) -> Result<Option<String>, String> {
    let start = start.trim();
    let end = end.trim();
    if start.is_empty() && end.is_empty() {
        return Ok(None);
    }
    let start_seconds = if start.is_empty() {
        0.0
    } else {
        parse_timestamp_seconds(start)
            .ok_or_else(|| "El inicio del recorte no es un tiempo válido.".to_string())?
    };
    let end_seconds = if end.is_empty() {
        None
    } else {
        Some(
            parse_timestamp_seconds(end)
                .ok_or_else(|| "El fin del recorte no es un tiempo válido.".to_string())?,
        )
    };
    if let Some(end_seconds) = end_seconds {
        if end_seconds <= start_seconds {
            return Err("El fin del recorte debe ser posterior al inicio.".to_string());
        }
    }
    let start_token = if start.is_empty() {
        "0".to_string()
    } else {
        start.to_string()
    };
    let end_token = if end.is_empty() {
        "inf".to_string()
    } else {
        end.to_string()
    };
    Ok(Some(format!("*{start_token}-{end_token}")))
}

pub fn normalize_output_template(template: &str) -> String {
    let trimmed = template.trim();
    if trimmed.is_empty() {
        DEFAULT_OUTPUT_TEMPLATE.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn extract_urls_from_text(text: &str) -> Vec<String> {
    let mut urls = Vec::new();
    for line in text.lines() {
        for token in line.split_whitespace() {
            let start = token
                .find("https://")
                .or_else(|| token.find("http://"));
            let Some(start) = start else {
                continue;
            };
            let candidate = token[start..]
                .trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | '(' | ')'))
                .trim_end_matches(|c: char| {
                    matches!(c, ',' | '.' | ';' | ':' | '!' | '?' | ')' | ']')
                })
                .to_string();
            if candidate.starts_with("http://") || candidate.starts_with("https://") {
                if !urls.contains(&candidate) {
                    urls.push(candidate);
                }
            }
        }
    }
    urls
}

pub fn merge_url_text(existing: &str, incoming: &str) -> String {
    let mut lines: Vec<String> = existing
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    for url in extract_urls_from_text(incoming) {
        if !lines.contains(&url) {
            lines.push(url);
        }
    }
    lines.join("\n")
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
    #[serde(default = "default_localized_metadata")]
    pub localized_metadata: bool,
    #[serde(default)]
    pub existing_file_policy: ExistingFilePolicy,
    #[serde(default = "default_output_template")]
    pub output_template: String,
    #[serde(default)]
    pub split_chapters: bool,
    #[serde(default)]
    pub trim_start: String,
    #[serde(default)]
    pub trim_end: String,
    #[serde(default)]
    pub rate_limit_kib: u32,
    #[serde(default)]
    pub scheduled_at: Option<i64>,
}

impl DownloadRequest {
    fn push_connection_args(&self, args: &mut Vec<String>) {
        if let Some(file) = &self.cookies_file {
            args.push("--cookies".to_string());
            args.push(file.to_string_lossy().to_string());
        }
        if let Some(browser) = &self.cookies_browser {
            args.push("--cookies-from-browser".to_string());
            args.push(browser.clone());
        }
        push_js_runtime_args(args, self.has_node);
    }

    pub fn build_args(&self) -> Vec<String> {
        self.build_args_inner(None)
    }

    pub fn build_args_with_info(&self, info_json: &Path) -> Vec<String> {
        self.build_args_inner(Some(info_json))
    }

    fn build_args_inner(&self, info_json: Option<&Path>) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();

        let output_template = if self.split_chapters {
            CHAPTER_OUTPUT_TEMPLATE.to_string()
        } else {
            normalize_output_template(&self.output_template)
        };
        args.extend([
            "-P".to_string(),
            self.destination.to_string_lossy().to_string(),
            "-o".to_string(),
            output_template,
            "--newline".to_string(),
        ]);
        match self.existing_file_policy {
            ExistingFilePolicy::Skip => {
                args.extend(["--no-force-overwrites".to_string(), "--continue".to_string()]);
            }
            ExistingFilePolicy::Overwrite => {
                args.push("--force-overwrites".to_string());
            }
        }
        if let Ok(Some(section)) = build_download_section(&self.trim_start, &self.trim_end) {
            args.extend([
                "--download-sections".to_string(),
                section,
                "--force-keyframes-at-cuts".to_string(),
            ]);
        }
        if self.split_chapters {
            args.push("--split-chapters".to_string());
        }
        if self.rate_limit_kib > 0 {
            args.extend([
                "--limit-rate".to_string(),
                format!("{}K", self.rate_limit_kib),
            ]);
        }
        if yt_dlp_supports_option("--progress-delta") {
            args.extend(["--progress-delta".to_string(), "0.5".to_string()]);
        }
        args.extend([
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
            if self
                .urls
                .iter()
                .any(|url| url_is_pure_playlist_link(url))
            {
                args.push("--playlist-items".to_string());
                args.push("1".to_string());
            }
        }

        self.push_connection_args(&mut args);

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
        if let Some(path) = info_json {
            args.push("--load-info-json".to_string());
            args.push(path.to_string_lossy().to_string());
        } else {
            args.extend(self.urls.iter().cloned());
        }
        args
    }

    pub fn build_thumbnail_args(&self) -> Vec<String> {
        self.build_thumbnail_args_inner(None)
    }

    pub fn build_thumbnail_args_with_info(&self, info_json: &Path) -> Vec<String> {
        self.build_thumbnail_args_inner(Some(info_json))
    }

    fn build_thumbnail_args_inner(&self, info_json: Option<&Path>) -> Vec<String> {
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
        if self
            .urls
            .iter()
            .any(|url| url_is_playlist_link(url))
        {
            args.push("--playlist-items".to_string());
            args.push("1".to_string());
        }
        self.push_connection_args(&mut args);
        if let Some(path) = info_json {
            args.push("--load-info-json".to_string());
            args.push(path.to_string_lossy().to_string());
        } else {
            args.extend(self.urls.iter().cloned());
        }
        args
    }

    pub fn build_localization_search_args(&self, video_id: &str) -> Vec<String> {
        let mut args = vec![
            "-J".to_string(),
            "--flat-playlist".to_string(),
            "--skip-download".to_string(),
            "--no-warnings".to_string(),
            "--no-playlist".to_string(),
        ];
        self.push_connection_args(&mut args);
        args.extend(self.extra_args.iter().cloned());
        args.extend([
            "--extractor-args".to_string(),
            "youtube:lang=es".to_string(),
            format!("ytsearch1:https://www.youtube.com/watch?v={video_id}"),
        ]);
        args
    }

    pub fn build_info_json_args(&self, url: &str) -> Vec<String> {
        let mut args = vec![
            "-J".to_string(),
            "--no-warnings".to_string(),
            "--no-playlist".to_string(),
        ];
        self.push_connection_args(&mut args);
        args.extend(self.extra_args.iter().cloned());
        args.push(url.to_string());
        args
    }
}

pub fn youtube_video_id(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let (host_raw, path_and_query) = rest.split_once('/').unwrap_or((rest, ""));
    let host_lower = host_raw
        .split(':')
        .next()
        .unwrap_or(host_raw)
        .to_ascii_lowercase();
    let host = host_lower
        .strip_prefix("www.")
        .or_else(|| host_lower.strip_prefix("m."))
        .or_else(|| host_lower.strip_prefix("music."))
        .unwrap_or(&host_lower);
    let is_youtube = host == "youtu.be"
        || host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtube-nocookie.com"
        || host.ends_with(".youtube-nocookie.com");
    if !is_youtube {
        return None;
    }
    if host == "youtu.be" {
        let id = path_and_query.split(['/', '?', '#']).next().unwrap_or("");
        return valid_video_id(id);
    }
    let path = path_and_query
        .split(['?', '#'])
        .next()
        .unwrap_or(path_and_query);
    if path == "watch" {
        return query_param(path_and_query, "v").and_then(|value| valid_video_id(&value));
    }
    for prefix in ["shorts/", "live/", "embed/", "v/"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            let id = rest.split('/').next().unwrap_or("");
            return valid_video_id(id);
        }
    }
    None
}

fn valid_video_id(id: &str) -> Option<String> {
    if id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Some(id.to_string())
    } else {
        None
    }
}

fn query_param(query: &str, key: &str) -> Option<String> {
    let query = query.split_once('?')?.1.split('#').next().unwrap_or("");
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn url_query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next().unwrap_or("");
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn url_path(url: &str) -> &str {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let path = rest.split_once('/').map(|(_, rest)| rest).unwrap_or("");
    path.split(['?', '#']).next().unwrap_or(path)
}

pub fn url_is_playlist_link(url: &str) -> bool {
    if url_query_param(url, "list")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
    {
        return true;
    }
    let path = url_path(url).to_ascii_lowercase();
    let trimmed = path.trim_matches('/');
    if trimmed == "playlist" || trimmed.starts_with("playlist/") {
        return true;
    }
    trimmed
        .split('/')
        .any(|segment| segment == "playlist" || segment == "playlists")
}

pub fn url_is_pure_playlist_link(url: &str) -> bool {
    url_is_playlist_link(url) && youtube_video_id(url).is_none()
}

pub fn should_expand_playlist(url: &str, playlist_setting: bool) -> bool {
    url_is_pure_playlist_link(url) || (playlist_setting && url_is_playlist_link(url))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub url: String,
    pub title: String,
    pub channel: String,
    pub thumbnail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistExpansion {
    pub title: String,
    pub entries: Vec<PlaylistEntry>,
}

fn playlist_entry_from_json(value: &serde_json::Value) -> Option<PlaylistEntry> {
    let object = value.as_object()?;
    let id = object
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let mut url = object
        .get("webpage_url")
        .and_then(|v| v.as_str())
        .or_else(|| object.get("url").and_then(|v| v.as_str()))
        .unwrap_or("")
        .trim()
        .to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        if id.is_empty() {
            return None;
        }
        let ie_key = object
            .get("ie_key")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ie_key.is_empty() || ie_key.contains("youtube") {
            url = format!("https://www.youtube.com/watch?v={id}");
        } else {
            return None;
        }
    }
    let title = object
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let channel = object
        .get("channel")
        .or_else(|| object.get("uploader"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let thumbnail = {
        let mut candidates: Vec<(u64, String)> = Vec::new();
        if let Some(thumbnails) = object.get("thumbnails").and_then(|value| value.as_array()) {
            for item in thumbnails {
                let Some(url) = item
                    .get("url")
                    .and_then(|value| value.as_str())
                    .map(str::trim)
                    .filter(|url| !url.is_empty())
                else {
                    continue;
                };
                let width = item.get("width").and_then(|value| value.as_u64()).unwrap_or(0);
                candidates.push((width, url.to_string()));
            }
        }
        if candidates.is_empty() {
            object
                .get("thumbnail")
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|url| !url.is_empty())
                .map(str::to_string)
        } else {
            candidates.sort_by_key(|(width, _)| std::cmp::Reverse(*width));
            let chosen = candidates
                .iter()
                .find(|(width, _)| *width > 0 && *width <= 640)
                .or_else(|| candidates.first());
            chosen.map(|(_, url)| url.clone())
        }
    };
    Some(PlaylistEntry {
        url,
        title,
        channel,
        thumbnail,
    })
}

pub fn parse_playlist_expansion(json: &str) -> Result<PlaylistExpansion, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|err| format!("JSON inválido: {err}"))?;
    let is_playlist = value.get("_type").and_then(|v| v.as_str()) == Some("playlist");
    let title = value
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let mut entries = Vec::new();
    if is_playlist {
        if let Some(items) = value.get("entries").and_then(|v| v.as_array()) {
            for item in items {
                if let Some(entry) = playlist_entry_from_json(item) {
                    entries.push(entry);
                }
            }
        }
    } else if let Some(entry) = playlist_entry_from_json(&value) {
        entries.push(entry);
    }
    if entries.is_empty() {
        return Err("La lista de reproducción no tiene elementos descargables.".to_string());
    }
    Ok(PlaylistExpansion { title, entries })
}

pub fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' => '_',
            '\0' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut trimmed = collapsed.trim_matches('.').trim().to_string();
    if trimmed.chars().count() > 150 {
        trimmed = trimmed.chars().take(150).collect::<String>();
        trimmed = trimmed.trim().to_string();
    }
    if trimmed.is_empty() {
        "Lista de reproducción".to_string()
    } else {
        trimmed
    }
}

pub fn extract_playlist(
    url: &str,
    cookies_file: Option<&Path>,
    cookies_browser: Option<&str>,
    extra_args: &[String],
    has_node: bool,
) -> Result<PlaylistExpansion, String> {
    let mut cmd = Command::new(resolve_yt_dlp());
    cmd.args([
        "--flat-playlist",
        "--skip-download",
        "-J",
        "--no-warnings",
        "--yes-playlist",
    ]);
    if let Some(file) = cookies_file {
        cmd.arg("--cookies").arg(file);
    }
    if let Some(browser) = cookies_browser {
        cmd.arg("--cookies-from-browser").arg(browser);
    }
    append_js_runtime_args(&mut cmd, has_node);
    cmd.args(["--extractor-args", "youtube:lang=es"]);
    cmd.args(extra_args);
    cmd.arg(url);
    let output = cmd
        .output()
        .map_err(|err| format!("No se pudo ejecutar yt-dlp: {err}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = err.lines().rev().take(8).collect();
        let msg = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
        return Err(if msg.is_empty() {
            "yt-dlp no pudo leer la lista de reproducción.".to_string()
        } else {
            msg
        });
    }
    parse_playlist_expansion(&String::from_utf8_lossy(&output.stdout))
}

pub fn is_localized_thumbnail_url(url: &str) -> bool {
    let path = url.split('?').next().unwrap_or(url);
    if path.contains("/vi_lc/") {
        return true;
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file
        .strip_suffix(".jpg")
        .or_else(|| file.strip_suffix(".webp"))
        .or_else(|| file.strip_suffix(".png"))
        .unwrap_or(file);
    if let Some((_, suffix)) = stem.rsplit_once('_') {
        let suffix = suffix.to_ascii_lowercase();
        return suffix == "es" || suffix.starts_with("es-") || suffix.starts_with("es_");
    }
    false
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalizedThumbnail {
    pub url: String,
    pub width: Option<u64>,
    pub height: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalizedSearchResult {
    pub video_id: String,
    pub title: String,
    pub thumbnail: Option<LocalizedThumbnail>,
}

pub fn parse_localized_search(json: &str, expected_id: &str) -> Option<LocalizedSearchResult> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let entry = if value.get("_type").and_then(|v| v.as_str()) == Some("playlist") {
        value
            .get("entries")?
            .as_array()?
            .iter()
            .find(|entry| entry.get("id").and_then(|v| v.as_str()) == Some(expected_id))?
    } else {
        if value.get("id").and_then(|v| v.as_str()) != Some(expected_id) {
            return None;
        }
        &value
    };
    let title = entry
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let mut best: Option<LocalizedThumbnail> = None;
    if let Some(thumbnails) = entry.get("thumbnails").and_then(|v| v.as_array()) {
        for thumb in thumbnails {
            let Some(url) = thumb.get("url").and_then(|v| v.as_str()) else {
                continue;
            };
            if !is_localized_thumbnail_url(url) {
                continue;
            }
            let width = thumb.get("width").and_then(|v| v.as_u64());
            let height = thumb.get("height").and_then(|v| v.as_u64());
            let better = match &best {
                None => true,
                Some(previous) => width.unwrap_or(0) > previous.width.unwrap_or(0),
            };
            if better {
                best = Some(LocalizedThumbnail {
                    url: url.to_string(),
                    width,
                    height,
                });
            }
        }
    }
    Some(LocalizedSearchResult {
        video_id: expected_id.to_string(),
        title,
        thumbnail: best,
    })
}

pub fn apply_localized_metadata(
    info_json: &str,
    localized: &LocalizedSearchResult,
) -> Option<String> {
    let mut value: serde_json::Value = serde_json::from_str(info_json).ok()?;
    if value.get("_type").and_then(|v| v.as_str()) == Some("playlist") {
        return None;
    }
    if value.get("is_live").and_then(|v| v.as_bool()) == Some(true) {
        return None;
    }
    let info_id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if !info_id.is_empty() && info_id != localized.video_id {
        return None;
    }
    let title = localized.title.trim();
    if title.is_empty() {
        return None;
    }
    let object = value.as_object_mut()?;
    object.insert("title".to_string(), serde_json::Value::String(title.to_string()));
    object.insert(
        "fulltitle".to_string(),
        serde_json::Value::String(title.to_string()),
    );
    if let Some(thumb) = &localized.thumbnail {
        let mut thumb_obj = serde_json::Map::new();
        thumb_obj.insert(
            "url".to_string(),
            serde_json::Value::String(thumb.url.clone()),
        );
        if let Some(width) = thumb.width {
            thumb_obj.insert("width".to_string(), serde_json::Value::from(width));
        }
        if let Some(height) = thumb.height {
            thumb_obj.insert("height".to_string(), serde_json::Value::from(height));
        }
        thumb_obj.insert("id".to_string(), serde_json::Value::String("es".to_string()));
        thumb_obj.insert("preference".to_string(), serde_json::Value::from(100));
        object.insert(
            "thumbnail".to_string(),
            serde_json::Value::String(thumb.url.clone()),
        );
        object.insert(
            "thumbnails".to_string(),
            serde_json::Value::Array(vec![serde_json::Value::Object(thumb_obj)]),
        );
    }
    serde_json::to_string(&value).ok()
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
    append_js_runtime_args(&mut cmd, has_node);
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
    fn applies_existing_file_policy_args() {
        let mut req = test_request();
        req.existing_file_policy = ExistingFilePolicy::Skip;
        let args = req.build_args();
        assert!(args.contains(&"--no-force-overwrites".to_string()));
        assert!(args.contains(&"--continue".to_string()));
        assert!(!args.contains(&"--force-overwrites".to_string()));

        req.existing_file_policy = ExistingFilePolicy::Overwrite;
        let args = req.build_args();
        assert!(args.contains(&"--force-overwrites".to_string()));
        assert!(!args.contains(&"--no-force-overwrites".to_string()));
        assert!(!args.contains(&"--continue".to_string()));
    }

    #[test]
    fn maps_existing_file_policy_indexes() {
        assert_eq!(ExistingFilePolicy::from_index(0), ExistingFilePolicy::Skip);
        assert_eq!(
            ExistingFilePolicy::from_index(1),
            ExistingFilePolicy::Overwrite
        );
        assert_eq!(ExistingFilePolicy::Skip.index(), 0);
        assert_eq!(ExistingFilePolicy::Overwrite.index(), 1);
        assert_eq!(
            ExistingFilePolicy::default(),
            ExistingFilePolicy::Skip
        );
    }

    #[test]
    fn rejects_missing_or_empty_media_files() {
        assert!(!media_file_is_valid(Path::new("/tmp/deoiindlp-does-not-exist")));
    }

    #[test]
    fn builds_valid_python_module_probe_script() {
        let script = module_probe_script("[\"mutagen\"]");
        assert!(script.contains("\nmods = [\"mutagen\"]\n"));
        assert!(script.contains("\nout = {}"));
        assert!(script.contains("\nfor m in mods:\n"));
        assert!(!script.contains("jsonmods"));
    }

    #[test]
    fn maps_preset_expected_extensions() {
        assert_eq!(Preset::Opus.expected_extensions(), &["opus", "ogg"]);
        assert_eq!(Preset::Mp3_192.expected_extensions(), &["mp3"]);
        assert!(Preset::BestMp4.expected_extensions().contains(&"mp4"));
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
            localized_metadata: true,
            existing_file_policy: ExistingFilePolicy::Skip,
            output_template: DEFAULT_OUTPUT_TEMPLATE.to_string(),
            split_chapters: false,
            trim_start: String::new(),
            trim_end: String::new(),
            rate_limit_kib: 0,
            scheduled_at: None,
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
            localized_metadata: false,
            existing_file_policy: ExistingFilePolicy::Skip,
            output_template: DEFAULT_OUTPUT_TEMPLATE.to_string(),
            split_chapters: false,
            trim_start: String::new(),
            trim_end: String::new(),
            rate_limit_kib: 0,
            scheduled_at: None,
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
            localized_metadata: false,
            existing_file_policy: ExistingFilePolicy::Skip,
            output_template: DEFAULT_OUTPUT_TEMPLATE.to_string(),
            split_chapters: false,
            trim_start: String::new(),
            trim_end: String::new(),
            rate_limit_kib: 0,
            scheduled_at: None,
        };
        let args = req.build_args();
        assert!(!args.contains(&"--write-subs".to_string()));
        assert!(args.contains(&"--embed-metadata".to_string()));
    }

    fn test_request() -> DownloadRequest {
        DownloadRequest {
            urls: vec!["https://www.youtube.com/watch?v=qExxP4OKhfM".to_string()],
            destination: PathBuf::from("/tmp"),
            preset: Preset::BestMp4,
            cookies_file: None,
            cookies_browser: None,
            use_aria2c: false,
            aria2c_connections: 1,
            sponsorblock: false,
            subtitles: false,
            thumbnail: true,
            embed_metadata: true,
            playlist: false,
            sub_langs: "es".to_string(),
            format_override: None,
            extra_args: vec![],
            title_file: PathBuf::from("/tmp/t"),
            path_file: PathBuf::from("/tmp/p"),
            meta_file: PathBuf::from("/tmp/m"),
            thumb_file: PathBuf::from("/tmp/th"),
            has_node: false,
            localized_metadata: true,
            existing_file_policy: ExistingFilePolicy::Skip,
            output_template: DEFAULT_OUTPUT_TEMPLATE.to_string(),
            split_chapters: false,
            trim_start: String::new(),
            trim_end: String::new(),
            rate_limit_kib: 0,
            scheduled_at: None,
        }
    }

    #[test]
    fn extracts_youtube_video_ids() {
        assert_eq!(
            youtube_video_id("https://www.youtube.com/watch?v=qExxP4OKhfM"),
            Some("qExxP4OKhfM".to_string())
        );
        assert_eq!(
            youtube_video_id("https://youtu.be/qExxP4OKhfM?t=15"),
            Some("qExxP4OKhfM".to_string())
        );
        assert_eq!(
            youtube_video_id("https://m.youtube.com/shorts/qExxP4OKhfM"),
            Some("qExxP4OKhfM".to_string())
        );
        assert_eq!(
            youtube_video_id("https://music.youtube.com/watch?v=qExxP4OKhfM&list=RD"),
            Some("qExxP4OKhfM".to_string())
        );
        assert_eq!(
            youtube_video_id("https://youtube.com/live/qExxP4OKhfM?feature=share"),
            Some("qExxP4OKhfM".to_string())
        );
        assert_eq!(youtube_video_id("https://vimeo.com/123"), None);
        assert_eq!(
            youtube_video_id("https://www.youtube.com/playlist?list=PL123"),
            None
        );
        assert_eq!(youtube_video_id("https://www.youtube.com/watch?v=short"), None);
    }

    #[test]
    fn detects_localized_thumbnails() {
        assert!(is_localized_thumbnail_url(
            "https://i.ytimg.com/vi_lc/qExxP4OKhfM/hq720_es-419.jpg?sqp=abc"
        ));
        assert!(is_localized_thumbnail_url(
            "https://i.ytimg.com/vi/qExxP4OKhfM/maxresdefault_es.jpg"
        ));
        assert!(!is_localized_thumbnail_url(
            "https://i.ytimg.com/vi/qExxP4OKhfM/maxresdefault.jpg"
        ));
        assert!(!is_localized_thumbnail_url(
            "https://i.ytimg.com/vi/qExxP4OKhfM/hq720_pt.jpg"
        ));
    }

    #[test]
    fn parses_localized_search_result_and_picks_best_thumb() {
        let json = r#"{
            "_type": "playlist",
            "entries": [{
                "id": "qExxP4OKhfM",
                "title": "Kamen Rider ZEZTZ: La Película - Misión de Despedida | Película - Gratis (Subtitulado)",
                "thumbnails": [
                    {"url": "https://i.ytimg.com/vi/qExxP4OKhfM/maxresdefault.jpg", "width": 1280, "height": 720},
                    {"url": "https://i.ytimg.com/vi_lc/qExxP4OKhfM/hq720_es-419.jpg?sqp=small", "width": 360, "height": 202},
                    {"url": "https://i.ytimg.com/vi_lc/qExxP4OKhfM/hq720_es-419.jpg?sqp=large", "width": 720, "height": 404}
                ]
            }]
        }"#;
        let parsed = parse_localized_search(json, "qExxP4OKhfM").unwrap();
        assert_eq!(parsed.title, "Kamen Rider ZEZTZ: La Película - Misión de Despedida | Película - Gratis (Subtitulado)");
        let thumb = parsed.thumbnail.unwrap();
        assert_eq!(thumb.url, "https://i.ytimg.com/vi_lc/qExxP4OKhfM/hq720_es-419.jpg?sqp=large");
        assert_eq!(thumb.width, Some(720));
        assert!(parse_localized_search(json, "dQw4w9WgXcQ").is_none());
    }

    #[test]
    fn applies_localized_metadata_over_info_json() {
        let info = r#"{
            "id": "qExxP4OKhfM",
            "title": "Kamen Rider ZEZTZ: O Filme - Missão de Adeus | Filme Completo",
            "fulltitle": "Kamen Rider ZEZTZ: O Filme - Missão de Adeus | Filme Completo",
            "thumbnail": "https://i.ytimg.com/vi/qExxP4OKhfM/maxresdefault.jpg",
            "thumbnails": [{"url": "https://i.ytimg.com/vi/qExxP4OKhfM/maxresdefault.jpg", "width": 1280, "height": 720}],
            "formats": []
        }"#;
        let localized = LocalizedSearchResult {
            video_id: "qExxP4OKhfM".to_string(),
            title: "Kamen Rider ZEZTZ: La Película - Misión de Despedida | Película - Gratis (Subtitulado)".to_string(),
            thumbnail: Some(LocalizedThumbnail {
                url: "https://i.ytimg.com/vi_lc/qExxP4OKhfM/hq720_es-419.jpg?sqp=abc".to_string(),
                width: Some(720),
                height: Some(404),
            }),
        };
        let patched = apply_localized_metadata(info, &localized).unwrap();
        let value: serde_json::Value = serde_json::from_str(&patched).unwrap();
        assert_eq!(value["title"], localized.title);
        assert_eq!(value["fulltitle"], localized.title);
        assert_eq!(
            value["thumbnail"],
            "https://i.ytimg.com/vi_lc/qExxP4OKhfM/hq720_es-419.jpg?sqp=abc"
        );
        assert_eq!(value["thumbnails"].as_array().unwrap().len(), 1);
        assert_eq!(value["thumbnails"][0]["width"], 720);
    }

    #[test]
    fn keeps_original_thumbnail_when_not_localized() {
        let info = r#"{"id": "qExxP4OKhfM", "title": "Original", "thumbnail": "https://i.ytimg.com/vi/qExxP4OKhfM/hq720.jpg", "thumbnails": [{"url": "https://i.ytimg.com/vi/qExxP4OKhfM/hq720.jpg"}]}"#;
        let localized = LocalizedSearchResult {
            video_id: "qExxP4OKhfM".to_string(),
            title: "Título en español".to_string(),
            thumbnail: None,
        };
        let patched = apply_localized_metadata(info, &localized).unwrap();
        let value: serde_json::Value = serde_json::from_str(&patched).unwrap();
        assert_eq!(value["title"], "Título en español");
        assert_eq!(value["thumbnail"], "https://i.ytimg.com/vi/qExxP4OKhfM/hq720.jpg");
        assert_eq!(value["thumbnails"][0]["url"], "https://i.ytimg.com/vi/qExxP4OKhfM/hq720.jpg");
    }

    #[test]
    fn builds_localization_commands() {
        let req = test_request();
        let search = req.build_localization_search_args("qExxP4OKhfM");
        assert!(search.contains(&"--extractor-args".to_string()));
        assert!(search.contains(&"youtube:lang=es".to_string()));
        assert_eq!(
            search.last(),
            Some(&"ytsearch1:https://www.youtube.com/watch?v=qExxP4OKhfM".to_string())
        );
        let info = req.build_info_json_args("https://www.youtube.com/watch?v=qExxP4OKhfM");
        assert!(info.contains(&"-J".to_string()));
        assert_eq!(
            info.last(),
            Some(&"https://www.youtube.com/watch?v=qExxP4OKhfM".to_string())
        );
        let args = req.build_args_with_info(Path::new("/tmp/info.json"));
        assert!(args.contains(&"--load-info-json".to_string()));
        assert!(args.contains(&"/tmp/info.json".to_string()));
        assert!(!args.contains(&"https://www.youtube.com/watch?v=qExxP4OKhfM".to_string()));
        let thumb_args = req.build_thumbnail_args_with_info(Path::new("/tmp/info.json"));
        assert!(thumb_args.contains(&"--skip-download".to_string()));
        assert!(thumb_args.contains(&"--load-info-json".to_string()));
        assert!(thumb_args.contains(&"/tmp/info.json".to_string()));
        assert!(!thumb_args.contains(&"https://www.youtube.com/watch?v=qExxP4OKhfM".to_string()));
    }

    #[test]
    fn detects_playlist_links_and_expansion_rules() {
        let pure = "https://music.youtube.com/playlist?list=PLEdarp_Ew4NM&si=abc";
        let watch_in_list = "https://www.youtube.com/watch?v=qExxP4OKhfM&list=PL123";
        let watch = "https://www.youtube.com/watch?v=qExxP4OKhfM";
        assert!(url_is_playlist_link(pure));
        assert!(url_is_pure_playlist_link(pure));
        assert!(url_is_playlist_link(watch_in_list));
        assert!(!url_is_pure_playlist_link(watch_in_list));
        assert!(!url_is_playlist_link(watch));
        assert!(should_expand_playlist(pure, false));
        assert!(should_expand_playlist(pure, true));
        assert!(!should_expand_playlist(watch_in_list, false));
        assert!(should_expand_playlist(watch_in_list, true));
        assert!(!should_expand_playlist(watch, true));
    }

    #[test]
    fn parses_playlist_expansion_entries() {
        let json = r#"{
            "_type": "playlist",
            "title": "Música para leer",
            "entries": [
                {
                    "_type": "url",
                    "id": "nMKy61ylsrU",
                    "title": "May Be",
                    "url": "https://music.youtube.com/watch?v=nMKy61ylsrU",
                    "ie_key": "Youtube",
                    "channel": "YIRUMA place / 이루마 official",
                    "thumbnails": [
                        {"url": "https://i.ytimg.com/vi/nMKy61ylsrU/maxresdefault.jpg", "width": 1280, "height": 720},
                        {"url": "https://i.ytimg.com/vi/nMKy61ylsrU/hqdefault.jpg", "width": 480, "height": 360}
                    ]
                },
                {
                    "_type": "url",
                    "id": "-cosoU8M1Ec",
                    "title": "I",
                    "url": "https://music.youtube.com/watch?v=-cosoU8M1Ec",
                    "uploader": "YIRUMA place / 이루마 official"
                },
                {"_type": "url", "id": "abc", "title": "Sin enlace útil", "ie_key": "Other"}
            ]
        }"#;
        let parsed = parse_playlist_expansion(json).unwrap();
        assert_eq!(parsed.title, "Música para leer");
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].url, "https://music.youtube.com/watch?v=nMKy61ylsrU");
        assert_eq!(parsed.entries[0].title, "May Be");
        assert_eq!(parsed.entries[0].channel, "YIRUMA place / 이루마 official");
        assert_eq!(
            parsed.entries[0].thumbnail.as_deref(),
            Some("https://i.ytimg.com/vi/nMKy61ylsrU/hqdefault.jpg")
        );
        assert_eq!(parsed.entries[1].channel, "YIRUMA place / 이루마 official");
        assert_eq!(parsed.entries[1].thumbnail, None);
        let empty = parse_playlist_expansion(r#"{"_type":"playlist","entries":[]}"#);
        assert!(empty.is_err());
    }

    #[test]
    fn sanitizes_playlist_folder_names() {
        assert_eq!(sanitize_folder_name("Música para leer"), "Música para leer");
        assert_eq!(sanitize_folder_name("A/B\\C"), "A_B_C");
        assert_eq!(sanitize_folder_name("  ..  "), "Lista de reproducción");
        assert_eq!(sanitize_folder_name("Lista\tnueva\notra"), "Lista nueva otra");
    }

    #[test]
    fn prevents_thumbnail_prefetch_from_walking_whole_playlist() {
        let mut req = test_request();
        req.urls = vec!["https://music.youtube.com/playlist?list=PL123".to_string()];
        req.playlist = false;
        let args = req.build_args();
        assert!(args.contains(&"--no-playlist".to_string()));
        let position = args
            .iter()
            .position(|arg| arg == "--playlist-items")
            .expect("debe limitar la lista pura a un elemento");
        assert_eq!(args[position + 1], "1");
        let thumb_args = req.build_thumbnail_args();
        let position = thumb_args
            .iter()
            .position(|arg| arg == "--playlist-items")
            .expect("la miniatura no debe recorrer toda la lista");
        assert_eq!(thumb_args[position + 1], "1");
    }

    #[test]
    fn parses_node_versions_and_requires_version_22() {
        assert_eq!(parse_node_version("v22.0.0\n"), Some((22, 0, 0)));
        assert_eq!(parse_node_version("v24.19.0"), Some((24, 19, 0)));
        assert_eq!(parse_node_version("v22.1.0-rc.1"), Some((22, 1, 0)));
        assert_eq!(parse_node_version("basura"), None);
    }

    #[test]
    fn detects_supported_ytdlp_options_in_help() {
        let help = "--js-runtimes RUNTIME[:PATH]  Additional\n--remote-components COMPONENT\n--progress-delta SECONDS";
        assert!(help_supports_option(help, "--js-runtimes"));
        assert!(help_supports_option(help, "--remote-components"));
        assert!(help_supports_option(help, "--progress-delta"));
        assert!(!help_supports_option(help, "--invented-option"));
        assert!(help_supports_option("--output=FILE", "--output"));
    }

    #[test]
    fn maps_new_high_resolution_and_mkv_presets() {
        for index in 10..=12 {
            let preset = Preset::from_index(index);
            assert_eq!(Preset::from_index(index) as usize, index as usize);
            assert_eq!(preset.label(), Preset::LABELS[index as usize]);
            assert!(!preset.is_audio());
        }
        assert_eq!(Preset::from_index(10), Preset::Video1440);
        assert_eq!(Preset::from_index(11), Preset::Video2160);
        assert_eq!(Preset::from_index(12), Preset::BestMkv);
        assert!(Preset::Video1440
            .args()
            .iter()
            .any(|arg| arg.contains("height<=1440")));
        assert!(Preset::Video2160
            .args()
            .iter()
            .any(|arg| arg.contains("height<=2160")));
        let mkv = Preset::BestMkv.args();
        assert!(mkv.contains(&"--merge-output-format".to_string()));
        assert!(mkv.contains(&"mkv".to_string()));
        assert_eq!(Preset::BestMkv.expected_extensions(), &["mkv"]);
    }

    #[test]
    fn applies_custom_output_template() {
        let mut req = test_request();
        req.output_template = "  %(uploader)s - %(title)s.%(ext)s  ".to_string();
        let args = req.build_args();
        let position = args.iter().position(|arg| arg == "-o").unwrap();
        assert_eq!(args[position + 1], "%(uploader)s - %(title)s.%(ext)s");
        req.output_template = "   ".to_string();
        let args = req.build_args();
        let position = args.iter().position(|arg| arg == "-o").unwrap();
        assert_eq!(args[position + 1], DEFAULT_OUTPUT_TEMPLATE);
    }

    #[test]
    fn builds_download_sections_for_trims() {
        assert_eq!(build_download_section("", "").unwrap(), None);
        assert_eq!(
            build_download_section("00:10", "00:20").unwrap(),
            Some("*00:10-00:20".to_string())
        );
        assert_eq!(
            build_download_section("90", "").unwrap(),
            Some("*90-inf".to_string())
        );
        assert_eq!(
            build_download_section("", "1:00").unwrap(),
            Some("*0-1:00".to_string())
        );
        assert!(build_download_section("00:20", "00:10").is_err());
        assert!(build_download_section("abc", "").is_err());
        assert_eq!(parse_timestamp_seconds("1:02:03.5"), Some(3723.5));
        assert_eq!(parse_timestamp_seconds("2:99"), None);

        let mut req = test_request();
        req.trim_start = "00:10".to_string();
        req.trim_end = "00:20".to_string();
        let args = req.build_args();
        let position = args
            .iter()
            .position(|arg| arg == "--download-sections")
            .unwrap();
        assert_eq!(args[position + 1], "*00:10-00:20");
        assert!(args.contains(&"--force-keyframes-at-cuts".to_string()));
    }

    #[test]
    fn builds_split_chapter_args_and_template() {
        let mut req = test_request();
        req.split_chapters = true;
        req.output_template = "custom.%(ext)s".to_string();
        let args = req.build_args();
        assert!(args.contains(&"--split-chapters".to_string()));
        let position = args.iter().position(|arg| arg == "-o").unwrap();
        assert_eq!(args[position + 1], CHAPTER_OUTPUT_TEMPLATE);
    }

    #[test]
    fn adds_rate_limit_argument() {
        let mut req = test_request();
        req.rate_limit_kib = 512;
        let args = req.build_args();
        let position = args.iter().position(|arg| arg == "--limit-rate").unwrap();
        assert_eq!(args[position + 1], "512K");
        req.rate_limit_kib = 0;
        assert!(!req.build_args().contains(&"--limit-rate".to_string()));
    }

    #[test]
    fn extracts_and_merges_urls_from_pasted_text() {
        let extracted = extract_urls_from_text(
            "Mira esto: https://youtu.be/abc, y (https://example.com/a?b=1&c=2).\nhttps://youtu.be/abc",
        );
        assert_eq!(
            extracted,
            vec![
                "https://youtu.be/abc".to_string(),
                "https://example.com/a?b=1&c=2".to_string()
            ]
        );
        let merged = merge_url_text(
            "https://uno.example/v\n",
            "texto sin enlaces\nhttps://dos.example/v\nhttps://uno.example/v",
        );
        assert_eq!(
            merged,
            "https://uno.example/v\nhttps://dos.example/v"
        );
    }
}
