//! Updates from GitHub: the newest release is looked for at start and every half hour while the
//! program is open; depending on the setting it is installed by itself (the program restarted
//! at once while no map is open, else the next time it is started or when asked to), or offered
//! (install, not now, or never again). GitHub's API answers an address only so often, and one
//! address is shared by many at some providers: refused there, the releases' web page is asked. The packages are the ones the release workflow publishes; the download is
//! checked against the release's SHA256SUMS before the program's file is replaced.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::RichText;
use sha2::{Digest, Sha256};

use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::install::Prefs;
use crate::theme::pal;

const LATEST: &str = "https://api.github.com/repos/agustinrichettajuan-collab/OpenAgus/releases/latest";
const PAGE: &str = "https://github.com/agustinrichettajuan-collab/OpenAgus/releases/latest";
const FILES: &str = "https://github.com/agustinrichettajuan-collab/OpenAgus/releases/download";
const NOTES: &str = "https://raw.githubusercontent.com/agustinrichettajuan-collab/OpenAgus";
/// How long after a look the next one is, and after one that failed.
const AGAIN: Duration = Duration::from_secs(30 * 60);
const AGAIN_FAILED: Duration = Duration::from_secs(5 * 60);

/// What to do about new versions (`Prefs::update_mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Offer each new version.
    Ask,
    /// Install it without asking (the default).
    Auto,
    /// Never look.
    Off,
}

impl Mode {
    pub fn from_code(s: &str) -> Mode {
        match s {
            "ask" => Mode::Ask,
            "off" => Mode::Off,
            _ => Mode::Auto,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Mode::Ask => "ask",
            Mode::Auto => "auto",
            Mode::Off => "off",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub notes: String,
    asset: String,
    url: String,
    sums_url: Option<String>,
}

enum State {
    Idle,
    Checking(Receiver<Result<Option<Release>, String>>),
    Available(Release),
    /// (how many hundredths of it have come)
    Installing(Release, Receiver<Result<(), String>>, Arc<AtomicU8>),
    /// Installed; the restart waits for the map to be saved.
    Installed(String),
    UpToDate,
    Failed(String),
}

pub struct Updater {
    state: State,
    /// When to look next.
    next: Option<Instant>,
    /// The version whose offer was answered "not now" (until the next start).
    declined: Option<String>,
    /// The person asked for it to be installed, or to restart: the program restarts as soon as
    /// nothing is unsaved.
    asked: bool,
    /// The note that it is installed was put away.
    hushed: bool,
    /// The Updates window (settings and "check now").
    pub window: bool,
    manual: bool,
}

impl Updater {
    pub fn new() -> Updater {
        Updater { state: State::Idle, next: Some(Instant::now() + Duration::from_secs(4)), declined: None, asked: false, hushed: false, window: false, manual: false }
    }

    /// Whether this run looks for updates by itself: not a development build, not a
    /// scripted run.
    fn automatic() -> bool {
        std::env::var_os("OPENMAPPER_SHOT").is_none() && std::env::var_os("OPENMAPPER_NO_UPDATE").is_none() && (!cfg!(debug_assertions) || std::env::var_os("OPENMAPPER_UPDATE_CHECK").is_some())
    }

    fn check(&mut self) {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(latest());
        });
        self.state = State::Checking(rx);
    }

    fn install(&mut self, r: Release) {
        let (tx, rx) = channel();
        let job = r.clone();
        let come = Arc::new(AtomicU8::new(0));
        let count = come.clone();
        std::thread::spawn(move || {
            let _ = tx.send(download_and_replace(&job, &count));
        });
        // (a failure of an install is shown, whatever started it)
        self.manual = true;
        self.state = State::Installing(r, rx, come);
    }

