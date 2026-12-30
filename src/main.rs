mod history;
mod ytdlp;

use gtk4 as gtk;
use gtk::prelude::*;
use history::{History, HistoryEntry};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use ytdlp::{
    BROWSER_LABELS, DownloadRequest, FormatReport, Preset, ProgressUpdate, analyze_formats,
    browser_key, command_exists, expanded_aria2c_path_env, format_eta, human_bytes,
    parse_progress, resolve_aria2c, split_extra_args, yt_dlp_version,
};

const APP_TITLE: &str = "deoiinDLP";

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
    playlist: bool,
    sub_langs: String,
    format_override: String,
    extra_args: String,
    max_concurrent: u32,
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
            playlist: false,
            sub_langs: "es.*,en.*".to_string(),
            format_override: String::new(),
            extra_args: String::new(),
            max_concurrent: 2,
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

struct PendingJob {
    id: u64,
    url: String,
    request: DownloadRequest,
    pgid: Arc<Mutex<Option<i32>>>,
    mode: String,
    destination: String,
}

struct JobUi {
    row: gtk::ListBoxRow,
    status_label: gtk::Label,
    detail_label: gtk::Label,
    progress: gtk::ProgressBar,
    cancel_btn: gtk::Button,
    pgid: Arc<Mutex<Option<i32>>>,
}

struct AppState {
    next_id: u64,
    running: usize,
    pending: VecDeque<PendingJob>,
    jobs: HashMap<u64, JobUi>,
    cancelled: HashSet<u64>,
    history: History,
    settings: Settings,
    sender: Sender<Event>,
}

enum Event {
    Progress {
        id: u64,
        update: ProgressUpdate,
    },
    Status {
        id: u64,
        text: String,
    },
    Finished {
        id: u64,
        url: String,
        title: String,
        filepath: String,
        destination: String,
        mode: String,
        success: bool,
        error: String,
    },
    Formats {
        url: String,
        result: Result<FormatReport, String>,
    },
}

struct Ui {
    window: gtk::ApplicationWindow,
    stack: gtk::Stack,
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
    playlist_check: gtk::CheckButton,
    sublangs_entry: gtk::Entry,
    extra_entry: gtk::Entry,
    concurrent_spin: gtk::SpinButton,
    cookies_entry: gtk::Entry,
    browser_dd: gtk::DropDown,
    profile_entry: gtk::Entry,
    dl_list: gtk::ListBox,
    hist_list: gtk::ListBox,
    format_btn: gtk::Button,
    info_label: gtk::Label,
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
}

fn escape_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn show_error(parent: &impl IsA<gtk::Window>, message: &str, detail: &str) {
    let dialog = gtk::AlertDialog::builder()
        .message(message)
        .detail(detail)
        .buttons(["Aceptar"])
        .build();
    dialog.show(Some(parent));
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

fn collect_settings(ui: &Ui) -> Settings {
    let aria_available = resolve_aria2c().is_some();
    Settings {
        destination: ui.dest_entry.text().trim().to_string(),
        preset_index: ui.preset_dd.selected(),
        cookies_file: ui.cookies_entry.text().trim().to_string(),
        browser_index: ui.browser_dd.selected(),
        browser_profile: ui.profile_entry.text().trim().to_string(),
        use_aria2c: ui.aria2_check.is_active() && aria_available,
        aria2c_connections: ui.conn_spin.value_as_int().max(1) as u32,
        sponsorblock: ui.sponsor_check.is_active(),
        subtitles: ui.subs_check.is_active(),
        thumbnail: ui.thumb_check.is_active(),
        embed_metadata: ui.meta_check.is_active(),
        playlist: ui.playlist_check.is_active(),
        sub_langs: ui.sublangs_entry.text().trim().to_string(),
        format_override: ui.format_entry.text().trim().to_string(),
        extra_args: ui.extra_entry.text().to_string(),
        max_concurrent: ui.concurrent_spin.value_as_int().clamp(1, 10) as u32,
    }
}

fn friendly_status(line: &str) -> String {
    let trimmed = line.trim();
    if trimmed.contains("Destination:") {
        let rest = trimmed.split("Destination:").nth(1).unwrap_or("").trim();
        let name = rest.rsplit('/').next().unwrap_or(rest);
        return format!("Descargando {name}");
    }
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

fn spawn_download(job: PendingJob, sender: Sender<Event>) {
    std::thread::spawn(move || {
        let args = job.request.build_args();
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
                let _ = sender.send(Event::Finished {
                    id: job.id,
                    url: job.url.clone(),
                    title: job.url,
                    filepath: String::new(),
                    destination: job.destination,
                    mode: job.mode,
                    success: false,
                    error: format!("No se pudo ejecutar yt-dlp: {err}"),
                });
                return;
            }
        };

        if let Ok(mut guard) = job.pgid.lock() {
            *guard = Some(child.id() as i32);
        }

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

        if let Some(stdout) = child.stdout.take() {
            use std::io::BufRead;
            let reader = std::io::BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(update) = parse_progress(&line) {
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
                if trimmed.starts_with("[download] Destination:")
                    || trimmed.starts_with("[Merger]")
                    || trimmed.starts_with("[ExtractAudio]")
                    || trimmed.starts_with("[Embed")
                    || trimmed.starts_with("[Metadata]")
                    || trimmed.starts_with("[Fixup")
                    || trimmed.starts_with("ERROR")
                {
                    let _ = sender.send(Event::Status {
                        id: job.id,
                        text: friendly_status(trimmed),
                    });
                }
            }
        }

        let status = child.wait();
        let err_lines = stderr_thread
            .and_then(|handle| handle.join().ok())
            .unwrap_or_default();
        let success = status.as_ref().map(|s| s.success()).unwrap_or(false);

        let title = read_last_line(&job.request.title_file).unwrap_or_default();
        let filepath = read_last_line(&job.request.path_file).unwrap_or_default();
        let _ = std::fs::remove_file(&job.request.title_file);
        let _ = std::fs::remove_file(&job.request.path_file);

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
            error,
        });
    });
}

