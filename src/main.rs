mod cookies;
mod history;
mod requirements;
mod schedule;
mod subscriptions;
mod ytdlp;

use gtk::prelude::*;
use gtk4 as gtk;
use cookies::prepare_cookies_file;
use history::{History, HistoryEntry};
use requirements::{
    PackageManager, build_install_command, build_pipx_inject_command, build_update_ytdlp_command,
    missing_tools,
};
use subscriptions::SubscriptionsStore;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use ytdlp::{
    BROWSER_LABELS, DEFAULT_OUTPUT_TEMPLATE, DownloadRequest, ExistingFilePolicy, FormatReport,
    Preset, ProgressUpdate, analyze_formats, browser_key, expanded_aria2c_path_env, format_eta,
    human_bytes, parse_aria2c_progress, parse_progress, split_extra_args, yt_dlp_version,
};

const APP_TITLE: &str = "deoiinDLP";

const APP_CSS: &str = r#"
window, .app-root {
    background-color: #17131f;
    color: #f4effa;
}
headerbar {
    background-color: #120f19;
    background-image: none;
    border: none;
    box-shadow: none;
    min-height: 34px;
}
label {
    color: #f4effa;
}
.sidebar {
    background-color: #120f19;
    border-right: 1px solid #241d31;
}
.sidebar-title {
    font-size: 24px;
    font-weight: bold;
    color: #f7f3fb;
}
.nav-button {
    background-color: transparent;
    background-image: none;
    box-shadow: none;
    border: none;
    outline: none;
    color: #c7bfd4;
    padding: 11px 16px;
    border-radius: 12px;
    font-size: 16px;
    font-weight: 500;
    min-height: 24px;
    text-shadow: none;
}
.nav-button:hover {
    background-color: #241d31;
    color: #f4effa;
}
.nav-button.selected {
    background-color: #3b2c50;
    color: #ffffff;
}
.footer-label {
    color: #a99fba;
    font-size: 13px;
}
.page-title {
    font-size: 30px;
    font-weight: bold;
    color: #f7f3fb;
}
.section-title {
    font-size: 18px;
    font-weight: bold;
    color: #f7f3fb;
}
.field-label {
    color: #b7aec6;
    font-size: 14px;
}
.muted {
    color: #a99fba;
    font-size: 14px;
}
.detail-label {
    color: #a99fba;
    font-size: 13px;
}
.card {
    background-color: #201a2a;
    border-radius: 18px;
    padding: 20px;
}
.history-card {
    background-color: #201a2a;
    border-radius: 18px;
    padding: 8px 16px;
}
.entry-field {
    background-color: #15111d;
    border: 1px solid #3d344a;
    border-radius: 10px;
    color: #f4effa;
    box-shadow: none;
    outline: none;
}
entry.entry-field {
    padding: 8px 12px;
    min-height: 28px;
}
scrolledwindow.entry-field {
    padding: 0;
}
scrolledwindow.entry-field:focus-within,
entry.entry-field:focus {
    border-color: #ff6f7d;
}
scrolledwindow.entry-field textview,
scrolledwindow.entry-field textview text {
    background-color: transparent;
    color: #f4effa;
}
button.secondary {
    background-color: #2a2336;
    background-image: none;
    color: #f4effa;
    border: 1px solid #423852;
    border-radius: 10px;
    padding: 8px 18px;
    font-weight: 500;
    box-shadow: none;
    text-shadow: none;
    min-height: 26px;
}
button.secondary:hover {
    background-color: #342b43;
}
button.primary {
    background-color: #ff6f7d;
    background-image: none;
    color: #2a1520;
    border: none;
    border-radius: 12px;
    padding: 10px 24px;
    font-weight: bold;
    box-shadow: none;
    text-shadow: none;
    min-height: 26px;
}
button.primary:hover {
    background-color: #ff8792;
}
dropdown > button {
    background-color: #2a2336;
    background-image: none;
    color: #f4effa;
    border: 1px solid #423852;
    border-radius: 10px;
    padding: 8px 14px;
    box-shadow: none;
    text-shadow: none;
    min-height: 26px;
}
dropdown.accent > button {
    border: 1px solid #ff6f7d;
}
popover > contents {
    background-color: #241d31;
    color: #f4effa;
}
checkbutton {
    color: #e7e0ef;
}
expander {
    color: #f4effa;
}
.expander-card {
    background-color: #261f32;
    border: 1px solid #3d344a;
    border-radius: 12px;
    padding: 4px 10px;
}
.expander-title {
    font-size: 15px;
    font-weight: 500;
    color: #f0eaf7;
}
button.icon-button {
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    outline: none;
    color: #c7bfd4;
    padding: 6px;
    min-width: 30px;
    min-height: 30px;
    border-radius: 8px;
    text-shadow: none;
}
button.icon-button:hover {
    background-color: #2a2336;
    color: #f4effa;
}
button.icon-button:disabled {
    color: #5a5168;
}
progressbar trough {
    background-color: #3a304b;
    border-radius: 6px;
    min-height: 8px;
    border: none;
}
progressbar progress {
    background-color: #ff6f7d;
    border-radius: 6px;
    min-height: 8px;
    border: none;
}
.download-card {
    background-color: #201a2a;
    border-radius: 16px;
}
.playlist-header {
    background-color: #2a2138;
    border: 1px solid #3d344a;
    border-radius: 12px;
}
.playlist-title {
    font-size: 15px;
    font-weight: 600;
    color: #f4effa;
}
.download-title {
    font-size: 15px;
    font-weight: bold;
    color: #f7f3fb;
}
.download-subtitle {
    font-size: 13px;
    color: #a99fba;
}
.history-row {
    border-bottom: 1px solid #2f273c;
}
.thumb {
    background-color: #2a2336;
    border: 1px solid #3d344a;
    border-radius: 10px;
}
.thumb-icon {
    color: #8f84a3;
}
list, listbox {
    background-color: transparent;
}
scrollbar slider {
    background-color: #3d344a;
    border-radius: 4px;
    min-width: 6px;
    min-height: 6px;
}
tooltip {
    background-color: #2a2336;
    color: #f4effa;
}
"#;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    destination: String,
    preset_index: u32,
    cookies_file: String,
    browser_index: u32,
    browser_profile: String,
    use_aria2c: bool,
    aria2c_connections: u32,
    sponsorblock: bool,
    subtitles: bool,
    thumbnail: bool,
    embed_metadata: bool,
    localized_metadata: bool,
    playlist: bool,
    sub_langs: String,
    format_override: String,
    extra_args: String,
    max_concurrent: u32,
    existing_file_policy: ExistingFilePolicy,
    notifications: bool,
    filename_template: String,
    split_chapters: bool,
    trim_start: String,
    trim_end: String,
    rate_limit_kib: u32,
}

impl Default for Settings {
    fn default() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let downloads = home.join("Descargas");
        let destination = if downloads.is_dir() { downloads } else { home };
        Self {
            destination: destination.to_string_lossy().to_string(),
            preset_index: 0,
            cookies_file: String::new(),
            browser_index: 0,
            browser_profile: String::new(),
            use_aria2c: true,
            aria2c_connections: 16,
            sponsorblock: false,
            subtitles: true,
            thumbnail: true,
            embed_metadata: true,
            localized_metadata: true,
            playlist: false,
            sub_langs: "es.*,en.*".to_string(),
            format_override: String::new(),
            extra_args: String::new(),
            max_concurrent: 2,
            existing_file_policy: ExistingFilePolicy::Skip,
            notifications: true,
            filename_template: DEFAULT_OUTPUT_TEMPLATE.to_string(),
            split_chapters: false,
            trim_start: String::new(),
            trim_end: String::new(),
            rate_limit_kib: 0,
        }
    }
}

impl Settings {
    fn config_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("deoiindlp").join("settings.json")
    }

    fn load() -> Self {
        let path = Self::config_path();
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self) {
        let path = Self::config_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StopReason {
    Pause,
    Cancel,
}

#[derive(Clone)]
struct PendingJob {
    id: u64,
    url: String,
    request: DownloadRequest,
    pgid: Arc<Mutex<Option<i32>>>,
    stop: Arc<Mutex<Option<StopReason>>>,
    mode: String,
    destination: String,
    group_id: u64,
    group_title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedJob {
    id: u64,
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    channel: String,
    request: DownloadRequest,
    mode: String,
    destination: String,
    #[serde(default)]
    paused: bool,
    #[serde(default)]
    group_id: u64,
    #[serde(default)]
    group_title: String,
}

#[derive(Default, Serialize, Deserialize)]
struct PersistedQueue {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    jobs: Vec<PersistedJob>,
}

impl PendingJob {
    fn from_persisted(job: PersistedJob) -> Self {
        Self {
            id: job.id,
            url: job.url,
            request: job.request,
            pgid: Arc::new(Mutex::new(None)),
            stop: Arc::new(Mutex::new(None)),
            mode: job.mode,
            destination: job.destination,
            group_id: job.group_id,
            group_title: job.group_title,
        }
    }
}

struct PlaylistGroup {
    row: gtk::ListBoxRow,
    toggle_btn: gtk::Button,
    summary_label: gtk::Label,
    child_ids: Vec<u64>,
    collapsed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobPhase {
    Queued,
    Running,
    Paused,
    Done,
}

struct JobUi {
    row: gtk::ListBoxRow,
    thumb_box: gtk::Box,
    title_label: gtk::Label,
    status_label: gtk::Label,
    detail_label: gtk::Label,
    progress: gtk::ProgressBar,
    pause_btn: gtk::Button,
    cancel_btn: gtk::Button,
    details_btn: gtk::Button,
    error_detail: Rc<RefCell<String>>,
    pgid: Arc<Mutex<Option<i32>>>,
    channel: String,
    status_text: String,
    phase: JobPhase,
    group_id: u64,
}

struct PreviewWindow {
    boxes: Vec<gtk::Box>,
    cancel: Arc<AtomicBool>,
}

struct AppState {
    next_id: u64,
    next_group_id: u64,
    next_preview_id: u64,
    preview_windows: HashMap<u64, PreviewWindow>,
    running: usize,
    pending: VecDeque<PendingJob>,
    paused: Vec<PendingJob>,
    running_jobs: HashMap<u64, PendingJob>,
    jobs: HashMap<u64, JobUi>,
    groups: HashMap<u64, PlaylistGroup>,
    thumbs_pending: HashSet<i64>,
    thumbs_failed: HashSet<i64>,
    pending_expansions: usize,
    history: History,
    settings: Settings,
    subscriptions: SubscriptionsStore,
    subscription_checks: HashSet<u64>,
    sender: Sender<Event>,
}

enum Event {
    Meta {
        id: u64,
        title: String,
        channel: String,
    },
    Progress {
        id: u64,
        update: ProgressUpdate,
    },
    Status {
        id: u64,
        text: String,
    },
    Paused {
        job: PendingJob,
    },
    Finished {
        id: u64,
        url: String,
        title: String,
        filepath: String,
        destination: String,
        mode: String,
        success: bool,
        cancelled: bool,
        skipped_existing: bool,
        error: String,
    },
    Formats {
        url: String,
        result: Result<FormatReport, String>,
    },
    Expanded {
        result: Result<ytdlp::PlaylistExpansion, String>,
        settings: Settings,
        preset: Preset,
        cookies_file: Option<PathBuf>,
        cookies_browser: Option<String>,
        extra_args: Vec<String>,
        has_node: bool,
        scheduled_at: Option<i64>,
    },
    RestoredPlaylist {
        template: PendingJob,
        paused: bool,
        title: String,
        channel: String,
        result: Result<ytdlp::PlaylistExpansion, String>,
    },
    Thumbnail {
        id: u64,
        path: PathBuf,
    },
    HistoryThumbnail {
        entry_id: i64,
        job_id: Option<u64>,
        ok: bool,
    },
    SubscriptionChecked {
        id: u64,
        result: Result<ytdlp::PlaylistExpansion, String>,
    },
    PlaylistThumbnail {
        token: u64,
        index: usize,
        path: PathBuf,
    },
}

struct Ui {
    window: gtk::ApplicationWindow,
    stack: gtk::Stack,
    nav_download: gtk::Button,
    nav_history: gtk::Button,
    nav_subscriptions: gtk::Button,
    nav_cookies: gtk::Button,
    url_view: gtk::TextView,
    dest_entry: gtk::Entry,
    preset_dd: gtk::DropDown,
    format_entry: gtk::Entry,
    aria2_check: gtk::CheckButton,
    conn_spin: gtk::SpinButton,
    sponsor_check: gtk::CheckButton,
    subs_check: gtk::CheckButton,
    thumb_check: gtk::CheckButton,
    meta_check: gtk::CheckButton,
    localized_check: gtk::CheckButton,
    playlist_check: gtk::CheckButton,
    sublangs_entry: gtk::Entry,
    extra_entry: gtk::Entry,
    concurrent_spin: gtk::SpinButton,
    existing_dd: gtk::DropDown,
    notifications_check: gtk::CheckButton,
    filename_entry: gtk::Entry,
    split_chapters_check: gtk::CheckButton,
    trim_start_entry: gtk::Entry,
    trim_end_entry: gtk::Entry,
    rate_spin: gtk::SpinButton,
    schedule_check: gtk::CheckButton,
    schedule_date_entry: gtk::Entry,
    schedule_time_entry: gtk::Entry,
    paste_btn: gtk::Button,
    ytdlp_status_label: gtk::Label,
    update_ytdlp_btn: gtk::Button,
    subs_url_entry: gtk::Entry,
    subs_name_entry: gtk::Entry,
    subs_interval_spin: gtk::SpinButton,
    subs_add_btn: gtk::Button,
    subs_list: gtk::ListBox,
    subs_empty: gtk::Label,
    cookies_entry: gtk::Entry,
    browser_dd: gtk::DropDown,
    profile_entry: gtk::Entry,
    add_download_btn: gtk::Button,
    add_submit_btn: gtk::Button,
    add_window: gtk::Window,
    settings_btn: gtk::Button,
    settings_window: gtk::Window,
    dl_list: gtk::ListBox,
    dl_empty: gtk::Label,
    hist_list: gtk::ListBox,
    hist_stack: gtk::Stack,
    hist_search: gtk::Entry,
    format_btn: gtk::Button,
    req_ytdlp_label: gtk::Label,
    req_tools_label: gtk::Label,
    req_state_label: gtk::Label,
    install_req_btn: gtk::Button,
    install_in_progress: Cell<bool>,
}

impl Ui {
    fn urls(&self) -> Vec<String> {
        let buffer = self.url_view.buffer();
        let text = buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string();
        text.lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    }

    fn set_url(&self, url: &str) {
        self.url_view.buffer().set_text(url);
    }

    fn show_page(&self, name: &str) {
        self.stack.set_visible_child_name(name);
        let entries = [
            (&self.nav_download, "download"),
            (&self.nav_history, "history"),
            (&self.nav_subscriptions, "subscriptions"),
            (&self.nav_cookies, "cookies"),
        ];
        for (button, key) in entries {
            if key == name {
                button.add_css_class("selected");
            } else {
                button.remove_css_class("selected");
            }
        }
    }

    fn update_downloads_placeholder(&self, state: &Rc<RefCell<AppState>>) {
        let empty = state.borrow().jobs.is_empty();
        self.dl_empty.set_visible(empty);
    }
}

fn append_urls_to_view(ui: &Rc<Ui>, incoming: &str) -> bool {
    let existing = ui.urls().join("\n");
    let merged = ytdlp::merge_url_text(&existing, incoming);
    if merged == existing {
        return false;
    }
    ui.url_view.buffer().set_text(&merged);
    true
}

fn paste_urls_from_clipboard(ui: &Rc<Ui>) {
    let Some(display) = gtk::gdk::Display::default() else {
        show_error(
            &ui.add_window,
            "Portapapeles no disponible",
            "No se pudo acceder al portapapeles del sistema.",
        );
        return;
    };
    let clipboard = display.clipboard();
    let ui_c = ui.clone();
    clipboard.read_text_async(None::<&gtk::gio::Cancellable>, move |result| match result {
        Ok(Some(text)) => {
            if !append_urls_to_view(&ui_c, text.as_str())
                && ytdlp::extract_urls_from_text(text.as_str()).is_empty()
            {
                show_error(
                    &ui_c.add_window,
                    "Sin enlaces en el portapapeles",
                    "Copia el enlace de un video o lista y vuelve a pulsar «Pegar enlaces».",
                );
            }
        }
        Ok(None) => {
            show_error(
                &ui_c.add_window,
                "Portapapeles vacío",
                "Copia el enlace de un video o lista y vuelve a pulsar «Pegar enlaces».",
            );
        }
        Err(err) => {
            show_error(
                &ui_c.add_window,
                "No se pudo leer el portapapeles",
                &err.to_string(),
            );
        }
    });
}

fn attach_url_drop_target(widget: &impl IsA<gtk::Widget>, ui: &Rc<Ui>, open_add: bool) {
    let target = gtk::DropTarget::new(gtk::glib::Type::STRING, gtk::gdk::DragAction::COPY);
    let ui_c = ui.clone();
    target.connect_drop(move |_, value, _, _| {
        let Ok(text) = value.get::<String>() else {
            return false;
        };
        if !append_urls_to_view(&ui_c, &text) && ytdlp::extract_urls_from_text(&text).is_empty() {
            return false;
        }
        if open_add && !ui_c.add_window.is_visible() {
            ui_c.add_window.present();
        }
        true
    });
    widget.add_controller(target);
}

fn escape_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn preview_cache_dir() -> PathBuf {
    let dir = thumbs_cache_dir().join("previews");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn preview_thumbnail_url(entry: &ytdlp::PlaylistEntry) -> Option<String> {
    if let Some(id) = ytdlp::youtube_video_id(&entry.url) {
        return Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"));
    }
    entry
        .thumbnail
        .as_deref()
        .map(str::trim)
        .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
        .map(str::to_string)
}

fn preview_cache_path(dir: &std::path::Path, url: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    dir.join(format!("preview-{:016x}.jpg", hasher.finish()))
}

fn fetch_preview_image(url: &str, dest: &std::path::Path) -> bool {
    if dest
        .metadata()
        .map(|metadata| metadata.is_file() && metadata.len() > 0)
        .unwrap_or(false)
    {
        return true;
    }
    if let Some(dir) = dest.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let tmp = dest.with_extension(format!("part-{}-{stamp}.jpg", std::process::id()));
    let curl_ok = Command::new("curl")
        .args(["-fsSL", "--max-time", "20", "-o"])
        .arg(&tmp)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
        && tmp
            .metadata()
            .map(|metadata| metadata.len() > 0)
            .unwrap_or(false);
    let ok = if curl_ok {
        std::fs::rename(&tmp, dest).is_ok()
    } else {
        let _ = std::fs::remove_file(&tmp);
        let ffmpeg_ok = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-rw_timeout",
                "20000000",
                "-i",
            ])
            .arg(url)
            .args(["-frames:v", "1", "-vf", "scale=320:-2", "-q:v", "4"])
            .arg(&tmp)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
            && tmp
                .metadata()
                .map(|metadata| metadata.len() > 0)
                .unwrap_or(false);
        ffmpeg_ok && std::fs::rename(&tmp, dest).is_ok()
    };
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    ok
}

fn spawn_preview_fetch(
    state: &Rc<RefCell<AppState>>,
    token: u64,
    urls: Vec<Option<String>>,
    cancel: Arc<AtomicBool>,
) {
    if urls.iter().all(Option::is_none) {
        return;
    }
    let sender = state.borrow().sender.clone();
    let cache_dir = preview_cache_dir();
    let next = Arc::new(Mutex::new(0usize));
    let workers = urls.len().clamp(1, 4);
    for _ in 0..workers {
        let urls = urls.clone();
        let next = next.clone();
        let sender = sender.clone();
        let cache_dir = cache_dir.clone();
        let cancel = cancel.clone();
        std::thread::spawn(move || loop {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let index = {
                let mut guard = match next.lock() {
                    Ok(guard) => guard,
                    Err(_) => break,
                };
                let index = *guard;
                *guard += 1;
                index
            };
            let Some(slot) = urls.get(index) else {
                break;
            };
            let Some(url) = slot.as_deref() else {
                continue;
            };
            let dest = preview_cache_path(&cache_dir, url);
            if fetch_preview_image(url, &dest) && !cancel.load(Ordering::Relaxed) {
                let _ = sender.send(Event::PlaylistThumbnail {
                    token,
                    index,
                    path: dest,
                });
            }
        });
    }
}

fn show_playlist_selection_window(
    ui: &Rc<Ui>,
    state: &Rc<RefCell<AppState>>,
    title: &str,
    entries: Vec<ytdlp::PlaylistEntry>,
    template: DownloadRequest,
    preset: Preset,
    folder: PathBuf,
) {
    let clean_title = ytdlp::sanitize_folder_name(title);
    let window = gtk::Window::builder()
        .title("Seleccionar videos")
        .transient_for(&ui.window)
        .modal(true)
        .default_width(720)
        .default_height(640)
        .build();
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.set_margin_top(18);
    outer.set_margin_bottom(18);
    outer.set_margin_start(18);
    outer.set_margin_end(18);

    let heading = gtk::Label::new(Some(&format!(
        "Selecciona los videos de «{}» ({} en la lista)",
        clean_title,
        entries.len()
    )));
    heading.set_xalign(0.0);
    heading.add_css_class("section-title");
    outer.append(&heading);

    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let select_all_btn = gtk::Button::with_label("Seleccionar todo");
    style_secondary(&select_all_btn);
    let select_none_btn = gtk::Button::with_label("Quitar selección");
    style_secondary(&select_none_btn);
    let count_label = gtk::Label::new(None);
    count_label.set_xalign(1.0);
    count_label.set_hexpand(true);
    count_label.add_css_class("muted");
    toolbar.append(&select_all_btn);
    toolbar.append(&select_none_btn);
    toolbar.append(&count_label);
    outer.append(&toolbar);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    let preview_urls: Vec<Option<String>> = entries.iter().map(preview_thumbnail_url).collect();
    let mut checks: Vec<gtk::CheckButton> = Vec::with_capacity(entries.len());
    let mut preview_boxes: Vec<gtk::Box> = Vec::with_capacity(entries.len());
    for entry in &entries {
        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row_box.set_margin_top(5);
        row_box.set_margin_bottom(5);
        row_box.set_margin_start(6);
        row_box.set_margin_end(6);

        let thumb_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        thumb_box.add_css_class("thumb");
        thumb_box.set_size_request(THUMB_W, THUMB_H);
        thumb_box.set_valign(gtk::Align::Center);
        thumb_box.set_overflow(gtk::Overflow::Hidden);
        fill_thumb_box(&thumb_box, None, "video-x-generic-symbolic");
        row_box.append(&thumb_box);
        preview_boxes.push(thumb_box);

        let check = gtk::CheckButton::new();
        check.set_active(true);
        check.set_hexpand(true);
        check.set_valign(gtk::Align::Center);
        check.set_tooltip_text(Some(&entry.url));
        let text_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_box.set_valign(gtk::Align::Center);
        let title_label = gtk::Label::new(Some(&entry.title));
        title_label.set_xalign(0.0);
        title_label.set_wrap(true);
        title_label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        text_box.append(&title_label);
        if !entry.channel.trim().is_empty() {
            let channel_label = gtk::Label::new(Some(entry.channel.trim()));
            channel_label.set_xalign(0.0);
            channel_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            channel_label.add_css_class("muted");
            text_box.append(&channel_label);
        }
        check.set_child(Some(&text_box));
        row_box.append(&check);
        list.append(&row_box);
        checks.push(check);
    }
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    scroll.set_child(Some(&list));
    outer.append(&scroll);

    let checks = Rc::new(checks);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    let cancel_btn = gtk::Button::with_label("Cancelar");
    style_secondary(&cancel_btn);
    let confirm_btn = gtk::Button::with_label("Descargar seleccionados");
    confirm_btn.add_css_class("primary");
    confirm_btn.set_size_request(220, 44);
    actions.append(&cancel_btn);
    actions.append(&confirm_btn);
    outer.append(&actions);
    window.set_child(Some(&outer));

    let update_count = {
        let checks = checks.clone();
        let count_label = count_label.clone();
        let confirm_btn = confirm_btn.clone();
        move || {
            let selected = checks.iter().filter(|c| c.is_active()).count();
            count_label.set_text(&format!("{selected} de {} seleccionados", checks.len()));
            confirm_btn.set_sensitive(selected > 0);
            confirm_btn.set_label(&format!("Descargar seleccionados ({selected})"));
        }
    };
    let update_count = Rc::new(update_count);
    for check in checks.iter() {
        let update_c = update_count.clone();
        check.connect_toggled(move |_| update_c());
    }
    {
        let checks_c = checks.clone();
        let update_c = update_count.clone();
        select_all_btn.connect_clicked(move |_| {
            for check in checks_c.iter() {
                check.set_active(true);
            }
            update_c();
        });
    }
    {
        let checks_c = checks.clone();
        let update_c = update_count.clone();
        select_none_btn.connect_clicked(move |_| {
            for check in checks_c.iter() {
                check.set_active(false);
            }
            update_c();
        });
    }
    {
        let window_c = window.clone();
        cancel_btn.connect_clicked(move |_| {
            window_c.close();
        });
    }
    {
        let entries = Rc::new(entries);
        let checks_c = checks.clone();
        let state_c = state.clone();
        let ui_c = ui.clone();
        let window_c = window.clone();
        let template_c = template;
        let folder_c = folder;
        let title_c = clean_title;
        confirm_btn.connect_clicked(move |_| {
            let selected: Vec<ytdlp::PlaylistEntry> = entries
                .iter()
                .enumerate()
                .filter(|(index, _)| checks_c[*index].is_active())
                .map(|(_, entry)| entry.clone())
                .collect();
            if selected.is_empty() {
                return;
            }
            let group_id = {
                let mut st = state_c.borrow_mut();
                st.next_group_id += 1;
                st.next_group_id
            };
            let destination = folder_c.to_string_lossy().to_string();
            for entry in selected {
                let mut job = new_pending_job(
                    &state_c,
                    entry.url,
                    &template_c,
                    preset,
                    destination.clone(),
                );
                job.group_id = group_id;
                job.group_title = title_c.clone();
                register_job(
                    &ui_c,
                    &state_c,
                    job,
                    false,
                    entry.title,
                    entry.channel,
                );
            }
            pump_queue(&ui_c, &state_c);
            window_c.close();
        });
    }
    let token = {
        let mut st = state.borrow_mut();
        st.next_preview_id += 1;
        st.next_preview_id
    };
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut st = state.borrow_mut();
        st.preview_windows.insert(
            token,
            PreviewWindow {
                boxes: preview_boxes,
                cancel: cancel.clone(),
            },
        );
    }
    spawn_preview_fetch(state, token, preview_urls, cancel);
    {
        let state_c = state.clone();
        window.connect_close_request(move |_| {
            if let Some(preview) = state_c.borrow_mut().preview_windows.remove(&token) {
                preview.cancel.store(true, Ordering::Relaxed);
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.present();
    update_count();
}

fn show_error(parent: &impl IsA<gtk::Window>, message: &str, detail: &str) {
    let dialog = gtk::AlertDialog::builder()
        .message(message)
        .detail(detail)
        .buttons(["Aceptar"])
        .build();
    dialog.show(Some(parent));
}

fn show_error_details(parent: &impl IsA<gtk::Window>, title: &str, error: &str) {
    let mut builder = gtk::Window::builder()
        .title("Detalles del error")
        .transient_for(parent)
        .modal(true)
        .default_width(760)
        .default_height(520);
    if let Some(app) = parent.upcast_ref::<gtk::Window>().application() {
        builder = builder.application(&app);
    }
    let win = builder.build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.add_css_class("app-root");
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let heading = page_title("Detalles del error");
    root.append(&heading);

    if !title.trim().is_empty() {
        let subtitle = muted_label(title.trim());
        root.append(&subtitle);
    }

    let view = gtk::TextView::new();
    view.set_editable(false);
    view.set_cursor_visible(false);
    view.set_monospace(true);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.buffer().set_text(error);
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    scroll.add_css_class("entry-field");
    scroll.set_child(Some(&view));
    root.append(&scroll);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);

    let copy_btn = gtk::Button::with_label("Copiar");
    style_secondary(&copy_btn);
    let error_c = error.to_string();
    copy_btn.connect_clicked(move |button| {
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard().set_text(&error_c);
            button.set_label("Copiado");
        }
    });

    let close_btn = gtk::Button::with_label("Cerrar");
    close_btn.add_css_class("primary");
    let win_c = win.clone();
    close_btn.connect_clicked(move |_| win_c.close());

    actions.append(&copy_btn);
    actions.append(&close_btn);
    root.append(&actions);

    win.set_child(Some(&root));
    win.present();
}

const THUMB_W: i32 = 112;
const THUMB_H: i32 = 63;

fn thumbs_cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("deoiindlp").join("thumbs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn job_thumb_base(job_id: u64) -> PathBuf {
    thumbs_cache_dir().join(format!("job-{job_id}"))
}

fn job_thumb_jpg(job_id: u64) -> PathBuf {
    job_thumb_base(job_id).with_extension("jpg")
}

fn history_thumb_path(entry_id: i64) -> PathBuf {
    thumbs_cache_dir().join(format!("hist-{entry_id}.jpg"))
}

fn queue_path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".local").join("state"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("deoiindlp").join("queue.json")
}

fn load_queue() -> PersistedQueue {
    std::fs::read_to_string(queue_path())
        .ok()
        .and_then(|text| serde_json::from_str::<PersistedQueue>(&text).ok())
        .unwrap_or_default()
}

fn save_queue(state: &AppState) {
    let mut jobs: Vec<PersistedJob> = Vec::new();
    let mut push_job = |job: &PendingJob, paused: bool| {
        let (title, channel) = state
            .jobs
            .get(&job.id)
            .map(|job_ui| {
                (
                    job_ui.title_label.text().to_string(),
                    job_ui.channel.clone(),
                )
            })
            .unwrap_or_default();
        jobs.push(PersistedJob {
            id: job.id,
            url: job.url.clone(),
            title,
            channel,
            request: job.request.clone(),
            mode: job.mode.clone(),
            destination: job.destination.clone(),
            paused,
            group_id: job.group_id,
            group_title: job.group_title.clone(),
        });
    };
    let mut running: Vec<&PendingJob> = state.running_jobs.values().collect();
    running.sort_by_key(|job| job.id);
    for job in running {
        push_job(job, false);
    }
    for job in &state.pending {
        push_job(job, false);
    }
    for job in &state.paused {
        push_job(job, true);
    }
    let queue = PersistedQueue {
        next_id: state.next_id,
        jobs,
    };
    let path = queue_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(&queue) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

fn current_stop(job: &PendingJob) -> Option<StopReason> {
    job.stop.lock().ok().and_then(|guard| *guard)
}

fn terminate_process_group(pid: i32) {
    #[cfg(unix)]
    {
        if pid <= 0 {
            return;
        }
        unsafe {
            libc::kill(-pid, libc::SIGTERM);
        }
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            let still_running = unsafe { libc::kill(-pid, 0) == 0 };
            if still_running {
                unsafe {
                    libc::kill(-pid, libc::SIGKILL);
                }
            }
        });
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
    }
}

fn clear_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn fill_thumb_box(container: &gtk::Box, path: Option<&std::path::Path>, icon_name: &str) {
    clear_box(container);
    if let Some(path) = path {
        if path.is_file() {
            if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
                let picture = gtk::Picture::new();
                picture.set_paintable(Some(&texture));
                picture.set_content_fit(gtk::ContentFit::Cover);
                picture.set_can_shrink(true);
                picture.set_size_request(THUMB_W, THUMB_H);
                container.append(&picture);
                return;
            }
        }
    }
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.set_pixel_size(28);
    icon.add_css_class("thumb-icon");
    icon.set_halign(gtk::Align::Center);
    icon.set_valign(gtk::Align::Center);
    icon.set_hexpand(true);
    icon.set_vexpand(true);
    container.append(&icon);
}