    /// One frame: the looks, the offer or the window. `working`: a map is open. True when the
    /// program should be restarted now (the new one is in place, nothing is unsaved, and nobody
    /// is interrupted by it).
    pub fn frame(&mut self, ctx: &egui::Context, prefs: &mut Prefs, unsaved: bool, working: bool) -> bool {
        let mode = Mode::from_code(&prefs.update_mode);
        if self.next.is_some_and(|t| Instant::now() >= t) {
            self.next = Some(Instant::now() + AGAIN);
            // (an offer still open, or one on its way, is left)
            let free = match &self.state {
                State::Idle | State::UpToDate | State::Failed(_) => !self.window && !self.manual,
                State::Available(r) => self.declined.as_ref() == Some(&r.version),
                _ => false,
            };
            if mode != Mode::Off && Self::automatic() && free {
                self.check();
            }
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        let mut next = None;
        match &mut self.state {
            State::Checking(rx) => {
                ctx.request_repaint_after(Duration::from_millis(300));
                if let Ok(r) = rx.try_recv() {
                    next = Some(match r {
                        Ok(Some(rel)) => State::Available(rel),
                        Ok(None) => State::UpToDate,
                        // (a failed look by itself is not worth a message: tried again soon)
                        Err(e) => {
                            log::warn!("looking for a new version: {e}");
                            self.next = Some(Instant::now() + AGAIN_FAILED);
                            State::Failed(e)
                        }
                    });
                }
            }
            State::Installing(rel, rx, _) => {
                ctx.request_repaint_after(Duration::from_millis(300));
                if let Ok(r) = rx.try_recv() {
                    next = Some(match r {
                        Ok(()) => State::Installed(rel.version.clone()),
                        Err(e) => {
                            log::warn!("installing {}: {e}", rel.version);
                            State::Failed(e)
                        }
                    });
                }
            }
            _ => {}
        }
        if let Some(n) = next {
            self.state = n;
        }
        // automatic mode: a new version is installed without asking
        if mode == Mode::Auto {
            if let State::Available(r) = &self.state {
                let r = r.clone();
                self.install(r);
            }
        }
        if let State::Installed(_) = self.state {
            if !unsaved && (self.asked || !working) {
                return true;
            }
        }
        self.ui(ctx, prefs, mode, unsaved);
        false
    }

    fn ui(&mut self, ctx: &egui::Context, prefs: &mut Prefs, mode: Mode, unsaved: bool) {
        let offer = matches!(&self.state, State::Available(r) if self.declined.as_ref() != Some(&r.version)) && mode == Mode::Ask;
        // (by itself: a small note in the corner, nobody's work covered up)
        if !self.window && !self.asked && matches!(self.state, State::Installing(..) | State::Installed(_)) {
            self.note(ctx);
            return;
        }
        let busy = matches!(self.state, State::Installing(..)) || matches!(self.state, State::Installed(_));
        let failed_shown = matches!(self.state, State::Failed(_)) && self.manual && !self.window;
        if !(offer || self.window || busy || failed_shown) {
            return;
        }
        let mut install = None;
        let mut close = false;
        let mut set_mode = mode;
        let mut check = false;
        let mut open = true;
        let mut restart = false;
        egui::Window::new(icons::labelled(Icon::Update, tr("Updates", "Обновления"))).open(&mut open).collapsible(false).resizable(true).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(format!("{} {}", tr("This version:", "Эта версия:"), env!("CARGO_PKG_VERSION")));
            match &self.state {
                State::Available(r) => {
                    ui.label(RichText::new(format!("{} {}", tr("New version:", "Новая версия:"), r.version)).strong());
                    if !r.notes.is_empty() {
                        egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                            crate::markdown::show(ui, r.notes.trim());
                        });
                    }
                    ui.horizontal(|ui| {
                        if ui.button(icons::labelled(Icon::Update, tr("Install and restart", "Установить и перезапустить"))).clicked() {
                            install = Some(r.clone());
                        }
                        if ui.button(tr("Not now", "Не сейчас")).clicked() {
                            close = true;
                        }
                        ui.hyperlink_to(tr("What changed", "Что нового"), PAGE);
                    });
                }
                State::Installing(r, _, come) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!("{} {}… {} %", tr("Downloading and installing", "Скачивание и установка"), r.version, come.load(Ordering::Relaxed)));
                    });
                }
                State::Installed(v) => {
                    ui.label(format!("{} {v}", tr("Installed version", "Установлена версия")));
                    if !self.asked && ui.button(icons::labelled(Icon::Update, tr("Restart now", "Перезапустить сейчас"))).clicked() {
                        restart = true;
                    }
                    if unsaved && (self.asked || restart) {
                        ui.label(RichText::new(tr("Open Agus restarts when you save the map.", "Open Agus перезапустится, когда вы сохраните карту.")).color(pal().text_dim));
                    }
                }
                State::Checking(_) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Looking for a new version…", "Поиск новой версии…"));
                    });
                }
                State::UpToDate => {
                    ui.label(tr("This is the newest version.", "Это самая новая версия."));
                }
                State::Failed(e) => {
                    ui.colored_label(pal().error, e);
                    ui.hyperlink_to(tr("Download it from GitHub by hand", "Скачать вручную с GitHub"), PAGE);
                }
                State::Idle => {}
            }
            if self.window {
                ui.separator();
                ui.label(tr("When there is a new version:", "Когда есть новая версия:"));
                ui.radio_value(&mut set_mode, Mode::Ask, tr("Offer it to me", "Предлагать установить"));
                ui.radio_value(&mut set_mode, Mode::Auto, tr("Install it by itself", "Ставить самому"));
                ui.radio_value(&mut set_mode, Mode::Off, tr("Never look for updates", "Не проверять обновления"));
                if ui.add_enabled(!matches!(self.state, State::Checking(_) | State::Installing(..) | State::Installed(_)), egui::Button::new(icons::labelled(Icon::Refresh, tr("Check now", "Проверить сейчас")))).clicked() {
                    check = true;
                }
            } else if offer {
                ui.separator();
                if ui.button(icons::labelled(Icon::Block, tr("Never offer updates again", "Больше не предлагать обновления"))).clicked() {
                    set_mode = Mode::Off;
                }
            }
        });
        if set_mode != mode {
            prefs.update_mode = set_mode.code().to_string();
            prefs.save();
        }
        if check {
            self.manual = true;
            self.check();
        }
        if let Some(r) = install {
            self.asked = true;
            self.install(r);
        }
        if restart {
            self.asked = true;
        }
        if !open || close {
            if let (true, State::Available(r)) = (offer, &self.state) {
                self.declined = Some(r.version.clone());
            }
            self.window = false;
            if matches!(self.state, State::Failed(_) | State::UpToDate) {
                self.state = State::Idle;
            }
            self.manual = false;
        }
    }

    /// An update made by itself: how far it is, then that it is there.
    fn note(&mut self, ctx: &egui::Context) {
        if self.hushed {
            return;
        }
        let (mut restart, mut hush) = (false, false);
        egui::Window::new("update note").title_bar(false).resizable(false).anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-14.0, -44.0)).show(ctx, |ui| match &self.state {
            State::Installing(r, _, come) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("{} {}… {} %", tr("Downloading and installing", "Скачивание и установка"), r.version, come.load(Ordering::Relaxed)));
                });
            }
            State::Installed(v) => {
                ui.label(format!("{} {v}", tr("Installed version", "Установлена версия")));
                ui.label(RichText::new(tr("It is there the next time you open the program.", "Она откроется при следующем запуске программы.")).small().color(pal().text_dim));
                ui.horizontal(|ui| {
                    restart = ui.button(icons::labelled(Icon::Update, tr("Restart now", "Перезапустить сейчас"))).clicked();
                    hush = ui.button(tr("Not now", "Не сейчас")).clicked();
                });
            }
            _ => {}
        });
        self.asked |= restart;
        self.hushed |= hush;
    }
}