fn build_download_row(
    url: &str,
) -> (
    gtk::ListBoxRow,
    gtk::Label,
    gtk::Label,
    gtk::ProgressBar,
    gtk::Button,
) {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);

    let outer = gtk::Box::new(gtk::Orientation::Vertical, 4);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);
    outer.set_margin_start(12);
    outer.set_margin_end(12);

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = gtk::Label::new(Some(url));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let status_label = gtk::Label::new(Some("En cola"));
    status_label.set_opacity(0.8);
    let cancel_btn = gtk::Button::with_label("Cancelar");
    cancel_btn.set_valign(gtk::Align::Center);
    top.append(&title);
    top.append(&status_label);
    top.append(&cancel_btn);

    let progress = gtk::ProgressBar::new();
    let detail_label = gtk::Label::new(Some("Esperando turno…"));
    detail_label.set_xalign(0.0);
    detail_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    detail_label.set_opacity(0.75);

    outer.append(&top);
    outer.append(&progress);
    outer.append(&detail_label);
    row.set_child(Some(&outer));

    (row, status_label, detail_label, progress, cancel_btn)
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
        let label = gtk::Label::new(Some("Todavía no hay descargas registradas."));
        label.set_margin_top(32);
        label.set_opacity(0.7);
        ui.hist_list.append(&label);
        return;
    }
    for entry in entries {
        ui.hist_list.append(&build_history_row(ui, state, &entry));
    }
}

fn build_history_row(
    ui: &Rc<Ui>,
    state: &Rc<RefCell<AppState>>,
    entry: &HistoryEntry,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);

    let outer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);
    outer.set_margin_start(12);
    outer.set_margin_end(12);

    let left = gtk::Box::new(gtk::Orientation::Vertical, 2);
    left.set_hexpand(true);

    let title_text = if entry.title.trim().is_empty() {
        entry.url.as_str()
    } else {
        entry.title.as_str()
    };
    let title = gtk::Label::new(None);
    title.set_markup(&format!("<b>{}</b>", escape_markup(title_text)));
    title.set_xalign(0.0);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    left.append(&title);

    let url_label = gtk::Label::new(Some(&entry.url));
    url_label.set_xalign(0.0);
    url_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    url_label.set_opacity(0.7);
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
    meta_label.set_opacity(0.7);
    left.append(&meta_label);

    if !entry.error.trim().is_empty() {
        let error_label = gtk::Label::new(Some(&entry.error));
        error_label.set_xalign(0.0);
        error_label.set_wrap(true);
        error_label.set_opacity(0.8);
        left.append(&error_label);
    }

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    buttons.set_valign(gtk::Align::Center);

    let open_btn = gtk::Button::with_label("Abrir");
    open_btn.set_tooltip_text(Some("Abrir la carpeta donde se guardó"));
    {
        let dir = if !entry.filepath.trim().is_empty() {
            PathBuf::from(&entry.filepath)
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(&entry.destination))
        } else if !entry.destination.trim().is_empty() {
            PathBuf::from(&entry.destination)
        } else {
            PathBuf::from(".")
        };
        open_btn.connect_clicked(move |_| {
            let _ = Command::new("xdg-open").arg(&dir).spawn();
        });
    }

    let retry_btn = gtk::Button::with_label("Reintentar");
    {
        let ui_c = ui.clone();
        let url = entry.url.clone();
        retry_btn.connect_clicked(move |_| {
            ui_c.set_url(&url);
            ui_c.stack.set_visible_child_name("download");
        });
    }

    let delete_btn = gtk::Button::with_label("Borrar");
    {
        let ui_c = ui.clone();
        let state_c = state.clone();
        let id = entry.id;
        delete_btn.connect_clicked(move |_| {
            {
                let st = state_c.borrow();
                let _ = st.history.delete(id);
            }
            refresh_history(&ui_c, &state_c);
        });
    }

    buttons.append(&open_btn);
    buttons.append(&retry_btn);
    buttons.append(&delete_btn);
    outer.append(&left);
    outer.append(&buttons);
    row.set_child(Some(&outer));
    row
}

