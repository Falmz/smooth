//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Bar, Config, Island, Size};
use smooth_core::date::{Date, DAY};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// Topmost switches for the windows represented by one app button.
    PinWindows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    EditTiles,
    Capture,
    Tray,
    SharedTray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    Region,
    Full,
    Text,
    Qr,
    Picker,
    Record,
}

impl Capture {
    pub const ALL: [Self; 6] = [Self::Region, Self::Full, Self::Text, Self::Qr, Self::Picker, Self::Record];

    pub fn label(self) -> &'static str {
        use smooth_core::i18n::tr;
        match self {
            Self::Region => tr("Region"),
            Self::Full => tr("Full screen"),
            Self::Text => tr("Text from screen"),
            Self::Qr => tr("QR code"),
            Self::Picker => tr("Colour picker"),
            Self::Record => tr("Screen recording"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Colors,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Typing,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 13] =
        [Page::General, Page::Look, Page::Colors, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Typing, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TypingPane {
    #[default]
    Preview,
    Rules,
    Hints,
    Keys,
    Personal,
    Entries(Field, usize),
    ConfirmReset,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Hex,
    TypingDemo,
    TypingWord,
    TypingExcluded,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    Refraction,
    PanelTransparency,
    IconTransparency,
    Channel(usize),
    IconSize,
    TypingSensitivity,
    TypingDelay,
    TypingOpacity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    RefreshBatteries,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    PassClicks {
        hwnd: isize,
        pid: u32,
        on: bool,
    },
    SetTopmost {
        hwnd: isize,
        pid: u32,
        on: bool,
    },
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Edit a file or an unsaved capture. Only the active toast owns the capture.
    Edit(String),
    EditCapture(std::sync::Weak<Pixels>),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    DownloadTyping,
    TypingPane(TypingPane),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    SelectBar(Option<isize>),
    SetBar(isize, Change),
    ResetBar(isize),
    ShowBar(isize, bool),
    OpenBarTray(isize),
    ToggleTrayPin(String),
    SelectColor(&'static str),
    ResetColor,
    ResetPalette,
    Autostart(bool),
    ClaudeSetup,
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    PostponeUpdate,
    Capture(Capture),
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    EditCapture(Arc<Pixels>),
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// Downloaded and checked. Only automatic downloads wait for idle.
    Pending,
    /// A manual update was downloaded but a recording or edit prevented the restart.
    ManualPending,
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    pub fn prepared(&mut self, automatic: bool) {
        self.stage = if automatic { Stage::Pending } else { Stage::ManualPending };
    }
    pub fn downloaded(&self) -> bool {
        matches!(self.stage, Stage::Pending | Stage::ManualPending)
    }
    /// A manual download can remain on disk indefinitely. Keep checking for
    /// newer releases, but don't replace the offer while a transfer is running.
    pub fn can_poll(&self) -> bool {
        matches!(self.stage, Stage::Rest | Stage::Failed(_) | Stage::ManualPending)
    }
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        self.downloaded() || matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(usize),
    Idle,
}

/// Runtime handles are only used while a monitor is attached. The saved key
/// identifies its Windows interface independently of the desktop layout.
#[derive(Clone, Debug, PartialEq)]
pub struct BarDisplay {
    pub id: isize,
    pub key: String,
    pub name: String,
    pub primary: bool,
    pub width: i32,
    pub height: i32,
}
impl BarDisplay {
    pub fn connected(monitors: &[os::util::Monitor]) -> Vec<Self> {
        monitors
            .iter()
            .map(|m| {
                let (key, name) = os::util::monitor_identity(m);
                Self { id: m.id, key, name, primary: m.primary, width: m.w, height: m.h }
            })
            .collect()
    }
    pub fn enabled(&self, cfg: &Config) -> bool {
        self.primary || cfg.monitor_bars.get(&self.key).map_or(cfg.bar.all_screens, |p| p.enabled)
    }
}

#[derive(Default)]
pub struct LocalTasks {
    pub order: Vec<String>,
    pub tasks: Vec<Task>,
}

pub struct State {
    pub cfg: Config,
    pub bar_displays: Vec<BarDisplay>,
    pub bar_target: Option<isize>,
    pub local_tasks: HashMap<isize, LocalTasks>,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    pub color_key: &'static str,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<crate::icons::Cache>,
    /// Only the taskbar uses these variants. A grey desktop has an explicit None.
    pub icon_accents: HashMap<isize, Option<Color>>,
    /// Overrides for monitors with a readable Wallpaper Engine project preview.
    pub engine_accents: crate::wallpaper_engine::Accents,
    pub bar_icons: crate::bar_icons::Cache,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub battery_hub: crate::battery::Snapshot,
    pub battery_monitor: crate::battery::Monitor,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub typing_pack: crate::typing_pack::Status,
    pub typing_pane: TypingPane,
    pub typing_keys: Vec<(char, f32)>,
    pub typing_result: String,
    typing_demo: Option<smooth_core::typing::Engine>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            bar_displays: vec![],
            bar_target: None,
            local_tasks: HashMap::new(),
            pal: Palette::new(true, accent, cfg.look.tint),
            color_key: "accent",
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            icon_accents: Default::default(),
            engine_accents: Default::default(),
            bar_icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            battery_hub: Default::default(),
            battery_monitor: Default::default(),
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            typing_pack: crate::typing_pack::Status::Unchecked,
            typing_pane: TypingPane::default(),
            typing_keys: Vec::new(),
            typing_result: String::new(),
            typing_demo: None,
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }

    /// The practice field is completely separate from typing in other programs.
    /// Nothing typed here is added to the dictionary or sent to the system.
    pub fn preview_typing(&mut self) {
        self.typing_keys.clear();
        self.typing_result.clear();
        if self.typing_pack != crate::typing_pack::Status::Ready {
            return;
        }
        let text = self.draft(Field::TypingDemo).to_owned();
        if text.is_empty() {
            return;
        }
        let engine = self.typing_demo.get_or_insert_default();
        let cfg = &self.cfg.typing;
        let next = engine.predict(&text, cfg);
        self.typing_keys = next.keys;
        if cfg.suggestions && !next.rest.is_empty() {
            self.typing_result = text + &next.rest;
        } else if let Some(fix) = engine.correct(&text, cfg) {
            if let Some(prefix) = text.strip_suffix(&fix.original) {
                self.typing_result = prefix.to_string() + &fix.replacement;
            }
        }
        if self.typing_result.chars().count() > 2000 {
            self.typing_result.clear();
        }
    }

    pub fn submit_typing_demo(&mut self) {
        if !self.typing_result.is_empty() {
            self.drafts.entry(Field::TypingDemo).or_default().set(&self.typing_result);
            self.preview_typing();
        }
    }

    pub fn clear_typing_demo(&mut self) {
        for f in [Field::TypingDemo, Field::TypingWord, Field::TypingExcluded] {
            self.drafts.remove(&f);
        }
        self.typing_result.clear();
        self.typing_keys.clear();
        self.typing_pane = TypingPane::Preview;
    }

    pub fn selected_color(&self) -> Color {
        self.pal.get(self.color_key).unwrap_or(self.pal.accent)
    }

    pub fn sync_color(&mut self) {
        if self.field != Some(Field::Hex) {
            self.drafts.insert(Field::Hex, TextBox::new(&self.selected_color().hex_rgba()));
        }
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        if key.is_empty() || key.len() > 128 * 1024 || key.contains('\0') {
            return None;
        }
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None if key.starts_with("tray:") => None,
            None => {
                let mut wanted = self.wanted.borrow_mut();
                if !wanted.contains(key) {
                    wanted.insert(key.to_string());
                }
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn display(&self, id: isize) -> Option<&BarDisplay> {
        self.bar_displays.iter().find(|d| d.id == id)
    }
    pub fn profile_key(&self, id: isize) -> Option<&str> {
        self.display(id).map(|d| d.key.as_str()).filter(|key| self.cfg.monitor_bars.contains_key(*key))
    }
    pub fn bar_for(&self, id: isize) -> &Bar {
        self.display(id).and_then(|d| self.cfg.monitor_bars.get(&d.key)).map_or(&self.cfg.bar, |p| &p.bar)
    }
    pub fn size_for(&self, id: isize) -> Size {
        self.display(id).and_then(|d| self.cfg.monitor_bars.get(&d.key)).map_or(self.cfg.general.size, |p| p.size)
    }
    pub fn uses_island(&self, i: Island) -> bool {
        if self.bar_displays.is_empty() {
            return self.cfg.bar.order.contains(&i);
        }
        self.bar_displays.iter().any(|d| d.enabled(&self.cfg) && self.bar_for(d.id).order.contains(&i))
    }
    pub fn pins_for(&self, id: isize) -> &[String] {
        self.bar_for(id).pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    pub fn arrange_local(&mut self, pairs: &[(isize, String)]) {
        self.local_tasks.retain(|id, _| self.bar_displays.iter().any(|d| d.id == *id && self.cfg.monitor_bars.contains_key(&d.key)));
        for d in &self.bar_displays {
            let Some(p) = self.cfg.monitor_bars.get(&d.key) else { continue };
            let pins = p.bar.pins.as_deref().unwrap_or(&self.taskbar_pins);
            let local = self.local_tasks.entry(d.id).or_default();
            local.tasks = smooth_core::tasks::arrange(&mut local.order, pins, pairs, &p.bar.hidden_apps);
        }
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = self.bar_for(monitor);
        let multiple = if self.bar_displays.is_empty() { b.all_screens } else { self.bar_displays.iter().filter(|d| d.enabled(&self.cfg)).nth(1).is_some() };
        multiple && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let tasks = self.local_tasks.get(&monitor).map_or(&self.tasks, |l| &l.tasks);
        if !self.own_only(monitor) {
            return tasks.clone();
        }
        smooth_core::tasks::only(tasks, monitor == self.main || self.profile_key(monitor).is_some(), |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Count all the calendar dots in one pass. Each event adds one at
    /// its first day and subtracts it just after its last occupied day.
    pub fn agenda_counts<const N: usize>(&self, first: Date) -> [usize; N] {
        let base = first.days();
        let mut changes = [0isize; N];
        let index = |t: i64| t.div_euclid(DAY) - base;
        for e in &self.events {
            let start = index(e.start).max(0);
            let end = index(e.end.saturating_sub(1).max(e.start)) + 1;
            if start < end && start < N as i64 {
                changes[start as usize] += 1;
                if end < N as i64 {
                    changes[end as usize] -= 1;
                }
            }
        }
        let mut count = 0;
        let mut days = changes.map(|delta| {
            count += delta;
            count as usize
        });
        for e in &self.own {
            let day = index(e.start);
            if (0..N as i64).contains(&day) {
                days[day as usize] += 1;
            }
        }
        days
    }

    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, &str, &str, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start.saturating_add(1)) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.as_str(), e.place.as_str(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.as_str(), "", Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.2.cmp(b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_automatic_downloads_wait_for_idle_but_both_can_resume_without_fetching() {
        let mut update = Update { stage: Stage::Fetching(1.), ..Update::default() };
        assert!(update.busy() && !update.downloaded() && !update.can_poll());
        update.prepared(false);
        assert_eq!(update.stage, Stage::ManualPending);
        assert!(update.busy() && update.downloaded() && update.can_poll());
        update.prepared(true);
        assert_eq!(update.stage, Stage::Pending);
        assert!(update.busy() && update.downloaded() && !update.can_poll());
    }
    #[test]
    fn typing_practice_stays_local_with_the_service_off() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: smooth_core::config::Lang::Ru, accent: None });
        let saved = st.cfg.clone();
        st.drafts.insert(Field::TypingDemo, TextBox::new("Спас"));
        st.preview_typing();
        assert!(st.typing_result.is_empty() && st.typing_keys.is_empty());
        crate::typing_pack::fixture();
        st.typing_pack = crate::typing_pack::Status::Ready;
        st.preview_typing();
        assert_eq!(st.typing_result, "Спасибо");
        assert!(!st.typing_keys.is_empty());
        st.submit_typing_demo();
        assert_eq!(st.draft(Field::TypingDemo), "Спасибо");
        st.drafts.insert(Field::TypingDemo, TextBox::new("ghbdtn"));
        st.preview_typing();
        st.submit_typing_demo();
        assert_eq!(st.draft(Field::TypingDemo).to_lowercase(), "привет");
        st.drafts.insert(Field::TypingWord, TextBox::new("Opal"));
        st.clear_typing_demo();
        assert!(st.typing_result.is_empty() && st.typing_keys.is_empty());
        assert!(st.draft(Field::TypingDemo).is_empty() && st.draft(Field::TypingWord).is_empty());
        assert_eq!(st.cfg, saved);
    }

    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: smooth_core::config::Lang::En, accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, frame_pid: 1, pin: Some(false), pass_clicks: false, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
        let display = |id, primary| BarDisplay { id, key: format!("monitor-{id}"), name: "Display".into(), primary, width: 1920, height: 1080 };
        st.bar_displays = vec![display(1, true), display(2, false)];
        let p = st.cfg.profile("monitor-2");
        p.enabled = true;
        p.bar.pins = Some(vec!["second".into()]);
        p.bar.hidden_apps = vec!["b".into()];
        p.size = Size::Small;
        let pairs = [(10, "a".into()), (11, "a".into()), (12, "b".into())];
        st.arrange_local(&pairs);
        assert_eq!(shown(&st, 1), "pin0 a1 b1");
        assert_eq!(shown(&st, 2), "second0 a1");
        assert_eq!(st.size_for(2), Size::Small);
        assert_eq!(st.size_for(1), Size::Normal);
        st.cfg.profile("monitor-2").bar.apps_on = AppsOn::Everywhere;
        assert_eq!(shown(&st, 2), "second0 a2");
        st.cfg.profile("monitor-2").enabled = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
        st.cfg.monitor_bars.remove("monitor-2");
        st.arrange_local(&pairs);
        assert_eq!(st.tasks_on(2), st.tasks_on(1));
        assert!(st.local_tasks.is_empty());
        assert_eq!(st.size_for(2), Size::Normal);
    }
    #[test]
    fn calendar_dots_match_the_agenda_across_month_boundaries() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: false, h24: true, language: smooth_core::config::Lang::En, accent: None });
        let first = Date::new(2026, 12, 21);
        for day in -5..47 {
            let start = first.add(day).at(0);
            for length in [-1, 0, 1, DAY, DAY + 1, 5 * DAY, 90 * DAY] {
                st.events.push(Event { start, end: start + length, all_day: length == DAY, title: "event".into(), place: "place".into() });
            }
            st.own.push(OwnEvent { start, title: "personal".into() });
        }
        let dots = st.agenda_counts::<42>(first);
        for (i, n) in dots.into_iter().enumerate() {
            let day = first.add(i as i64);
            assert_eq!(n, st.agenda(day).len());
            assert_eq!(st.agenda_counts::<1>(day), [n]);
        }
    }

    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: smooth_core::config::Lang::En, accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
}
