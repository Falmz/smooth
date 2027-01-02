//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::Date;
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::Plan;
mod limits;
pub use limits::Limits;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Key(os::keys::Key),
    LearnedWord(String),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Batteries(crate::battery::Snapshot),
    Screens(Vec<os::power::Screen>),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    CaptureStatus(&'static str, &'static str),
    CaptureForEdit(&'static str, &'static str, Pixels),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(crate::icons::Load, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Request, Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Request, Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Request, Vec<(String, String)>),
    Files(Request, Vec<os::files::Hit>),
    Weather(Request, Option<Weather>),
    Towns(Request, Vec<Town>),
    Events(Request, Vec<Event>),
    Github(Request, Vec<(Date, u8, u32)>),
    Limits(Request, Vec<Plan>, Found),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    TypingPack(crate::typing_pack::Status),
    /// A verified file is ready. Automatic installs wait for an idle desktop.
    Prepared(Result<(), String>, bool),
    /// The threads of T3 Code, if they could be read.
    Agents(Request, Option<Vec<Agent>>),
    /// The main wallpaper preview, plus the requested per-screen colours and glass.
    Wallpaper {
        request: u64,
        small: Pixels,
        accent: Option<Color>,
        icon_accents: HashMap<isize, Option<Color>>,
        blurred: Vec<(isize, Pixels)>,
    },
    Wallpapers(Vec<String>),
    Engine(u64, Box<crate::wallpaper_engine::Sampler>, crate::wallpaper_engine::Accents),
    ChosenIcon(String, String, Option<String>),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        if self.tx.send(m).is_err() || self.host == 0 {
            return;
        }
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                if PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0)).is_err() {
                    self.awake();
                }
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    /// The clipboard listener ignores our own writes. Send only captures
    /// the user opted to remember through the normal screenshot preview.
    pub fn copy_capture(&self, title: &'static str, clip: os::clipboard::Clip, history: bool, shot_text: bool) {
        use os::clipboard::{self, Clip, ShotWrite};
        let status = match &clip {
            Clip::Image(p) if shot_text => {
                let before = clipboard::sequence();
                self.send(Msg::CaptureStatus(title, tr("Recognising text…")));
                let text = crate::capture::recognize(p);
                let outcome = clipboard::write_screenshot(self.host, p, text.as_deref().ok(), before);
                Some(match outcome {
                    ShotWrite::Both => tr("Image and text copied"),
                    ShotWrite::Image if text.is_err() => tr("Image copied. OCR unavailable"),
                    ShotWrite::Image if text.as_ref().is_ok_and(|s| s.trim().is_empty()) => tr("Image copied. No text found"),
                    ShotWrite::Image => tr("Only the image was copied"),
                    ShotWrite::Failed | ShotWrite::Changed => {
                        // Keep the original accessible for editing without adding
                        // a screenshot to history that was never copied.
                        let body = if outcome == ShotWrite::Changed { tr("Clipboard changed. Edit image") } else { tr("Copy failed. Edit image") };
                        if let Clip::Image(pixels) = clip {
                            self.send(Msg::CaptureForEdit(title, body, pixels));
                        }
                        return;
                    }
                })
            }
            _ if clipboard::write(self.host, &clip) => None,
            _ => {
                self.send(Msg::CaptureStatus(title, tr("Could not copy to the clipboard")));
                return;
            }
        };
        let copied = Msg::CaptureStatus(title, status.unwrap_or_else(|| tr("Copied to clipboard")));
        if let os::clipboard::Clip::Image(p) = clip {
            if let Some(item) = history.then(|| keep_picture(&p, None, true)).flatten() {
                // Send the preview last so it takes precedence in the pill.
                self.send(copied);
                self.send(Msg::Copied(item));
            } else {
                // Only keep this frame in memory for the life of the toast.
                self.send(Msg::CaptureForEdit(title, status.unwrap_or_else(|| tr("Copied. Edit image")), p));
            }
        } else {
            self.send(copied);
        }
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader {
    tx: SyncSender<crate::icons::Load>,
    outstanding: usize,
    deferred: bool,
}
impl Loader {
    // Include decoded pictures waiting for the UI, not just queued work.
    const LIMIT: usize = 32;

    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = sync_channel::<crate::icons::Load>(Self::LIMIT);
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok(load) = rx.lock().unwrap().recv() else { return };
                let p = if load.current() {
                    // Report completion even if one decoder panics. Otherwise
                    // the UI loses a slot permanently and this worker exits.
                    std::panic::catch_unwind(|| crate::icons::load(&load.key)).unwrap_or_default()
                } else {
                    None
                };
                link.send(Msg::Icon(load, p));
            });
        }
        Loader { tx, outstanding: 0, deferred: false }
    }

    pub fn load(&mut self, cache: &mut crate::icons::Cache, key: String) {
        if self.outstanding == Self::LIMIT {
            self.deferred = true;
            return;
        }
        let Some(load) = cache.begin(key) else { return };
        match self.tx.try_send(load) {
            Ok(()) => self.outstanding += 1,
            Err(error) => {
                let load = match error {
                    std::sync::mpsc::TrySendError::Full(load) | std::sync::mpsc::TrySendError::Disconnected(load) => load,
                };
                cache.finish(load, None);
            }
        }
    }

    pub fn complete(&mut self, cache: &mut crate::icons::Cache, load: crate::icons::Load, pixels: Option<Pixels>) -> bool {
        self.outstanding -= 1;
        // Even a cancelled job frees a slot for a visible icon. Let the
        // next repaint request what is still visible after scrolling.
        let deferred = std::mem::take(&mut self.deferred);
        cache.finish(load, pixels) || deferred
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> SyncSender<()> {
    // At most one wake-up is useful while a previous picture is being
    // saved. The worker always reads the latest clipboard contents.
    let (tx, rx) = sync_channel::<()>(1);
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let shot = is_shot(&os::clipboard::owner_program().unwrap_or_default(), os::keys::since_snip());
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_external(link.host, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, shot),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), shot),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, shot: bool) -> Option<Copied> {
    let path = crate::clips::pictures::keep(&data_dir().join("stash"), p, png, shot)?;
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<Option<bool>> {
    let (tx, rx) = channel::<Option<bool>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut top) = rx.recv() {
            while let Ok(t) = rx.try_recv() {
                top = t;
            }
            let now = s.sample();
            link.send(Msg::Stats(now, top.map(|m| s.top(6, m))));
        }
    });
    tx
}