fn show_formats_window(ui: &Rc<Ui>, url: &str, report: &FormatReport) {
    let win = gtk::Window::builder()
        .title("Formatos disponibles")
        .transient_for(&ui.window)
        .default_width(940)
        .default_height(620)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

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
    hint.set_opacity(0.75);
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
    status_label: &gtk::Label,
    detail_label: &gtk::Label,
    update: &ProgressUpdate,
) {
    if update.status == "finished" {
        progress.set_fraction(1.0);
        status_label.set_text("Procesando...");
        detail_label.set_text("Descarga del flujo completa; preparando el archivo final…");
        return;
    }
    status_label.set_text("Descargando");
    let mut parts: Vec<String> = Vec::new();
    let fraction = match (update.downloaded, update.total) {
        (Some(downloaded), Some(total)) if total > 0.0 => {
            let frac = (downloaded / total).clamp(0.0, 1.0);
            parts.push(format!("{} / {}", human_bytes(downloaded), human_bytes(total)));
            parts.push(format!("{:.1} %", frac * 100.0));
            frac
        }
        (Some(downloaded), _) => {
            parts.push(human_bytes(downloaded));
            0.0
        }
        _ => 0.0,
    };
    progress.set_fraction(fraction);
    if let Some(speed) = update.speed {
        parts.push(format!("{}/s", human_bytes(speed)));
    }
    if let Some(eta) = update.eta {
        parts.push(format!("ETA {}", format_eta(eta)));
    }
    detail_label.set_text(&parts.join(" · "));
}

fn pump_queue(_ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>) {
    loop {
        let job = {
            let mut st = state.borrow_mut();
            let max_concurrent = st.settings.max_concurrent.max(1) as usize;
            if st.running >= max_concurrent {
                return;
            }
            match st.pending.pop_front() {
                Some(job) => {
                    st.running += 1;
                    Some(job)
                }
                None => None,
            }
        };
        let Some(job) = job else {
            return;
        };
        let id = job.id;
        {
            let st = state.borrow();
            if let Some(job_ui) = st.jobs.get(&id) {
                job_ui.status_label.set_text("Iniciando...");
                job_ui.detail_label.set_text("Ejecutando yt-dlp…");
            }
        }
        let sender = state.borrow().sender.clone();
        spawn_download(job, sender);
    }
}

fn handle_event(ui: &Rc<Ui>, state: &Rc<RefCell<AppState>>, event: Event) {
    match event {
        Event::Progress { id, update } => {
            let st = state.borrow();
            if let Some(job) = st.jobs.get(&id) {
                update_progress(
                    &job.progress,
                    &job.status_label,
                    &job.detail_label,
                    &update,
                );
            }
        }
        Event::Status { id, text } => {
            let st = state.borrow();
            if let Some(job) = st.jobs.get(&id) {
                job.status_label.set_text(&text);
                job.detail_label.set_text(&text);
            }
        }
        Event::Finished {
            id,
            url,
            title,
            filepath,
            destination,
            mode,
            success,
            error,
        } => {
            let mut st = state.borrow_mut();
            let cancelled = st.cancelled.remove(&id);
            let final_status = if cancelled {
                "Cancelado"
            } else if success {
                "Completado"
            } else {
                "Error"
            };
            let final_detail = if success {
                if filepath.is_empty() {
                    format!("Guardado en {destination}")
                } else {
                    filepath.clone()
                }
            } else if cancelled {
                "Descarga cancelada por el usuario".to_string()
            } else {
                let first = error.lines().next().unwrap_or("Fallo desconocido");
                first.to_string()
            };

            if let Some(job_ui) = st.jobs.get(&id) {
                job_ui.status_label.set_text(final_status);
                job_ui.detail_label.set_text(&final_detail);
                job_ui
                    .progress
                    .set_fraction(if success { 1.0 } else { 0.0 });
                job_ui.cancel_btn.set_label("Quitar");
                if let Ok(mut guard) = job_ui.pgid.lock() {
                    *guard = None;
                }
            }

            let history_error = if success {
                String::new()
            } else if cancelled {
                "Cancelado por el usuario".to_string()
            } else {
                error.clone()
            };
            if let Err(err) = st.history.add(
                &url,
                &title,
                &filepath,
                &destination,
                &mode,
                final_status,
                &history_error,
            ) {
                eprintln!("No se pudo guardar en el historial: {err}");
            }
            st.running = st.running.saturating_sub(1);
            drop(st);

            refresh_history(ui, state);
            pump_queue(ui, state);
        }
        Event::Formats { url, result } => {
            ui.format_btn.set_sensitive(true);
            ui.format_btn.set_label("Ver formatos");
            match result {
                Ok(report) => show_formats_window(ui, &url, &report),
                Err(err) => show_error(
                    &ui.window,
                    "No se pudieron obtener los formatos",
                    &err,
                ),
            }
        }
    }
}