fn make_thumb_box(path: Option<&std::path::Path>, icon_name: &str) -> gtk::Box {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    container.add_css_class("thumb");
    container.set_size_request(THUMB_W, THUMB_H);
    container.set_valign(gtk::Align::Center);
    container.set_overflow(gtk::Overflow::Hidden);
    fill_thumb_box(&container, path, icon_name);
    container
}

fn generate_thumbnail(input: &std::path::Path, output: &std::path::Path) -> bool {
    if !input.is_file() {
        return false;
    }
    if let Some(dir) = output.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let run = |seek: bool| -> bool {
        let _ = std::fs::remove_file(output);
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
        if seek {
            cmd.args(["-ss", "1"]);
        }
        cmd.arg("-i").arg(input);
        cmd.args([
            "-map",
            "0:v:0",
            "-frames:v",
            "1",
            "-vf",
            "scale=320:-2",
            "-q:v",
            "4",
        ])
        .arg(output);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        matches!(cmd.status(), Ok(status) if status.success())
            && output.metadata().map(|m| m.len() > 0).unwrap_or(false)
    };
    if run(true) {
        return true;
    }
    if run(false) {
        return true;
    }
    let _ = std::fs::remove_file(output);
    false
}

fn spawn_thumbnail_generation(
    input: PathBuf,
    output: PathBuf,
    job_id: Option<u64>,
    entry_id: i64,
    sender: Sender<Event>,
) {
    std::thread::spawn(move || {
        let ok = generate_thumbnail(&input, &output);
        let _ = sender.send(Event::HistoryThumbnail {
            entry_id,
            job_id,
            ok,
        });
    });
}

fn field_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("field-label");
    label
}

fn page_title(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("page-title");
    label
}

fn section_title(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("section-title");
    label
}

fn muted_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class("muted");
    label
}

fn style_secondary(button: &gtk::Button) {
    button.add_css_class("secondary");
}

fn cookies_browser_value(settings: &Settings) -> Option<String> {
    let key = browser_key(settings.browser_index)?;
    let profile = settings.browser_profile.trim();
    if profile.is_empty() {
        Some(key.to_string())
    } else {
        Some(format!("{key}:{profile}"))
    }
}

fn cookies_file_value(settings: &Settings) -> Option<PathBuf> {
    let path = settings.cookies_file.trim();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

fn prepare_cookies_for_settings(
    settings: &Settings,
) -> Result<(Option<PathBuf>, Option<String>), String> {
    let cookies_file = match cookies_file_value(settings) {
        Some(path) => Some(prepare_cookies_file(&path)?),
        None => None,
    };
    let cookies_browser = if cookies_file.is_some() {
        None
    } else {
        cookies_browser_value(settings)
    };
    Ok((cookies_file, cookies_browser))
}

fn build_request_template(
    settings: &Settings,
    destination: PathBuf,
    preset: Preset,
    cookies_file: Option<PathBuf>,
    cookies_browser: Option<String>,
    extra_args: Vec<String>,
    has_node: bool,
    playlist: bool,
    scheduled_at: Option<i64>,
) -> DownloadRequest {
    DownloadRequest {
        urls: Vec::new(),
        destination,
        preset,
        cookies_file,
        cookies_browser,
        use_aria2c: settings.use_aria2c,
        aria2c_connections: settings.aria2c_connections,
        sponsorblock: settings.sponsorblock,
        subtitles: settings.subtitles,
        thumbnail: settings.thumbnail,
        embed_metadata: settings.embed_metadata,
        localized_metadata: settings.localized_metadata,
        existing_file_policy: settings.existing_file_policy,
        playlist,
        sub_langs: settings.sub_langs.clone(),
        format_override: if settings.format_override.is_empty() {
            None
        } else {
            Some(settings.format_override.clone())
        },
        extra_args: extra_args.to_vec(),
        title_file: PathBuf::new(),
        path_file: PathBuf::new(),
        meta_file: PathBuf::new(),
        thumb_file: PathBuf::new(),
        has_node,
        output_template: if settings.filename_template.trim().is_empty() {
            DEFAULT_OUTPUT_TEMPLATE.to_string()
        } else {
            settings.filename_template.trim().to_string()
        },
        split_chapters: settings.split_chapters,
        trim_start: settings.trim_start.clone(),
        trim_end: settings.trim_end.clone(),
        rate_limit_kib: settings.rate_limit_kib,
        scheduled_at,
    }
}

fn collect_settings(ui: &Ui) -> Settings {
    Settings {
        destination: ui.dest_entry.text().trim().to_string(),
        preset_index: ui.preset_dd.selected(),
        cookies_file: ui.cookies_entry.text().trim().to_string(),
        browser_index: ui.browser_dd.selected(),
        browser_profile: ui.profile_entry.text().trim().to_string(),
        use_aria2c: ui.aria2_check.is_active(),
        aria2c_connections: ui.conn_spin.value_as_int().max(1) as u32,
        sponsorblock: ui.sponsor_check.is_active(),
        subtitles: ui.subs_check.is_active(),
        thumbnail: ui.thumb_check.is_active(),
        embed_metadata: ui.meta_check.is_active(),
        localized_metadata: ui.localized_check.is_active(),
        playlist: ui.playlist_check.is_active(),
        sub_langs: ui.sublangs_entry.text().trim().to_string(),
        format_override: ui.format_entry.text().trim().to_string(),
        extra_args: ui.extra_entry.text().to_string(),
        max_concurrent: ui.concurrent_spin.value_as_int().clamp(1, 10) as u32,
        existing_file_policy: ExistingFilePolicy::from_index(ui.existing_dd.selected()),
        notifications: ui.notifications_check.is_active(),
        filename_template: ui.filename_entry.text().trim().to_string(),
        split_chapters: ui.split_chapters_check.is_active(),
        trim_start: ui.trim_start_entry.text().trim().to_string(),
        trim_end: ui.trim_end_entry.text().trim().to_string(),
        rate_limit_kib: ui.rate_spin.value_as_int().max(0) as u32,
    }
}

fn apply_settings_to_job_request(request: &mut DownloadRequest, settings: &Settings) {
    request.use_aria2c = settings.use_aria2c;
    request.aria2c_connections = settings.aria2c_connections;
    request.sponsorblock = settings.sponsorblock;
    request.subtitles = settings.subtitles;
    request.thumbnail = settings.thumbnail;
    request.embed_metadata = settings.embed_metadata;
    request.localized_metadata = settings.localized_metadata;
    request.sub_langs = settings.sub_langs.clone();
    request.format_override = if settings.format_override.is_empty() {
        None
    } else {
        Some(settings.format_override.clone())
    };
    request.extra_args = split_extra_args(&settings.extra_args);
    request.has_node = ytdlp::node_supported();
    request.existing_file_policy = settings.existing_file_policy;
    request.output_template = settings.filename_template.clone();
    request.split_chapters = settings.split_chapters;
    request.trim_start = settings.trim_start.clone();
    request.trim_end = settings.trim_end.clone();
    request.rate_limit_kib = settings.rate_limit_kib;
}

fn apply_ui_settings(ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>) {
    let settings = collect_settings(ui);
    settings.save();
    {
        let mut st = state.borrow_mut();
        let AppState {
            pending,
            paused,
            settings: st_settings,
            ..
        } = &mut *st;
        *st_settings = settings.clone();
        for job in pending.iter_mut() {
            apply_settings_to_job_request(&mut job.request, &settings);
        }
        for job in paused.iter_mut() {
            apply_settings_to_job_request(&mut job.request, &settings);
        }
    }
    pump_queue(ui, state);
}

fn wire_live_toggle(
    check: &gtk::CheckButton,
    ui: &Rc<Ui>,
    state: &Rc<RefCell<AppState>>,
) {
    let ui_c = ui.clone();
    let state_c = state.clone();
    check.connect_toggled(move |_| apply_ui_settings(&ui_c, &state_c));
}

fn wire_live_entry(entry: &gtk::Entry, ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>) {
    let ui_c = ui.clone();
    let state_c = state.clone();
    entry.connect_changed(move |_| apply_ui_settings(&ui_c, &state_c));
}

fn wire_live_spin(spin: &gtk::SpinButton, ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>) {
    let ui_c = ui.clone();
    let state_c = state.clone();
    spin.connect_value_changed(move |_| apply_ui_settings(&ui_c, &state_c));
}

fn compose_status(job: &JobUi) -> String {
    if job.channel.trim().is_empty() {
        job.status_text.clone()
    } else {
        format!("{} · {}", job.channel.trim(), job.status_text)
    }
}

fn python_module_error_hint(module: &str) -> String {
    let origin = ytdlp::yt_dlp_origin();
    if origin.is_pipx() {
        let dist = requirements::module_dist_name(module).unwrap_or(module);
        return format!(
            "Falta el módulo Python {module} en el entorno pipx de yt-dlp. Ejecuta: pipx inject yt-dlp {dist}, o pulsa Instalar requisitos."
        );
    }
    let package = PackageManager::detect()
        .and_then(|manager| manager.package_for(module))
        .or_else(|| requirements::module_system_package(module));
    match package {
        Some(package) => format!(
            "Falta el módulo Python {module} en el intérprete de yt-dlp. Instala el paquete {package} con el gestor de paquetes del sistema, o pulsa Instalar requisitos."
        ),
        None => format!(
            "Falta el módulo Python {module} en el intérprete de yt-dlp. Instálalo en ese entorno con pip o con el gestor de paquetes del sistema."
        ),
    }
}

fn summarize_error(error: &str) -> String {
    let lower = error.to_lowercase();
    if lower.contains("account cookies are no longer valid") {
        return "Las cookies de YouTube ya no son válidas o fueron rotadas. Exporta cookies nuevas o usa las del navegador.".to_string();
    }
    if lower.contains("cookies file must be netscape") {
        return "El archivo de cookies no tiene un formato válido. Usa un cookies.txt en formato Netscape o un JSON exportado por una extensión.".to_string();
    }
    if lower.contains("module mutagen was not found")
        || (lower.contains("mutagen") && lower.contains("not found"))
    {
        return python_module_error_hint("mutagen");
    }
    if lower.contains("secretstorage")
        && (lower.contains("not installed") || lower.contains("not available"))
    {
        return python_module_error_hint("secretstorage");
    }
    if lower.contains("ffprobe and ffmpeg not found")
        || lower.contains("ffprobe not found")
        || (lower.contains("ffmpeg") && lower.contains("not found"))
    {
        return "Faltan ffmpeg/ffprobe. Instálalos con el gestor de paquetes del sistema o pulsa Instalar requisitos.".to_string();
    }
    if lower.contains("no such option")
        && (lower.contains("--progress-delta")
            || lower.contains("--js-runtimes")
            || lower.contains("--remote-components"))
    {
        return "La versión de yt-dlp es demasiado antigua para algunas opciones de la app. Actualiza yt-dlp a una versión reciente.".to_string();
    }
    let line = error
        .lines()
        .rev()
        .find(|line| line.contains("ERROR:"))
        .or_else(|| error.lines().next())
        .unwrap_or("Fallo desconocido");
    let cleaned = line
        .split_once("ERROR:")
        .map(|(_, rest)| rest.trim())
        .unwrap_or_else(|| line.trim());
    let mut short: String = cleaned.chars().take(220).collect();
    if cleaned.chars().count() > 220 {
        short.push('…');
    }
    short
}

fn set_job_status(job: &mut JobUi, status: &str) {
    job.status_text = status.to_string();
    job.status_label.set_text(&compose_status(job));
}

fn friendly_status(line: &str, is_audio: bool) -> String {
    let trimmed = line.trim();
    if trimmed.starts_with("[Merger]") {
        return "Uniendo video y audio...".to_string();
    }
    if trimmed.starts_with("[ExtractAudio]") {
        return "Extrayendo audio...".to_string();
    }
    if trimmed.starts_with("[EmbedSubtitle]") {
        return "Incrustando subtítulos...".to_string();
    }
    if trimmed.starts_with("[EmbedThumbnail]") {
        return "Incrustando miniatura...".to_string();
    }
    if trimmed.starts_with("[Metadata]") {
        return "Añadiendo metadatos...".to_string();
    }
    if trimmed.starts_with("[Fixup") {
        return "Finalizando archivo...".to_string();
    }
    if trimmed.starts_with("ERROR") {
        return "yt-dlp reportó un error...".to_string();
    }
    if trimmed.starts_with("[download]") && trimmed.contains("has already been downloaded") {
        return "El archivo ya existe; comprobando si es válido…".to_string();
    }
    if trimmed.starts_with("[download] Destination:") {
        let rest = trimmed
            .split("Destination:")
            .nth(1)
            .unwrap_or("")
            .trim();
        let name = rest.rsplit('/').next().unwrap_or(rest);
        if let Some(idx) = name.rfind(".f") {
            let after = &name[idx + 2..];
            let code = after.split('.').next().unwrap_or("");
            let ext = name.rsplit('.').next().unwrap_or("");
            if !code.is_empty() && code.chars().all(|c| c.is_ascii_digit()) && !ext.is_empty() {
                let kind = match ext.to_lowercase().as_str() {
                    "m4a" | "mp3" | "opus" | "flac" | "ogg" => "audio",
                    _ => "video",
                };
                return format!("Descargando {} (f{}, {})", kind, code, ext.to_uppercase());
            }
        }
        return if is_audio {
            "Descargando audio...".to_string()
        } else {
            "Descargando video...".to_string()
        };
    }
    if trimmed.chars().count() > 90 {
        let short: String = trimmed.chars().take(90).collect();
        format!("{short}…")
    } else {
        trimmed.to_string()
    }
}

fn read_last_line(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines()
        .rev()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .map(|line| line.to_string())
}

fn read_meta_file(path: &std::path::Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = text
        .lines()
        .rev()
        .find(|line| line.starts_with("DEOIINMETA|||"))?;
    let rest = line.strip_prefix("DEOIINMETA|||")?;
    let mut parts = rest.splitn(3, "|||");
    let title = parts.next().unwrap_or("").trim().to_string();
    let channel = parts.next().unwrap_or("").trim().to_string();
    let uploader = parts.next().unwrap_or("").trim().to_string();
    let real_channel = if !channel.is_empty() && channel != "NA" {
        channel
    } else if !uploader.is_empty() && uploader != "NA" {
        uploader
    } else {
        String::new()
    };
    if title.is_empty() || title == "NA" {
        None
    } else {
        Some((title, real_channel))
    }
}

fn emit_cancelled(sender: &Sender<Event>, job: &PendingJob, title: String, filepath: String) {
    let _ = sender.send(Event::Finished {
        id: job.id,
        url: job.url.clone(),
        title,
        filepath,
        destination: job.destination.clone(),
        mode: job.mode.clone(),
        success: false,
        cancelled: true,
        skipped_existing: false,
        error: String::new(),
    });
}

fn register_child(job: &PendingJob, pid: i32) {
    if let Ok(mut guard) = job.pgid.lock() {
        *guard = Some(pid);
    }
    // The pause/cancel click may have happened between spawning and storing
    // the process group id; in that case stop the new child right away.
    if current_stop(job).is_some() {
        terminate_process_group(pid);
    }
}

fn clear_child(job: &PendingJob) {
    if let Ok(mut guard) = job.pgid.lock() {
        *guard = None;
    }
}

fn localized_info_path(request: &DownloadRequest) -> PathBuf {
    request.title_file.with_extension("info.json")
}

fn title_from_existing_path(path: &std::path::Path, video_id: Option<&str>) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    if let Some(id) = video_id {
        if let Some(title) = stem.strip_suffix(&format!(" [{id}]")) {
            if !title.trim().is_empty() {
                return Some(title.to_string());
            }
        }
    }
    (!stem.trim().is_empty()).then_some(stem)
}

