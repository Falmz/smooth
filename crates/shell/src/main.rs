#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod app;
mod bar_icons;
mod battery;
mod capture;
mod clips;
mod drop;
mod guard;
mod icons;
mod input;
mod install;
mod jobs;
mod layout;
mod overlay;
mod photo;
mod pick;
mod record;
mod render;
mod search;
mod state;
mod surface;
mod take;
mod typing;
mod typing_fx;
mod typing_pack;
mod ui;
mod uia;
mod update;
mod views;
mod wallpaper_engine;
mod win;

use smooth_core::i18n;
use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "Opal [option]
  (nothing)     start, or open the settings of the running copy
  --try         start beside the Windows taskbar: nothing is hidden, no keys are taken
  --edit [image]   open the Opal image editor
  --trim <file.mp4>    open the video trimmer
  --video-check <new folder>   encode and trim test patterns without recording the desktop
  --ocr <image> [ru|en|pl]   read the image locally and write text to stdout
  --render batteryhub-live out.png   read device batteries once and save a preview
  --quit        end the running copy
  --restore     bring the Windows taskbar back
  --install     copy to your programs, with a shortcut
  --uninstall   remove that copy
  --typing-check    score text from a JSON lines stream, offline
  --typing-credits  dictionary sources and licenses
  --version";

const HELP_RU: &str = "Opal [параметр]
  без параметров   запустить Opal или открыть его настройки
  --try            пробный запуск рядом с панелью задач Windows без перехвата клавиш
  --edit [фото]    открыть редактор изображений Opal
  --trim <файл.mp4>    открыть обрезку видео
  --video-check <новая папка>    проверить кодирование и обрезку без записи экрана
  --ocr <фото> [ru|en|pl]   распознать текст в файле и вывести его в консоль
  --render batteryhub-live out.png   проверить заряд и сохранить снимок виджета
  --quit           закрыть работающую копию
  --restore        вернуть панель задач Windows
  --install        установить программу и создать ярлык
  --uninstall      удалить установленную копию
  --typing-check    проверить текст из потока JSON-строк без запуска панели
  --typing-credits  источники словарей и лицензии
  --version        показать версию";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if first == install::FLAG {
        install::claude_line();
        return;
    }
    if first == "--typing-check" {
        // This diagnostic must not load a profile, start the shell or register for keystrokes.
        if typing_pack::load() != typing_pack::Status::Ready {
            eprintln!("Opal Typing is not installed or needs repair. Open Settings > Opal Typing.");
            std::process::exit(2);
        }
        if let Err(e) = smooth_core::typing_check::run(std::io::stdin().lock(), std::io::stdout().lock()) {
            eprintln!("{e}");
            std::process::exit(2);
        }
        return;
    }
    if matches!(first, "--ocr" | "--render" | "--video-check" | "--help" | "-h" | "/?" | "--typing-credits" | "--version") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    if first == "--video-check" {
        if args.len() != 2 {
            eprintln!("Opal --video-check <new folder>");
            std::process::exit(2);
        }
        if let Err(e) = record::check(std::path::Path::new(arg(1))) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let end = |r: windows::core::Result<()>| {
        if let Err(e) = r {
            install::failed(&e);
            std::process::exit(1);
        }
    };
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let system = util::system_look().language;
    if first == "--ocr" {
        use std::io::Write;
        let Some(lang) = capture::ocr_language(&args[1..], system) else {
            eprintln!("Opal --ocr <image> [ru|en|pl]");
            std::process::exit(2);
        };
        i18n::set_language(lang);
        let text = capture::ocr_file(arg(1)).unwrap_or_else(|message| {
            eprintln!("{message}");
            std::process::exit(1);
        });
        let mut out = std::io::stdout().lock();
        if let Err(err) = out.write_all(text.as_bytes()).and_then(|_| out.flush()) {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return;
    }
    let lang = match first {
        "" | "--try" | "--watch" | "--watch-pins" | "--guard" | "--quit" | "--restore" | "--version" | "--handover" | taskbar::PLACE => system,
        _ => smooth_core::config::Config::for_shell(&util::data_dir()).general.language.resolve(system),
    };
    i18n::set_language(lang);
    let help = if i18n::russian() { HELP_RU } else { HELP };
    match first {
        "" | "--try" => run(first == "--try"),
        "--typing-credits" => print!("{}\n{}", include_str!("../../core/src/typing/WORDS.md"), smooth_platform::screen::QR_NOTICE),
        "--edit" => {
            if photo::standalone(args.get(1).cloned()).is_err() {
                std::process::exit(1);
            }
        }
        "--trim" => end(record::open_trim(std::path::Path::new(arg(1)))),
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0)),
        "--watch" | "--watch-pins" => guard::watch(arg(1).parse().unwrap_or(0), first == "--watch-pins"),
        taskbar::PLACE => taskbar::place(&args[1..]),
        "--handover" => update::hand_over(arg(1).parse().unwrap_or(0), arg(2), &args[3.min(args.len())..]),
        "--restore" => taskbar::restore(),
        "--quit" => {
            // Come back only when it is gone, so that whatever follows can start a new one.
            if let Some(pid) = win::call(win::Call::Quit) {
                guard::ended(pid, Duration::from_secs(10));
            }
        }
        "--install" => end(install::install()),
        "--uninstall" => end(install::uninstall()),
        "--version" => println!("{} {}", update::version_name(&std::env::current_exe().unwrap_or_default()), env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "/?" => println!("{help}"),
        other => {
            let message = if i18n::russian() { "Неизвестный параметр" } else { "unknown option" };
            eprintln!("{message}: {other}\n{help}");
            std::process::exit(2);
        }
    }
}

fn run(trial: bool) {
    let since = Instant::now();
    while !guard::alone() {
        // The other copy may be about to end. Then this one takes its place.
        match win::call(win::Call::Show) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("SMOOTH_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    let how = app::Run { trial, hands_off: var("SMOOTH_TEST").is_some(), screens };
    if !trial {
        // A copy that did not end properly may have left the taskbar hidden.
        taskbar::give_back(PATIENCE);
    }
    guard::start(trial);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    match std::panic::catch_unwind(|| app::start(how)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            taskbar::give_back(PATIENCE);
            install::failed(&e);
            std::process::exit(1);
        }
        Err(_) => {
            taskbar::give_back(PATIENCE);
            std::process::exit(guard::PANIC as i32);
        }
    }
}