fn build_download_page(ui_builder: &mut UiBuilder) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    page.set_margin_top(12);
    page.set_margin_bottom(12);
    page.set_margin_start(12);
    page.set_margin_end(12);

    let url_title = gtk::Label::new(None);
    url_title.set_markup("<b>Enlaces (uno por línea):</b>");
    url_title.set_xalign(0.0);
    page.append(&url_title);

    let url_view = gtk::TextView::new();
    url_view.set_wrap_mode(gtk::WrapMode::WordChar);
    url_view.set_accepts_tab(false);
    url_view.set_top_margin(6);
    url_view.set_bottom_margin(6);
    url_view.set_left_margin(6);
    url_view.set_right_margin(6);
    let url_scroll = gtk::ScrolledWindow::new();
    url_scroll.set_min_content_height(92);
    url_scroll.set_vexpand(false);
    url_scroll.set_child(Some(&url_view));
    let url_frame = gtk::Frame::new(None);
    url_frame.set_child(Some(&url_scroll));
    page.append(&url_frame);

    let grid = gtk::Grid::new();
    grid.set_column_spacing(8);
    grid.set_row_spacing(8);
    grid.set_hexpand(true);

    let dest_label = gtk::Label::new(Some("Carpeta de destino:"));
    dest_label.set_xalign(0.0);
    let dest_entry = gtk::Entry::new();
    dest_entry.set_hexpand(true);
    let choose_btn = gtk::Button::with_label("Elegir…");
    grid.attach(&dest_label, 0, 0, 1, 1);
    grid.attach(&dest_entry, 1, 0, 1, 1);
    grid.attach(&choose_btn, 2, 0, 1, 1);

    let preset_label = gtk::Label::new(Some("Formato:"));
    preset_label.set_xalign(0.0);
    let preset_dd = gtk::DropDown::from_strings(Preset::LABELS);
    preset_dd.set_halign(gtk::Align::Start);
    grid.attach(&preset_label, 0, 1, 1, 1);
    grid.attach(&preset_dd, 1, 1, 1, 1);

    let format_label = gtk::Label::new(Some("Formato específico (ID):"));
    format_label.set_xalign(0.0);
    let format_entry = gtk::Entry::builder()
        .placeholder_text("opcional, ej. 137+140")
        .max_width_chars(30)
        .build();
    format_entry.set_tooltip_text(Some(
        "Si lo escribes, tiene prioridad sobre el formato elegido arriba.",
    ));
    grid.attach(&format_label, 0, 2, 1, 1);
    grid.attach(&format_entry, 1, 2, 1, 1);

    page.append(&grid);

    let expander = gtk::Expander::new(Some(
        "Opciones avanzadas (metadatos, subtítulos, aria2c, cookies)",
    ));
    let opt_grid = gtk::Grid::new();
    opt_grid.set_column_spacing(12);
    opt_grid.set_row_spacing(8);
    opt_grid.set_margin_top(8);

    let subs_check = gtk::CheckButton::with_label("Incrustar subtítulos si el video los tiene");
    let thumb_check = gtk::CheckButton::with_label("Incrustar miniatura del video");
    let meta_check = gtk::CheckButton::with_label("Incrustar metadatos del video (título, autor, descripción, fecha)");
    let sponsor_check = gtk::CheckButton::with_label("Eliminar segmentos patrocinados (SponsorBlock)");
    let playlist_check = gtk::CheckButton::with_label("Descargar la lista de reproducción completa si el enlace es una lista");

    let sublangs_label = gtk::Label::new(Some("Idiomas de subtítulos:"));
    sublangs_label.set_xalign(0.0);
    let sublangs_entry = gtk::Entry::builder()
        .placeholder_text("es.*,en.*")
        .hexpand(true)
        .build();
    sublangs_entry.set_tooltip_text(Some(
        "Sintaxis de yt-dlp: es.*,en.* incluye todas las variantes de español e inglés.",
    ));

    let aria2_check = gtk::CheckButton::with_label("Usar aria2c para descargar más rápido");
    let conn_label = gtk::Label::new(Some("Conexiones por descarga:"));
    conn_label.set_xalign(0.0);
    let conn_spin = gtk::SpinButton::with_range(1.0, 32.0, 1.0);
    conn_spin.set_value(16.0);

    let aria_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    aria_row.append(&aria2_check);
    aria_row.append(&conn_label);
    aria_row.append(&conn_spin);

    let concurrent_label = gtk::Label::new(Some("Descargas simultáneas:"));
    concurrent_label.set_xalign(0.0);
    let concurrent_spin = gtk::SpinButton::with_range(1.0, 10.0, 1.0);
    concurrent_spin.set_value(2.0);
    let concurrent_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    concurrent_row.append(&concurrent_label);
    concurrent_row.append(&concurrent_spin);

    let extra_label = gtk::Label::new(Some("Argumentos adicionales de yt-dlp:"));
    extra_label.set_xalign(0.0);
    let extra_entry = gtk::Entry::builder()
        .placeholder_text("ej. --limit-rate 2M --write-description")
        .hexpand(true)
        .build();

    opt_grid.attach(&subs_check, 0, 0, 3, 1);
    opt_grid.attach(&sublangs_label, 0, 1, 1, 1);
    opt_grid.attach(&sublangs_entry, 1, 1, 2, 1);
    opt_grid.attach(&thumb_check, 0, 2, 3, 1);
    opt_grid.attach(&meta_check, 0, 3, 3, 1);
    opt_grid.attach(&sponsor_check, 0, 4, 3, 1);
    opt_grid.attach(&playlist_check, 0, 5, 3, 1);
    opt_grid.attach(&aria_row, 0, 6, 3, 1);
    opt_grid.attach(&concurrent_row, 0, 7, 3, 1);
    opt_grid.attach(&extra_label, 0, 8, 1, 1);
    opt_grid.attach(&extra_entry, 1, 8, 2, 1);
    expander.set_child(Some(&opt_grid));
    page.append(&expander);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let format_btn = gtk::Button::with_label("Ver formatos");
    let download_btn = gtk::Button::with_label("Descargar");
    download_btn.add_css_class("suggested-action");
    let clear_btn = gtk::Button::with_label("Limpiar enlaces");
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    actions.append(&format_btn);
    actions.append(&clear_btn);
    actions.append(&spacer);
    actions.append(&download_btn);
    page.append(&actions);

    let dl_title = gtk::Label::new(None);
    dl_title.set_markup("<b>Descargas de esta sesión:</b>");
    dl_title.set_xalign(0.0);
    page.append(&dl_title);

    let dl_list = gtk::ListBox::new();
    dl_list.set_selection_mode(gtk::SelectionMode::None);
    let dl_scroll = gtk::ScrolledWindow::new();
    dl_scroll.set_min_content_height(150);
    dl_scroll.set_vexpand(true);
    dl_scroll.set_child(Some(&dl_list));
    let dl_frame = gtk::Frame::new(None);
    dl_frame.set_child(Some(&dl_scroll));
    page.append(&dl_frame);

    let info_label = gtk::Label::new(None);
    info_label.set_xalign(0.0);
    info_label.set_wrap(true);
    info_label.set_opacity(0.7);
    page.append(&info_label);

    ui_builder.url_view = Some(url_view);
    ui_builder.dest_entry = Some(dest_entry);
    ui_builder.choose_dest_btn = Some(choose_btn);
    ui_builder.preset_dd = Some(preset_dd);
    ui_builder.format_entry = Some(format_entry);
    ui_builder.subs_check = Some(subs_check);
    ui_builder.thumb_check = Some(thumb_check);
    ui_builder.meta_check = Some(meta_check);
    ui_builder.sponsor_check = Some(sponsor_check);
    ui_builder.playlist_check = Some(playlist_check);
    ui_builder.sublangs_entry = Some(sublangs_entry);
    ui_builder.aria2_check = Some(aria2_check);
    ui_builder.conn_spin = Some(conn_spin);
    ui_builder.concurrent_spin = Some(concurrent_spin);
    ui_builder.extra_entry = Some(extra_entry);
    ui_builder.format_btn = Some(format_btn);
    ui_builder.download_btn = Some(download_btn);
    ui_builder.clear_btn = Some(clear_btn);
    ui_builder.dl_list = Some(dl_list);
    ui_builder.info_label = Some(info_label);

    page
}