fn find_youtube_existing_file(
    destination: &str,
    video_id: &str,
    preset: Preset,
) -> Option<PathBuf> {
    let entries: Vec<PathBuf> = std::fs::read_dir(destination)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    for ext in preset.expected_extensions() {
        let suffix = format!(" [{video_id}].{ext}").to_ascii_lowercase();
        for path in &entries {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
            if name.to_ascii_lowercase().ends_with(&suffix)
                && ytdlp::media_file_is_valid(path)
            {
                return Some(path.clone());
            }
        }
    }
    None
}

fn find_existing_download(job: &PendingJob) -> Option<(String, String)> {
    if job.request.existing_file_policy != ExistingFilePolicy::Skip {
        return None;
    }
    let video_id = ytdlp::youtube_video_id(&job.url);
    if let Ok(history) = History::open_default() {
        if let Ok(entries) = history.completed_files(&job.url, &job.destination, &job.mode) {
            for (title, filepath) in entries {
                let path = std::path::Path::new(filepath.trim());
                if path.is_file()
                    && path.starts_with(&job.destination)
                    && ytdlp::media_file_is_valid(path)
                {
                    let resolved_title = if title.trim().is_empty() {
                        title_from_existing_path(path, video_id.as_deref())
                            .unwrap_or_else(|| job.url.clone())
                    } else {
                        title
                    };
                    return Some((resolved_title, filepath));
                }
            }
        }
    }
    if let Some(id) = video_id {
        if let Some(path) = find_youtube_existing_file(&job.destination, &id, job.request.preset) {
            let title = title_from_existing_path(&path, Some(&id))
                .unwrap_or_else(|| job.url.clone());
            return Some((title, path.to_string_lossy().to_string()));
        }
    }
    None
}

fn cleanup_zero_byte_temp(path: &std::path::Path) {
    if !path.is_file() {
        return;
    }
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return;
    };
    let temp = path.with_file_name(format!("{stem}.temp.{ext}"));
    if let Ok(metadata) = std::fs::metadata(&temp) {
        if metadata.is_file() && metadata.len() == 0 {
            let _ = std::fs::remove_file(temp);
        }
    }
}

