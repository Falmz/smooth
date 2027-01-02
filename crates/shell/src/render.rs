//! Draws any view into a file, without touching the screen: `Opal --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, IconStyle, Island, Lang};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [en|pl|ru] [icons=original|opal|wallpaper|accent] [engine] [engine-theme] [icon-size=26] [icon-opacity=0.8] [panel-opacity=0.7] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`; with an accent the
/// picture is used as it is, so that several views can be put back into one scene.
/// Add 'liquid' and optionally 'refraction=0..100' to preview Liquid Glass.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        let name = args.first().map_or("bar", |s| s.as_str());
        smooth_core::i18n::set_language(if has("ru") {
            Lang::Ru
        } else if has("pl") {
            Lang::Pl
        } else if has("en") || !name.starts_with("batteryhub-live") {
            Lang::En
        } else {
            smooth_core::i18n::language()
        });
        let gfx = Gfx::new()?;
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        if matches!(name, "editor" | "editor-text" | "editor-replace") {
            use crate::photo::Preview;
            let mode = match name {
                "editor-text" => Preview::Select,
                "editor-replace" => {
                    let at = val("at")
                        .and_then(|p| p.split_once(','))
                        .and_then(|(x, y)| Some((x.parse::<u32>().ok()? as f32, y.parse::<u32>().ok()? as f32)))
                        .ok_or(windows::Win32::Foundation::E_INVALIDARG)?;
                    let text = val("replace").ok_or(windows::Win32::Foundation::E_INVALIDARG)?;
                    Preview::Replace { at, text, export: has("image-only") }
                }
                _ => Preview::Markup,
            };
            let path = args.get(1).ok_or(windows::Win32::Foundation::E_INVALIDARG)?;
            return crate::photo::preview(&gfx, path, val("wall"), !has("light"), scale, has("liquid"), mode);
        }
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse), has("liquid"));
        let style = match val("icons") {
            Some("wallpaper") => IconStyle::Wallpaper,
            Some("opal" | "smooth") => IconStyle::Smooth,
            Some("accent") => IconStyle::Accent,
            _ => IconStyle::Original,
        };
        st.cfg.bar.icon_style = style;
        let opacity = |key| val(key).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.0, 1.0);
        if let Some(size) = val("icon-size").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()) {
            use smooth_core::config::Bar;
            st.cfg.bar.icon_size = size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round();
        }
        st.cfg.bar.icon_opacity = opacity("icon-opacity");
        st.cfg.bar.panel_opacity = opacity("panel-opacity");
        st.cfg.look.wallpaper_engine = has("engine-theme");
        if st.cfg.look.liquid_glass {
            st.cfg.look.glass = smooth_core::config::Glass::Wallpaper;
        }
        if let Some(amount) = val("refraction").and_then(|v| v.parse::<u8>().ok()) {
            st.cfg.look.refraction = amount.min(100);
        }
        if style == IconStyle::Wallpaper && has("engine") || st.cfg.look.wallpaper_engine {
            let screens = os::util::monitors();
            let mut colours = crate::wallpaper_engine::Sampler::default().sample(0, &screens);
            if let Some(hue) = screens.iter().find(|m| m.primary).and_then(|m| colours.remove(&m.id)) {
                st.engine_accents.insert(1, hue);
            }
        }
        for key in Palette::KEYS {
            if let Some(col) = val(key).and_then(Color::parse_rgba).filter(|_| key != "accent" || has("custom")) {
                st.cfg.look.colors.insert(key.into(), col.hex_rgba());
            }
        }
        st.main = 1;
        // Offscreen previews use the actual monitor layout only when requested.
        // The live configuration and the desktop itself are never read or changed.
        if name == "settings-bar" && has("displays") {
            st.bar_displays = BarDisplay::connected(&os::util::monitors());
            if let Some(d) = val("display").and_then(|n| n.parse::<usize>().ok()).and_then(|n| n.checked_sub(1)).and_then(|i| st.bar_displays.get(i)) {
                st.bar_target = Some(d.id);
                if has("separate") {
                    let p = st.cfg.profile(&d.key);
                    p.bar.edge = smooth_core::config::Edge::Top;
                    p.bar.panel_opacity = 0.72;
                    p.bar.icon_opacity = 0.90;
                }
            }
        }
        if st.cfg.look.liquid_glass || st.cfg.look.wallpaper_engine || !st.cfg.look.colors.is_empty() {
            st.pal = st.cfg.look.palette(!has("light"), st.accent, st.engine_accents.get(&1).copied(), st.look.accent);
        }
        st.sync_color();
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| !matches!(a.as_str(), "light" | "liquid" | "pl" | "ru" | "en") && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let look = st.cfg.look.clone();
            let palette = st.pal;
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse), look.liquid_glass);
                st.cfg.look = look.clone();
                st.pal = palette;
                st.cfg.bar.icon_style = style;
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            let message = sample("unknown view", "Неизвестный экран");
            eprintln!("{message}: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            let (w, h, px) = paint(&gfx, &st, &list, scale, name == "settings-icons")?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = demo_icon(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

/// Only illustrative content. Real device, calendar and application names come from Windows.
fn sample(en: &'static str, ru: &'static str) -> &'static str {
    if smooth_core::i18n::russian() {
        ru
    } else {
        en
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "settings-typing" | "settings-typing-rules" | "settings-typing-hints" | "settings-typing-keys" | "settings-typing-personal" | "settings-typing-reset" => {
            st.typing_pack = crate::typing_pack::load();
            if st.typing_pack != crate::typing_pack::Status::Ready {
                return Some(vec![What::Settings(Page::Typing)]);
            }
            st.cfg.typing.enabled = true;
            st.typing_pane = match name {
                "settings-typing-rules" => TypingPane::Rules,
                "settings-typing-hints" => TypingPane::Hints,
                "settings-typing-keys" => TypingPane::Keys,
                "settings-typing-personal" => TypingPane::Personal,
                "settings-typing-reset" => TypingPane::ConfirmReset,
                _ => TypingPane::Preview,
            };
            if st.typing_pane == TypingPane::Preview {
                st.drafts.insert(Field::TypingDemo, TextBox::new(sample("tha", "спас")));
                st.field = Some(Field::TypingDemo);
                st.preview_typing();
            } else if matches!(st.typing_pane, TypingPane::Personal | TypingPane::ConfirmReset) {
                st.cfg.typing.add_word("Opal");
                st.cfg.typing.add_word("BatteryHub");
                st.cfg.typing.add_exclusion("Game.exe");
            }
            What::Settings(Page::Typing)
        }
        "always-on-top" => What::Island(Island::AlwaysOnTop),
        "pinned-windows" | "pass-clicks" | "always-on-top-pinned" => {
            let win = st.wins.iter_mut().find(|w| w.hwnd == st.active)?;
            win.pin = Some(true);
            win.pass_clicks = name == "pass-clicks";
            if name != "always-on-top-pinned" {
                What::Widget(Island::AlwaysOnTop)
            } else {
                What::Island(Island::AlwaysOnTop)
            }
        }
        "apps" | "settings-icons" => {
            // Use built-in desktop icons where demo app IDs may not be installed.
            for (index, path) in
                [(3, r"C:\Windows\System32\Taskmgr.exe"), (4, r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"), (5, r"C:\Windows\regedit.exe"), (6, r"C:\Windows\System32\charmap.exe")]
            {
                st.cfg.bar.icons.insert(st.apps[index].id.clone(), path.into());
            }
            if name == "apps" {
                What::Island(Island::Apps)
            } else {
                What::Settings(Page::Bar)
            }
        }
        "batteryhub-live" | "batteryhub-live-bar" => {
            st.battery_hub = crate::battery::preview();
            if name.ends_with("-bar") {
                What::Island(Island::BatteryHub)
            } else {
                What::Widget(Island::BatteryHub)
            }
        }
        "batteryhub-empty" => {
            st.battery_hub = crate::battery::Snapshot::ready(vec![]);
            What::Widget(Island::BatteryHub)
        }
        "batteryhub-bar" => What::Island(Island::BatteryHub),
        "home" => What::Home,
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new(sample("the", "причал")));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win {
                hwnd: 401,
                title: "Northern Lights – The Quiet Hours".into(),
                aumid: id.into(),
                exe: String::new(),
                pid: 1,
                frame_pid: 1,
                pin: Some(false),
                pass_clicks: false,
                minimized: true,
                monitor: 1,
            });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "quick-edit" => What::Quick(Quick::EditTiles),
        "quick-all" => {
            st.cfg.quick_tiles = smooth_core::config::QuickTile::ALL.to_vec();
            What::Quick(Quick::Main)
        }
        "capture" => What::Quick(Quick::Capture),
        "capture-ocr" => {
            st.cfg.alerts.shot_text = true;
            What::Quick(Quick::Capture)
        }
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", sample("Explorer", "Проводник")),
                (r"C:\Windows\System32\notepad.exe", sample("Notepad", "Блокнот")),
                (r"C:\Windows\System32\Taskmgr.exe", sample("Task Manager", "Диспетчер задач")),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", sample("Snipping Tool", "Ножницы")),
                (r"C:\Windows\System32\mstsc.exe", sample("Remote Desktop", "Удалённый рабочий стол")),
            ] {
                let Some(p) = crate::icons::load(id) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" => What::Quick(Quick::Wifi),
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-window" | "menu-pinned" | "menu-pass-clicks" => {
            st.wins.retain(|w| w.hwnd == 61 || st.owner.get(&w.hwnd).is_none_or(|id| id != "Notes"));
            let win = st.wins.iter_mut().find(|w| w.hwnd == 61)?;
            win.pin = Some(name != "menu-window");
            win.pass_clicks = name == "menu-pass-clicks";
            What::Menu(Menu::App("Notes".into()))
        }
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent(sample("Dark theme for the settings", "Тёмная тема настроек"), Phase::Question)]),
                    "agents" => {
                        st.agents =
                            Some(vec![agent(sample("Dark theme for the settings", "Тёмная тема настроек"), Phase::Working), agent(sample("Release notes", "Описание обновления"), Phase::Working)])
                    }
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text(
            sample(
                "The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.",
                "Порт открывается в восемь. Возьмите синюю папку и оба комплекта ключей. У стойки спросите расписание приливов.\n\nКатер отходит от второго причала.",
            )
            .into(),
        ),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The examples in copy() use Windows wallpapers in place of saved PNGs.