fn build_history_page(ui_builder: &mut UiBuilder) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    page.set_margin_top(12);
    page.set_margin_bottom(12);
    page.set_margin_start(12);
    page.set_margin_end(12);

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = gtk::Label::new(None);
    title.set_markup("<b>Historial de descargas</b>");
    title.set_xalign(0.0);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let refresh_btn = gtk::Button::with_label("Actualizar");
    let clear_btn = gtk::Button::with_label("Borrar todo");
    top.append(&title);
    top.append(&spacer);
    top.append(&refresh_btn);
    top.append(&clear_btn);
    page.append(&top);

    let hist_list = gtk::ListBox::new();
    hist_list.set_selection_mode(gtk::SelectionMode::None);
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    scroll.set_child(Some(&hist_list));
    let frame = gtk::Frame::new(None);
    frame.set_child(Some(&scroll));
    page.append(&frame);

    ui_builder.hist_list = Some(hist_list);
    ui_builder.hist_refresh_btn = Some(refresh_btn);
    ui_builder.hist_clear_btn = Some(clear_btn);
    page
}

fn build_cookies_page(ui_builder: &mut UiBuilder) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(12);
    page.set_margin_bottom(12);
    page.set_margin_start(12);
    page.set_margin_end(12);

    let intro = gtk::Label::new(Some(
        "Las cookies sirven para descargar videos privados, con restricción de edad o que requieren iniciar sesión. \
         Puedes usar un archivo cookies.txt en formato Netscape o extraer las cookies directamente de un navegador instalado \
         (Firefox, Brave, Chrome, Chromium, Edge, Opera, Vivaldi o Whale).",
    ));
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    page.append(&intro);

    let file_title = gtk::Label::new(None);
    file_title.set_markup("<b>Archivo de cookies</b>");
    file_title.set_xalign(0.0);
    page.append(&file_title);

    let file_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let cookies_entry = gtk::Entry::new();
    cookies_entry.set_hexpand(true);
    cookies_entry.set_placeholder_text(Some("Ruta a cookies.txt (formato Netscape)"));
    let choose_btn = gtk::Button::with_label("Elegir…");
    let clear_btn = gtk::Button::with_label("Quitar");
    file_row.append(&cookies_entry);
    file_row.append(&choose_btn);
    file_row.append(&clear_btn);
    page.append(&file_row);

    let browser_title = gtk::Label::new(None);
    browser_title.set_markup("<b>Extraer cookies directamente del navegador</b>");
    browser_title.set_xalign(0.0);
    page.append(&browser_title);

    let browser_grid = gtk::Grid::new();
    browser_grid.set_column_spacing(8);
    browser_grid.set_row_spacing(8);

    let browser_label = gtk::Label::new(Some("Navegador:"));
    browser_label.set_xalign(0.0);
    let browser_dd = gtk::DropDown::from_strings(BROWSER_LABELS);
    browser_dd.set_halign(gtk::Align::Start);
    browser_grid.attach(&browser_label, 0, 0, 1, 1);
    browser_grid.attach(&browser_dd, 1, 0, 1, 1);

    let profile_label = gtk::Label::new(Some("Perfil (opcional):"));
    profile_label.set_xalign(0.0);
    let profile_entry = gtk::Entry::builder()
        .placeholder_text("ej. default-release, o ruta al perfil")
        .hexpand(true)
        .build();
    profile_entry.set_tooltip_text(Some(
        "Se pasa a yt-dlp como navegador:perfil. Déjalo vacío para usar el perfil predeterminado.",
    ));
    browser_grid.attach(&profile_label, 0, 1, 1, 1);
    browser_grid.attach(&profile_entry, 1, 1, 1, 1);
    page.append(&browser_grid);

    let note = gtk::Label::new(Some(
        "Nota: si la extracción del navegador falla, cierra el navegador e inténtalo de nuevo, \
         o elige un archivo cookies.txt. Firefox suele funcionar mejor con su perfil predeterminado. \
         En los navegadores basados en Chromium puede pedir la contraseña del llavero del sistema.",
    ));
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_opacity(0.75);
    page.append(&note);

    ui_builder.cookies_entry = Some(cookies_entry);
    ui_builder.cookie_choose_btn = Some(choose_btn);
    ui_builder.cookie_clear_btn = Some(clear_btn);
    ui_builder.browser_dd = Some(browser_dd);
    ui_builder.profile_entry = Some(profile_entry);
    page
}