fn run_ytdlp_capture(job: &PendingJob, args: &[String]) -> Result<String, String> {
    let mut cmd = Command::new(ytdlp::resolve_yt_dlp());
    cmd.args(args);
    if let Some(path_env) = expanded_aria2c_path_env() {
        cmd.env("PATH", path_env);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let child = cmd
        .spawn()
        .map_err(|err| format!("No se pudo ejecutar yt-dlp: {err}"))?;
    register_child(job, child.id() as i32);
    let output = child.wait_with_output();
    clear_child(job);
    let output = output.map_err(|err| format!("Error esperando a yt-dlp: {err}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = err.lines().rev().take(6).collect();
        return Err(tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
    String::from_utf8(output.stdout).map_err(|err| err.to_string())
}

fn spawn_download(mut job: PendingJob, sender: Sender<Event>) {
    std::thread::spawn(move || {
        let _ = std::fs::remove_file(&job.request.title_file);
        let _ = std::fs::remove_file(&job.request.path_file);
        let _ = std::fs::remove_file(&job.request.meta_file);

        if let Some(reason) = current_stop(&job) {
            clear_child(&job);
            match reason {
                StopReason::Pause => {
                    let _ = sender.send(Event::Paused { job });
                }
                StopReason::Cancel => {
                    emit_cancelled(&sender, &job, job.url.clone(), String::new());
                }
            }
            return;
        }

        if let Some((title, filepath)) = find_existing_download(&job) {
            let path = PathBuf::from(&filepath);
            let thumb_path = job_thumb_jpg(job.id);
            if !thumb_path.is_file() {
                let _ = generate_thumbnail(&path, &thumb_path);
            }
            let _ = sender.send(Event::Status {
                id: job.id,
                text: "El archivo ya existe y es válido; descarga omitida".to_string(),
            });
            if thumb_path.is_file() {
                let _ = sender.send(Event::Thumbnail {
                    id: job.id,
                    path: thumb_path,
                });
            }
            let _ = sender.send(Event::Finished {
                id: job.id,
                url: job.url.clone(),
                title,
                filepath,
                destination: job.destination,
                mode: job.mode,
                success: true,
                cancelled: false,
                skipped_existing: true,
                error: String::new(),
            });
            return;
        }

        let info_path = localized_info_path(&job.request);
        let _ = std::fs::remove_file(&info_path);
        let mut localized_info: Option<PathBuf> = None;
        if job.request.localized_metadata {
            let is_playlist_link =
                job.request.playlist && job.url.to_ascii_lowercase().contains("list=");
            if !is_playlist_link {
                if let Some(video_id) = ytdlp::youtube_video_id(&job.url) {
                    let _ = sender.send(Event::Status {
                        id: job.id,
                        text: "Buscando título y miniatura en español…".to_string(),
                    });
                    let search_args = job.request.build_localization_search_args(&video_id);
                    let search_json = run_ytdlp_capture(&job, &search_args).ok();
                    if current_stop(&job).is_none() {
                        if let Some(search_json) = search_json {
                            if let Some(localized) =
                                ytdlp::parse_localized_search(&search_json, &video_id)
                            {
                                let info_args = job.request.build_info_json_args(&job.url);
                                let info_json = run_ytdlp_capture(&job, &info_args).ok();
                                if current_stop(&job).is_none() {
                                    if let Some(info_json) = info_json {
                                        if let Some(patched) =
                                            ytdlp::apply_localized_metadata(&info_json, &localized)
                                        {
                                            if std::fs::write(&info_path, patched).is_ok() {
                                                localized_info = Some(info_path.clone());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Some(reason) = current_stop(&job) {
            clear_child(&job);
            let _ = std::fs::remove_file(&info_path);
            match reason {
                StopReason::Pause => {
                    let _ = sender.send(Event::Paused { job });
                }
                StopReason::Cancel => {
                    emit_cancelled(&sender, &job, job.url.clone(), String::new());
                }
            }
            return;
        }

        let thumb_path = job_thumb_jpg(job.id);
        let mut thumb_sent = false;
        if thumb_path.is_file() {
            thumb_sent = true;
            let _ = sender.send(Event::Thumbnail {
                id: job.id,
                path: thumb_path.clone(),
            });
        } else {
            let _ = sender.send(Event::Status {
                id: job.id,
                text: "Obteniendo miniatura…".to_string(),
            });
            let thumb_args = match &localized_info {
                Some(path) => job.request.build_thumbnail_args_with_info(path),
                None => job.request.build_thumbnail_args(),
            };
            let mut thumb_cmd = Command::new(ytdlp::resolve_yt_dlp());
            thumb_cmd.args(&thumb_args);
            if let Some(path_env) = expanded_aria2c_path_env() {
                thumb_cmd.env("PATH", path_env);
            }
            thumb_cmd
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                thumb_cmd.process_group(0);
            }
            if let Ok(mut child) = thumb_cmd.spawn() {
                register_child(&job, child.id() as i32);
                let status = child.wait();
                clear_child(&job);
                let interrupted = status.as_ref().map(|s| s.code().is_none()).unwrap_or(false);
                if interrupted {
                    let _ = std::fs::remove_file(&info_path);
                    match current_stop(&job) {
                        Some(StopReason::Pause) => {
                            let _ = sender.send(Event::Paused { job });
                        }
                        Some(StopReason::Cancel) => {
                            emit_cancelled(&sender, &job, job.url.clone(), String::new());
                        }
                        None => {
                            emit_cancelled(&sender, &job, job.url.clone(), String::new());
                        }
                    }
                    return;
                }
            }
        }

        if let Some(reason) = current_stop(&job) {
            clear_child(&job);
            let _ = std::fs::remove_file(&info_path);
            match reason {
                StopReason::Pause => {
                    let _ = sender.send(Event::Paused { job });
                }
                StopReason::Cancel => {
                    emit_cancelled(&sender, &job, job.url.clone(), String::new());
                }
            }
            return;
        }

        if thumb_path.is_file() && !thumb_sent {
            thumb_sent = true;
            let _ = sender.send(Event::Thumbnail {
                id: job.id,
                path: thumb_path.clone(),
            });
        }
        let _ = sender.send(Event::Status {
            id: job.id,
            text: "Iniciando descarga…".to_string(),
        });

        let original_policy = job.request.existing_file_policy;
        let mut attempt = 0u8;
        let mut skipped_existing = false;
        let (success, status, err_lines, title, filepath) = loop {
            if attempt > 0 {
                job.request.existing_file_policy = ExistingFilePolicy::Overwrite;
                let _ = sender.send(Event::Status {
                    id: job.id,
                    text: "El archivo existente está dañado; volviendo a descargar…".to_string(),
                });
            }
            let _ = std::fs::remove_file(&job.request.title_file);
            let _ = std::fs::remove_file(&job.request.path_file);
            let _ = std::fs::remove_file(&job.request.meta_file);

            let args = match &localized_info {
                Some(path) => job.request.build_args_with_info(path),
                None => job.request.build_args(),
            };
            let mut cmd = Command::new(ytdlp::resolve_yt_dlp());
            cmd.args(&args);
            if let Some(path_env) = expanded_aria2c_path_env() {
                cmd.env("PATH", path_env);
            }
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                cmd.process_group(0);
            }

            let mut child = match cmd.spawn() {
                Ok(child) => child,
                Err(err) => {
                    let _ = std::fs::remove_file(&info_path);
                    let _ = sender.send(Event::Finished {
                        id: job.id,
                        url: job.url.clone(),
                        title: job.url,
                        filepath: String::new(),
                        destination: job.destination,
                        mode: job.mode,
                        success: false,
                        cancelled: false,
                        skipped_existing: false,
                        error: format!("No se pudo ejecutar yt-dlp: {err}"),
                    });
                    return;
                }
            };

            register_child(&job, child.id() as i32);

            let stderr_thread = child.stderr.take().map(|stderr| {
                std::thread::spawn(move || {
                    use std::io::BufRead;
                    let reader = std::io::BufReader::new(stderr);
                    let mut lines: Vec<String> = Vec::new();
                    for line in reader.lines().map_while(Result::ok) {
                        let line = line.trim().to_string();
                        if !line.is_empty() {
                            if lines.len() >= 15 {
                                lines.remove(0);
                            }
                            lines.push(line);
                        }
                    }
                    lines
                })
            });

            let mut meta_sent = false;
            let mut existing_reported = false;
            let mut existing_path = String::new();
            if let Some(stdout) = child.stdout.take() {
                use std::io::BufRead;
                let reader = std::io::BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if !thumb_sent && thumb_path.is_file() {
                        thumb_sent = true;
                        let _ = sender.send(Event::Thumbnail {
                            id: job.id,
                            path: thumb_path.clone(),
                        });
                    }
                    if !meta_sent {
                        if let Some((title, channel)) = read_meta_file(&job.request.meta_file) {
                            meta_sent = true;
                            let _ = sender.send(Event::Meta {
                                id: job.id,
                                title,
                                channel,
                            });
                        }
                    }
                    if let Some(update) =
                        parse_progress(&line).or_else(|| parse_aria2c_progress(&line))
                    {
                        let _ = sender.send(Event::Progress {
                            id: job.id,
                            update,
                        });
                        continue;
                    }
                    let trimmed = line.trim();
                    if trimmed.is_empty()
                        || trimmed.starts_with("[youtube]")
                        || trimmed.starts_with("[info]")
                        || trimmed.starts_with("[generic]")
                        || trimmed.starts_with("[vimeo]")
                    {
                        continue;
                    }
                    if trimmed.starts_with("[download]")
                        && trimmed.contains("has already been downloaded")
                    {
                        existing_reported = true;
                        if let Some(path) = trimmed
                            .strip_prefix("[download]")
                            .map(str::trim)
                            .and_then(|rest| rest.strip_suffix(" has already been downloaded"))
                            .map(str::trim)
                        {
                            if !path.is_empty() {
                                existing_path = path.to_string();
                            }
                        }
                    }
                    if trimmed.starts_with("[download] Destination:")
                        || (trimmed.starts_with("[download]")
                            && trimmed.contains("has already been downloaded"))
                        || trimmed.starts_with("[Merger]")
                        || trimmed.starts_with("[ExtractAudio]")
                        || trimmed.starts_with("[Embed")
                        || trimmed.starts_with("[Metadata]")
                        || trimmed.starts_with("[Fixup")
                        || trimmed.starts_with("ERROR")
                    {
                        let _ = sender.send(Event::Status {
                            id: job.id,
                            text: friendly_status(trimmed, job.request.preset.is_audio()),
                        });
                    }
                }
            }

            let status = child.wait();
            clear_child(&job);
            let mut err_lines = stderr_thread
                .and_then(|handle| handle.join().ok())
                .unwrap_or_default();
            let mut success = status.as_ref().map(|s| s.success()).unwrap_or(false);

            if !success {
                let stop = current_stop(&job);
                if let Some(reason) = stop {
                    let _ = std::fs::remove_file(&job.request.title_file);
                    let _ = std::fs::remove_file(&job.request.path_file);
                    let _ = std::fs::remove_file(&job.request.meta_file);
                    let _ = std::fs::remove_file(&info_path);
                    match reason {
                        StopReason::Pause => {
                            let _ = sender.send(Event::Paused { job });
                        }
                        StopReason::Cancel => {
                            emit_cancelled(&sender, &job, job.url.clone(), String::new());
                        }
                    }
                    return;
                }
            }

            let title = read_last_line(&job.request.title_file).unwrap_or_default();
            let mut filepath = read_last_line(&job.request.path_file).unwrap_or_default();
            if filepath.trim().is_empty() && existing_reported {
                filepath = existing_path.clone();
            }

            if attempt == 0 && original_policy == ExistingFilePolicy::Skip {
                let file = filepath.trim();
                let path = std::path::Path::new(file);
                let file_exists = !file.is_empty() && path.exists();
                let needs_validation = existing_reported || (success && file_exists);
                let valid = file_exists && ytdlp::media_file_is_valid(path);
                if needs_validation && file_exists && !valid {
                    cleanup_zero_byte_temp(path);
                    attempt = 1;
                    continue;
                }
                if existing_reported && valid {
                    skipped_existing = true;
                    if !success {
                        success = true;
                        err_lines.clear();
                    }
                }
            }

            break (success, status, err_lines, title, filepath);
        };

        if skipped_existing {
            cleanup_zero_byte_temp(std::path::Path::new(filepath.trim()));
        }
        let _ = std::fs::remove_file(&job.request.title_file);
        let _ = std::fs::remove_file(&job.request.path_file);
        let _ = std::fs::remove_file(&job.request.meta_file);
        let _ = std::fs::remove_file(&info_path);
        if !thumb_path.is_file()
            && !filepath.trim().is_empty()
            && !generate_thumbnail(std::path::Path::new(filepath.trim()), &thumb_path)
        {
            eprintln!("No se pudo generar la miniatura de {}", job.url);
        }
        if thumb_path.is_file() && !thumb_sent {
            let _ = sender.send(Event::Thumbnail {
                id: job.id,
                path: thumb_path.clone(),
            });
        }

        let error = if success {
            String::new()
        } else {
            let code = match status.as_ref() {
                Ok(s) => match s.code() {
                    Some(c) => format!("yt-dlp terminó con código {c}"),
                    None => "yt-dlp fue interrumpido".to_string(),
                },
                Err(e) => format!("Error esperando a yt-dlp: {e}"),
            };
            if err_lines.is_empty() {
                code
            } else {
                format!("{code}\n{}", err_lines.join("\n"))
            }
        };
        let title = if title.is_empty() {
            job.url.clone()
        } else {
            title
        };

        let _ = sender.send(Event::Finished {
            id: job.id,
            url: job.url,
            title,
            filepath,
            destination: job.destination,
            mode: job.mode,
            success,
            cancelled: false,
            skipped_existing: success && skipped_existing,
            error,
        });
    });
}

struct DownloadRowWidgets {
    row: gtk::ListBoxRow,
    thumb_box: gtk::Box,
    title_label: gtk::Label,
    status_label: gtk::Label,
    detail_label: gtk::Label,
    progress: gtk::ProgressBar,
    pause_btn: gtk::Button,
    cancel_btn: gtk::Button,
    details_btn: gtk::Button,
}

fn icon_button(icon_name: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::new();
    let image = gtk::Image::from_icon_name(icon_name);
    image.set_pixel_size(16);
    button.set_child(Some(&image));
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("icon-button");
    button.set_valign(gtk::Align::Center);
    button
}

fn set_button_icon(button: &gtk::Button, icon_name: &str) {
    if let Some(child) = button.child() {
        if let Ok(image) = child.downcast::<gtk::Image>() {
            image.set_icon_name(Some(icon_name));
        }
    }
}

fn update_pause_button(job: &JobUi) {
    match job.phase {
        JobPhase::Paused => {
            set_button_icon(&job.pause_btn, "media-playback-start-symbolic");
            job.pause_btn.set_tooltip_text(Some("Reanudar"));
            job.pause_btn.set_sensitive(true);
        }
        JobPhase::Queued | JobPhase::Running => {
            set_button_icon(&job.pause_btn, "media-playback-pause-symbolic");
            job.pause_btn.set_tooltip_text(Some("Pausar"));
            job.pause_btn.set_sensitive(true);
        }
        JobPhase::Done => {
            set_button_icon(&job.pause_btn, "media-playback-pause-symbolic");
            job.pause_btn.set_tooltip_text(None);
            job.pause_btn.set_sensitive(false);
        }
    }
}

fn update_cancel_button(job: &JobUi) {
    match job.phase {
        JobPhase::Done => {
            set_button_icon(&job.cancel_btn, "window-close-symbolic");
            job.cancel_btn.set_tooltip_text(Some("Quitar de la lista"));
        }
        _ => {
            set_button_icon(&job.cancel_btn, "process-stop-symbolic");
            job.cancel_btn.set_tooltip_text(Some("Cancelar"));
        }
    }
}

fn build_download_row(url: &str) -> DownloadRowWidgets {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.add_css_class("download-card");
    row.set_margin_bottom(12);

    let outer = gtk::Box::new(gtk::Orientation::Vertical, 6);
    outer.set_margin_top(16);
    outer.set_margin_bottom(16);
    outer.set_margin_start(18);
    outer.set_margin_end(18);

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let thumb_box = make_thumb_box(None, "video-x-generic-symbolic");
    let text_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text_box.set_hexpand(true);

    let title_label = gtk::Label::new(Some(url));
    title_label.set_xalign(0.0);
    title_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title_label.add_css_class("download-title");

    let status_label = gtk::Label::new(Some("En cola"));
    status_label.set_xalign(0.0);
    status_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    status_label.add_css_class("download-subtitle");

    text_box.append(&title_label);
    text_box.append(&status_label);

    let details_btn = icon_button("dialog-warning-symbolic", "Ver detalles del error");
    details_btn.set_visible(false);
    let pause_btn = icon_button("media-playback-pause-symbolic", "Pausar");
    let cancel_btn = icon_button("process-stop-symbolic", "Cancelar");
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    buttons.set_valign(gtk::Align::Center);
    buttons.append(&details_btn);
    buttons.append(&pause_btn);
    buttons.append(&cancel_btn);

    top.append(&thumb_box);
    top.append(&text_box);
    top.append(&buttons);

    let progress = gtk::ProgressBar::new();
    progress.set_show_text(false);
    progress.set_margin_top(10);

    let detail_label = gtk::Label::new(Some("Esperando turno…"));
    detail_label.set_xalign(0.0);
    detail_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    detail_label.add_css_class("detail-label");

    outer.append(&top);
    outer.append(&progress);
    outer.append(&detail_label);
    row.set_child(Some(&outer));

    DownloadRowWidgets {
        row,
        thumb_box,
        title_label,
        status_label,
        detail_label,
        progress,
        pause_btn,
        cancel_btn,
        details_btn,
    }
}

fn wire_job_buttons(
    ui: &Rc<Ui>,
    state: &Rc<RefCell<AppState>>,
    id: u64,
    pause_btn: gtk::Button,
    cancel_btn: gtk::Button,
) {
    {
        let ui_c = ui.clone();
        let state_c = state.clone();
        pause_btn.connect_clicked(move |_| {
            let mut st = state_c.borrow_mut();
            let phase = match st.jobs.get(&id) {
                Some(job) => job.phase,
                None => return,
            };
            match phase {
                JobPhase::Paused => {
                    let Some(pos) = st.paused.iter().position(|job| job.id == id) else {
                        return;
                    };
                    let job = st.paused.remove(pos);
                    if let Ok(mut guard) = job.stop.lock() {
                        *guard = None;
                    }
                    if let Some(job_ui) = st.jobs.get_mut(&id) {
                        job_ui.phase = JobPhase::Queued;
                        set_job_status(job_ui, "En cola");
                        job_ui.detail_label.set_text("Reanudando…");
                        update_pause_button(job_ui);
                        update_cancel_button(job_ui);
                    }
                    st.pending.push_front(job);
                    save_queue(&st);
                    drop(st);
                    pump_queue(&ui_c, &state_c);
                }
                JobPhase::Queued => {
                    let Some(pos) = st.pending.iter().position(|job| job.id == id) else {
                        return;
                    };
                    let Some(job) = st.pending.remove(pos) else {
                        return;
                    };
                    if let Some(job_ui) = st.jobs.get_mut(&id) {
                        job_ui.phase = JobPhase::Paused;
                        set_job_status(job_ui, "En pausa");
                        job_ui.detail_label.set_text("Descarga pausada");
                        update_pause_button(job_ui);
                        update_cancel_button(job_ui);
                    }
                    st.paused.push(job);
                    save_queue(&st);
                }
                JobPhase::Running => {
                    let pid = st.jobs.get(&id).and_then(|job_ui| {
                        job_ui.pgid.lock().ok().and_then(|guard| *guard)
                    });
                    if let Some(job) = st.running_jobs.get(&id) {
                        if let Ok(mut guard) = job.stop.lock() {
                            *guard = Some(StopReason::Pause);
                        }
                    }
                    if let Some(job_ui) = st.jobs.get_mut(&id) {
                        set_job_status(job_ui, "Pausando...");
                        job_ui.detail_label.set_text("Deteniendo la descarga…");
                        job_ui.pause_btn.set_sensitive(false);
                    }
                    if let Some(pid) = pid {
                        terminate_process_group(pid);
                    }
                }
                JobPhase::Done => {}
            }
        });
    }
    {
        let ui_c = ui.clone();
        let state_c = state.clone();
        cancel_btn.connect_clicked(move |_| {
            let mut st = state_c.borrow_mut();
            let phase = match st.jobs.get(&id) {
                Some(job) => job.phase,
                None => return,
            };
            match phase {
                JobPhase::Done => {
                    remove_job_from_ui(&ui_c, &mut st, id);
                    save_queue(&st);
                    drop(st);
                    ui_c.update_downloads_placeholder(&state_c);
                }
                JobPhase::Queued => {
                    let Some(pos) = st.pending.iter().position(|job| job.id == id) else {
                        return;
                    };
                    let _ = st.pending.remove(pos);
                    remove_job_from_ui(&ui_c, &mut st, id);
                    save_queue(&st);
                    drop(st);
                    ui_c.update_downloads_placeholder(&state_c);
                }
                JobPhase::Paused => {
                    let Some(pos) = st.paused.iter().position(|job| job.id == id) else {
                        return;
                    };
                    st.paused.remove(pos);
                    remove_job_from_ui(&ui_c, &mut st, id);
                    save_queue(&st);
                    drop(st);
                    ui_c.update_downloads_placeholder(&state_c);
                }
                JobPhase::Running => {
                    let pid = st.jobs.get(&id).and_then(|job_ui| {
                        job_ui.pgid.lock().ok().and_then(|guard| *guard)
                    });
                    if let Some(job) = st.running_jobs.get(&id) {
                        if let Ok(mut guard) = job.stop.lock() {
                            *guard = Some(StopReason::Cancel);
                        }
                    }
                    if let Some(job_ui) = st.jobs.get_mut(&id) {
                        set_job_status(job_ui, "Cancelando...");
                        job_ui.detail_label.set_text("Deteniendo la descarga…");
                        job_ui.cancel_btn.set_sensitive(false);
                        job_ui.pause_btn.set_sensitive(false);
                    }
                    if let Some(pid) = pid {
                        terminate_process_group(pid);
                    }
                }
            }
        });
    }
}

fn new_pending_job(
    state: &Rc<RefCell<AppState>>,
    url: String,
    request_template: &DownloadRequest,
    preset: Preset,
    destination: String,
) -> PendingJob {
    let mut st = state.borrow_mut();
    st.next_id += 1;
    let id = st.next_id;
    let tmp = std::env::temp_dir();
    let title_file = tmp.join(format!("deoiindlp-{id}-title.txt"));
    let path_file = tmp.join(format!("deoiindlp-{id}-path.txt"));
    let meta_file = tmp.join(format!("deoiindlp-{id}-meta.txt"));
    let thumb_file = job_thumb_base(id);
    let _ = std::fs::remove_file(&title_file);
    let _ = std::fs::remove_file(&path_file);
    let _ = std::fs::remove_file(&meta_file);
    let _ = std::fs::remove_file(job_thumb_jpg(id));
    let mut request = request_template.clone();
    request.urls = vec![url.clone()];
    request.destination = PathBuf::from(&destination);
    request.title_file = title_file;
    request.path_file = path_file;
    request.meta_file = meta_file;
    request.thumb_file = thumb_file;
    PendingJob {
        id,
        url,
        request,
        pgid: Arc::new(Mutex::new(None)),
        stop: Arc::new(Mutex::new(None)),
        mode: preset.label().to_string(),
        destination,
        group_id: 0,
        group_title: String::new(),
    }
}

fn format_group_count(count: usize) -> String {
    if count == 1 {
        "1 elemento".to_string()
    } else {
        format!("{count} elementos")
    }
}

struct PlaylistHeaderWidgets {
    row: gtk::ListBoxRow,
    toggle_btn: gtk::Button,
    summary_label: gtk::Label,
}

fn build_playlist_header_row(title: &str) -> PlaylistHeaderWidgets {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.add_css_class("playlist-header");
    row.set_margin_bottom(8);

    let inner = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    inner.set_margin_top(10);
    inner.set_margin_bottom(10);
    inner.set_margin_start(14);
    inner.set_margin_end(14);

    let toggle_btn = icon_button("pan-down-symbolic", "Contraer lista");
    let title_label = gtk::Label::new(Some(title));
    title_label.set_xalign(0.0);
    title_label.set_hexpand(true);
    title_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title_label.add_css_class("playlist-title");
    let summary_label = gtk::Label::new(Some("Lista de reproducción"));
    summary_label.add_css_class("detail-label");

    inner.append(&toggle_btn);
    inner.append(&title_label);
    inner.append(&summary_label);
    row.set_child(Some(&inner));

    PlaylistHeaderWidgets {
        row,
        toggle_btn,
        summary_label,
    }
}

fn wire_group_toggle(
    state: &Rc<RefCell<AppState>>,
    group_id: u64,
    toggle_btn: &gtk::Button,
) {
    let state_c = state.clone();
    toggle_btn.connect_clicked(move |_| {
        let mut st = state_c.borrow_mut();
        let Some(group) = st.groups.get_mut(&group_id) else {
            return;
        };
        let collapsed = !group.collapsed;
        group.collapsed = collapsed;
        set_button_icon(
            &group.toggle_btn,
            if collapsed {
                "pan-end-symbolic"
            } else {
                "pan-down-symbolic"
            },
        );
        group.toggle_btn.set_tooltip_text(Some(if collapsed {
            "Expandir lista"
        } else {
            "Contraer lista"
        }));
        let children = group.child_ids.clone();
        for child_id in children {
            if let Some(job_ui) = st.jobs.get(&child_id) {
                job_ui.row.set_visible(!collapsed);
            }
        }
    });
}

fn update_group_summary(group: &mut PlaylistGroup) {
    group
        .summary_label
        .set_text(&format_group_count(group.child_ids.len()));
}

fn remove_job_from_ui(ui: &Rc<Ui>, st: &mut AppState, id: u64) {
    let Some(job_ui) = st.jobs.remove(&id) else {
        return;
    };
    ui.dl_list.remove(&job_ui.row);
    let group_id = job_ui.group_id;
    if group_id == 0 {
        return;
    }
    let mut remove_group = false;
    if let Some(group) = st.groups.get_mut(&group_id) {
        group.child_ids.retain(|child_id| *child_id != id);
        if group.child_ids.is_empty() {
            remove_group = true;
        } else {
            update_group_summary(group);
        }
    }
    if remove_group {
        if let Some(group) = st.groups.remove(&group_id) {
            ui.dl_list.remove(&group.row);
        }
    }
}

fn register_job(
    ui: &Rc<Ui>,
    state: &Rc<RefCell<AppState>>,
    job: PendingJob,
    paused: bool,
    title: String,
    channel: String,
) {
    let id = job.id;
    let url = job.url.clone();
    let group_id = job.group_id;
    let group_title = job.group_title.clone();
    let widgets = build_download_row(&url);
    if group_id != 0 {
        widgets.row.set_margin_start(20);
    }
    if !title.trim().is_empty() {
        widgets.title_label.set_text(&title);
    }
    let thumb_path = job_thumb_jpg(id);
    if thumb_path.is_file() {
        fill_thumb_box(
            &widgets.thumb_box,
            Some(&thumb_path),
            "video-x-generic-symbolic",
        );
    }
    let scheduled_future = if paused {
        None
    } else {
        job.request
            .scheduled_at
            .filter(|timestamp| !schedule::is_due(Some(*timestamp), schedule::local_now()))
    };
    let status = if paused {
        "En pausa"
    } else if scheduled_future.is_some() {
        "Programada"
    } else {
        "En cola"
    };
    let detail = if paused {
        "Descarga pausada".to_string()
    } else if let Some(timestamp) = scheduled_future {
        format!("Programada para {}", schedule::format_local_datetime(timestamp))
    } else {
        "Esperando turno…".to_string()
    };
    widgets.detail_label.set_text(&detail);
    let status_line = if channel.trim().is_empty() {
        status.to_string()
    } else {
        format!("{} · {}", channel.trim(), status)
    };
    widgets.status_label.set_text(&status_line);
    let phase = if paused {
        JobPhase::Paused
    } else {
        JobPhase::Queued
    };
    let pause_btn = widgets.pause_btn.clone();
    let cancel_btn = widgets.cancel_btn.clone();
    let error_detail = Rc::new(RefCell::new(String::new()));
    {
        let window = ui.window.clone();
        let title_label = widgets.title_label.clone();
        let error_detail = error_detail.clone();
        widgets.details_btn.connect_clicked(move |_| {
            let detail = error_detail.borrow().clone();
            if detail.trim().is_empty() {
                return;
            }
            show_error_details(&window, &title_label.text(), &detail);
        });
    }
    let mut toggle_to_wire: Option<(u64, gtk::Button)> = None;
    {
        let mut st = state.borrow_mut();
        if id > st.next_id {
            st.next_id = id;
        }
        if group_id > st.next_group_id {
            st.next_group_id = group_id;
        }
        if group_id != 0 && !st.groups.contains_key(&group_id) {
            let header = build_playlist_header_row(&group_title);
            ui.dl_list.append(&header.row);
            let toggle_btn = header.toggle_btn.clone();
            st.groups.insert(
                group_id,
                PlaylistGroup {
                    row: header.row,
                    toggle_btn: header.toggle_btn,
                    summary_label: header.summary_label,
                    child_ids: Vec::new(),
                    collapsed: false,
                },
            );
            toggle_to_wire = Some((group_id, toggle_btn));
        }
        let job_ui = JobUi {
            row: widgets.row,
            thumb_box: widgets.thumb_box,
            title_label: widgets.title_label,
            status_label: widgets.status_label,
            detail_label: widgets.detail_label,
            progress: widgets.progress,
            pause_btn: pause_btn.clone(),
            cancel_btn: cancel_btn.clone(),
            details_btn: widgets.details_btn,
            error_detail,
            pgid: job.pgid.clone(),
            channel,
            status_text: status.to_string(),
            phase,
            group_id,
        };
        update_pause_button(&job_ui);
        update_cancel_button(&job_ui);
        ui.dl_list.append(&job_ui.row);
        st.jobs.insert(id, job_ui);
        if group_id != 0 {
            let collapsed = if let Some(group) = st.groups.get_mut(&group_id) {
                group.child_ids.push(id);
                update_group_summary(group);
                group.collapsed
            } else {
                false
            };
            if collapsed {
                if let Some(job_ui) = st.jobs.get(&id) {
                    job_ui.row.set_visible(false);
                }
            }
        }
        if paused {
            st.paused.push(job);
        } else {
            st.pending.push_back(job);
        }
        save_queue(&st);
    }
    if let Some((group_id, toggle_btn)) = toggle_to_wire {
        wire_group_toggle(state, group_id, &toggle_btn);
    }
    ui.update_downloads_placeholder(state);
    wire_job_buttons(ui, state, id, pause_btn, cancel_btn);
}

fn refresh_history(ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>) {
    while let Some(child) = ui.hist_list.first_child() {
        ui.hist_list.remove(&child);
    }
    let entries = {
        let st = state.borrow();
        st.history.list().unwrap_or_default()
    };
    if entries.is_empty() {
        ui.hist_stack.set_visible_child_name("empty");
        return;
    }
    ui.hist_stack.set_visible_child_name("list");
    let query = ui.hist_search.text().trim().to_lowercase();
    let filtered: Vec<HistoryEntry> = entries
        .into_iter()
        .filter(|entry| {
            query.is_empty()
                || entry.title.to_lowercase().contains(&query)
                || entry.url.to_lowercase().contains(&query)
        })
        .collect();
    if filtered.is_empty() {
        let label = gtk::Label::new(Some("No hay descargas que coincidan con la búsqueda."));
        label.set_margin_top(32);
        label.set_margin_bottom(32);
        label.add_css_class("muted");
        ui.hist_list.append(&label);
        return;
    }
    for entry in filtered {
        let thumb_path = history_thumb_path(entry.id);
        if !thumb_path.is_file() {
            let filepath = entry.filepath.trim();
            let source = if !filepath.is_empty() && std::path::Path::new(filepath).is_file() {
                Some(PathBuf::from(filepath))
            } else {
                None
            };
            if let Some(source) = source {
                let mut st = state.borrow_mut();
                if !st.thumbs_pending.contains(&entry.id) && !st.thumbs_failed.contains(&entry.id)
                {
                    st.thumbs_pending.insert(entry.id);
                    let sender = st.sender.clone();
                    drop(st);
                    spawn_thumbnail_generation(source, thumb_path, None, entry.id, sender);
                }
            }
        }
        ui.hist_list.append(&build_history_row(ui, state, &entry));
    }
}

fn open_path_in_file_manager(window: &gtk::ApplicationWindow, filepath: &str, destination: &str) {
    let existing = if !filepath.trim().is_empty() {
        let path = PathBuf::from(filepath.trim());
        if path.exists() {
            Some(path)
        } else {
            None
        }
    } else {
        None
    };
    let folder = existing
        .as_ref()
        .and_then(|path| path.parent().map(|p| p.to_path_buf()))
        .or_else(|| {
            let dest = destination.trim();
            if dest.is_empty() {
                None
            } else {
                Some(PathBuf::from(dest))
            }
        })
        .unwrap_or_else(|| PathBuf::from("."));

    if let Some(file_path) = existing {
        let file = gtk::gio::File::for_path(&file_path);
        let launcher = gtk::FileLauncher::new(Some(&file));
        let window_c = window.clone();
        let folder_c = folder.clone();
        launcher.open_containing_folder(
            Some(window),
            None::<&gtk::gio::Cancellable>,
            move |result| {
                if let Err(err) = result {
                    eprintln!("No se pudo abrir la carpeta con el lanzador: {err}");
                    spawn_xdg_open(&window_c, &folder_c);
                }
            },
        );
    } else {
        spawn_xdg_open(window, &folder);
    }
}

fn spawn_xdg_open(window: &gtk::ApplicationWindow, target: &std::path::Path) {
    match Command::new("xdg-open").arg(target).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(err) => show_error(
            window,
            "No se pudo abrir",
            &format!("{}: {err}", target.display()),
        ),
    }
}

fn play_file(window: &gtk::ApplicationWindow, filepath: &str) {
    let path = PathBuf::from(filepath.trim());
    if !path.is_file() {
        return;
    }
    let file = gtk::gio::File::for_path(&path);
    let launcher = gtk::FileLauncher::new(Some(&file));
    let window_c = window.clone();
    let path_c = path.clone();
    launcher.launch(
        Some(window),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Err(err) = result {
                eprintln!("No se pudo reproducir con el lanzador: {err}");
                spawn_xdg_open(&window_c, &path_c);
            }
        },
    );
}

fn build_history_row(
    ui: &Rc<Ui>,
    state: &Rc<RefCell<AppState>>,
    entry: &HistoryEntry,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.add_css_class("history-row");

    let outer = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    outer.set_margin_top(12);
    outer.set_margin_bottom(12);
    outer.set_margin_start(4);
    outer.set_margin_end(4);

    let lower_mode = entry.mode.to_lowercase();
    let thumb_icon = if lower_mode.contains("audio") || lower_mode.contains("mp3") {
        "audio-x-generic-symbolic"
    } else {
        "video-x-generic-symbolic"
    };
    let thumb = make_thumb_box(Some(&history_thumb_path(entry.id)), thumb_icon);
    outer.append(&thumb);

    let left = gtk::Box::new(gtk::Orientation::Vertical, 2);
    left.set_hexpand(true);

    let missing_file = !entry.filepath.trim().is_empty()
        && !std::path::Path::new(entry.filepath.trim()).exists();
    let title_text = if entry.title.trim().is_empty() {
        entry.url.as_str()
    } else {
        entry.title.as_str()
    };
    let title = gtk::Label::new(None);
    let title_markup = if missing_file {
        format!("<s><b>{}</b></s>", escape_markup(title_text))
    } else {
        format!("<b>{}</b>", escape_markup(title_text))
    };
    title.set_markup(&title_markup);
    title.set_xalign(0.0);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    if missing_file {
        title.set_tooltip_text(Some("El archivo ya no está en la carpeta"));
    }
    left.append(&title);

    let url_label = gtk::Label::new(Some(&entry.url));
    url_label.set_xalign(0.0);
    url_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    url_label.add_css_class("muted");
    left.append(&url_label);

    let location = if entry.filepath.trim().is_empty() {
        entry.destination.as_str()
    } else {
        entry.filepath.as_str()
    };
    let meta = if entry.mode.trim().is_empty() {
        format!("{} · {} · {}", entry.status, entry.created_at, location)
    } else {
        format!(
            "{} · {} · {} · {}",
            entry.status, entry.mode, entry.created_at, location
        )
    };
    let meta_label = gtk::Label::new(Some(&meta));
    meta_label.set_xalign(0.0);
    meta_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    meta_label.add_css_class("detail-label");
    left.append(&meta_label);

    if !entry.error.trim().is_empty() {
        let error_label = gtk::Label::new(Some(&summarize_error(&entry.error)));
        error_label.set_xalign(0.0);
        error_label.set_wrap(true);
        error_label.add_css_class("detail-label");
        left.append(&error_label);
    }

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    buttons.set_valign(gtk::Align::Center);

    let play_btn = if !entry.filepath.trim().is_empty()
        && std::path::Path::new(entry.filepath.trim()).is_file()
    {
        let btn = gtk::Button::with_label("Reproducir");
        btn.set_tooltip_text(Some("Reproducir el archivo con la aplicación predeterminada"));
        style_secondary(&btn);
        let window = ui.window.clone();
        let filepath = entry.filepath.clone();
        btn.connect_clicked(move |_| {
            play_file(&window, &filepath);
        });
        Some(btn)
    } else {
        None
    };

    let open_btn = gtk::Button::with_label("Abrir carpeta");
    open_btn.set_tooltip_text(Some("Abrir la carpeta donde se guardó"));
    style_secondary(&open_btn);
    {
        let window = ui.window.clone();
        let filepath = entry.filepath.clone();
        let destination = entry.destination.clone();
        open_btn.connect_clicked(move |_| {
            open_path_in_file_manager(&window, &filepath, &destination);
        });
    }

    let details_btn = if !entry.error.trim().is_empty() {
        let btn = gtk::Button::with_label("Ver detalles");
        btn.set_tooltip_text(Some("Ver la salida completa del error y copiarla"));
        style_secondary(&btn);
        let window = ui.window.clone();
        let title = if entry.title.trim().is_empty() {
            entry.url.clone()
        } else {
            entry.title.clone()
        };
        let error = entry.error.clone();
        btn.connect_clicked(move |_| {
            show_error_details(&window, &title, &error);
        });
        Some(btn)
    } else {
        None
    };

    let completed = entry.status.trim().eq_ignore_ascii_case("Completado");
    let retry_btn = if completed {
        None
    } else {
        let btn = gtk::Button::with_label("Reintentar");
        style_secondary(&btn);
        let ui_c = ui.clone();
        let url = entry.url.clone();
        btn.connect_clicked(move |_| {
            ui_c.set_url(&url);
            ui_c.show_page("download");
        });
        Some(btn)
    };

    let delete_btn = gtk::Button::with_label("Borrar");
    style_secondary(&delete_btn);
    {
        let ui_c = ui.clone();
        let state_c = state.clone();
        let id = entry.id;
        delete_btn.connect_clicked(move |_| {
            {
                let st = state_c.borrow();
                let _ = st.history.delete(id);
            }
            let _ = std::fs::remove_file(history_thumb_path(id));
            refresh_history(&ui_c, &state_c);
        });
    }

    if let Some(play_btn) = &play_btn {
        buttons.append(play_btn);
    }
    buttons.append(&open_btn);
    if let Some(details_btn) = &details_btn {
        buttons.append(details_btn);
    }
    if let Some(retry_btn) = &retry_btn {
        buttons.append(retry_btn);
    }
    buttons.append(&delete_btn);
    buttons.set_halign(gtk::Align::End);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.set_hexpand(true);
    content.append(&left);
    content.append(&buttons);
    outer.append(&content);
    row.set_child(Some(&outer));
    row
}

fn show_formats_window(ui: &Rc<Ui>, url: &str, report: &FormatReport) {
    let win = gtk::Window::builder()
        .title("Formatos disponibles")
        .transient_for(&ui.add_window)
        .default_width(940)
        .default_height(620)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.add_css_class("app-root");
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);

    let duration = report
        .duration
        .map(format_eta)
        .unwrap_or_else(|| "desconocida".to_string());
    let header_text = if report.uploader.is_empty() {
        format!("{}\nDuración: {} · {}", report.title, duration, url)
    } else {
        format!(
            "{}\nCanal: {} · Duración: {} · {}",
            report.title, report.uploader, duration, url
        )
    };
    let header = gtk::Label::new(Some(&header_text));
    header.set_xalign(0.0);
    header.set_wrap(true);
    root.append(&header);

    let hint = gtk::Label::new(Some(
        "Escribe el ID deseado (por ejemplo 137+140) en el campo «Formato específico» de la pestaña Descargar.",
    ));
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    hint.add_css_class("muted");
    root.append(&hint);

    let mut text = format!(
        "{:<10} {:<5} {:<13} {:<5} {:<13} {:<13} {:<11} {}\n",
        "ID", "EXT", "RESOLUCIÓN", "FPS", "VIDEO", "AUDIO", "TAMAÑO", "NOTA"
    );
    for e in &report.entries {
        text.push_str(&format!(
            "{:<10} {:<5} {:<13} {:<5} {:<13} {:<13} {:<11} {}\n",
            e.format_id,
            e.ext,
            e.resolution,
            if e.fps.is_empty() { "-" } else { &e.fps },
            e.vcodec,
            e.acodec,
            if e.filesize.is_empty() {
                "-"
            } else {
                &e.filesize
            },
            e.note
        ));
    }

    let tv = gtk::TextView::new();
    tv.set_editable(false);
    tv.set_monospace(true);
    tv.set_wrap_mode(gtk::WrapMode::None);
    tv.buffer().set_text(&text);
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    scroll.set_child(Some(&tv));
    root.append(&scroll);

    let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let close_btn = gtk::Button::with_label("Cerrar");
    style_secondary(&close_btn);
    {
        let win_c = win.clone();
        close_btn.connect_clicked(move |_| win_c.close());
    }
    bottom.append(&spacer);
    bottom.append(&close_btn);
    root.append(&bottom);

    win.set_child(Some(&root));
    win.present();
}

fn update_progress(
    progress: &gtk::ProgressBar,
    detail_label: &gtk::Label,
    update: &ProgressUpdate,
) -> Option<String> {
    if update.status == "finished" {
        progress.set_fraction(1.0);
        detail_label.set_text("Preparando el archivo final…");
        return Some("Procesando...".to_string());
    }
    let mut parts: Vec<String> = Vec::new();
    let mut percent: Option<f64> = None;
    let fraction = match (update.downloaded, update.total) {
        (Some(downloaded), Some(total)) if total > 0.0 => {
            let frac = (downloaded / total).clamp(0.0, 1.0);
            percent = Some(frac * 100.0);
            parts.push(format!("{:.0} %", frac * 100.0));
            parts.push(format!("{} / {}", human_bytes(downloaded), human_bytes(total)));
            frac
        }
        (Some(downloaded), _) => {
            parts.push(human_bytes(downloaded));
            0.0
        }
        _ => 0.0,
    };
    progress.set_fraction(fraction);
    if let Some(speed) = update.speed.filter(|value| *value > 0.0) {
        parts.push(format!("{}/s", human_bytes(speed)));
    }
    if let Some(eta) = update.eta {
        parts.push(format!("ETA {}", format_eta(eta)));
    }
    detail_label.set_text(&parts.join(" · "));
    Some(match percent {
        Some(value) => format!("Descargando {:.0} %", value),
        None => "Descargando".to_string(),
    })
}

fn pump_queue(_ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>) {
    loop {
        let job = {
            let mut st = state.borrow_mut();
            let max_concurrent = st.settings.max_concurrent.max(1) as usize;
            if st.running >= max_concurrent {
                return;
            }
            let now = schedule::local_now();
            let due_position = st
                .pending
                .iter()
                .position(|pending| schedule::is_due(pending.request.scheduled_at, now));
            let Some(position) = due_position else {
                return;
            };
            let Some(job) = st.pending.remove(position) else {
                return;
            };
            st.running += 1;
            st.running_jobs.insert(job.id, job.clone());
            if let Ok(mut guard) = job.stop.lock() {
                *guard = None;
            }
            if let Some(job_ui) = st.jobs.get_mut(&job.id) {
                job_ui.phase = JobPhase::Running;
                set_job_status(job_ui, "Iniciando...");
                job_ui.detail_label.set_text("Ejecutando yt-dlp…");
                job_ui.pause_btn.set_sensitive(true);
                job_ui.cancel_btn.set_sensitive(true);
                update_pause_button(job_ui);
                update_cancel_button(job_ui);
            }
            save_queue(&st);
            job
        };
        let sender = state.borrow().sender.clone();
        spawn_download(job, sender);
    }
}

fn notification_content(
    title: &str,
    url: &str,
    mode: &str,
    success: bool,
    error: &str,
) -> (String, String) {
    let name = if title.trim().is_empty() {
        url.trim()
    } else {
        title.trim()
    };
    if success {
        let body = if mode.trim().is_empty() {
            name.to_string()
        } else {
            format!("{name} · {}", mode.trim())
        };
        ("Descarga completada".to_string(), body)
    } else {
        (
            "Error en la descarga".to_string(),
            format!("{name} · {}", summarize_error(error)),
        )
    }
}

fn send_notification(window: &gtk::ApplicationWindow, id: u64, heading: &str, body: &str) {
    use gtk::gio::prelude::ApplicationExt;
    let Some(app) = window.application() else {
        return;
    };
    let notification = gtk::gio::Notification::new(heading);
    notification.set_body(Some(body));
    notification.set_default_action("app.focus");
    app.send_notification(Some(&format!("deoiindlp-job-{id}")), &notification);
}

fn handle_event(ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>, event: Event) {
    match event {
        Event::PlaylistThumbnail { token, index, path } => {
            let st = state.borrow();
            if let Some(preview) = st.preview_windows.get(&token) {
                if let Some(thumb_box) = preview.boxes.get(index) {
                    fill_thumb_box(thumb_box, Some(&path), "video-x-generic-symbolic");
                }
            }
        }
        Event::Meta { id, title, channel } => {
            let mut st = state.borrow_mut();
            if let Some(job) = st.jobs.get_mut(&id) {
                job.title_label.set_text(&title);
                job.channel = channel;
                job.status_label.set_text(&compose_status(job));
            }
        }
        Event::Thumbnail { id, path } => {
            let st = state.borrow();
            if let Some(job) = st.jobs.get(&id) {
                fill_thumb_box(
                    &job.thumb_box,
                    Some(&path),
                    "video-x-generic-symbolic",
                );
            }
        }
        Event::HistoryThumbnail {
            entry_id,
            job_id,
            ok,
        } => {
            let mut st = state.borrow_mut();
            st.thumbs_pending.remove(&entry_id);
            if !ok {
                st.thumbs_failed.insert(entry_id);
            }
            if ok {
                if let Some(job_id) = job_id {
                    if let Some(job) = st.jobs.get(&job_id) {
                        let icon_name = "video-x-generic-symbolic";
                        fill_thumb_box(
                            &job.thumb_box,
                            Some(&history_thumb_path(entry_id)),
                            icon_name,
                        );
                    }
                }
            }
            drop(st);
            if ok && ui.stack.visible_child_name().as_deref() == Some("history") {
                refresh_history(ui, state);
            }
        }
        Event::Progress { id, update } => {
            let mut st = state.borrow_mut();
            if let Some(job) = st.jobs.get_mut(&id) {
                if let Some(status) =
                    update_progress(&job.progress, &job.detail_label, &update)
                {
                    set_job_status(job, &status);
                }
            }
        }
        Event::Status { id, text } => {
            let mut st = state.borrow_mut();
            if let Some(job) = st.jobs.get_mut(&id) {
                if text.starts_with("Uniendo")
                    || text.starts_with("Extrayendo")
                    || text.starts_with("Incrustando")
                    || text.starts_with("Añadiendo")
                    || text.starts_with("Finalizando")
                    || text.starts_with("El archivo ya existe")
                {
                    job.progress.set_fraction(1.0);
                }
                set_job_status(job, &text);
                job.detail_label.set_text(&text);
            }
        }
        Event::Paused { job } => {
            let id = job.id;
            let mut st = state.borrow_mut();
            st.running = st.running.saturating_sub(1);
            st.running_jobs.remove(&id);
            if let Some(job_ui) = st.jobs.get_mut(&id) {
                job_ui.phase = JobPhase::Paused;
                set_job_status(job_ui, "En pausa");
                job_ui.detail_label.set_text("Descarga pausada");
                if let Ok(mut guard) = job_ui.pgid.lock() {
                    *guard = None;
                }
                update_pause_button(job_ui);
                update_cancel_button(job_ui);
            }
            st.paused.push(job);
            save_queue(&st);
            drop(st);
            pump_queue(ui, state);
        }
        Event::Finished {
            id,
            url,
            title,
            filepath,
            destination,
            mode,
            success,
            cancelled,
            skipped_existing,
            error,
        } => {
            let mut st = state.borrow_mut();
            st.running_jobs.remove(&id);
            let notifications_enabled = st.settings.notifications;
            let final_status = if cancelled {
                "Cancelado"
            } else if success && skipped_existing {
                "Ya existía"
            } else if success {
                "Completado"
            } else {
                "Error"
            };
            let final_detail = if success && skipped_existing {
                if filepath.is_empty() {
                    "El archivo ya existe y es válido; descarga omitida".to_string()
                } else {
                    format!("El archivo ya existe y es válido; no se volvió a descargar: {filepath}")
                }
            } else if success {
                if filepath.is_empty() {
                    format!("Guardado en {destination}")
                } else {
                    filepath.clone()
                }
            } else if cancelled {
                "Descarga cancelada por el usuario".to_string()
            } else {
                summarize_error(&error)
            };

            if let Some(job_ui) = st.jobs.get_mut(&id) {
                if !title.trim().is_empty() {
                    job_ui.title_label.set_text(&title);
                }
                set_job_status(job_ui, final_status);
                job_ui.detail_label.set_text(&final_detail);
                job_ui.progress.set_fraction(if success { 1.0 } else { 0.0 });
                job_ui.phase = JobPhase::Done;
                update_pause_button(job_ui);
                update_cancel_button(job_ui);
                job_ui.cancel_btn.set_sensitive(true);
                if let Ok(mut guard) = job_ui.pgid.lock() {
                    *guard = None;
                }
                if !success && !cancelled && !error.trim().is_empty() {
                    *job_ui.error_detail.borrow_mut() = error.clone();
                    job_ui.details_btn.set_visible(true);
                } else {
                    job_ui.details_btn.set_visible(false);
                }
            }

            let history_error = if success {
                String::new()
            } else if cancelled {
                "Cancelado por el usuario".to_string()
            } else {
                error.clone()
            };
            match st.history.add(
                &url,
                &title,
                &filepath,
                &destination,
                &mode,
                final_status,
                &history_error,
            ) {
                Ok(entry_id) => {
                    let job_thumb = job_thumb_jpg(id);
                    if success && job_thumb.is_file() {
                        let target = history_thumb_path(entry_id);
                        let _ = std::fs::copy(&job_thumb, &target);
                    }
                }
                Err(err) => eprintln!("No se pudo guardar en el historial: {err}"),
            }
            let notification = if notifications_enabled
                && !cancelled
                && (!success || !skipped_existing)
            {
                Some(notification_content(&title, &url, &mode, success, &error))
            } else {
                None
            };
            st.running = st.running.saturating_sub(1);
            save_queue(&st);
            drop(st);

            if let Some((heading, body)) = notification {
                send_notification(&ui.window, id, &heading, &body);
            }
            refresh_history(ui, state);
            pump_queue(ui, state);
        }
        Event::Formats { url, result } => {
            ui.format_btn.set_sensitive(true);
            ui.format_btn.set_label("Ver formatos");
            match result {
                Ok(report) => show_formats_window(ui, &url, &report),
                Err(err) => show_error(
                    &ui.add_window,
                    "No se pudieron obtener los formatos",
                    &err,
                ),
            }
        }
        Event::Expanded {
            result,
            settings,
            preset,
            cookies_file,
            cookies_browser,
            extra_args,
            has_node,
            scheduled_at,
        } => {
            let mut error: Option<String> = None;
            match result {
                Ok(expansion) => {
                    let base = PathBuf::from(&settings.destination);
                    let folder = base.join(ytdlp::sanitize_folder_name(&expansion.title));
                    if let Err(err) = std::fs::create_dir_all(&folder) {
                        error = Some(format!("No se pudo crear la carpeta de la lista: {err}"));
                    } else {
                        let template = build_request_template(
                            &settings,
                            folder.clone(),
                            preset,
                            cookies_file,
                            cookies_browser,
                            extra_args,
                            has_node,
                            false,
                            scheduled_at,
                        );
                        show_playlist_selection_window(
                            ui,
                            state,
                            &expansion.title,
                            expansion.entries,
                            template,
                            preset,
                            folder,
                        );
                    }
                }
                Err(err) => error = Some(err),
            }
            let remaining = {
                let mut st = state.borrow_mut();
                st.pending_expansions = st.pending_expansions.saturating_sub(1);
                st.pending_expansions
            };
            if let Some(err) = error {
                show_error(
                    &ui.window,
                    "No se pudo leer la lista de reproducción",
                    &err,
                );
            }
            if remaining == 0 {
                ui.add_submit_btn.set_sensitive(true);
                ui.add_submit_btn.set_label("Descargar");
                ui.add_window.close();
                ui.url_view.buffer().set_text("");
            }
        }
        Event::RestoredPlaylist {
            template,
            paused,
            title,
            channel,
            result,
        } => match result {
            Ok(expansion) => {
                let base = PathBuf::from(&template.destination);
                let folder = base.join(ytdlp::sanitize_folder_name(&expansion.title));
                if let Err(err) = std::fs::create_dir_all(&folder) {
                    show_error(
                        &ui.window,
                        "No se pudo crear la carpeta de la lista",
                        &format!("{}: {err}", folder.display()),
                    );
                    register_job(ui, state, template, paused, title, channel);
                    pump_queue(ui, state);
                    return;
                }
                let destination = folder.to_string_lossy().to_string();
                let group_title = ytdlp::sanitize_folder_name(&expansion.title);
                let group_id = {
                    let mut st = state.borrow_mut();
                    st.next_group_id += 1;
                    st.next_group_id
                };
                let mut request_template = template.request.clone();
                request_template.destination = folder;
                request_template.playlist = false;
                for entry in expansion.entries {
                    let mut job = new_pending_job(
                        state,
                        entry.url,
                        &request_template,
                        template.request.preset,
                        destination.clone(),
                    );
                    job.group_id = group_id;
                    job.group_title = group_title.clone();
                    register_job(ui, state, job, paused, entry.title, entry.channel);
                }
                pump_queue(ui, state);
            }
            Err(_) => {
                register_job(ui, state, template, paused, title, channel);
                pump_queue(ui, state);
            }
        },
        Event::SubscriptionChecked { id, result } => {
            let now = schedule::local_now();
            let mut new_entries = Vec::new();
            let mut sub_name = String::new();
            {
                let mut st = state.borrow_mut();
                st.subscription_checks.remove(&id);
                match result {
                    Ok(expansion) => {
                        if let Some(outcome) =
                            st.subscriptions.apply_expansion(id, &expansion, now)
                        {
                            sub_name = outcome.title.clone();
                            if !outcome.baseline {
                                new_entries = outcome.new_entries;
                            }
                        }
                    }
                    Err(err) => {
                        if let Some(sub) = st.subscriptions.get_mut(id) {
                            sub.last_checked = Some(now);
                            sub.last_error = Some(err);
                        }
                    }
                }
                st.subscriptions.save();
            }
            if !new_entries.is_empty() {
                enqueue_subscription_entries(ui, state, id, &new_entries, &sub_name);
            }
            refresh_subscriptions(ui, state);
        }
    }
}

#[derive(Default)]
struct UiBuilder {
    nav_download: Option<gtk::Button>,
    nav_history: Option<gtk::Button>,
    nav_subscriptions: Option<gtk::Button>,
    nav_cookies: Option<gtk::Button>,
    url_view: Option<gtk::TextView>,
    dest_entry: Option<gtk::Entry>,
    choose_dest_btn: Option<gtk::Button>,
    preset_dd: Option<gtk::DropDown>,
    format_entry: Option<gtk::Entry>,
    subs_check: Option<gtk::CheckButton>,
    thumb_check: Option<gtk::CheckButton>,
    meta_check: Option<gtk::CheckButton>,
    localized_check: Option<gtk::CheckButton>,
    sponsor_check: Option<gtk::CheckButton>,
    playlist_check: Option<gtk::CheckButton>,
    sublangs_entry: Option<gtk::Entry>,
    aria2_check: Option<gtk::CheckButton>,
    conn_spin: Option<gtk::SpinButton>,
    concurrent_spin: Option<gtk::SpinButton>,
    existing_dd: Option<gtk::DropDown>,
    notifications_check: Option<gtk::CheckButton>,
    filename_entry: Option<gtk::Entry>,
    split_chapters_check: Option<gtk::CheckButton>,
    trim_start_entry: Option<gtk::Entry>,
    trim_end_entry: Option<gtk::Entry>,
    rate_spin: Option<gtk::SpinButton>,
    schedule_check: Option<gtk::CheckButton>,
    schedule_date_entry: Option<gtk::Entry>,
    schedule_time_entry: Option<gtk::Entry>,
    paste_btn: Option<gtk::Button>,
    ytdlp_status_label: Option<gtk::Label>,
    update_ytdlp_btn: Option<gtk::Button>,
    subs_url_entry: Option<gtk::Entry>,
    subs_name_entry: Option<gtk::Entry>,
    subs_interval_spin: Option<gtk::SpinButton>,
    subs_add_btn: Option<gtk::Button>,
    subs_list: Option<gtk::ListBox>,
    subs_empty: Option<gtk::Label>,
    extra_entry: Option<gtk::Entry>,
    format_btn: Option<gtk::Button>,
    download_btn: Option<gtk::Button>,
    clear_btn: Option<gtk::Button>,
    dl_list: Option<gtk::ListBox>,
    dl_empty: Option<gtk::Label>,
    hist_list: Option<gtk::ListBox>,
    hist_stack: Option<gtk::Stack>,
    hist_search: Option<gtk::Entry>,
    hist_refresh_btn: Option<gtk::Button>,
    hist_clear_btn: Option<gtk::Button>,
    hist_empty_btn: Option<gtk::Button>,
    add_download_btn: Option<gtk::Button>,
    add_cancel_btn: Option<gtk::Button>,
    add_window: Option<gtk::Window>,
    settings_btn: Option<gtk::Button>,
    settings_close_btn: Option<gtk::Button>,
    settings_window: Option<gtk::Window>,
    cookies_entry: Option<gtk::Entry>,
    cookie_choose_btn: Option<gtk::Button>,
    cookie_clear_btn: Option<gtk::Button>,
    browser_dd: Option<gtk::DropDown>,
    profile_entry: Option<gtk::Entry>,
    req_ytdlp_label: Option<gtk::Label>,
    req_tools_label: Option<gtk::Label>,
    req_state_label: Option<gtk::Label>,
    install_req_btn: Option<gtk::Button>,
}

fn join_spanish(items: &[&str]) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].to_string(),
        _ => {
            let (last, rest) = items.split_last().unwrap();
            format!("{} y {}", rest.join(", "), last)
        }
    }
}

struct RequirementSummary {
    ytdlp_line: String,
    ytdlp_available: bool,
    tools_line: String,
    state_line: String,
    missing: Vec<&'static str>,
}

fn missing_python_modules() -> Vec<&'static str> {
    let origin = ytdlp::yt_dlp_origin();
    let Some(status) = ytdlp::yt_dlp_module_status() else {
        return Vec::new();
    };
    let mut missing = Vec::new();
    for module in ytdlp::REQUIRED_PYTHON_MODULES {
        if !status.get(module).copied().unwrap_or(false) {
            missing.push(module);
        }
    }
    for module in ytdlp::EXTRA_PYTHON_MODULES {
        if module == "yt_dlp_ejs" && !origin.is_pipx() {
            continue;
        }
        if !status.get(module).copied().unwrap_or(false) {
            missing.push(module);
        }
    }
    missing
}

fn missing_requirements() -> Vec<&'static str> {
    let ytdlp_available = yt_dlp_version().is_some();
    let mut missing = missing_tools(|tool| match tool {
        "yt-dlp" => ytdlp_available,
        "ffmpeg" => ytdlp::ffmpeg_available(),
        "ffprobe" => ytdlp::ffprobe_available(),
        "node" => ytdlp::node_supported() || ytdlp::command_exists("node"),
        "aria2c" => ytdlp::aria2c_available(),
        _ => true,
    });
    missing.extend(missing_python_modules());
    missing
}

fn requirement_summary() -> RequirementSummary {
    let ytdlp_version = yt_dlp_version();
    let origin = ytdlp::yt_dlp_origin();
    let mut ytdlp_line = match &ytdlp_version {
        Some(version) => format!("yt-dlp {version} ({})", origin.label()),
        None => "yt-dlp no encontrado".to_string(),
    };
    if ytdlp_version.is_some() {
        if let Some(warning) = ytdlp::module_outdated_capabilities_warning() {
            ytdlp_line.push_str(&format!(" · {warning}"));
        }
    }

    let tools = [
        ("ffmpeg", ytdlp::ffmpeg_available()),
        ("ffprobe", ytdlp::ffprobe_available()),
        ("node", ytdlp::node_supported()),
        ("aria2c", ytdlp::aria2c_available()),
    ];
    let available: Vec<&str> = tools
        .iter()
        .filter(|(_, ok)| *ok)
        .map(|(name, _)| *name)
        .collect();
    let missing = missing_requirements();
    let missing_modules: Vec<&str> = missing
        .iter()
        .copied()
        .filter(|key| ytdlp::module_is_python(key))
        .collect();
    let module_line = if ytdlp::yt_dlp_module_status().is_none() {
        "módulos Python: sin datos".to_string()
    } else if missing_modules.is_empty() {
        "módulos Python: ok".to_string()
    } else {
        format!("módulos Python: faltan {}", missing_modules.join(", "))
    };
    let tools_line = if available.is_empty() {
        format!("ninguna herramienta disponible · {module_line}")
    } else {
        format!("{} · {module_line}", join_spanish(&available))
    };
    let node_old = ytdlp::command_exists("node") && !ytdlp::node_supported();
    let mut state_line = if missing.is_empty() {
        "disponibles".to_string()
    } else {
        format!("faltan: {}", missing.join(", "))
    };
    if node_old {
        state_line.push_str(" · node antiguo (<22), actualízalo para YouTube");
    }

    RequirementSummary {
        ytdlp_line,
        ytdlp_available: ytdlp_version.is_some(),
        tools_line,
        state_line,
        missing,
    }
}

fn refresh_requirements(ui: &Ui) {
    let summary = requirement_summary();
    ui.req_ytdlp_label.set_text(&summary.ytdlp_line);
    ui.req_tools_label.set_text(&summary.tools_line);
    ui.req_state_label.set_text(&summary.state_line);
    ui.install_req_btn.set_visible(!summary.missing.is_empty());
    ui.install_req_btn
        .set_sensitive(!ui.install_in_progress.get());
    ui.ytdlp_status_label.set_text(&summary.ytdlp_line);
    ui.update_ytdlp_btn.set_visible(summary.ytdlp_available);
    ui.update_ytdlp_btn
        .set_sensitive(summary.ytdlp_available && !ui.install_in_progress.get());
}

enum InstallMessage {
    Line(String),
    Done { success: bool, detail: String },
}

fn show_install_requirements(ui: &Rc<Ui>) {
    if ui.install_in_progress.get() {
        return;
    }
    let missing = missing_requirements();
    if missing.is_empty() {
        refresh_requirements(ui);
        return;
    }
    let Some(manager) = PackageManager::detect() else {
        show_error(
            &ui.window,
            "No se detectó el gestor de paquetes",
            "Se admite apt-get, dnf, pacman o zypper. Instala las herramientas manualmente.",
        );
        return;
    };
    let pipx_mode = ytdlp::yt_dlp_origin().is_pipx();
    let system_keys: Vec<&str> = missing
        .iter()
        .copied()
        .filter(|key| !(pipx_mode && ytdlp::module_is_python(key)))
        .collect();
    let pipx_modules: Vec<&str> = if pipx_mode {
        missing
            .iter()
            .copied()
            .filter(|key| ytdlp::module_is_python(key))
            .collect()
    } else {
        Vec::new()
    };
    let packages = manager.packages_for(&system_keys);
    if packages.is_empty() && pipx_modules.is_empty() {
        show_error(
            &ui.window,
            "No se pudo preparar la instalación",
            &format!(
                "Faltan: {}.\nNo hay paquetes automáticos para estos requisitos en esta instalación. Instálalos manualmente o actualiza yt-dlp con sus extras.",
                missing.join(", ")
            ),
        );
        return;
    }

    let mut actions = Vec::new();
    if !packages.is_empty() {
        actions.push(format!(
            "Con {}: {}",
            manager.binary(),
            packages.join(", ")
        ));
    }
    if !pipx_modules.is_empty() {
        actions.push(format!(
            "Módulos Python en el entorno pipx de yt-dlp: {}",
            pipx_modules.join(", ")
        ));
    }
    let privilege_note = if !packages.is_empty() && unsafe { libc::geteuid() != 0 } {
        "\n\nEl sistema pedirá la contraseña de administrador para los paquetes."
    } else {
        ""
    };
    let detail = format!(
        "Requisitos que faltan: {}.\n{}{}",
        missing.join(", "),
        actions.join("\n"),
        privilege_note
    );
    let summary = if packages.is_empty() {
        format!("módulos Python: {}", pipx_modules.join(", "))
    } else if pipx_modules.is_empty() {
        format!("paquetes: {}", packages.join(", "))
    } else {
        format!(
            "paquetes: {} · módulos Python: {}",
            packages.join(", "),
            pipx_modules.join(", ")
        )
    };
    let dialog = gtk::AlertDialog::builder()
        .message("Instalar requisitos faltantes")
        .detail(detail)
        .buttons(["Cancelar", "Instalar"])
        .cancel_button(0)
        .default_button(1)
        .build();
    let ui_c = ui.clone();
    dialog.choose(
        Some(&ui.window),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Ok(choice) = result {
                if choice == 1 {
                    let mut commands = Vec::new();
                    if !packages.is_empty() {
                        let privileged = unsafe { libc::geteuid() != 0 };
                        match build_install_command(manager, &packages, privileged) {
                            Ok(command) => commands.push(command),
                            Err(err) => {
                                show_error(
                                    &ui_c.window,
                                    "No se pudo iniciar la instalación",
                                    &err,
                                );
                                return;
                            }
                        }
                    }
                    if !pipx_modules.is_empty() {
                        match build_pipx_inject_command(&pipx_modules) {
                            Ok(command) => commands.push(command),
                            Err(err) => {
                                show_error(
                                    &ui_c.window,
                                    "No se pudo iniciar la instalación",
                                    &err,
                                );
                                return;
                            }
                        }
                    }
                    start_requirement_install(&ui_c, commands, summary);
                }
            }
        },
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SetupTask {
    Requirements,
    UpdateYtDlp,
}

fn show_update_ytdlp(ui: &Rc<Ui>) {
    if ui.install_in_progress.get() {
        return;
    }
    let origin = ytdlp::yt_dlp_origin();
    let privileged = unsafe { libc::geteuid() != 0 };
    let command = match build_update_ytdlp_command(origin, privileged) {
        Ok(command) => command,
        Err(err) => {
            show_error(&ui.window, "No se pudo actualizar yt-dlp", &err);
            return;
        }
    };
    let summary = format!("yt-dlp ({})", origin.label());
    start_setup_task(ui, vec![command], summary, SetupTask::UpdateYtDlp);
}

fn start_requirement_install(ui: &Rc<Ui>, commands: Vec<Command>, summary: String) {
    start_setup_task(ui, commands, summary, SetupTask::Requirements);
}

fn start_setup_task(
    ui: &Rc<Ui>,
    mut commands: Vec<Command>,
    summary: String,
    task: SetupTask,
) {
    if ui.install_in_progress.replace(true) {
        return;
    }
    ui.install_req_btn.set_sensitive(false);
    ui.update_ytdlp_btn.set_sensitive(false);

    let (window_title, busy_status, busy_label, done_message, fail_prefix) = match task {
        SetupTask::Requirements => (
            "Instalando requisitos",
            "Ejecutando la instalación. Escribe la contraseña si el sistema la pide.",
            format!("Instalando {summary}"),
            "Requisitos instalados correctamente.",
            "La instalación no se completó",
        ),
        SetupTask::UpdateYtDlp => (
            "Actualizando yt-dlp",
            "Actualizando yt-dlp. Escribe la contraseña si el sistema la pide.",
            format!("Actualizando {summary}"),
            "yt-dlp se actualizó correctamente.",
            "La actualización no se completó",
        ),
    };

    let window = gtk::Window::builder()
        .title(window_title)
        .transient_for(&ui.window)
        .modal(true)
        .default_width(680)
        .default_height(420)
        .build();
    window.set_deletable(false);

    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(20);
    page.set_margin_bottom(20);
    page.set_margin_start(20);
    page.set_margin_end(20);

    let heading = page_title(window_title);
    page.append(&heading);

    let status_label = gtk::Label::new(Some(busy_status));
    status_label.set_xalign(0.0);
    status_label.set_wrap(true);
    status_label.add_css_class("detail-label");
    page.append(&status_label);

    let spinner_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let spinner = gtk::Spinner::new();
    spinner.start();
    spinner_row.append(&spinner);
    let packages_label = gtk::Label::new(Some(&busy_label));
    packages_label.set_xalign(0.0);
    packages_label.set_wrap(true);
    spinner_row.append(&packages_label);
    page.append(&spinner_row);

    let log_view = gtk::TextView::new();
    log_view.set_editable(false);
    log_view.set_cursor_visible(false);
    log_view.set_monospace(true);
    log_view.set_wrap_mode(gtk::WrapMode::WordChar);
    let log_scroll = gtk::ScrolledWindow::new();
    log_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    log_scroll.set_vexpand(true);
    log_scroll.set_hexpand(true);
    log_scroll.add_css_class("entry-field");
    log_scroll.set_child(Some(&log_view));
    page.append(&log_scroll);

    let close_btn = gtk::Button::with_label("Cerrar");
    close_btn.add_css_class("secondary");
    close_btn.set_halign(gtk::Align::End);
    close_btn.set_sensitive(false);
    let window_c = window.clone();
    close_btn.connect_clicked(move |_| window_c.close());
    page.append(&close_btn);

    window.set_child(Some(&page));
    window.present();

    let (sender, receiver) = mpsc::channel::<InstallMessage>();
    std::thread::spawn(move || {
        let result = run_install_command(&mut commands, &sender);
        let (success, detail) = match result {
            Ok(()) => (true, String::new()),
            Err(err) => (false, err),
        };
        let _ = sender.send(InstallMessage::Done { success, detail });
    });

    let ui_p = ui.clone();
    let spinner_c = spinner.clone();
    let status_c = status_label.clone();
    let log_view_c = log_view.clone();
    let close_btn_c = close_btn.clone();
    let window_c = window.clone();
    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        let mut finished: Option<(bool, String)> = None;
        loop {
            match receiver.try_recv() {
                Ok(InstallMessage::Line(line)) => {
                    let buffer = log_view_c.buffer();
                    let mut end = buffer.end_iter();
                    buffer.insert(&mut end, &(line + "\n"));
                    let mark = buffer.create_mark(None, &buffer.end_iter(), false);
                    log_view_c.scroll_mark_onscreen(&mark);
                    buffer.delete_mark(&mark);
                }
                Ok(InstallMessage::Done { success, detail }) => {
                    finished = Some((success, detail));
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    finished = Some((
                        false,
                        "La tarea se interrumpió inesperadamente.".to_string(),
                    ));
                    break;
                }
            }
        }
        if let Some((success, detail)) = finished {
            spinner_c.stop();
            spinner_c.set_visible(false);
            window_c.set_deletable(true);
            close_btn_c.set_sensitive(true);
            ui_p.install_in_progress.set(false);
            if success {
                status_c.set_text(done_message);
                ytdlp::invalidate_yt_dlp_help_cache();
                refresh_requirements(&ui_p);
                if task == SetupTask::Requirements {
                    let aria_available = ytdlp::aria2c_available();
                    ui_p.aria2_check.set_sensitive(aria_available);
                    if aria_available && !ui_p.aria2_check.is_active() {
                        ui_p.aria2_check.set_active(true);
                    }
                }
            } else {
                status_c.set_text(&format!("{fail_prefix}: {detail}"));
                refresh_requirements(&ui_p);
            }
            return gtk::glib::ControlFlow::Break;
        }
        gtk::glib::ControlFlow::Continue
    });
}

fn spawn_install_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    sender: Sender<InstallMessage>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            let _ = sender.send(InstallMessage::Line(line));
        }
    })
}