fn demo_icon(key: &str) -> Option<Pixels> {
    for size in [crate::icons::BIG, crate::icons::PREVIEW] {
        if let Some(path) = key.strip_prefix(size).and_then(|p| p.strip_prefix("stash:")) {
            return crate::icons::load(&format!("{size}{path}"));
        }
    }
    crate::icons::load(key)
}

/// Film exports may run on a Windows image without the demo's Store apps.
/// Prefer the registered icon, then try a desktop app in the same category.
fn layer_icon(id: &str) -> Option<Rc<Bitmap>> {
    let image = demo_icon(id).or_else(|| {
        let (root, path) = match id {
            "Microsoft.Paint_8wekyb3d8bbwe!App" => ("SystemRoot", r"System32\mspaint.exe"),
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App" => ("SystemRoot", r"System32\WindowsPowerShell\v1.0\powershell.exe"),
            "MSEdge" => ("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
            _ => return None,
        };
        let file = std::path::PathBuf::from(std::env::var_os(root)?).join(path);
        // Classic Paint can put a tiny icon in a bordered 256 px canvas.
        let size = if path.ends_with("mspaint.exe") { 48 } else { 256 };
        os::apps::icon(file.to_str()?, size)
    })?;
    Some(Bitmap::new(image.w, image.h, image.bgra))
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("{}: {name}", sample("unknown view", "Неизвестный экран"));
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| layer_icon(&k));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| {
                    p.bar_contrast(panel_opacity(&st, &what, ctx.monitor));
                    draw_sprite(p, &st.pal, &s.draw, p.area())
                })?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head(sample("New", "Что нового").into()),
        item(sample("Opal updates itself: the pill tells when there is a new version, one click brings it.", "Когда появится новая версия, в капсуле появится кнопка обновления.")),
        item(sample("Windows can be moved to another screen by dragging their preview.", "Перетащите миниатюру окна, чтобы переместить его на другой экран.")),
        Note::Head(sample("Better", "Улучшения").into()),
        item(sample("Alt+Tab lays windows out wider than tall.", "В меню Alt+Tab миниатюры окон стали шире.")),
        item(sample("Notifications show the picture of whoever wrote.", "В уведомлениях отображается фото отправителя.")),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32, opacity: f32) {
    let fade = |c: Color| c.alpha(c.a * opacity);
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, fade(Color::BLACK.alpha(if st.pal.dark { 0.018 } else { 0.007 })));
    }
    if st.pal.liquid {
        let stop = |(offset, color)| (offset, fade(color));
        p.fill_gradient(r, radius, &st.pal.liquid_tint().map(stop), false);
        p.stroke_gradient(r, radius, 1.0, &st.pal.liquid_edge().map(stop), true);
        p.stroke_gradient(r.inset(1., 1.), radius - 1., 3., &st.pal.liquid_bevel().map(stop), false);
    } else {
        p.fill_gradient(r, radius, &[(0.0, fade(st.pal.tint.0)), (1.0, fade(st.pal.tint.1))], false);
        p.stroke(r, radius, 1.0, fade(st.pal.rim));
    }
}