// ---------------------------------------------------------------------------- the network

/// GitHub, by the certificates the program has with it, or by the system's own (`system`): an
/// antivirus that looks into every connection puts a certificate of its own there, which only the
/// system knows.
fn agent(system: bool) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    let roots = if system { RootCerts::PlatformVerifier } else { RootCerts::WebPki };
    ureq::Agent::config_builder().tls_config(TlsConfig::builder().root_certs(roots).build()).user_agent(crate::geo::fetch::USER_AGENT).timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(40))).timeout_global(Some(Duration::from_secs(40 * 60))).build().into()
}

/// The answer at an address, asked again by the system's certificates where the connection is
/// not trusted by the program's.
fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    let ask = |system: bool| agent(system).get(url).header("Accept", if url == LATEST { "application/vnd.github+json" } else { "*/*" }).call();
    match ask(false) {
        Err(e) if e.to_string().contains("certificate") => {
            log::warn!("{url}: {e}; by the system's certificates");
            ask(true).map_err(net)
        }
        r => r.map_err(net),
    }
}

/// The platform's name in the package files.
fn platform() -> Option<(&'static str, &'static str, &'static str)> {
    let os = if cfg!(target_os = "windows") {
        ("windows", "zip")
    } else if cfg!(target_os = "macos") {
        ("macos", "zip")
    } else if cfg!(target_os = "linux") {
        ("linux", "tar.gz")
    } else {
        return None;
    };
    let arch = if cfg!(target_arch = "x86_64") {
        "x64"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        return None;
    };
    Some((os.0, arch, os.1))
}