fn run_install_command(
    commands: &mut [Command],
    sender: &Sender<InstallMessage>,
) -> Result<(), String> {
    for command in commands {
        let program = command.get_program().to_string_lossy().to_string();
        let _ = sender.send(InstallMessage::Line(format!("→ {program}")));
        let mut child = command
            .spawn()
            .map_err(|err| format!("No se pudo ejecutar {program}: {err}"))?;
        let out_handle = child
            .stdout
            .take()
            .map(|out| spawn_install_reader(out, sender.clone()));
        let err_handle = child
            .stderr
            .take()
            .map(|err| spawn_install_reader(err, sender.clone()));

        let status = child
            .wait()
            .map_err(|err| format!("Error esperando a {program}: {err}"))?;
        if let Some(handle) = out_handle {
            let _ = handle.join();
        }
        if let Some(handle) = err_handle {
            let _ = handle.join();
        }
        if !status.success() {
            let code = status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "desconocido".to_string());
            return Err(format!("{program} terminó con código {code}."));
        }
    }
    Ok(())
}

fn build_sidebar(ui_builder: &mut UiBuilder) -> gtk::Box {
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar.add_css_class("sidebar");
    sidebar.set_size_request(250, -1);

    let title = gtk::Label::new(Some(APP_TITLE));
    title.set_xalign(0.0);
    title.add_css_class("sidebar-title");
    title.set_margin_top(24);
    title.set_margin_bottom(18);
    title.set_margin_start(24);
    title.set_margin_end(16);
    sidebar.append(&title);

    let nav = gtk::Box::new(gtk::Orientation::Vertical, 6);
    nav.set_margin_start(14);
    nav.set_margin_end(14);

    let nav_download = gtk::Button::with_label("Descargar");
    let nav_history = gtk::Button::with_label("Historial");
    let nav_subscriptions = gtk::Button::with_label("Suscripciones");
    let nav_cookies = gtk::Button::with_label("Galletas");
    for button in [&nav_download, &nav_history, &nav_subscriptions, &nav_cookies] {
        button.set_halign(gtk::Align::Fill);
        button.add_css_class("nav-button");
        nav.append(button);
    }
    sidebar.append(&nav);

    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    sidebar.append(&spacer);

    let footer = gtk::Box::new(gtk::Orientation::Vertical, 3);
    footer.set_margin_start(24);
    footer.set_margin_end(16);
    footer.set_margin_bottom(22);

    let req_ytdlp_label = gtk::Label::new(None);
    let req_tools_label = gtk::Label::new(None);
    let req_state_label = gtk::Label::new(None);
    for label in [&req_ytdlp_label, &req_tools_label, &req_state_label] {
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.add_css_class("footer-label");
        footer.append(label);
    }

    let install_req_btn = gtk::Button::with_label("Instalar requisitos");
    install_req_btn.add_css_class("secondary");
    install_req_btn.set_margin_top(8);
    install_req_btn.set_halign(gtk::Align::Start);
    footer.append(&install_req_btn);
    sidebar.append(&footer);

    ui_builder.nav_download = Some(nav_download);
    ui_builder.nav_history = Some(nav_history);
    ui_builder.nav_subscriptions = Some(nav_subscriptions);
    ui_builder.nav_cookies = Some(nav_cookies);
    ui_builder.req_ytdlp_label = Some(req_ytdlp_label);
    ui_builder.req_tools_label = Some(req_tools_label);
    ui_builder.req_state_label = Some(req_state_label);
    ui_builder.install_req_btn = Some(install_req_btn);
    sidebar
}