/// One view the way the compositor would show it.
fn view_at(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect, bottom: bool) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            let offset = if bottom { (h - r.h).max(0.0) } else { 0.0 };
            p.inner(rect(r.x, r.y - offset, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32, bottom: bool) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let parts: Vec<_> = match list.first() {
        None => layout::islands(st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r.offset(0., h - ctx.h))).collect(),
        Some(x) => vec![(x.clone(), rect(40., 40., w - 80., h - 80.))],
    };
    let background = |p: &mut Painter| match &st.wallpaper {
        Some(b) => p.image(b, p.area(), 0.0, 1.0),
        None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
    };
    let backdrop = if st.pal.liquid && st.cfg.look.refraction > 0 {
        let mut pixels = gfx.offscreen(pw, ph, scale, background)?;
        for (what, r) in &parts {
            let shape = smooth_compose::Shape { rect: r.scale(scale), radius: views::radius(what, r.h) * scale };
            preview_lens(&mut pixels, pw, shape, scale, st.cfg.look.refraction, panel_opacity(st, what, ctx.monitor));
        }
        Some(Bitmap::new(pw, ph, pixels))
    } else {
        None
    };
    let px = gfx.offscreen(pw, ph, scale, |p| {
        if let Some(b) = &backdrop {
            p.image(b, p.area(), 0., 1.);
        } else {
            background(p);
        }
        for (what, r) in &parts {
            glass(p, st, *r, views::radius(what, r.h), panel_opacity(st, what, ctx.monitor));
            view_at(p, st, ctx, what, *r, bottom);
        }
    })?;
    Ok((pw, ph, px))
}