/// "1.2.3" or "v1.2.3" as numbers.
pub fn parse_version(s: &str) -> Option<Vec<u64>> {
    s.trim().trim_start_matches('v').split('-').next()?.split('.').map(|p| p.parse().ok()).collect()
}

pub fn newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// The release in GitHub's answer, when it is newer than `current` and has a package for
/// this platform.
pub fn pick(body: &str, current: &str, os: &str, arch: &str, ext: &str) -> Result<Option<Release>, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let tag = v.get("tag_name").and_then(|t| t.as_str()).ok_or("no tag in the answer")?;
    if !newer(tag, current) {
        return Ok(None);
    }
    let version = tag.trim_start_matches('v').to_string();
    let wanted = package(&version, os, arch, ext);
    let assets = v.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let find = |name: &str| assets.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some(name)).and_then(|a| a.get("browser_download_url")).and_then(|u| u.as_str()).map(String::from);
    let Some(url) = find(&wanted) else {
        return Err(format!("{} {version}: {wanted}", tr("The release has no package", "В релизе нет пакета")));
    };
    Ok(Some(Release { version, notes: v.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string(), asset: wanted, url, sums_url: find("SHA256SUMS") }))
}

/// A release's package for a platform. The one beside it called `openMapper-…`, with the program
/// under its old name, is for the versions up to 0.8.1, which look for that one.
fn package(version: &str, os: &str, arch: &str, ext: &str) -> String {
    format!("OpenAgus-{version}-{os}-{arch}.{ext}")
}

fn latest() -> Result<Option<Release>, String> {
    let (os, arch, ext) = platform().ok_or_else(|| tr("No automatic updates for this system.", "Для этой системы нет автообновления.").to_string())?;
    let current = env!("CARGO_PKG_VERSION");
    let api = get(LATEST).and_then(|mut r| r.body_mut().read_to_string().map_err(net)).and_then(|b| pick(&b, current, os, arch, ext));
    match api {
        Ok(r) => Ok(r),
        // (refused for asking too often, or the answer is not one: by way of the page)
        Err(e) => {
            log::warn!("GitHub's API: {e}; asking the releases' page");
            by_page(current, os, arch, ext).map_err(|_| e)
        }
    }
}

/// The newest release as the releases' web page leads to it.
fn by_page(current: &str, os: &str, arch: &str, ext: &str) -> Result<Option<Release>, String> {
    use ureq::ResponseExt;
    let r = get(PAGE)?;
    let to = r.get_uri().path().to_string();
    let Some(mut rel) = by_tag(to.rsplit('/').next().unwrap_or(""), current, os, arch, ext)? else { return Ok(None) };
    rel.notes = fetch(&format!("{NOTES}/v{}/NOVEDADES.md", rel.version), 4 << 20, None).ok().and_then(|b| notes_of(&String::from_utf8_lossy(&b), &rel.version)).unwrap_or_default();
    Ok(Some(rel))
}