fn app_list(mut installed: Vec<os::apps::App>, steam: Vec<os::apps::App>) -> Vec<os::apps::App> {
    // Steam also puts shortcuts in Start. Keep Windows' entry when both exist.
    if !steam.is_empty() {
        let mut names: std::collections::HashSet<_> = installed.iter().map(|a| a.name.clone()).collect();
        installed.extend(steam.into_iter().filter(|g| names.insert(g.name.clone())));
    }
    installed.sort_by_cached_key(|a| a.name.chars().map(smooth_core::search::fold).collect::<String>());
    installed
}

pub fn apps(jobs: &mut Latest, link: &Link) {
    let link = link.clone();
    jobs.run("apps", move |r| {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        let pins = os::apps::taskbar_pins();
        if !r.current() {
            return;
        }
        link.send(Msg::Pins(r.clone(), pins));
        let installed = os::apps::installed();
        if !r.current() {
            return;
        }
        let v = app_list(installed, os::apps::steam());
        if r.current() {
            link.send(Msg::Apps(r, v));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(jobs: &mut Latest, link: &Link) {
    let link = link.clone();
    jobs.run("recent", move |r| {
        let files = os::apps::recent(6);
        if r.current() {
            link.send(Msg::Recent(r, files));
        }
    });
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

pub fn files(jobs: &mut Latest, link: &Link, query: &str) {
    let query = query.to_string();
    let link = link.clone();
    jobs.run("files", move |r| {
        const MAX: usize = 8;
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if !r.current() {
            return;
        }
        if hits.len() >= MAX {
            link.send(Msg::Files(r, hits));
            return;
        }
        if !hits.is_empty() {
            link.send(Msg::Files(r.clone(), hits.clone()));
        }
        let more = os::files::elsewhere_while(&query, MAX - hits.len(), || r.current());
        if !more.is_empty() && r.current() {
            hits.extend(more);
            link.send(Msg::Files(r, hits));
        }
    });
}

// A slow request can outlive a settings change or a new search. Keep only
// the latest pending job for each service, and check its ticket again when
// the UI consumes the response (it may already be in the message queue).
#[derive(Clone)]
pub struct Request(Weak<()>);

impl Request {
    pub fn current(&self) -> bool {
        self.0.strong_count() != 0
    }

    fn fetch(&self, url: &str, limit: usize) -> Option<String> {
        if !self.current() {
            return None;
        }
        let mut bytes = Vec::new();
        os::web::download(url, limit, |part| {
            if !self.current() {
                return Err(windows::Win32::Foundation::E_ABORT.into());
            }
            bytes.try_reserve(part.len()).map_err(|_| windows::core::Error::from_hresult(windows::Win32::Foundation::E_OUTOFMEMORY))?;
            bytes.extend_from_slice(part);
            Ok(())
        })
        .ok()?;
        if !self.current() {
            return None;
        }
        String::from_utf8(bytes).ok()
    }
}

type Work = Box<dyn FnOnce() + Send>;

#[derive(Default)]
pub struct Latest {
    current: Option<Arc<()>>,
    next: Arc<Mutex<Option<Work>>>,
    worker: Weak<()>,
}

impl Latest {
    pub fn cancel(&mut self) {
        self.current = None;
        self.next.lock().unwrap().take();
    }

    fn run(&mut self, name: &'static str, job: impl FnOnce(Request) + Send + 'static) {
        let owner = Arc::new(());
        let request = Request(Arc::downgrade(&owner));
        self.current = Some(owner);
        let mut slot = self.next.lock().unwrap();
        *slot = Some(Box::new(move || {
            if request.current() {
                job(request);
            }
        }));
        if self.worker.strong_count() != 0 {
            return;
        }
        let running = Arc::new(());
        self.worker = Arc::downgrade(&running);
        drop(slot);
        let next = self.next.clone();
        thread(name, move || loop {
            let mut slot = next.lock().unwrap();
            let Some(work) = slot.take() else {
                // Retire under the same lock as submission, so a request
                // cannot land between finding an empty slot and exiting.
                drop(running);
                return;
            };
            drop(slot);
            // A newer job can already be waiting. A panic in one query must
            // not strand it until yet another edit or scheduled refresh.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
        });
    }
}

#[derive(Default)]
pub struct Feeds {
    pub limits: Limits,
    pub agents: Latest,
    pub weather: Latest,
    pub towns: Latest,
    pub calendars: Latest,
    pub github: Latest,
}

pub(crate) const DOCUMENT_LIMIT: usize = 8 << 20;
const WEATHER_LIMIT: usize = 1 << 20;

pub fn weather(jobs: &mut Latest, link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    jobs.run("weather", move |request| {
        let forecast = request.fetch(&url, WEATHER_LIMIT).and_then(|j| feeds::weather(&j));
        if request.current() {
            link.send(Msg::Weather(request, forecast));
        }
    });
}
pub fn towns(jobs: &mut Latest, link: &Link, name: &str) {
    let lang = match smooth_core::i18n::language() {
        smooth_core::config::Lang::Ru => "ru",
        smooth_core::config::Lang::Pl => "pl",
        _ => "en",
    };
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    jobs.run("towns", move |request| {
        let results = request.fetch(&url, WEATHER_LIMIT).map(|j| feeds::towns(&j)).unwrap_or_default();
        if request.current() {
            link.send(Msg::Towns(request, results));
        }
    });
}

fn regular_file(path: &std::path::Path) -> std::io::Result<(std::fs::File, std::fs::Metadata)> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT};
    let file = std::fs::File::options().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok((file, meta))
}

pub(crate) fn document(path: &std::path::Path) -> std::io::Result<(String, std::fs::Metadata)> {
    use std::io::Read;
    let (file, meta) = regular_file(path)?;
    if meta.len() > DOCUMENT_LIMIT as u64 {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    let mut text = String::new();
    file.take(DOCUMENT_LIMIT as u64 + 1).read_to_string(&mut text)?;
    if text.len() > DOCUMENT_LIMIT {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    Ok((text, meta))
}

fn cached_calendar(path: &std::path::Path) -> Option<String> {
    document(path).ok().map(|d| d.0)
}

fn calendar(copy: &std::path::Path, fresh: Option<String>, today: Date, budget: &mut ics::Budget, request: &Request) -> Option<Vec<Event>> {
    let mut parse = |text: &str| {
        let text = text.trim_start_matches('\u{feff}').trim();
        if !request.current() || text.lines().next()?.trim() != "BEGIN:VCALENDAR" || text.lines().next_back()?.trim() != "END:VCALENDAR" {
            return None;
        }
        ics::try_events(text, today.add(-60), today.add(370), &to_local, budget)
    };
    if let Some(text) = fresh {
        if let Some(events) = parse(&text) {
            if request.current() {
                let _ = smooth_core::store::write_atomic(copy, text.as_bytes());
            }
            return Some(events);
        }
    }
    if !request.current() {
        return None;
    }
    parse(&cached_calendar(copy)?)
}

pub fn calendars(jobs: &mut Latest, link: &Link, urls: Vec<String>) {
    let link = link.clone();
    jobs.run("calendars", move |request| {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let mut all = vec![];
        let mut budget = ics::Budget::default();
        let mut seen = std::collections::HashSet::new();
        for u in &urls {
            if !request.current() {
                return;
            }
            if !seen.insert(u) {
                continue;
            }
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            if let Some(events) = calendar(&copy, request.fetch(u, DOCUMENT_LIMIT), today, &mut budget, &request) {
                all.extend(events);
            }
        }
        if request.current() {
            all.sort_by_key(|e| e.start);
            link.send(Msg::Events(request, all));
        }
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(jobs: &mut Latest, link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    jobs.run("github", move |request| {
        if let Some(t) = request.fetch(&url, DOCUMENT_LIMIT) {
            link.send(Msg::Github(request, feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub t3: Option<usize>,
    pub own: Vec<usize>,
}

pub fn agents(jobs: &mut Latest, link: &Link) {
    let link = link.clone();
    jobs.run("agents", move |r| {
        let rows = os::agents::root().and_then(|root| os::agents::read(&root));
        if r.current() {
            link.send(Msg::Agents(r, rows.map(|rows| smooth_core::agents::agents(&rows))));
        }
    });
}

pub fn engine(link: &Link, revision: u64, monitors: Vec<os::util::Monitor>, mut sampler: Box<crate::wallpaper_engine::Sampler>) {
    let link = link.clone();
    thread("wallpaper-engine", move || {
        let accents = sampler.sample(revision, &monitors);
        link.send(Msg::Engine(revision, sampler, accents));
    });
}

/// The first overlay is the one used for Opal's main accent and wallpaper preview.
pub fn wallpaper(link: &Link, request: u64, screens: Vec<os::util::Monitor>, blur: Option<usize>, icons: bool) {
    let link = link.clone();
    thread("wallpaper", move || link.send(sample_wallpapers(request, &screens, blur, icons, os::wallpaper::current)));
}

fn sample_wallpapers(request: u64, screens: &[os::util::Monitor], blur: Option<usize>, icons: bool, current: impl Fn(i32, i32) -> os::wallpaper::Picture) -> Msg {
    let centre = |m: &os::util::Monitor| (m.x + m.w / 2, m.y + m.h / 2);
    let (x, y) = screens.first().map_or((0, 0), centre);
    let primary = current(x, y);
    let small = os::wallpaper::pixels(&primary, 320, 180);
    let accent = smooth_core::color::accent(&small.rgba());
    let mut icon_accents = HashMap::new();
    let mut blurred = vec![];
    for (i, m) in screens.iter().enumerate() {
        if icons && i == 0 {
            icon_accents.insert(m.id, accent);
        }
        if blur.is_none() && (!icons || i == 0) {
            continue;
        }
        let (x, y) = centre(m);
        let secondary = (i != 0).then(|| current(x, y));
        let mut p = os::wallpaper::pixels(secondary.as_ref().unwrap_or(&primary), (m.w / 8).max(1) as u32, (m.h / 8).max(1) as u32);
        // Use the glass pixels before blurring. A neutral wallpaper gets its own None entry.
        if icons && i != 0 {
            icon_accents.insert(m.id, smooth_core::color::accent(&p.rgba()));
        }
        if let Some(radius) = blur {
            p.blur(radius);
            blurred.push((m.id, p));
        }
    }
    Msg::Wallpaper { request, small, accent, icon_accents, blurred }
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String, profile: Option<String>) {
    let link = link.clone();
    os::util::dialog_thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p, profile));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use os::util::Monitor;
    use os::wallpaper::Picture::Colour;

    #[test]
    fn app_sort_is_stable_and_prefers_installed_shortcuts_to_steam_duplicates() {
        let app = |id: &str, name: &str| os::apps::App { id: id.into(), name: name.into(), ..Default::default() };
        let list = app_list(vec![app("a", "Ёж"), app("b", "Game"), app("c", "Еж")], vec![app("d", "Game"), app("e", "Łódź"), app("f", "Łódź")]);
        assert_eq!(list.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["b", "e", "a", "c"]);
    }

    #[test]
    fn reopening_start_rejects_queued_index_batches_and_recent_files() {
        let (link, rx) = Link::new(0);
        let mut files = Latest::default();
        let mut recent = Latest::default();
        let wait = Duration::from_secs(5);
        let send = link.clone();
        files.run("files-test", move |r| {
            send.send(Msg::Files(r.clone(), vec![]));
            send.send(Msg::Files(r, vec![]));
        });
        let Msg::Files(first, _) = rx.recv_timeout(wait).unwrap() else { panic!("expected index hit") };
        assert!(first.current());
        files.cancel();
        let send = link.clone();
        files.run("files-test", move |r| send.send(Msg::Files(r, vec![])));
        let Msg::Files(old, _) = rx.recv_timeout(wait).unwrap() else { panic!("expected second batch") };
        let Msg::Files(new, _) = rx.recv_timeout(wait).unwrap() else { panic!("expected fresh result") };
        assert!(!first.current() && !old.current() && new.current());
        recent.run("recent-test", move |r| link.send(Msg::Recent(r, vec![])));
        let Msg::Recent(list, _) = rx.recv_timeout(wait).unwrap() else { panic!("expected recent files") };
        recent.cancel();
        assert!(!list.current() && new.current());
    }

    #[test]
    fn a_disconnected_shell_never_posts_a_wakeup() {
        let (link, rx) = Link::new(0);
        drop(rx);
        link.send(Msg::Dragged);
        assert!(!link.woken.load(SeqCst));
    }

    #[test]
    fn icon_queue_is_bounded_until_the_ui_processes_results() {
        let (tx, rx) = sync_channel(Loader::LIMIT);
        let mut loader = Loader { tx, outstanding: 0, deferred: false };
        let mut cache = crate::icons::Cache::default();
        loader.load(&mut cache, "app:0".into());
        loader.load(&mut cache, "app:0".into());
        assert_eq!(loader.outstanding, 1);
        for i in 1..Loader::LIMIT {
            loader.load(&mut cache, format!("app:{i}"));
        }
        let waiting: Vec<_> = rx.try_iter().collect();
        assert_eq!(waiting.len(), Loader::LIMIT);
        for i in 0..1000 {
            loader.load(&mut cache, format!("deferred:{i}"));
        }
        assert!(rx.try_recv().is_err());
        assert!(cache.get("deferred:999").is_none());
        let mut results = waiting.into_iter();
        let first = results.next().unwrap();
        cache.remove(&first.key);
        assert!(loader.complete(&mut cache, first, None));
        assert!(cache.get("app:0").is_none());
        loader.load(&mut cache, "deferred:999".into());
        let next = rx.try_recv().unwrap();
        assert_eq!(next.key, "deferred:999");
        for load in results.chain([next]) {
            assert!(!loader.complete(&mut cache, load, None));
        }
        assert_eq!(loader.outstanding, 0);
    }

    #[test]
    fn picture_workers_finish_a_second_batch_after_the_ui_catches_up() {
        use std::fs;
        struct Images(PathBuf);
        impl Drop for Images {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _apartment = os::util::mta().unwrap();
        let dir = std::env::temp_dir().join(format!("Opal-icons-{:?}", windows::core::GUID::new().unwrap()));
        fs::create_dir(&dir).unwrap();
        let dir = Images(dir);
        let image = Pixels { w: 1, h: 1, bgra: vec![30, 20, 10, 255] };
        let keys: Vec<_> = (0..Loader::LIMIT + 8)
            .map(|i| {
                let path = dir.0.join(format!("image-{i}.png"));
                os::image::save_png(&path, &image).unwrap();
                format!("wall:{}", path.display())
            })
            .collect();
        let (link, rx) = Link::new(0);
        // The test receives from the channel directly, without a desktop window.
        link.woken.store(true, SeqCst);
        let mut loader = Loader::new(&link);
        let mut cache = crate::icons::Cache::default();
        for expected in [Loader::LIMIT, 8, 0] {
            for k in &keys {
                if cache.get(k).is_none() {
                    loader.load(&mut cache, k.clone());
                }
            }
            assert_eq!(loader.outstanding, expected);
            for _ in 0..expected {
                let Msg::Icon(load, pixels) = rx.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!("unexpected message") };
                assert_eq!(pixels.as_ref(), Some(&image));
                assert!(loader.complete(&mut cache, load, pixels));
            }
        }
        assert!(keys.iter().all(|k| matches!(cache.get(k), Some(Some(_)))));
    }

    #[test]
    fn disconnected_picture_worker_does_not_leave_a_pending_request() {
        let (tx, rx) = sync_channel(Loader::LIMIT);
        drop(rx);
        let mut loader = Loader { tx, outstanding: 0, deferred: false };
        let mut cache = crate::icons::Cache::default();
        loader.load(&mut cache, "app".into());
        assert_eq!(loader.outstanding, 0);
        assert!(matches!(cache.get("app"), Some(None)));
    }

    #[test]
    fn a_failed_worker_call_does_not_strand_its_queued_replacement() {
        let mut jobs = Latest::default();
        let (ready, started) = channel();
        let (release, blocked) = channel();
        let (done, finished) = channel();
        let wait = Duration::from_secs(5);
        jobs.run("latest-test", move |_| {
            ready.send(()).unwrap();
            blocked.recv_timeout(wait).unwrap();
            panic!("simulated query failure");
        });
        started.recv_timeout(wait).unwrap();
        jobs.run("latest-test", move |r| done.send(r).unwrap());
        release.send(()).unwrap();
        assert!(finished.recv_timeout(wait).unwrap().current());
    }

    #[test]
    fn only_latest_queued_job_runs_and_old_results_expire() {
        let mut jobs = Latest::default();
        let (sent, received) = channel();
        let (release, blocked) = channel();
        let wait = Duration::from_secs(5);
        let first = sent.clone();
        jobs.run("feed-test", move |r| {
            first.send((0, r)).unwrap();
            blocked.recv_timeout(wait).unwrap();
        });
        let (id, ticket) = received.recv_timeout(wait).unwrap();
        assert_eq!(id, 0);
        assert!(ticket.current());
        for i in 1..=100 {
            let tx = sent.clone();
            jobs.run("feed-test", move |r| tx.send((i, r)).unwrap());
        }
        assert!(!ticket.current());
        assert!(received.try_recv().is_err());
        release.send(()).unwrap();
        let (id, newest) = received.recv_timeout(wait).unwrap();
        assert_eq!(id, 100);
        assert!(newest.current());
        jobs.cancel();
        assert!(!newest.current());
        jobs.run("feed-test", move |r| sent.send((101, r)).unwrap());
        assert_eq!(received.recv_timeout(wait).unwrap().0, 101);
    }

    #[test]
    fn cancellation_drops_pending_work_even_without_a_new_request() {
        let mut jobs = Latest::default();
        let (started, ready) = channel();
        let (release, blocked) = channel();
        let (sent, received) = channel();
        let wait = Duration::from_secs(5);
        jobs.run("feed-test", move |request| {
            started.send(()).unwrap();
            blocked.recv_timeout(wait).unwrap();
            assert!(!request.current());
            started.send(()).unwrap();
        });
        ready.recv_timeout(wait).unwrap();
        jobs.run("feed-test", move |_| sent.send(()).unwrap());
        jobs.cancel();
        assert!(matches!(received.try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected)));
        release.send(()).unwrap();
        ready.recv_timeout(wait).unwrap();
    }

    #[test]
    fn incomplete_overexpanded_or_cancelled_feed_cannot_replace_the_cache() {
        struct Cache(PathBuf);
        impl Drop for Cache {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let cache = Cache(std::env::temp_dir().join(format!("Opal-calendar-{:?}.ics", windows::core::GUID::new().unwrap())));
        let today = Date::new(2026, 12, 24);
        let owner = Arc::new(());
        let request = Request(Arc::downgrade(&owner));
        let load = |fresh| calendar(&cache.0, fresh, today, &mut ics::Budget::default(), &request);
        let good = "\u{feff}BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:original\r\nDTSTART:20261224\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(load(Some(good.into())).unwrap()[0].title, "original");
        let large = good.replace("original", &"x".repeat(64 * 1024)).replace("END:VEVENT", "RRULE:FREQ=DAILY\r\nEND:VEVENT");
        for bad in [None, Some("BEGIN:VCALENDAR\nBEGIN:VEVENT".into()), Some(good.replace("END:VEVENT\r\n", "")), Some(large)] {
            let events = load(bad).unwrap();
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].title, "original");
            assert_eq!(std::fs::read_to_string(&cache.0).unwrap(), good);
        }
        drop(owner);
        assert!(load(Some(good.replace("original", "late"))).is_none());
        assert_eq!(std::fs::read_to_string(&cache.0).unwrap(), good);
        std::fs::File::options().write(true).open(&cache.0).unwrap().set_len(DOCUMENT_LIMIT as u64 + 1).unwrap();
        assert!(cached_calendar(&cache.0).is_none());
    }
    #[test]
    fn wallpaper_icon_colours_follow_their_own_screen_with_or_without_glass() {
        let monitor = |id, x| Monitor { id, x, y: 0, w: 240, h: 160, scale: 1.0, name: String::new(), primary: id == 1 };
        let screens = [monitor(1, 0), monitor(2, -240), monitor(3, 240)];
        for blur in [None, Some(3), Some(9)] {
            let Msg::Wallpaper { accent, icon_accents, blurred, .. } = sample_wallpapers(1, &screens, blur, true, |x, _| match x {
                -120 => Colour(0, 60, 220),
                120 => Colour(230, 40, 20),
                360 => Colour(90, 90, 90),
                _ => panic!("wrong monitor"),
            }) else {
                unreachable!()
            };
            assert_eq!(icon_accents[&1], accent);
            assert!(icon_accents[&1].is_some_and(|c| c.r > c.b));
            assert!(icon_accents[&2].is_some_and(|c| c.b > c.r));
            assert_eq!(icon_accents[&3], None);
            assert_eq!(blurred.len(), if blur.is_some() { 3 } else { 0 });
        }
        let Msg::Wallpaper { icon_accents, blurred, .. } = sample_wallpapers(2, &screens, None, false, |x, _| {
            assert_eq!(x, 120);
            Colour(80, 80, 80)
        }) else {
            unreachable!()
        };
        assert!(icon_accents.is_empty() && blurred.is_empty());
    }
}