/// The file renderer has no Composition backdrop. Reproduce the four
/// mirrored strips on the demo wallpaper before drawing any controls.
fn preview_lens(pixels: &mut [u8], width: u32, shape: smooth_compose::Shape, scale: f32, amount: u8, opacity: f32) {
    use smooth_compose::glass::lens::{span, weight};
    if opacity <= 0. || width == 0 || amount == 0 {
        return;
    }
    let r = shape.rect;
    let height = pixels.len() / (width as usize * 4);
    let radius = shape.radius.min(r.w.min(r.h) / 2.);
    let n = span(scale, amount) as i32;
    for vertical in [true, false] {
        let (start, end, along, length, limit) = if vertical { (r.x, r.right(), r.y, r.h, height) } else { (r.y, r.bottom(), r.x, r.w, width as usize) };
        if end - start < n as f32 {
            continue;
        }
        let index = |cross: i32, pos: i32| {
            let (x, y) = if vertical { (cross, pos) } else { (pos, cross) };
            (x >= 0 && x < width as i32 && y >= 0 && y < height as i32).then(|| (y as usize * width as usize + x as usize) * 4)
        };
        for (edge, sign) in [(start.round() as i32, 1), (end.round() as i32 - 1, -1)] {
            for d in 0..n / 2 {
                let t = d as f32 + 0.5;
                let alpha = opacity * weight(t / n as f32, amount);
                let inset = radius - (radius * radius - (radius - t).max(0.).powi(2)).max(0.).sqrt();
                let lo = (along + inset).round().max(0.) as i32;
                let hi = (along + length - inset).round().min(limit as f32) as i32;
                for pos in lo..hi {
                    let Some(dst) = index(edge + sign * d, pos) else { continue };
                    let Some(src) = index(edge + sign * (n - d - 1), pos) else { continue };
                    for c in 0..4 {
                        let a = f32::from(pixels[dst + c]);
                        let b = f32::from(pixels[src + c]);
                        pixels[dst + c] = (a + (b - a) * alpha).round() as u8;
                    }
                }
            }
        }
    }
}