fn build_download_page(ui_builder: &mut UiBuilder) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(28);
    page.set_margin_bottom(28);
    page.set_margin_start(28);
    page.set_margin_end(28);

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let title = page_title("Descargar");
    title.set_hexpand(true);
    let add_download_btn = gtk::Button::with_label("Añadir descarga");
    add_download_btn.add_css_class("primary");
    add_download_btn.set_valign(gtk::Align::Center);
    add_download_btn.set_size_request(-1, 42);
    header.append(&title);
    header.append(&add_download_btn);
    page.append(&header);

    let dl_title = section_title("Descargas de esta sesión");
    dl_title.set_margin_top(18);
    dl_title.set_margin_bottom(10);
    page.append(&dl_title);

    let dl_list = gtk::ListBox::new();
    dl_list.set_selection_mode(gtk::SelectionMode::None);
    dl_list.set_hexpand(true);
    page.append(&dl_list);

    let dl_empty = gtk::Label::new(Some(
        "Aún no hay descargas en esta sesión. Pulsa «Añadir descarga» para empezar.",
    ));
    dl_empty.set_xalign(0.0);
    dl_empty.add_css_class("muted");
    dl_empty.set_margin_start(4);
    dl_empty.set_margin_top(8);
    page.append(&dl_empty);

    ui_builder.add_download_btn = Some(add_download_btn);
    ui_builder.dl_list = Some(dl_list);
    ui_builder.dl_empty = Some(dl_empty);
    page
}

fn build_add_download_window(ui_builder: &mut UiBuilder) -> gtk::Window {
    let window = gtk::Window::builder()
        .title("Añadir descarga")
        .default_width(860)
        .default_height(560)
        .build();
    window.set_hide_on_close(true);

    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.add_css_class("app-root");
    page.set_margin_top(22);
    page.set_margin_bottom(22);
    page.set_margin_start(22);
    page.set_margin_end(22);

    let title = page_title("Añadir descarga");
    title.set_margin_bottom(12);
    page.append(&title);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("card");

    card.append(&field_label("Enlaces (uno por línea)"));

    let url_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let url_view = gtk::TextView::new();
    url_view.set_wrap_mode(gtk::WrapMode::WordChar);
    url_view.set_accepts_tab(false);
    url_view.set_top_margin(9);
    url_view.set_bottom_margin(9);
    url_view.set_left_margin(10);
    url_view.set_right_margin(10);
    url_view.set_hexpand(true);
    let url_scroll = gtk::ScrolledWindow::new();
    url_scroll.add_css_class("entry-field");
    url_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    url_scroll.set_size_request(-1, 110);
    url_scroll.set_hexpand(true);
    url_scroll.set_child(Some(&url_view));

    let download_btn = gtk::Button::with_label("Descargar");
    download_btn.add_css_class("primary");
    download_btn.set_size_request(150, 44);
    download_btn.set_valign(gtk::Align::Center);

    url_row.append(&url_scroll);
    card.append(&url_row);

    card.append(&field_label("Carpeta de destino"));
    let dest_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let dest_entry = gtk::Entry::new();
    dest_entry.add_css_class("entry-field");
    dest_entry.set_hexpand(true);
    dest_entry.set_size_request(-1, 46);
    let choose_btn = gtk::Button::with_label("Elegir…");
    style_secondary(&choose_btn);
    choose_btn.set_size_request(-1, 46);
    dest_row.append(&dest_entry);
    dest_row.append(&choose_btn);
    card.append(&dest_row);

    card.append(&field_label("Formato"));
    let format_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let preset_dd = gtk::DropDown::from_strings(Preset::LABELS);
    preset_dd.add_css_class("accent");
    preset_dd.set_size_request(220, 46);
    let format_btn = gtk::Button::with_label("Ver formatos");
    style_secondary(&format_btn);
    format_btn.set_size_request(-1, 46);
    let paste_btn = gtk::Button::with_label("Pegar enlaces");
    style_secondary(&paste_btn);
    paste_btn.set_size_request(-1, 46);
    paste_btn.set_tooltip_text(Some(
        "Añade los enlaces http(s) que haya en el portapapeles",
    ));
    let clear_btn = gtk::Button::with_label("Limpiar enlaces");
    style_secondary(&clear_btn);
    clear_btn.set_size_request(-1, 46);
    format_row.append(&preset_dd);
    format_row.append(&format_btn);
    format_row.append(&paste_btn);
    format_row.append(&clear_btn);
    card.append(&format_row);

    let schedule_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let schedule_check = gtk::CheckButton::with_label("Programar descarga");
    schedule_check.set_tooltip_text(Some(
        "La descarga quedará en espera hasta la fecha y hora indicadas.",
    ));
    let schedule_date_label = field_label("Fecha (AAAA-MM-DD):");
    let schedule_date_entry = gtk::Entry::builder()
        .placeholder_text("2030-01-31")
        .width_chars(12)
        .build();
    schedule_date_entry.add_css_class("entry-field");
    let schedule_time_label = field_label("Hora (HH:MM):");
    let schedule_time_entry = gtk::Entry::builder()
        .placeholder_text("20:00")
        .width_chars(6)
        .build();
    schedule_time_entry.add_css_class("entry-field");
    schedule_date_entry.set_sensitive(false);
    schedule_time_entry.set_sensitive(false);
    schedule_row.append(&schedule_check);
    schedule_row.append(&schedule_date_label);
    schedule_row.append(&schedule_date_entry);
    schedule_row.append(&schedule_time_label);
    schedule_row.append(&schedule_time_entry);
    card.append(&schedule_row);

    let options_note = muted_label(
        "Las opciones avanzadas (subtítulos, metadatos, aria2c, descargas simultáneas, etc.) se ajustan en Configuración, con la tuerquita de la barra superior.",
    );
    options_note.set_margin_top(4);
    card.append(&options_note);

    page.append(&card);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    actions.set_margin_top(12);
    let cancel_btn = gtk::Button::with_label("Cancelar");
    style_secondary(&cancel_btn);
    cancel_btn.set_size_request(-1, 44);
    actions.append(&cancel_btn);
    actions.append(&download_btn);
    page.append(&actions);

    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_hexpand(true);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&page));
    window.set_child(Some(&scroll));

    ui_builder.url_view = Some(url_view);
    ui_builder.dest_entry = Some(dest_entry);
    ui_builder.choose_dest_btn = Some(choose_btn);
    ui_builder.preset_dd = Some(preset_dd);
    ui_builder.format_btn = Some(format_btn);
    ui_builder.paste_btn = Some(paste_btn);
    ui_builder.download_btn = Some(download_btn);
    ui_builder.clear_btn = Some(clear_btn);
    ui_builder.schedule_check = Some(schedule_check);
    ui_builder.schedule_date_entry = Some(schedule_date_entry);
    ui_builder.schedule_time_entry = Some(schedule_time_entry);
    ui_builder.add_cancel_btn = Some(cancel_btn);
    ui_builder.add_window = Some(window.clone());

    window
}

fn build_settings_window(ui_builder: &mut UiBuilder) -> gtk::Window {
    let window = gtk::Window::builder()
        .title("Configuración")
        .default_width(820)
        .default_height(700)
        .build();
    window.set_hide_on_close(true);

    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.add_css_class("app-root");
    page.set_margin_top(22);
    page.set_margin_bottom(22);
    page.set_margin_start(22);
    page.set_margin_end(22);

    let title = page_title("Configuración");
    title.set_margin_bottom(8);
    page.append(&title);

    let intro = muted_label(
        "Los cambios se guardan automáticamente y se aplican a las descargas actuales. Las descargas simultáneas empiezan a usarse de inmediato; las descargas ya iniciadas conservan sus opciones hasta terminar y los trabajos en cola o pausados toman la nueva configuración.",
    );
    intro.set_margin_bottom(14);
    page.append(&intro);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("card");
    card.append(&section_title("Opciones de descarga"));

    let opt_grid = gtk::Grid::new();
    opt_grid.set_column_spacing(12);
    opt_grid.set_row_spacing(10);
    opt_grid.set_margin_top(6);

    let subs_check = gtk::CheckButton::with_label("Incrustar subtítulos si el video los tiene");
    let thumb_check = gtk::CheckButton::with_label("Incrustar miniatura del video");
    let meta_check = gtk::CheckButton::with_label(
        "Incrustar metadatos del video (título, autor, descripción, fecha)",
    );
    let localized_check =
        gtk::CheckButton::with_label("Usar título y miniatura en español si YouTube los ofrece");
    localized_check.set_tooltip_text(Some(
        "Se aplica a videos de YouTube cuando existe una versión en español. Si no está disponible, se usan los datos originales.",
    ));
    let sponsor_check =
        gtk::CheckButton::with_label("Eliminar segmentos patrocinados (SponsorBlock)");
    let playlist_check = gtk::CheckButton::with_label(
        "Si el enlace es un video dentro de una lista, poner en cola toda la lista",
    );
    playlist_check.set_tooltip_text(Some(
        "Los enlaces de listas de reproducción siempre se añaden elemento por elemento a la cola en una carpeta con el nombre de la lista.",
    ));

    let sublangs_label = field_label("Idiomas de subtítulos:");
    let sublangs_entry = gtk::Entry::builder()
        .placeholder_text("es.*,en.*")
        .hexpand(true)
        .build();
    sublangs_entry.add_css_class("entry-field");
    sublangs_entry.set_tooltip_text(Some(
        "Sintaxis de yt-dlp: es.*,en.* incluye todas las variantes de español e inglés.",
    ));

    let format_id_label = field_label("ID de formato (opcional):");
    let format_entry = gtk::Entry::builder()
        .placeholder_text("ej. 137+140")
        .hexpand(true)
        .build();
    format_entry.add_css_class("entry-field");
    format_entry.set_tooltip_text(Some(
        "Si lo escribes, tiene prioridad sobre el formato elegido en cada descarga.",
    ));

    let aria2_check = gtk::CheckButton::with_label("Usar aria2c para descargar más rápido");
    let conn_label = field_label("Conexiones:");
    let conn_spin = gtk::SpinButton::with_range(1.0, 32.0, 1.0);
    conn_spin.set_value(16.0);
    let aria_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    aria_row.append(&aria2_check);
    aria_row.append(&conn_label);
    aria_row.append(&conn_spin);

    let concurrent_label = field_label("Descargas simultáneas:");
    let concurrent_spin = gtk::SpinButton::with_range(1.0, 10.0, 1.0);
    concurrent_spin.set_value(2.0);
    let concurrent_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    concurrent_row.append(&concurrent_label);
    concurrent_row.append(&concurrent_spin);

    let extra_label = field_label("Argumentos adicionales de yt-dlp:");
    let extra_entry = gtk::Entry::builder()
        .placeholder_text("ej. --limit-rate 2M --write-description")
        .hexpand(true)
        .build();
    extra_entry.add_css_class("entry-field");

    let existing_label = field_label("Si el archivo ya existe:");
    let existing_dd = gtk::DropDown::from_strings(ExistingFilePolicy::LABELS);
    existing_dd.set_hexpand(true);
    existing_dd.set_tooltip_text(Some(
        "Saltar: si el archivo final existe y ffprobe lo valida, no se vuelve a descargar; si está dañado se sobrescribe una vez. Sobrescribir: se descarta el archivo existente y se descarga de nuevo desde cero con --force-overwrites.",
    ));

    let notifications_check =
        gtk::CheckButton::with_label("Mostrar notificaciones del sistema al terminar una descarga");
    notifications_check.set_tooltip_text(Some(
        "Avisa cuando una descarga termina o falla. No se notifica cuando el archivo ya existía y se omitió la descarga.",
    ));

    opt_grid.attach(&subs_check, 0, 0, 3, 1);
    opt_grid.attach(&sublangs_label, 0, 1, 1, 1);
    opt_grid.attach(&sublangs_entry, 1, 1, 2, 1);
    opt_grid.attach(&thumb_check, 0, 2, 3, 1);
    opt_grid.attach(&meta_check, 0, 3, 3, 1);
    opt_grid.attach(&localized_check, 0, 4, 3, 1);
    opt_grid.attach(&sponsor_check, 0, 5, 3, 1);
    opt_grid.attach(&playlist_check, 0, 6, 3, 1);
    opt_grid.attach(&format_id_label, 0, 7, 1, 1);
    opt_grid.attach(&format_entry, 1, 7, 2, 1);
    opt_grid.attach(&aria_row, 0, 8, 3, 1);
    opt_grid.attach(&concurrent_row, 0, 9, 3, 1);
    opt_grid.attach(&extra_label, 0, 10, 1, 1);
    opt_grid.attach(&extra_entry, 1, 10, 2, 1);
    opt_grid.attach(&existing_label, 0, 11, 1, 1);
    opt_grid.attach(&existing_dd, 1, 11, 2, 1);
    opt_grid.attach(&notifications_check, 0, 12, 3, 1);

    card.append(&opt_grid);
    page.append(&card);

    let naming_card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    naming_card.add_css_class("card");
    naming_card.set_margin_top(12);
    naming_card.append(&section_title("Nombre, recorte y velocidad"));
    let naming_grid = gtk::Grid::new();
    naming_grid.set_column_spacing(12);
    naming_grid.set_row_spacing(10);
    naming_grid.set_margin_top(6);

    let filename_label = field_label("Plantilla de nombre de archivo:");
    let filename_entry = gtk::Entry::builder()
        .placeholder_text(DEFAULT_OUTPUT_TEMPLATE)
        .hexpand(true)
        .build();
    filename_entry.add_css_class("entry-field");
    filename_entry.set_tooltip_text(Some(
        "Plantilla de yt-dlp. Variables habituales: %(title)s, %(id)s, %(uploader)s, %(ext)s. Al separar por capítulos se usan %(section_number)02d y %(section_title)s.",
    ));

    let rate_label = field_label("Límite de velocidad (KiB/s, 0 = sin límite):");
    let rate_spin = gtk::SpinButton::with_range(0.0, 1_048_576.0, 128.0);
    rate_spin.set_value(0.0);
    rate_spin.set_tooltip_text(Some(
        "Se pasa a yt-dlp como --limit-rate N K. Un valor de 0 desactiva el límite.",
    ));

    let trim_start_label = field_label("Recortar desde (HH:MM:SS o segundos):");
    let trim_start_entry = gtk::Entry::builder()
        .placeholder_text("ej. 00:01:30")
        .hexpand(true)
        .build();
    trim_start_entry.add_css_class("entry-field");
    let trim_end_label = field_label("Recortar hasta (opcional):");
    let trim_end_entry = gtk::Entry::builder()
        .placeholder_text("ej. 00:05:00")
        .hexpand(true)
        .build();
    trim_end_entry.add_css_class("entry-field");

    let split_chapters_check =
        gtk::CheckButton::with_label("Separar en archivos distintos por capítulos");
    split_chapters_check.set_tooltip_text(Some(
        "Usa --split-chapters de yt-dlp y un nombre de archivo con el número y título de cada capítulo.",
    ));
    let trim_note = muted_label(
        "El recorte usa --download-sections con cortes en fotogramas clave. Si el video no tiene capítulos, la opción de separar no cambia nada.",
    );

    naming_grid.attach(&filename_label, 0, 0, 1, 1);
    naming_grid.attach(&filename_entry, 1, 0, 2, 1);
    naming_grid.attach(&rate_label, 0, 1, 1, 1);
    naming_grid.attach(&rate_spin, 1, 1, 1, 1);
    naming_grid.attach(&trim_start_label, 0, 2, 1, 1);
    naming_grid.attach(&trim_start_entry, 1, 2, 2, 1);
    naming_grid.attach(&trim_end_label, 0, 3, 1, 1);
    naming_grid.attach(&trim_end_entry, 1, 3, 2, 1);
    naming_grid.attach(&split_chapters_check, 0, 4, 3, 1);
    naming_grid.attach(&trim_note, 0, 5, 3, 1);
    naming_card.append(&naming_grid);
    page.append(&naming_card);

    let maintenance = gtk::Box::new(gtk::Orientation::Vertical, 8);
    maintenance.add_css_class("card");
    maintenance.set_margin_top(12);
    maintenance.append(&section_title("Mantenimiento"));
    let ytdlp_status_label = muted_label("yt-dlp: comprobando…");
    maintenance.append(&ytdlp_status_label);
    let update_note = muted_label(
        "Actualiza yt-dlp según cómo esté instalado: con pipx, con su actualizador propio o con el gestor de paquetes del sistema. La ventana mostrará el progreso y el resultado.",
    );
    maintenance.append(&update_note);
    let update_ytdlp_btn = gtk::Button::with_label("Actualizar yt-dlp");
    style_secondary(&update_ytdlp_btn);
    update_ytdlp_btn.set_halign(gtk::Align::Start);
    update_ytdlp_btn.set_tooltip_text(Some("Actualizar yt-dlp a la última versión disponible"));
    maintenance.append(&update_ytdlp_btn);
    page.append(&maintenance);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    actions.set_margin_top(12);
    let close_btn = gtk::Button::with_label("Cerrar");
    close_btn.add_css_class("primary");
    close_btn.set_size_request(120, 44);
    actions.append(&close_btn);
    page.append(&actions);

    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_hexpand(true);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&page));
    window.set_child(Some(&scroll));

    ui_builder.format_entry = Some(format_entry);
    ui_builder.subs_check = Some(subs_check);
    ui_builder.thumb_check = Some(thumb_check);
    ui_builder.meta_check = Some(meta_check);
    ui_builder.localized_check = Some(localized_check);
    ui_builder.sponsor_check = Some(sponsor_check);
    ui_builder.playlist_check = Some(playlist_check);
    ui_builder.sublangs_entry = Some(sublangs_entry);
    ui_builder.aria2_check = Some(aria2_check);
    ui_builder.conn_spin = Some(conn_spin);
    ui_builder.concurrent_spin = Some(concurrent_spin);
    ui_builder.existing_dd = Some(existing_dd);
    ui_builder.notifications_check = Some(notifications_check);
    ui_builder.filename_entry = Some(filename_entry);
    ui_builder.rate_spin = Some(rate_spin);
    ui_builder.trim_start_entry = Some(trim_start_entry);
    ui_builder.trim_end_entry = Some(trim_end_entry);
    ui_builder.split_chapters_check = Some(split_chapters_check);
    ui_builder.ytdlp_status_label = Some(ytdlp_status_label);
    ui_builder.update_ytdlp_btn = Some(update_ytdlp_btn);
    ui_builder.extra_entry = Some(extra_entry);
    ui_builder.settings_close_btn = Some(close_btn);
    ui_builder.settings_window = Some(window.clone());

    window
}