#[derive(Default)]
struct UiBuilder {
    url_view: Option<gtk::TextView>,
    dest_entry: Option<gtk::Entry>,
    choose_dest_btn: Option<gtk::Button>,
    preset_dd: Option<gtk::DropDown>,
    format_entry: Option<gtk::Entry>,
    subs_check: Option<gtk::CheckButton>,
    thumb_check: Option<gtk::CheckButton>,
    meta_check: Option<gtk::CheckButton>,
    sponsor_check: Option<gtk::CheckButton>,
    playlist_check: Option<gtk::CheckButton>,
    sublangs_entry: Option<gtk::Entry>,
    aria2_check: Option<gtk::CheckButton>,
    conn_spin: Option<gtk::SpinButton>,
    concurrent_spin: Option<gtk::SpinButton>,
    extra_entry: Option<gtk::Entry>,
    format_btn: Option<gtk::Button>,
    download_btn: Option<gtk::Button>,
    clear_btn: Option<gtk::Button>,
    dl_list: Option<gtk::ListBox>,
    info_label: Option<gtk::Label>,
    hist_list: Option<gtk::ListBox>,
    hist_refresh_btn: Option<gtk::Button>,
    hist_clear_btn: Option<gtk::Button>,
    cookies_entry: Option<gtk::Entry>,
    cookie_choose_btn: Option<gtk::Button>,
    cookie_clear_btn: Option<gtk::Button>,
    browser_dd: Option<gtk::DropDown>,
    profile_entry: Option<gtk::Entry>,
}