/// The release of a tag, its files where the release workflow puts them.
fn by_tag(tag: &str, current: &str, os: &str, arch: &str, ext: &str) -> Result<Option<Release>, String> {
    if parse_version(tag).is_none() {
        return Err(format!("no release: {tag}"));
    }
    if !newer(tag, current) {
        return Ok(None);
    }
    let version = tag.trim_start_matches('v').to_string();
    let asset = package(&version, os, arch, ext);
    Ok(Some(Release { url: format!("{FILES}/v{version}/{asset}"), sums_url: Some(format!("{FILES}/v{version}/SHA256SUMS")), asset, version, notes: String::new() }))
}

/// A version's section of the notes.
fn notes_of(text: &str, version: &str) -> Option<String> {
    let mut lines = text.lines().skip_while(|l| !l.starts_with(&format!("## {version} ")));
    lines.next()?;
    Some(lines.take_while(|l| !l.starts_with("## ")).collect::<Vec<_>>().join("\n").trim().to_string())
}

fn net(e: ureq::Error) -> String {
    format!("{} ({e})", tr("No connection to GitHub: are you online?", "Нет связи с GitHub: есть ли интернет?"))
}

/// A file, `come` told how many hundredths of it are here.
fn fetch(url: &str, limit: u64, come: Option<&AtomicU8>) -> Result<Vec<u8>, String> {
    let mut r = get(url)?;
    let whole = r.body().content_length();
    let mut reader = r.body_mut().with_config().limit(limit).reader();
    let mut out = Vec::new();
    let mut part = vec![0u8; 1 << 16];
    loop {
        let n = reader.read(&mut part).map_err(|e| format!("{} ({e})", tr("No connection to GitHub: are you online?", "Нет связи с GitHub: есть ли интернет?")))?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&part[..n]);
        if let (Some(c), Some(w)) = (come, whole.filter(|w| *w > 0)) {
            c.store((out.len() as u64 * 100 / w).min(100) as u8, Ordering::Relaxed);
        }
    }
    if whole.is_some_and(|w| w != out.len() as u64) {
        return Err(tr("The download was cut short.", "Скачивание прервалось.").to_string());
    }
    Ok(out)
}

/// The hash a SHA256SUMS file gives for a file name.
pub fn hash_in(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (h, f) = l.split_once(char::is_whitespace)?;
        (f.trim().trim_start_matches('*') == name).then(|| h.to_lowercase())
    })
}

fn download_and_replace(r: &Release, come: &AtomicU8) -> Result<(), String> {
    // (a line that drops is tried once more)
    let bytes = fetch(&r.url, 400 << 20, Some(come)).or_else(|e| {
        log::warn!("downloading {}: {e}; once more", r.version);
        fetch(&r.url, 400 << 20, Some(come))
    })?;
    // the package must be the one the release lists: no sums, no update
    let sums_url = r.sums_url.as_ref().ok_or_else(|| tr("The release has no SHA256SUMS: not installed.", "В релизе нет SHA256SUMS: не устанавливаю.").to_string())?;
    let sums = String::from_utf8_lossy(&fetch(sums_url, 1 << 20, None)?).to_string();
    let want = hash_in(&sums, &r.asset).ok_or_else(|| tr("The package is not in SHA256SUMS: not installed.", "Пакета нет в SHA256SUMS: не устанавливаю.").to_string())?;
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if got != want {
        return Err(tr("The download does not match its checksum: not installed.", "Скачанное не совпадает с контрольной суммой: не устанавливаю.").to_string());
    }
    let program = extract_program(&r.asset, &bytes)?;
    replace_self(&program).map_err(|e| format!("{}: {e}", tr("Could not replace the program", "Не удалось заменить программу")))
}