fn subscription_status_text(sub: &subscriptions::Subscription) -> String {
    if let Some(err) = sub.last_error.as_deref().filter(|err| !err.trim().is_empty()) {
        format!("Error: {}", summarize_error(err))
    } else if let Some(last) = sub.last_checked {
        format!("Última comprobación: {}", schedule::format_local_datetime(last))
    } else {
        "Pendiente de primera comprobación".to_string()
    }
}

fn refresh_subscriptions(ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>) {
    while let Some(child) = ui.subs_list.first_child() {
        ui.subs_list.remove(&child);
    }
    let items = state.borrow().subscriptions.items.clone();
    ui.subs_empty.set_visible(items.is_empty());
    for sub in items {
        let row = gtk::ListBoxRow::new();
        row.set_activatable(false);
        row.set_margin_bottom(8);

        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        card.add_css_class("card");

        let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let name_text = if sub.name.trim().is_empty() {
            sub.url.clone()
        } else {
            sub.name.clone()
        };
        let name_label = gtk::Label::new(None);
        name_label.set_markup(&format!("<b>{}</b>", escape_markup(&name_text)));
        name_label.set_xalign(0.0);
        name_label.set_hexpand(true);
        name_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let status_label = gtk::Label::new(Some(&subscription_status_text(&sub)));
        status_label.add_css_class("detail-label");
        status_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        status_label.set_max_width_chars(48);
        top.append(&name_label);
        top.append(&status_label);
        card.append(&top);

        let url_label = gtk::Label::new(Some(&sub.url));
        url_label.set_xalign(0.0);
        url_label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        url_label.add_css_class("muted");
        card.append(&url_label);

        let controls = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let enabled_check = gtk::CheckButton::with_label("Activa");
        enabled_check.set_active(sub.enabled);
        let interval_label = muted_label(&format!("Cada {} h", (sub.interval_minutes / 60).max(1)));
        interval_label.set_hexpand(true);
        interval_label.set_xalign(0.0);
        let check_btn = gtk::Button::with_label("Comprobar ahora");
        style_secondary(&check_btn);
        let delete_btn = gtk::Button::with_label("Eliminar");
        style_secondary(&delete_btn);
        controls.append(&enabled_check);
        controls.append(&interval_label);
        controls.append(&check_btn);
        controls.append(&delete_btn);
        card.append(&controls);
        row.set_child(Some(&card));
        ui.subs_list.append(&row);

        {
            let state_c = state.clone();
            let id = sub.id;
            enabled_check.connect_toggled(move |check| {
                let mut st = state_c.borrow_mut();
                if let Some(item) = st.subscriptions.get_mut(id) {
                    item.enabled = check.is_active();
                }
                st.subscriptions.save();
            });
        }
        {
            let state_c = state.clone();
            let id = sub.id;
            check_btn.connect_clicked(move |_| {
                spawn_subscription_check(&state_c, id);
            });
        }
        {
            let ui_c = ui.clone();
            let state_c = state.clone();
            let id = sub.id;
            delete_btn.connect_clicked(move |_| {
                {
                    let mut st = state_c.borrow_mut();
                    st.subscription_checks.remove(&id);
                    st.subscriptions.remove(id);
                    st.subscriptions.save();
                }
                refresh_subscriptions(&ui_c, &state_c);
            });
        }
    }
}

fn spawn_subscription_check(state: &Rc<RefCell<AppState>>, id: u64) {
    let (url, settings, sender) = {
        let mut st = state.borrow_mut();
        let url = match st.subscriptions.get(id) {
            Some(sub) => sub.url.trim().to_string(),
            None => return,
        };
        if url.is_empty() {
            return;
        }
        if !st.subscription_checks.insert(id) {
            return;
        }
        (url, st.settings.clone(), st.sender.clone())
    };
    let (cookies_file, cookies_browser) = match prepare_cookies_for_settings(&settings) {
        Ok(values) => values,
        Err(err) => {
            let _ = sender.send(Event::SubscriptionChecked {
                id,
                result: Err(err),
            });
            return;
        }
    };
    let extra_args = split_extra_args(&settings.extra_args);
    let has_node = ytdlp::node_supported();
    std::thread::spawn(move || {
        let result = ytdlp::extract_playlist(
            &url,
            cookies_file.as_deref(),
            cookies_browser.as_deref(),
            &extra_args,
            has_node,
        );
        let _ = sender.send(Event::SubscriptionChecked { id, result });
    });
}

fn check_due_subscriptions(state: &Rc<RefCell<AppState>>) {
    let now = schedule::local_now();
    let ids = {
        let st = state.borrow();
        st.subscriptions.due_ids(now)
    };
    for id in ids {
        spawn_subscription_check(state, id);
    }
}

fn enqueue_subscription_entries(
    ui: &Rc<Ui>,
    state: &Rc<RefCell<AppState>>,
    id: u64,
    entries: &[ytdlp::PlaylistEntry],
    name: &str,
) {
    let settings = state.borrow().settings.clone();
    let fail = |message: String| {
        let mut st = state.borrow_mut();
        if let Some(sub) = st.subscriptions.get_mut(id) {
            sub.last_error = Some(message);
        }
        st.subscriptions.save();
    };
    if settings.destination.trim().is_empty() {
        fail("Falta la carpeta de destino para descargar videos nuevos.".to_string());
        return;
    }
    let folder_name = if name.trim().is_empty() {
        format!("Suscripción {id}")
    } else {
        ytdlp::sanitize_folder_name(name)
    };
    let folder = PathBuf::from(&settings.destination).join(&folder_name);
    if let Err(err) = std::fs::create_dir_all(&folder) {
        fail(format!("No se pudo crear la carpeta de la suscripción: {err}"));
        return;
    }
    let (cookies_file, cookies_browser) = match prepare_cookies_for_settings(&settings) {
        Ok(values) => values,
        Err(err) => {
            fail(err);
            return;
        }
    };
    let preset = Preset::from_index(settings.preset_index);
    let extra_args = split_extra_args(&settings.extra_args);
    let has_node = ytdlp::node_supported();
    let template = build_request_template(
        &settings,
        folder.clone(),
        preset,
        cookies_file,
        cookies_browser,
        extra_args,
        has_node,
        false,
        None,
    );
    let group_title = folder_name;
    let group_id = {
        let mut st = state.borrow_mut();
        st.next_group_id += 1;
        st.next_group_id
    };
    let destination = folder.to_string_lossy().to_string();
    for entry in entries {
        let mut job = new_pending_job(
            state,
            entry.url.clone(),
            &template,
            preset,
            destination.clone(),
        );
        job.group_id = group_id;
        job.group_title = group_title.clone();
        register_job(ui, state, job, false, entry.title.clone(), entry.channel.clone());
    }
    pump_queue(ui, state);
}

fn build_subscriptions_page(ui_builder: &mut UiBuilder) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(28);
    page.set_margin_bottom(28);
    page.set_margin_start(28);
    page.set_margin_end(28);

    let title = page_title("Suscripciones");
    title.set_margin_bottom(8);
    page.append(&title);
    let intro = muted_label(
        "Añade canales o listas de reproducción para comprobarlos periódicamente. La primera comprobación registra los videos existentes sin descargarlos; a partir de ahí se pondrán en cola solo los nuevos, con la configuración actual.",
    );
    intro.set_margin_bottom(14);
    page.append(&intro);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("card");
    card.append(&section_title("Añadir suscripción"));

    let url_label = field_label("Enlace del canal, lista o video:");
    card.append(&url_label);
    let subs_url_entry = gtk::Entry::builder()
        .placeholder_text("https://www.youtube.com/@canal o https://…/playlist?list=…")
        .hexpand(true)
        .build();
    subs_url_entry.add_css_class("entry-field");
    card.append(&subs_url_entry);

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let name_entry = gtk::Entry::builder()
        .placeholder_text("Nombre (opcional)")
        .hexpand(true)
        .build();
    name_entry.add_css_class("entry-field");
    let interval_label = field_label("Cada (horas):");
    let interval_spin = gtk::SpinButton::with_range(1.0, 168.0, 1.0);
    interval_spin.set_value(6.0);
    let add_btn = gtk::Button::with_label("Añadir suscripción");
    add_btn.add_css_class("primary");
    row.append(&name_entry);
    row.append(&interval_label);
    row.append(&interval_spin);
    row.append(&add_btn);
    card.append(&row);
    let note = muted_label(
        "Las comprobaciones usan yt-dlp con las cookies y opciones actuales. Si hay videos nuevos se añaden a la cola en una carpeta con el nombre de la suscripción.",
    );
    card.append(&note);
    page.append(&card);

    let list_title = section_title("Tus suscripciones");
    list_title.set_margin_top(18);
    list_title.set_margin_bottom(8);
    page.append(&list_title);

    let subs_list = gtk::ListBox::new();
    subs_list.set_selection_mode(gtk::SelectionMode::None);
    subs_list.set_hexpand(true);
    page.append(&subs_list);

    let subs_empty = gtk::Label::new(Some(
        "No hay suscripciones todavía. Añade un canal o una lista para vigilar videos nuevos.",
    ));
    subs_empty.set_xalign(0.0);
    subs_empty.add_css_class("muted");
    subs_empty.set_margin_start(4);
    subs_empty.set_margin_top(6);
    page.append(&subs_empty);

    ui_builder.subs_url_entry = Some(subs_url_entry);
    ui_builder.subs_name_entry = Some(name_entry);
    ui_builder.subs_interval_spin = Some(interval_spin);
    ui_builder.subs_add_btn = Some(add_btn);
    ui_builder.subs_list = Some(subs_list);
    ui_builder.subs_empty = Some(subs_empty);
    page
}

fn build_history_page(ui_builder: &mut UiBuilder) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(28);
    page.set_margin_bottom(28);
    page.set_margin_start(28);
    page.set_margin_end(28);

    let title = page_title("Historial de descargas");
    title.set_margin_bottom(10);
    page.append(&title);

    let search_label = field_label("Buscar en el historial");
    search_label.set_margin_bottom(6);
    page.append(&search_label);

    let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let hist_search = gtk::Entry::builder()
        .placeholder_text("Título o enlace")
        .hexpand(true)
        .build();
    hist_search.add_css_class("entry-field");
    hist_search.set_size_request(-1, 46);
    let refresh_btn = gtk::Button::with_label("Actualizar");
    style_secondary(&refresh_btn);
    refresh_btn.set_size_request(-1, 46);
    let clear_btn = gtk::Button::with_label("Borrar todo");
    style_secondary(&clear_btn);
    clear_btn.set_size_request(-1, 46);
    search_row.append(&hist_search);
    search_row.append(&refresh_btn);
    search_row.append(&clear_btn);
    page.append(&search_row);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");
    card.set_vexpand(true);
    card.set_margin_top(14);

    let hist_stack = gtk::Stack::new();
    hist_stack.set_vexpand(true);
    hist_stack.set_hexpand(true);

    let empty_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    empty_box.set_valign(gtk::Align::Center);
    empty_box.set_halign(gtk::Align::Center);
    empty_box.set_vexpand(true);
    let empty_title = gtk::Label::new(None);
    empty_title.set_markup("<b>Todavía no hay descargas registradas</b>");
    empty_title.add_css_class("section-title");
    let empty_subtitle = muted_label("Cuando descargues un video, aparecerá aquí.");
    let empty_btn = gtk::Button::with_label("Ir a Descargar");
    empty_btn.add_css_class("primary");
    empty_btn.set_halign(gtk::Align::Center);
    empty_btn.set_margin_top(6);
    empty_box.append(&empty_title);
    empty_box.append(&empty_subtitle);
    empty_box.append(&empty_btn);

    let hist_list = gtk::ListBox::new();
    hist_list.set_selection_mode(gtk::SelectionMode::None);
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    scroll.set_child(Some(&hist_list));

    hist_stack.add_named(&empty_box, Some("empty"));
    hist_stack.add_named(&scroll, Some("list"));
    hist_stack.set_visible_child_name("empty");
    card.append(&hist_stack);
    page.append(&card);

    ui_builder.hist_list = Some(hist_list);
    ui_builder.hist_stack = Some(hist_stack);
    ui_builder.hist_search = Some(hist_search);
    ui_builder.hist_refresh_btn = Some(refresh_btn);
    ui_builder.hist_clear_btn = Some(clear_btn);
    ui_builder.hist_empty_btn = Some(empty_btn);
    page
}

fn build_cookies_page(ui_builder: &mut UiBuilder) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(28);
    page.set_margin_bottom(28);
    page.set_margin_start(28);
    page.set_margin_end(28);

    let title = page_title("Galletas (cookies)");
    title.set_margin_bottom(8);
    page.append(&title);

    let intro = muted_label(
        "Sirven para videos privados, con restricción de edad o que requieren iniciar sesión. Usa una de estas dos opciones.",
    );
    intro.set_margin_bottom(14);
    page.append(&intro);

    let file_card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    file_card.add_css_class("card");
    file_card.append(&section_title("Desde un archivo"));
    file_card.append(&field_label("cookies.txt (formato Netscape)"));

    let file_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let cookies_entry = gtk::Entry::builder()
        .placeholder_text("Ruta al archivo")
        .hexpand(true)
        .build();
    cookies_entry.add_css_class("entry-field");
    cookies_entry.set_size_request(-1, 46);
    let choose_btn = gtk::Button::with_label("Elegir…");
    style_secondary(&choose_btn);
    choose_btn.set_size_request(-1, 46);
    let clear_btn = gtk::Button::with_label("Quitar");
    style_secondary(&clear_btn);
    clear_btn.set_size_request(-1, 46);
    file_row.append(&cookies_entry);
    file_row.append(&choose_btn);
    file_row.append(&clear_btn);
    file_card.append(&file_row);
    page.append(&file_card);

    let browser_card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    browser_card.add_css_class("card");
    browser_card.set_margin_top(14);
    browser_card.append(&section_title("Desde un navegador"));
    browser_card.append(&field_label("Navegador"));

    let browser_dd = gtk::DropDown::from_strings(BROWSER_LABELS);
    browser_dd.set_halign(gtk::Align::Start);
    browser_dd.set_size_request(140, 42);
    browser_card.append(&browser_dd);

    browser_card.append(&field_label("Perfil (opcional)"));
    let profile_entry = gtk::Entry::builder()
        .placeholder_text("ej. default-release, o ruta al perfil")
        .hexpand(true)
        .build();
    profile_entry.add_css_class("entry-field");
    profile_entry.set_tooltip_text(Some(
        "Se pasa a yt-dlp como navegador:perfil. Déjalo vacío para usar el perfil predeterminado.",
    ));
    browser_card.append(&profile_entry);

    let note = muted_label(
        "Usa una sola opción: si indicas un archivo, se usa en lugar del navegador. Se aceptan cookies.txt en formato Netscape y archivos JSON exportados por extensiones (se convierten automáticamente). Si la extracción del navegador falla, cierra el navegador e inténtalo de nuevo. En navegadores Chromium es necesario el módulo Python secretstorage: instálalo con pipx inject yt-dlp secretstorage si usas yt-dlp de pipx, o con el paquete python3-secretstorage del sistema; la barra lateral indica si falta y el botón Instalar requisitos puede añadirlo.",
    );
    note.set_margin_top(4);
    browser_card.append(&note);
    page.append(&browser_card);

    ui_builder.cookies_entry = Some(cookies_entry);
    ui_builder.cookie_choose_btn = Some(choose_btn);
    ui_builder.cookie_clear_btn = Some(clear_btn);
    ui_builder.browser_dd = Some(browser_dd);
    ui_builder.profile_entry = Some(profile_entry);
    page
}

fn wrap_scrolled(page: &gtk::Box) -> gtk::ScrolledWindow {
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    scroll.set_child(Some(page));
    scroll
}