fn build_ui(app: &gtk::Application) {
    gtk::Window::set_default_icon_name("deoiindlp");
    let mut builder = UiBuilder::default();
    let download_page = build_download_page(&mut builder);
    let history_page = build_history_page(&mut builder);
    let cookies_page = build_cookies_page(&mut builder);

    let stack = gtk::Stack::new();
    stack.add_titled(&download_page, Some("download"), "Descargar");
    stack.add_titled(&history_page, Some("history"), "Historial");
    stack.add_titled(&cookies_page, Some("cookies"), "Galletas");
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_visible_child_name("download");

    let switcher = gtk::StackSwitcher::new();
    switcher.set_stack(Some(&stack));

    let header = gtk::HeaderBar::new();
    header.set_title_widget(Some(&switcher));

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(APP_TITLE)
        .default_width(980)
        .default_height(800)
        .build();
    window.set_titlebar(Some(&header));
    window.set_child(Some(&stack));

    let aria_available = resolve_aria2c().is_some();
    let has_node = command_exists("node");
    let info_text = format!(
        "yt-dlp: {} · ffmpeg: {} · node: {} · aria2c: {}",
        yt_dlp_version().unwrap_or_else(|| "no encontrado".to_string()),
        if command_exists("ffmpeg") {
            "disponible"
        } else {
            "no encontrado"
        },
        if has_node { "disponible" } else { "no encontrado" },
        match resolve_aria2c() {
            Some(path) => format!("disponible ({})", path.display()),
            None => "no encontrado".to_string(),
        }
    );

    let ui = Rc::new(Ui {
        window: window.clone(),
        stack,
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
        playlist_check: builder.playlist_check.take().unwrap(),
        sublangs_entry: builder.sublangs_entry.take().unwrap(),
        extra_entry: builder.extra_entry.take().unwrap(),
        concurrent_spin: builder.concurrent_spin.take().unwrap(),
        cookies_entry: builder.cookies_entry.take().unwrap(),
        browser_dd: builder.browser_dd.take().unwrap(),
        profile_entry: builder.profile_entry.take().unwrap(),
        dl_list: builder.dl_list.take().unwrap(),
        hist_list: builder.hist_list.take().unwrap(),
        format_btn: builder.format_btn.take().unwrap(),
        info_label: builder.info_label.take().unwrap(),
    });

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
    ui.playlist_check.set_active(settings.playlist);
    ui.sublangs_entry.set_text(&settings.sub_langs);
    ui.extra_entry.set_text(&settings.extra_args);
    ui.concurrent_spin
        .set_value(settings.max_concurrent.clamp(1, 10) as f64);
    ui.cookies_entry.set_text(&settings.cookies_file);
    ui.browser_dd
        .set_selected(settings.browser_index.min(BROWSER_LABELS.len() as u32 - 1));
    ui.profile_entry.set_text(&settings.browser_profile);
    ui.info_label.set_text(&info_text);

    let history = History::open_default()
        .or_else(|_| History::open_in_memory())
        .expect("no se pudo abrir el historial");
    let (sender, receiver) = mpsc::channel();
    let state = Rc::new(RefCell::new(AppState {
        next_id: 0,
        running: 0,
        pending: VecDeque::new(),
        jobs: HashMap::new(),
        cancelled: HashSet::new(),
        history,
        settings,
        sender,
    }));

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

    // Cookie file chooser / clear.
    {
        let cookies_entry = ui.cookies_entry.clone();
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
                filter.set_name(Some("Archivos de texto (*.txt)"));
                filter.add_pattern("*.txt");
                dialog.set_default_filter(Some(&filter));
                let entry_c = cookies_entry.clone();
                dialog.open(
                    Some(&window),
                    None::<&gtk::gio::Cancellable>,
                    move |result| {
                        if let Ok(file) = result {
                            if let Some(path) = file.path() {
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
    }

    // History refresh and clear.
    {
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
                    &ui_c.window,
                    "Falta el enlace",
                    "Escribe al menos una URL antes de analizar los formatos.",
                );
                return;
            };
            let settings = collect_settings(&ui_c);
            let sender = state_c.borrow().sender.clone();
            let ui_b = ui_c.clone();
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
                    command_exists("node"),
                );
                let _ = sender.send(Event::Formats { url, result });
                let _ = ui_b;
            });
        });
    }

    // Start downloads.
    {
        let ui_c = ui.clone();
        let state_c = state.clone();
        let download_btn = builder.download_btn.take().unwrap();
        download_btn.connect_clicked(move |_| {
            let urls = ui_c.urls();
            if urls.is_empty() {
                show_error(
                    &ui_c.window,
                    "Falta el enlace",
                    "Escribe al menos una URL para descargar.",
                );
                return;
            }
            let settings = collect_settings(&ui_c);
            if settings.destination.is_empty() {
                show_error(
                    &ui_c.window,
                    "Falta la carpeta de destino",
                    "Elige una carpeta donde guardar las descargas.",
                );
                return;
            }
            let dest_path = PathBuf::from(&settings.destination);
            if let Err(err) = std::fs::create_dir_all(&dest_path) {
                show_error(
                    &ui_c.window,
                    "No se pudo crear la carpeta de destino",
                    &format!("{}: {err}", dest_path.display()),
                );
                return;
            }
            settings.save();
            {
                let mut st = state_c.borrow_mut();
                st.settings = settings.clone();
            }

            let preset = Preset::from_index(settings.preset_index);
            let cookies_file = cookies_file_value(&settings);
            let cookies_browser = cookies_browser_value(&settings);
            let extra_args = split_extra_args(&settings.extra_args);
            let has_node = command_exists("node");

            for url in urls {
                let mut st = state_c.borrow_mut();
                st.next_id += 1;
                let id = st.next_id;
                let tmp = std::env::temp_dir();
                let title_file = tmp.join(format!("deoiindlp-{id}-title.txt"));
                let path_file = tmp.join(format!("deoiindlp-{id}-path.txt"));
                let _ = std::fs::remove_file(&title_file);
                let _ = std::fs::remove_file(&path_file);

                let request = DownloadRequest {
                    urls: vec![url.clone()],
                    destination: dest_path.clone(),
                    preset,
                    cookies_file: cookies_file.clone(),
                    cookies_browser: cookies_browser.clone(),
                    use_aria2c: settings.use_aria2c,
                    aria2c_connections: settings.aria2c_connections,
                    sponsorblock: settings.sponsorblock,
                    subtitles: settings.subtitles,
                    thumbnail: settings.thumbnail,
                    embed_metadata: settings.embed_metadata,
                    playlist: settings.playlist,
                    sub_langs: settings.sub_langs.clone(),
                    format_override: if settings.format_override.is_empty() {
                        None
                    } else {
                        Some(settings.format_override.clone())
                    },
                    extra_args: extra_args.clone(),
                    title_file,
                    path_file,
                    has_node,
                };
                let pgid = Arc::new(Mutex::new(None));
                let (row, status_label, detail_label, progress, cancel_btn) =
                    build_download_row(&url);
                ui_c.dl_list.append(&row);
                st.jobs.insert(
                    id,
                    JobUi {
                        row,
                        status_label,
                        detail_label,
                        progress,
                        cancel_btn: cancel_btn.clone(),
                        pgid: pgid.clone(),
                    },
                );
                st.pending.push_back(PendingJob {
                    id,
                    url,
                    request,
                    pgid,
                    mode: preset.label().to_string(),
                    destination: settings.destination.clone(),
                });

                let ui_btn = ui_c.clone();
                let state_btn = state_c.clone();
                cancel_btn.connect_clicked(move |btn| {
                    let is_done = btn
                        .label()
                        .map(|label| label.as_str() == "Quitar")
                        .unwrap_or(false);
                    if is_done {
                        let mut st = state_btn.borrow_mut();
                        if let Some(job) = st.jobs.remove(&id) {
                            ui_btn.dl_list.remove(&job.row);
                        }
                        return;
                    }

                    let mut st = state_btn.borrow_mut();
                    if st.pending.iter().any(|p| p.id == id) {
                        st.pending.retain(|p| p.id != id);
                        if let Some(job) = st.jobs.remove(&id) {
                            ui_btn.dl_list.remove(&job.row);
                        }
                        return;
                    }

                    let pid = st
                        .jobs
                        .get(&id)
                        .and_then(|job| job.pgid.lock().ok().and_then(|g| *g));
                    if let Some(pid) = pid {
                        st.cancelled.insert(id);
                        if let Some(job) = st.jobs.get(&id) {
                            job.status_label.set_text("Cancelando...");
                        }
                        #[cfg(unix)]
                        unsafe {
                            libc::kill(-pid, libc::SIGTERM);
                        }
                        #[cfg(not(unix))]
                        {
                            let _ = pid;
                        }
                    }
                });
            }
            pump_queue(&ui_c, &state_c);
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

    refresh_history(&ui, &state);
    window.present();
}

fn main() {
    let app = gtk::Application::builder()
        .application_id("io.github.rodalvis_sys.DeoiinDLP")
        .build();
    app.connect_activate(build_ui);
    app.run();
}