/// The program's file out of the package.
fn extract_program(asset: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let exe = if cfg!(windows) { crate::own_name::FILE } else { "openmapper" };
    if asset.ends_with(".zip") {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| e.to_string())?;
            let name = f.name().map_err(|e| e.to_string())?.replace('\\', "/");
            let ok = name.rsplit('/').next() == Some(exe) && (!cfg!(target_os = "macos") || name.ends_with("Contents/MacOS/openmapper"));
            if f.is_file() && ok {
                let mut out = Vec::new();
                f.read_to_end(&mut out).map_err(|e| e.to_string())?;
                return Ok(out);
            }
        }
        return Err(tr("The package has no program in it.", "В пакете нет программы.").to_string());
    }
    // a tar.gz (Linux): unpacked by the system's tar into a folder of its own
    let dir = std::env::temp_dir().join(format!("openmapper-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tarball = dir.join("package.tar.gz");
    std::fs::write(&tarball, bytes).map_err(|e| e.to_string())?;
    let st = std::process::Command::new("tar").arg("-xzf").arg(&tarball).arg("-C").arg(&dir).status().map_err(|e| format!("tar: {e}"))?;
    let found = if st.success() { find_file(&dir, exe) } else { None };
    let out = found.map(std::fs::read);
    let _ = std::fs::remove_dir_all(&dir);
    match out {
        Some(Ok(b)) => Ok(b),
        Some(Err(e)) => Err(e.to_string()),
        None => Err(tr("The package has no program in it.", "В пакете нет программы.").to_string()),
    }
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().map(|n| n == name).unwrap_or(false) {
            return Some(p);
        }
    }
    None
}

/// Puts the new program where the running one is. The running file may be renamed (Windows)
/// or replaced (elsewhere) while it runs; the old one is removed at the next start.
fn replace_self(program: &[u8]) -> std::io::Result<()> {
    let exe = std::env::current_exe()?.canonicalize()?;
    let new = exe.with_extension("new");
    std::fs::write(&new, program)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))?;
    }
    // (Windows lets a running program be renamed, not overwritten; elsewhere the new file
    // simply takes the old one's place and the running program keeps its own copy)
    #[cfg(windows)]
    {
        let old = exe.with_extension("old");
        let _ = std::fs::remove_file(&old);
        if let Err(e) = std::fs::rename(&exe, &old).and_then(|_| std::fs::rename(&new, &exe)) {
            if !exe.exists() && old.exists() {
                let _ = std::fs::rename(&old, &exe);
            }
            let _ = std::fs::remove_file(&new);
            return Err(e);
        }
    }
    #[cfg(not(windows))]
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    #[cfg(target_os = "macos")]
    {
        // (the app's signature covered the old program: signed again, ad hoc, like the package)
        if let Some(app) = exe.ancestors().find(|p| p.extension().map(|e| e == "app").unwrap_or(false)) {
            let _ = std::process::Command::new("codesign").args(["--force", "--deep", "--sign", "-"]).arg(app).status();
        }
    }
    Ok(())
}

/// Removes what an update left beside the program (called at start).
pub fn clean_up() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old"));
        let _ = std::fs::remove_file(exe.with_extension("new"));
        // (what the update of a version up to 0.8.1 left, under the name it had)
        let _ = std::fs::remove_file(exe.with_file_name("openmapper.old"));
    }
}