fn build_ui(app: &gtk::Application) {
    gtk::Window::set_default_icon_name("deoiindlp");
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(true);
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_data(APP_CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let mut builder = UiBuilder::default();
    let sidebar = build_sidebar(&mut builder);
    let download_page = build_download_page(&mut builder);
    let history_page = build_history_page(&mut builder);
    let subscriptions_page = build_subscriptions_page(&mut builder);
    let cookies_page = build_cookies_page(&mut builder);
    build_add_download_window(&mut builder);
    build_settings_window(&mut builder);

    let download_scroll = wrap_scrolled(&download_page);
    let subscriptions_scroll = wrap_scrolled(&subscriptions_page);
    let cookies_scroll = wrap_scrolled(&cookies_page);

    let stack = gtk::Stack::new();
    stack.add_named(&download_scroll, Some("download"));
    stack.add_named(&history_page, Some("history"));
    stack.add_named(&subscriptions_scroll, Some("subscriptions"));
    stack.add_named(&cookies_scroll, Some("cookies"));
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_visible_child_name("download");

    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.add_css_class("app-root");
    root.append(&sidebar);
    root.append(&stack);

    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(true);
    let settings_btn = icon_button("preferences-system-symbolic", "Configuración");
    settings_btn.set_valign(gtk::Align::Center);
    header.pack_end(&settings_btn);
    builder.settings_btn = Some(settings_btn);

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(APP_TITLE)
        .default_width(1120)
        .default_height(820)
        .build();
    window.set_titlebar(Some(&header));
    window.set_child(Some(&root));

    let aria_available = ytdlp::aria2c_available();

    let ui = Rc::new(Ui {
        window: window.clone(),
        stack,
        nav_download: builder.nav_download.take().unwrap(),
        nav_history: builder.nav_history.take().unwrap(),
        nav_subscriptions: builder.nav_subscriptions.take().unwrap(),
        nav_cookies: builder.nav_cookies.take().unwrap(),
        url_view: builder.url_view.take().unwrap(),
        dest_entry: builder.dest_entry.take().unwrap(),
        preset_dd: builder.preset_dd.take().unwrap(),
        format_entry: builder.format_entry.take().unwrap(),
        aria2_check: builder.aria2_check.take().unwrap(),
        conn_spin: builder.conn_spin.take().unwrap(),
        sponsor_check: builder.sponsor_check.take().unwrap(),
        subs_check: builder.subs_check.take().unwrap(),
        thumb_check: builder.thumb_check.take().unwrap(),
        meta_check: builder.meta_check.take().unwrap(),
        localized_check: builder.localized_check.take().unwrap(),
        playlist_check: builder.playlist_check.take().unwrap(),
        sublangs_entry: builder.sublangs_entry.take().unwrap(),
        extra_entry: builder.extra_entry.take().unwrap(),
        concurrent_spin: builder.concurrent_spin.take().unwrap(),
        existing_dd: builder.existing_dd.take().unwrap(),
        notifications_check: builder.notifications_check.take().unwrap(),
        filename_entry: builder.filename_entry.take().unwrap(),
        split_chapters_check: builder.split_chapters_check.take().unwrap(),
        trim_start_entry: builder.trim_start_entry.take().unwrap(),
        trim_end_entry: builder.trim_end_entry.take().unwrap(),
        rate_spin: builder.rate_spin.take().unwrap(),
        schedule_check: builder.schedule_check.take().unwrap(),
        schedule_date_entry: builder.schedule_date_entry.take().unwrap(),
        schedule_time_entry: builder.schedule_time_entry.take().unwrap(),
        paste_btn: builder.paste_btn.take().unwrap(),
        ytdlp_status_label: builder.ytdlp_status_label.take().unwrap(),
        update_ytdlp_btn: builder.update_ytdlp_btn.take().unwrap(),
        subs_url_entry: builder.subs_url_entry.take().unwrap(),
        subs_name_entry: builder.subs_name_entry.take().unwrap(),
        subs_interval_spin: builder.subs_interval_spin.take().unwrap(),
        subs_add_btn: builder.subs_add_btn.take().unwrap(),
        subs_list: builder.subs_list.take().unwrap(),
        subs_empty: builder.subs_empty.take().unwrap(),
        cookies_entry: builder.cookies_entry.take().unwrap(),
        browser_dd: builder.browser_dd.take().unwrap(),
        profile_entry: builder.profile_entry.take().unwrap(),
        add_download_btn: builder.add_download_btn.take().unwrap(),
        add_submit_btn: builder.download_btn.take().unwrap(),
        add_window: builder.add_window.take().unwrap(),
        settings_btn: builder.settings_btn.take().unwrap(),
        settings_window: builder.settings_window.take().unwrap(),
        dl_list: builder.dl_list.take().unwrap(),
        dl_empty: builder.dl_empty.take().unwrap(),
        hist_list: builder.hist_list.take().unwrap(),
        hist_stack: builder.hist_stack.take().unwrap(),
        hist_search: builder.hist_search.take().unwrap(),
        format_btn: builder.format_btn.take().unwrap(),
        req_ytdlp_label: builder.req_ytdlp_label.take().unwrap(),
        req_tools_label: builder.req_tools_label.take().unwrap(),
        req_state_label: builder.req_state_label.take().unwrap(),
        install_req_btn: builder.install_req_btn.take().unwrap(),
        install_in_progress: Cell::new(false),
    });

    ui.add_window.set_transient_for(Some(&ui.window));
    ui.settings_window.set_transient_for(Some(&ui.window));
    {
        let settings_window = ui.settings_window.clone();
        ui.settings_btn.connect_clicked(move |_| {
            settings_window.present();
        });
    }
    {
        let settings_window = ui.settings_window.clone();
        builder
            .settings_close_btn
            .take()
            .unwrap()
            .connect_clicked(move |_| {
                settings_window.close();
            });
    }
    refresh_requirements(&ui);
    {
        let ui_c = ui.clone();
        ui.install_req_btn.connect_clicked(move |_| {
            show_install_requirements(&ui_c);
        });
    }
    {
        let ui_c = ui.clone();
        ui.update_ytdlp_btn.connect_clicked(move |_| {
            show_update_ytdlp(&ui_c);
        });
    }
    {
        use gtk::gio::prelude::ActionMapExt;
        let window_c = window.clone();
        let focus_action = gtk::gio::SimpleAction::new("focus", None);
        focus_action.connect_activate(move |_, _| {
            window_c.unminimize();
            window_c.present();
        });
        app.add_action(&focus_action);
    }

    // Apply loaded settings to widgets.
    let settings = Settings::load();
    ui.dest_entry.set_text(&settings.destination);
    ui.preset_dd
        .set_selected(settings.preset_index.min(Preset::LABELS.len() as u32 - 1));
    ui.format_entry.set_text(&settings.format_override);
    ui.aria2_check.set_active(settings.use_aria2c && aria_available);
    ui.aria2_check.set_sensitive(aria_available);
    ui.conn_spin.set_value(settings.aria2c_connections.clamp(1, 32) as f64);
    ui.sponsor_check.set_active(settings.sponsorblock);
    ui.subs_check.set_active(settings.subtitles);
    ui.thumb_check.set_active(settings.thumbnail);
    ui.meta_check.set_active(settings.embed_metadata);
    ui.localized_check.set_active(settings.localized_metadata);
    ui.playlist_check.set_active(settings.playlist);
    ui.sublangs_entry.set_text(&settings.sub_langs);
    ui.extra_entry.set_text(&settings.extra_args);
    ui.concurrent_spin
        .set_value(settings.max_concurrent.clamp(1, 10) as f64);
    ui.existing_dd
        .set_selected(settings.existing_file_policy.index());
    ui.notifications_check.set_active(settings.notifications);
    ui.filename_entry.set_text(if settings.filename_template.trim().is_empty() {
        DEFAULT_OUTPUT_TEMPLATE
    } else {
        &settings.filename_template
    });
    ui.split_chapters_check.set_active(settings.split_chapters);
    ui.trim_start_entry.set_text(&settings.trim_start);
    ui.trim_end_entry.set_text(&settings.trim_end);
    ui.rate_spin.set_value(settings.rate_limit_kib as f64);
    let (schedule_date, schedule_time) =
        schedule::split_local_datetime(schedule::local_now().saturating_add(300));
    ui.schedule_date_entry.set_text(&schedule_date);
    ui.schedule_time_entry.set_text(&schedule_time);
    ui.cookies_entry.set_text(&settings.cookies_file);
    ui.browser_dd
        .set_selected(settings.browser_index.min(BROWSER_LABELS.len() as u32 - 1));
    ui.profile_entry.set_text(&settings.browser_profile);

    let history = History::open_default()
        .or_else(|_| History::open_in_memory())
        .expect("no se pudo abrir el historial");
    let (sender, receiver) = mpsc::channel();
    let state = Rc::new(RefCell::new(AppState {
        next_id: 0,
        next_group_id: 0,
        running: 0,
        pending: VecDeque::new(),
        paused: Vec::new(),
        running_jobs: HashMap::new(),
        jobs: HashMap::new(),
        groups: HashMap::new(),
        thumbs_pending: HashSet::new(),
        thumbs_failed: HashSet::new(),
        pending_expansions: 0,
        history,
        settings,
        subscriptions: SubscriptionsStore::load(),
        subscription_checks: HashSet::new(),
        next_preview_id: 0,
        preview_windows: HashMap::new(),
        sender,
    }));

    // Apply settings changes to the current queue while the app is running.
    {
        let checks = [
            &ui.subs_check,
            &ui.thumb_check,
            &ui.meta_check,
            &ui.localized_check,
            &ui.sponsor_check,
            &ui.playlist_check,
            &ui.aria2_check,
            &ui.notifications_check,
            &ui.split_chapters_check,
        ];
        for check in checks {
            wire_live_toggle(check, &ui, &state);
        }
        let entries = [
            &ui.sublangs_entry,
            &ui.format_entry,
            &ui.extra_entry,
            &ui.filename_entry,
            &ui.trim_start_entry,
            &ui.trim_end_entry,
        ];
        for entry in entries {
            wire_live_entry(entry, &ui, &state);
        }
        let spins = [&ui.conn_spin, &ui.concurrent_spin, &ui.rate_spin];
        for spin in spins {
            wire_live_spin(spin, &ui, &state);
        }
        let ui_c = ui.clone();
        let state_c = state.clone();
        ui.existing_dd.connect_selected_notify(move |_| {
            apply_ui_settings(&ui_c, &state_c);
        });
    }

    // Sidebar navigation.
    {
        let ui_c = ui.clone();
        ui.nav_download.connect_clicked(move |_| {
            ui_c.show_page("download");
        });
        let ui_c = ui.clone();
        let state_c = state.clone();
        ui.nav_history.connect_clicked(move |_| {
            refresh_history(&ui_c, &state_c);
            ui_c.show_page("history");
        });
        let ui_c = ui.clone();
        let state_c = state.clone();
        ui.nav_subscriptions.connect_clicked(move |_| {
            refresh_subscriptions(&ui_c, &state_c);
            ui_c.show_page("subscriptions");
        });
        let ui_c = ui.clone();
        ui.nav_cookies.connect_clicked(move |_| {
            ui_c.show_page("cookies");
        });
        let ui_c = ui.clone();
        let state_c = state.clone();
        ui.subs_add_btn.connect_clicked(move |_| {
            let url = ui_c.subs_url_entry.text().trim().to_string();
            if url.is_empty() {
                show_error(
                    &ui_c.window,
                    "Falta el enlace",
                    "Escribe el enlace del canal o de la lista que quieres vigilar.",
                );
                return;
            }
            if !url.starts_with("http://") && !url.starts_with("https://") {
                show_error(
                    &ui_c.window,
                    "Enlace no válido",
                    "El enlace debe empezar por http:// o https://.",
                );
                return;
            }
            let name = ui_c.subs_name_entry.text().trim().to_string();
            let hours = ui_c.subs_interval_spin.value_as_int().max(1) as u64;
            let new_id = {
                let mut st = state_c.borrow_mut();
                let id = st
                    .subscriptions
                    .add(&url, &name, hours.saturating_mul(60));
                st.subscriptions.save();
                id
            };
            ui_c.subs_url_entry.set_text("");
            ui_c.subs_name_entry.set_text("");
            refresh_subscriptions(&ui_c, &state_c);
            spawn_subscription_check(&state_c, new_id);
        });
        let ui_c = ui.clone();
        builder.hist_empty_btn.take().unwrap().connect_clicked(move |_| {
            ui_c.show_page("download");
        });
        let add_window = ui.add_window.clone();
        ui.add_download_btn.connect_clicked(move |_| {
            add_window.present();
        });
        let add_window = ui.add_window.clone();
        builder
            .add_cancel_btn
            .take()
            .unwrap()
            .connect_clicked(move |_| {
                add_window.close();
            });
        ui.show_page("download");
    }

    // Destination folder chooser.
    {
        let dest_entry = ui.dest_entry.clone();
        let window = ui.window.clone();
        builder
            .choose_dest_btn
            .take()
            .unwrap()
            .connect_clicked(move |_| {
                let dialog = gtk::FileDialog::new();
                dialog.set_title("Elegir carpeta de destino");
                dialog.set_accept_label(Some("Seleccionar"));
                let current = PathBuf::from(dest_entry.text().trim());
                if current.is_dir() {
                    dialog.set_initial_folder(Some(&gtk::gio::File::for_path(&current)));
                }
                let dest_c = dest_entry.clone();
                dialog.select_folder(
                    Some(&window),
                    None::<&gtk::gio::Cancellable>,
                    move |result| {
                        if let Ok(file) = result {
                            if let Some(path) = file.path() {
                                dest_c.set_text(&path.to_string_lossy());
                            }
                        }
                    },
                );
            });
    }

    // Clear URL field.
    {
        let url_view = ui.url_view.clone();
        builder.clear_btn.take().unwrap().connect_clicked(move |_| {
            url_view.buffer().set_text("");
        });
    }

    // Paste URLs from clipboard and accept dragged links.
    {
        let ui_c = ui.clone();
        ui.paste_btn.connect_clicked(move |_| {
            paste_urls_from_clipboard(&ui_c);
        });
        attach_url_drop_target(&ui.add_window, &ui, false);
        attach_url_drop_target(&ui.window, &ui, true);
    }

    // Schedule controls.
    {
        let date_entry = ui.schedule_date_entry.clone();
        let time_entry = ui.schedule_time_entry.clone();
        let check = ui.schedule_check.clone();
        check.connect_toggled(move |button| {
            let active = button.is_active();
            date_entry.set_sensitive(active);
            time_entry.set_sensitive(active);
        });
    }

    // Cookie file chooser / clear.
    {
        let cookies_entry = ui.cookies_entry.clone();
        let browser_dd = ui.browser_dd.clone();
        let window = ui.window.clone();
        builder
            .cookie_choose_btn
            .take()
            .unwrap()
            .connect_clicked(move |_| {
                let dialog = gtk::FileDialog::new();
                dialog.set_title("Elegir archivo de cookies");
                dialog.set_accept_label(Some("Abrir"));
                let filter = gtk::FileFilter::new();
                filter.set_name(Some("Archivos de cookies (*.txt, *.json)"));
                filter.add_pattern("*.txt");
                filter.add_pattern("*.json");
                dialog.set_default_filter(Some(&filter));
                let entry_c = cookies_entry.clone();
                let browser_c = browser_dd.clone();
                dialog.open(
                    Some(&window),
                    None::<&gtk::gio::Cancellable>,
                    move |result| {
                        if let Ok(file) = result {
                            if let Some(path) = file.path() {
                                browser_c.set_selected(0);
                                entry_c.set_text(&path.to_string_lossy());
                            }
                        }
                    },
                );
            });
        let cookies_entry = ui.cookies_entry.clone();
        builder
            .cookie_clear_btn
            .take()
            .unwrap()
            .connect_clicked(move |_| {
                cookies_entry.set_text("");
            });

        let browser_dd = ui.browser_dd.clone();
        ui.cookies_entry.connect_changed(move |entry| {
            if !entry.text().trim().is_empty() {
                browser_dd.set_selected(0);
            }
        });
        let cookies_entry = ui.cookies_entry.clone();
        ui.browser_dd.connect_selected_notify(move |dropdown| {
            if dropdown.selected() != 0 {
                cookies_entry.set_text("");
            }
        });
    }

    // History search, refresh and clear.
    {
        let ui_c = ui.clone();
        let state_c = state.clone();
        ui.hist_search.connect_changed(move |_| {
            refresh_history(&ui_c, &state_c);
        });

        let ui_c = ui.clone();
        let state_c = state.clone();
        builder
            .hist_refresh_btn
            .take()
            .unwrap()
            .connect_clicked(move |_| {
                refresh_history(&ui_c, &state_c);
            });

        let ui_c = ui.clone();
        let state_c = state.clone();
        let window = ui.window.clone();
        builder
            .hist_clear_btn
            .take()
            .unwrap()
            .connect_clicked(move |_| {
                let dialog = gtk::AlertDialog::builder()
                    .message("¿Borrar todo el historial?")
                    .detail("Solo se borran los registros; los archivos descargados no se tocan.")
                    .buttons(["Cancelar", "Borrar todo"])
                    .cancel_button(0)
                    .default_button(0)
                    .build();
                let ui_d = ui_c.clone();
                let state_d = state_c.clone();
                dialog.choose(
                    Some(&window),
                    None::<&gtk::gio::Cancellable>,
                    move |result| {
                        if let Ok(choice) = result {
                            if choice == 1 {
                                {
                                    let st = state_d.borrow();
                                    let _ = st.history.clear();
                                }
                                if let Ok(entries) = std::fs::read_dir(thumbs_cache_dir()) {
                                    for entry in entries.flatten() {
                                        let name = entry.file_name();
                                        if name.to_string_lossy().starts_with("hist-") {
                                            let _ = std::fs::remove_file(entry.path());
                                        }
                                    }
                                }
                                refresh_history(&ui_d, &state_d);
                            }
                        }
                    },
                );
            });
    }

    // Analyze formats.
    {
        let ui_c = ui.clone();
        let state_c = state.clone();
        ui.format_btn.connect_clicked(move |_| {
            let urls = ui_c.urls();
            let Some(url) = urls.first().cloned() else {
                show_error(
                    &ui_c.add_window,
                    "Falta el enlace",
                    "Escribe al menos una URL antes de analizar los formatos.",
                );
                return;
            };
            let settings = collect_settings(&ui_c);
            let sender = state_c.borrow().sender.clone();
            ui_c.format_btn.set_sensitive(false);
            ui_c.format_btn.set_label("Analizando…");
            std::thread::spawn(move || {
                let cookies_file = cookies_file_value(&settings);
                let browser = cookies_browser_value(&settings);
                let extra = split_extra_args(&settings.extra_args);
                let result = analyze_formats(
                    &url,
                    cookies_file.as_deref(),
                    browser.as_deref(),
                    &extra,
                    ytdlp::node_supported(),
                );
                let _ = sender.send(Event::Formats { url, result });
            });
        });
    }

    // Start downloads.
    {
        let ui_c = ui.clone();
        let state_c = state.clone();
        let download_btn = ui.add_submit_btn.clone();
        download_btn.connect_clicked(move |_| {
            let urls = ui_c.urls();
            if urls.is_empty() {
                show_error(
                    &ui_c.add_window,
                    "Falta el enlace",
                    "Escribe al menos una URL para descargar.",
                );
                return;
            }
            let settings = collect_settings(&ui_c);
            if settings.destination.is_empty() {
                show_error(
                    &ui_c.add_window,
                    "Falta la carpeta de destino",
                    "Elige una carpeta donde guardar las descargas.",
                );
                return;
            }
            let dest_path = PathBuf::from(&settings.destination);
            if let Err(err) = std::fs::create_dir_all(&dest_path) {
                show_error(
                    &ui_c.add_window,
                    "No se pudo crear la carpeta de destino",
                    &format!("{}: {err}", dest_path.display()),
                );
                return;
            }
            if let Err(err) =
                ytdlp::build_download_section(&settings.trim_start, &settings.trim_end)
            {
                show_error(&ui_c.add_window, "Recorte no válido", &err);
                return;
            }
            let scheduled_at = if ui_c.schedule_check.is_active() {
                match schedule::parse_local_datetime(
                    &ui_c.schedule_date_entry.text(),
                    &ui_c.schedule_time_entry.text(),
                ) {
                    Ok(timestamp) => Some(timestamp),
                    Err(err) => {
                        show_error(&ui_c.add_window, "Programación no válida", &err);
                        return;
                    }
                }
            } else {
                None
            };
            settings.save();
            {
                let mut st = state_c.borrow_mut();
                st.settings = settings.clone();
            }

            let preset = Preset::from_index(settings.preset_index);
            let (cookies_file, cookies_browser) = match prepare_cookies_for_settings(&settings) {
                Ok(values) => values,
                Err(err) => {
                    show_error(
                        &ui_c.add_window,
                        "No se pudo usar el archivo de cookies",
                        &err,
                    );
                    return;
                }
            };
            let extra_args = split_extra_args(&settings.extra_args);
            let has_node = ytdlp::node_supported();

            let template = build_request_template(
                &settings,
                dest_path.clone(),
                preset,
                cookies_file.clone(),
                cookies_browser.clone(),
                extra_args.clone(),
                has_node,
                settings.playlist,
                scheduled_at,
            );

            let mut expand_urls = Vec::new();
            let mut direct_urls = Vec::new();
            for url in urls {
                if ytdlp::should_expand_playlist(&url, settings.playlist) {
                    expand_urls.push(url);
                } else {
                    direct_urls.push(url);
                }
            }

            for url in direct_urls {
                let job = new_pending_job(
                    &state_c,
                    url,
                    &template,
                    preset,
                    settings.destination.clone(),
                );
                register_job(
                    &ui_c,
                    &state_c,
                    job,
                    false,
                    String::new(),
                    String::new(),
                );
            }

            if expand_urls.is_empty() {
                pump_queue(&ui_c, &state_c);
                ui_c.add_window.close();
                ui_c.url_view.buffer().set_text("");
                return;
            }

            {
                let mut st = state_c.borrow_mut();
                st.pending_expansions += expand_urls.len();
            }
            ui_c.add_submit_btn.set_sensitive(false);
            ui_c.add_submit_btn.set_label("Leyendo lista…");
            pump_queue(&ui_c, &state_c);

            for url in expand_urls {
                let sender = state_c.borrow().sender.clone();
                let settings_c = settings.clone();
                let cookies_file_c = cookies_file.clone();
                let cookies_browser_c = cookies_browser.clone();
                let extra_c = extra_args.clone();
                std::thread::spawn(move || {
                    let result = ytdlp::extract_playlist(
                        &url,
                        cookies_file_c.as_deref(),
                        cookies_browser_c.as_deref(),
                        &extra_c,
                        has_node,
                    );
                    let _ = sender.send(Event::Expanded {
                        result,
                        settings: settings_c,
                        preset,
                        cookies_file: cookies_file_c,
                        cookies_browser: cookies_browser_c,
                        extra_args: extra_c,
                        has_node,
                        scheduled_at,
                    });
                });
            }
        });
    }

    // Poll worker events from the main thread.
    {
        let ui_t = ui.clone();
        let state_t = state.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
            loop {
                match receiver.try_recv() {
                    Ok(event) => handle_event(&ui_t, &state_t, event),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    // Start scheduled downloads as soon as their time arrives.
    {
        let ui_t = ui.clone();
        let state_t = state.clone();
        gtk::glib::timeout_add_local(Duration::from_secs(5), move || {
            pump_queue(&ui_t, &state_t);
            gtk::glib::ControlFlow::Continue
        });
    }

    // Restore unfinished downloads from the previous session.
    {
        let persisted = load_queue();
        {
            let mut st = state.borrow_mut();
            if persisted.next_id > st.next_id {
                st.next_id = persisted.next_id;
            }
        }
        let base_destination = state.borrow().settings.destination.clone();
        let mut legacy_groups: HashMap<String, (u64, String)> = HashMap::new();
        for job in persisted.jobs {
            let paused = job.paused;
            let title = job.title.clone();
            let channel = job.channel.clone();
            let mut pending = PendingJob::from_persisted(job);
            if pending.group_id == 0
                && !pending.destination.trim().is_empty()
                && pending.destination != base_destination
            {
                let destination = pending.destination.clone();
                let (group_id, group_title) =
                    legacy_groups.entry(destination.clone()).or_insert_with(|| {
                        let title = PathBuf::from(&destination)
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .filter(|name| !name.trim().is_empty())
                            .unwrap_or_else(|| "Lista de reproducción".to_string());
                        let mut st = state.borrow_mut();
                        st.next_group_id += 1;
                        (st.next_group_id, title)
                    });
                pending.group_id = *group_id;
                pending.group_title = group_title.clone();
            }
            if ytdlp::should_expand_playlist(&pending.url, pending.request.playlist) {
                let sender = state.borrow().sender.clone();
                let template = pending.clone();
                let url = pending.url.clone();
                std::thread::spawn(move || {
                    let result = ytdlp::extract_playlist(
                        &url,
                        template.request.cookies_file.as_deref(),
                        template.request.cookies_browser.as_deref(),
                        &template.request.extra_args,
                        template.request.has_node,
                    );
                    let _ = sender.send(Event::RestoredPlaylist {
                        template,
                        paused,
                        title,
                        channel,
                        result,
                    });
                });
            } else {
                register_job(&ui, &state, pending, paused, title, channel);
            }
        }
        pump_queue(&ui, &state);
    }

    // Subscription checks.
    refresh_subscriptions(&ui, &state);
    check_due_subscriptions(&state);
    {
        let state_t = state.clone();
        gtk::glib::timeout_add_local(Duration::from_secs(30), move || {
            check_due_subscriptions(&state_t);
            gtk::glib::ControlFlow::Continue
        });
    }

    // Save the queue and stop child processes when the window closes.
    {
        let state_c = state.clone();
        window.connect_close_request(move |_| {
            let st = state_c.borrow();
            save_queue(&st);
            for job in st.running_jobs.values() {
                if let Ok(guard) = job.pgid.lock() {
                    if let Some(pid) = *guard {
                        terminate_process_group(pid);
                    }
                }
            }
            gtk::glib::Propagation::Proceed
        });
    }

    refresh_history(&ui, &state);
    ui.update_downloads_placeholder(&state);
    window.present();
}

fn main() {
    let app = gtk::Application::builder()
        .application_id("io.github.rodalvis_sys.DeoiinDLP")
        .build();
    app.connect_activate(build_ui);
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_channel() -> (Sender<InstallMessage>, mpsc::Receiver<InstallMessage>) {
        mpsc::channel()
    }

    #[test]
    fn resolves_preview_thumbnail_urls() {
        let youtube = ytdlp::PlaylistEntry {
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: "Video".to_string(),
            channel: String::new(),
            thumbnail: None,
        };
        assert_eq!(
            preview_thumbnail_url(&youtube).as_deref(),
            Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg")
        );
        let generic = ytdlp::PlaylistEntry {
            url: "https://example.com/video".to_string(),
            title: "Video".to_string(),
            channel: String::new(),
            thumbnail: Some("https://example.com/thumb.jpg".to_string()),
        };
        assert_eq!(
            preview_thumbnail_url(&generic).as_deref(),
            Some("https://example.com/thumb.jpg")
        );
        let missing = ytdlp::PlaylistEntry {
            url: "https://example.com/video".to_string(),
            title: "Video".to_string(),
            channel: String::new(),
            thumbnail: None,
        };
        assert_eq!(preview_thumbnail_url(&missing), None);
    }

    #[test]
    fn builds_notification_content_for_success_and_error() {
        let (heading, body) = notification_content(
            "Título",
            "https://ejemplo/v",
            "Audio Opus (mejor)",
            true,
            "",
        );
        assert_eq!(heading, "Descarga completada");
        assert_eq!(body, "Título · Audio Opus (mejor)");

        let (heading, body) = notification_content(
            "",
            "https://ejemplo/v",
            "",
            false,
            "ERROR: fallo de prueba",
        );
        assert_eq!(heading, "Error en la descarga");
        assert_eq!(body, "https://ejemplo/v · fallo de prueba");
    }

    #[test]
    fn runs_setup_command_and_streams_output() {
        let (tx, rx) = test_channel();
        let mut command = Command::new("sh");
        command
            .args(["-c", "echo linea-uno; echo linea-dos >&2"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut commands = vec![command];
        run_install_command(&mut commands, &tx).unwrap();
        drop(tx);
        let lines: Vec<String> = rx
            .try_iter()
            .filter_map(|message| match message {
                InstallMessage::Line(line) => Some(line),
                InstallMessage::Done { .. } => None,
            })
            .collect();
        assert!(lines.iter().any(|line| line.contains("linea-uno")), "{lines:?}");
        assert!(lines.iter().any(|line| line.contains("linea-dos")), "{lines:?}");
    }

    #[test]
    fn reports_setup_command_failure_code() {
        let (tx, _rx) = test_channel();
        let mut command = Command::new("sh");
        command
            .args(["-c", "exit 3"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut commands = vec![command];
        let err = run_install_command(&mut commands, &tx).unwrap_err();
        assert!(err.contains("código 3"), "{err}");
    }
}