#[test]
fn liquid_preview_bends_only_the_inside_edges_and_respects_opacity() {
    let shape = smooth_compose::Shape { rect: rect(8., 8., 96., 80.), radius: 20. };
    let pixels: Vec<u8> = (0..96).flat_map(|y| (0..112).flat_map(move |x| [x, y, 0, 255])).collect();
    let pixel = |x: usize, y: usize| (y * 112 + x) * 4;
    for (amount, opacity) in [(0, 1.), (100, 0.)] {
        let mut copy = pixels.clone();
        preview_lens(&mut copy, 112, shape, 1., amount, opacity);
        assert!(copy == pixels);
    }
    let mut copy = pixels.clone();
    preview_lens(&mut copy, 112, shape, 1., 100, 1.);
    assert_eq!(copy[pixel(8, 48)], 37);
    assert_eq!(copy[pixel(103, 48)], 74);
    assert_eq!(copy[pixel(56, 8) + 1], 37);
    assert_eq!(copy[pixel(56, 87) + 1], 58);
    for y in 0..96 {
        for x in 0..112 {
            let i = pixel(x, y);
            let point = (x as f32 + 0.5, y as f32 + 0.5);
            if !shape.rect.contains(point.0, point.1) || shape.rect.inset(15., 15.).contains(point.0, point.1) || (x, y) == (8, 8) {
                assert_eq!(&copy[i..i + 4], &pixels[i..i + 4]);
            }
        }
    }
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>, liquid: bool) -> State {
    let mut cfg = Config::default();
    cfg.look.liquid_glass = liquid;
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::BatteryHub, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk];
    cfg.weather.town = Some(Town {
        name: sample("Kraków", "Краков").into(), region: sample("Małopolskie, Polska", "Малопольское воеводство, Польша").into(), lat: 50.0, lon: 20.0
    });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec![sample("Hidden", "Скрытое приложение").into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: smooth_core::i18n::language(), accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        let icon_accent = smooth_core::color::accent(&p.rgba());
        st.icon_accents.insert(1, icon_accent);
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = icon_accent.unwrap_or(st.accent);
                p.blur(st.cfg.look.wallpaper_blur());
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", sample("Explorer", "Проводник"), ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", sample("Notepad", "Блокнот"), ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", sample("Calculator", "Калькулятор"), ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", sample("Terminal", "Терминал"), ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", sample("Settings", "Параметры"), ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => sample("Pictures", "Изображения"),
                21 => sample("Calculator", "Калькулятор"),
                41 => "cargo build",
                42 => "~/projects",
                61 => sample("Packing list", "Список вещей"),
                62 => sample("Recipes", "Рецепты"),
                _ => sample("Ideas for the garden", "Идеи для сада"),
            };
            st.wins.push(os::wins::Win {
                hwnd: *w,
                title: title.into(),
                aumid: t.id.clone(),
                exe: String::new(),
                pid: 1,
                frame_pid: 1,
                pin: Some(false),
                pass_clicks: false,
                minimized: w % 4 == 3,
                monitor: 1,
            });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", sample("Headphones", "Наушники"), true), dev("b", sample("Desk speakers", "Колонки"), false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt(sample("Headphones", "Наушники"), true, Some(80)), bt(sample("Keyboard", "Клавиатура"), false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    use batteryhub::{DeviceKind, DeviceStatus};
    let device = |kind, name: &str, via: &str, percent| DeviceStatus { kind, name: name.into(), via: via.into(), percent, ..Default::default() };
    st.battery_hub = crate::battery::Snapshot::ready(vec![
        device(DeviceKind::Mouse, "Logitech G PRO X", "2.4 GHz", 18),
        DeviceStatus { charging: true, ..device(DeviceKind::Keyboard, "Keychron K3", "USB", 64) },
        DeviceStatus { detail: "L: 91%, R: 87% · Case 72%".into(), ..device(DeviceKind::Earbuds, "AirPods Pro", "Bluetooth", 87) },
        DeviceStatus { level_text: "Medium".into(), ..device(DeviceKind::Gamepad, "Xbox Wireless Controller", "XInput", 60) },
    ]);
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![
        os::power::Plan { id: 1, name: sample("Balanced", "Сбалансированная").into(), active: true },
        os::power::Plan { id: 2, name: sample("High performance", "Высокая производительность").into(), active: false },
    ];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats =
        os::stats::Stats {
            cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', sample("Games", "Игры"), 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4
        };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, sample("Mail", "Почта"), "MSEdge", "Olek Kowal", sample("Are we still on for tomorrow? I can bring the prints.", "Завтра встречаемся? Могу принести фотографии."), 240),
        note(
            2,
            sample("Calendar", "Календарь"),
            "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
            sample("Design review", "Обсуждение макета"),
            sample("Starts in 15 minutes in the small room", "Через 15 минут в малом зале"),
            3000,
        ),
    ];
    st.code = Some(Code { digits: "482913".into(), from: sample("Messages", "Сообщения").into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text(sample("Meet at the north entrance, 13:00", "Встречаемся у северного входа в 13:00").into())),
        (5, StashKind::Code { code: "482913".into(), from: sample("Messages", "Сообщения").into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [(sample("Send the invoice", "Отправить счёт"), false), (sample("Water the plants", "Полить цветы"), false), (sample("Book train tickets", "Купить билеты на поезд"), true)]
        .iter()
        .map(|t| Todo { text: t.0.into(), done: t.1, day })
        .collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![
        ev(sample("Design review", "Обсуждение макета"), sample("Small room", "Малый зал"), 0, 990, 45),
        ev(sample("Dinner with Ola", "Ужин с Олей"), "", 0, 1140, 90),
        ev(sample("Dentist", "Стоматолог"), "", 2, 600, 30),
        ev(sample("Release day", "День выпуска"), "", 4, 540, 60),
    ];
    st.own = vec![OwnEvent { title: sample("Call the bank", "Позвонить в банк").into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), own: vec![] };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}

#[cfg(test)]
mod monitor_controls {
    use super::*;
    use smooth_core::config::Edge;

    fn with_graphics(check: impl FnOnce(&Gfx) -> Result<()>) -> Result<()> {
        unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED)?;
        }
        struct Apartment;
        impl Drop for Apartment {
            fn drop(&mut self) {
                unsafe { RoUninitialize() }
            }
        }
        let _apartment = Apartment;
        let _queue =
            unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
        check(Gfx::new()?.as_ref())
    }

    #[test]
    fn compact_quick_settings_keep_the_footer_and_scroll_all_shortcuts() -> Result<()> {
        with_graphics(|gfx| {
            let mut st = State::new(Default::default(), os::util::system_look());
            st.cfg.quick_tiles = smooth_core::config::QuickTile::ALL.to_vec();
            st.screens.push(os::power::Screen { monitor: 1, level: 0.5 });
            let ctx = Ctx { apps: 0, monitor: 1, w: 568., h: 320. };
            let what = What::Quick(Quick::Main);
            for mixer in [false, true] {
                st.mixer = mixer;
                let mut chrome = Out::default();
                gfx.offscreen(384, 296, 1., |p| {
                    let mut ui = Ui::new(p, &st, ctx);
                    views::draw(&mut ui, &what);
                    chrome = ui.out;
                })?;
                let (viewport, height) = chrome.body.unwrap();
                assert!(viewport.h >= 114.0 && height > viewport.h);
                let edit = chrome.spots.iter().find(|s| matches!(s.act, Act::Open(What::Quick(Quick::EditTiles)))).unwrap();
                assert!(edit.r.y >= viewport.bottom() && edit.r.bottom() <= 296.0);
                let mut body = Out::default();
                gfx.offscreen(viewport.w as u32, height as u32, 1., |p| {
                    let mut ui = Ui::new(p, &st, ctx);
                    views::body(&mut ui, &what);
                    body = ui.out;
                })?;
                assert!(body.spots.iter().any(|s| matches!(s.act, Act::Slide(Slide::Brightness(1)))));
                assert!(body.spots.iter().any(|s| matches!(s.act, Act::Mixer)));
                assert!(body.spots.iter().all(|s| s.r.y >= 0.0 && s.r.bottom() <= height));
                assert_eq!(body.spots.iter().filter(|s| matches!(s.act, Act::Capture(_))).count(), if mixer { 0 } else { Capture::ALL.len() });
            }
            Ok(())
        })
    }

    #[test]
    fn settings_actions_edit_the_selected_display_not_the_host() -> Result<()> {
        with_graphics(check_monitor_settings)
    }

    fn check_monitor_settings(gfx: &Gfx) -> Result<()> {
        let mut st = State::new(Default::default(), os::util::system_look());
        st.bar_displays = (1..=4).map(|id| BarDisplay { id, name: "Monitor".into(), key: format!("screen-{id}"), width: 1920, height: 1080, primary: id == 1 }).collect();
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920., h: 1080. };
        let actions = |st: &State| -> Result<Vec<Act>> {
            let mut v = vec![];
            gfx.offscreen(612, 720, 1., |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, &What::Settings(Page::Bar));
                v = ui.out.spots.into_iter().map(|s| s.act).collect();
            })?;
            Ok(v)
        };
        let shared = actions(&st)?;
        assert!(shared.iter().any(|a| matches!(a, Act::SelectBar(Some(4)))));
        assert!(shared.iter().all(|a| !matches!(a, Act::SetBar(_, _) | Act::ShowBar(_, _))));
        st.bar_target = Some(2);
        let selected = actions(&st)?;
        assert!(selected.iter().any(|a| matches!(a, Act::ShowBar(2, false))));
        assert!(!selected.iter().any(|a| matches!(a, Act::Set(_))));
        let before = st.cfg.bar.clone();
        for a in selected {
            if let Act::SetBar(id, f) = a {
                assert_eq!(id, 2);
                st.cfg.edit_profile("screen-2", |c| f(c));
                if st.bar_for(2).edge == Edge::Top {
                    break;
                }
            }
        }
        assert_eq!(st.bar_for(2).edge, Edge::Top);
        assert_eq!(st.bar_for(1), &before);
        assert_eq!(st.bar_for(3), &before);
        assert!(actions(&st)?.iter().any(|a| matches!(a, Act::ResetBar(2))));
        st.bar_target = Some(1);
        assert!(!actions(&st)?.iter().any(|a| matches!(a, Act::ShowBar(_, _))));
        Ok(())
    }
}