/// Starts the program again (with the map it was given, if any) and ends this one.
pub fn restart() -> ! {
    if let Ok(exe) = std::env::current_exe() {
        let mut c = std::process::Command::new(exe);
        c.args(std::env::args_os().skip(1));
        let _ = c.spawn();
    }
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("v0.1.1", "0.1.0"));
        assert!(newer("0.2.0", "0.1.9"));
        assert!(newer("v0.10.0", "0.9.0"));
        assert!(!newer("v0.1.0", "0.1.0"));
        assert!(!newer("v0.0.9", "0.1.0"));
        assert!(!newer("nonsense", "0.1.0"));
    }

    #[test]
    fn release_for_a_platform() {
        let body = r#"{"tag_name":"v0.1.1","body":"notes","assets":[
            {"name":"openMapper-0.1.1-windows-x64.zip","browser_download_url":"https://x/old.zip"},
            {"name":"OpenAgus-0.1.1-windows-x64.zip","browser_download_url":"https://x/w.zip"},
            {"name":"SHA256SUMS","browser_download_url":"https://x/sums"}]}"#;
        let r = pick(body, "0.1.0", "windows", "x64", "zip").unwrap().unwrap();
        assert_eq!(r.version, "0.1.1");
        assert_eq!(r.url, "https://x/w.zip");
        assert_eq!(r.sums_url.as_deref(), Some("https://x/sums"));
        assert!(pick(body, "0.1.1", "windows", "x64", "zip").unwrap().is_none());
        assert!(pick(body, "0.1.0", "linux", "x64", "tar.gz").is_err());
    }

    #[test]
    fn a_release_by_its_page() {
        let r = by_tag("v0.5.9", "0.5.8", "windows", "x64", "zip").unwrap().unwrap();
        assert_eq!(r.url, "https://github.com/agustinrichettajuan-collab/OpenAgus/releases/download/v0.5.9/OpenAgus-0.5.9-windows-x64.zip");
        assert!(r.sums_url.unwrap().ends_with("/v0.5.9/SHA256SUMS"));
        assert!(by_tag("v0.5.8", "0.5.8", "windows", "x64", "zip").unwrap().is_none());
        assert!(by_tag("latest", "0.5.8", "windows", "x64", "zip").is_err(), "no release there");
        let text = "# Notes\n\n## 0.5.9 - 2026-12-24\n\n### New\n- One\n\n## 0.5.8 - 2026-12-23\n- Two\n";
        assert_eq!(notes_of(text, "0.5.9").unwrap(), "### New\n- One");
        assert_eq!(notes_of(text, "0.5.8").unwrap(), "- Two");
        assert!(notes_of(text, "0.5.7").is_none());
    }

    /// Installed by itself, the program restarts at once with no map open; with one, only when
    /// asked, and never over unsaved work.
    #[test]
    fn it_restarts_when_nobody_is_working() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::icons::fonts());
        let mut prefs = Prefs::default();
        assert_eq!(Mode::from_code(&prefs.update_mode), Mode::Auto);
        let mut run = |u: &mut Updater, unsaved: bool, working: bool| { let mut out = false; let _ = ctx.run_ui(Default::default(), |ui| out = u.frame(&ui.ctx().clone(), &mut prefs, unsaved, working)); out };
        let mut u = Updater::new();
        u.state = State::Installed("9.9.9".into());
        assert!(run(&mut u, false, false));
        assert!(!run(&mut u, false, true) && !run(&mut u, true, true));
        u.asked = true;
        assert!(!run(&mut u, true, true), "not over unsaved work");
        assert!(run(&mut u, false, true));
    }

    /// `OPENMAPPER_NET=1`: the real releases, found both ways, and the newest downloaded whole.
    #[test]
    fn the_real_releases() {
        if std::env::var_os("OPENMAPPER_NET").is_none() {
            return;
        }
        let a = get(LATEST).and_then(|mut r| r.body_mut().read_to_string().map_err(net)).and_then(|b| pick(&b, "0.4.0", "windows", "x64", "zip")).unwrap().unwrap();
        let b = by_page("0.4.0", "windows", "x64", "zip").unwrap().unwrap();
        println!("SHOW {} {} {} notes {} / {}", a.version, b.version, b.url, a.notes.len(), b.notes.len());
        assert_eq!((&a.version, &a.url, &a.sums_url), (&b.version, &b.url, &b.sums_url));
        let come = AtomicU8::new(0);
        let zip = fetch(&b.url, 400 << 20, Some(&come)).unwrap();
        let sums = String::from_utf8(fetch(b.sums_url.as_ref().unwrap(), 1 << 20, None).unwrap()).unwrap();
        let got: String = Sha256::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hash_in(&sums, &b.asset).unwrap(), got);
        assert_eq!(come.load(Ordering::Relaxed), 100);
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&zip)).unwrap();
        assert!((0..z.len()).any(|i| z.by_index(i).unwrap().name().unwrap().replace('\\', "/").ends_with("/OpenAgus.exe")));
    }

    #[test]
    fn sums() {
        let s = "AB12  openMapper-0.1.1-windows-x64.zip\ncd34 *other.zip\n";
        assert_eq!(hash_in(s, "openMapper-0.1.1-windows-x64.zip").as_deref(), Some("ab12"));
        assert_eq!(hash_in(s, "other.zip").as_deref(), Some("cd34"));
        assert_eq!(hash_in(s, "none"), None);
    }
}
