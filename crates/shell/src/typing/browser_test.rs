//! Opt-in integration test. The browser must belong to our isolated fixture. Do not send Enter.
use super::*;
use crate::typing::*;
use std::time::{Duration, Instant};

const FIELDS: [&str; 8] = ["input", "textarea", "chat", "rich", "hint", "password", "readonly", "selected"];

// No foreground desktop required. Inspect fixture labels, ownership and
// editability flags, never the text or selection. This is separate from browser_fields.
#[test]
#[ignore = "requires tests/typing-browser.ps1 -OwnershipOnly"]
fn browser_ownership() -> windows::core::Result<()> {
    let pid: u32 = std::env::var("OPAL_QA_BROWSER_PID").unwrap().parse().unwrap();
    let owner = hwnd(std::env::var("OPAL_QA_BROWSER_HWND").unwrap().parse().unwrap());
    assert_ne!(pid, 0);
    assert_eq!(wins::pid(owner), pid);
    assert_eq!(class(owner), "chrome_widgetwin_1");
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let editor = Editor::new();
        let ui = editor.automation.as_ref().unwrap();
        let window = ui.ElementFromHandle(owner)?;
        assert!(window.CurrentName()?.to_string().starts_with("Opal Typing QA"));
        let condition = ui.CreateTrueCondition()?;
        let started = Instant::now();
        let mut verified = HashSet::new();
        let mut fields = Vec::new();
        while started.elapsed() < Duration::from_secs(8) && verified.len() < FIELDS.len() {
            std::thread::sleep(Duration::from_millis(100));
            let nodes = window.FindAll(TreeScope_Descendants, &condition)?;
            for i in 0..nodes.Length()? {
                let el = nodes.GetElement(i)?;
                let name = el.CurrentName()?.to_string();
                let Some(kind) = name.strip_prefix("Opal QA ") else { continue };
                if !FIELDS.contains(&kind) || !verified.insert(kind.to_owned()) {
                    continue;
                }
                let reported = el.CurrentProcessId()? as u32;
                let proof = chrome_window_matches(ui, &el, owner, pid)?;
                assert!(matches_process(pid, reported, || proof), "{kind}: unexpected UIA PID {reported}");
                assert!(matches_process(pid, 0, || proof), "{kind}: Chrome ancestor mismatch");
                assert!(editor.same_element(&el, &nodes.GetElement(i)?));
                assert!(fields.iter().all(|other| !editor.same_element(other, &el)), "{kind}: two fields in one window must stay distinct");
                let password = el.CurrentIsPassword()?.as_bool();
                assert_eq!(password, kind == "password", "{kind}: password flag");
                if !password {
                    let pattern = el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)?;
                    assert_eq!(writable(&el, &pattern.DocumentRange()?), kind != "readonly", "{kind}: editability");
                }
                fields.push(el);
                eprintln!("{kind}: Chrome PID {pid}, UIA PID {reported}, ancestor, identity and flags verified");
            }
        }
        assert_eq!(verified.len(), FIELDS.len(), "verified fields: {verified:?}");
    }
    Ok(())
}

fn focused(pid: u32, editor: &Editor) -> Option<(Target, String)> {
    let target = Target::current()?;
    if wins::pid(hwnd(target.owner)) != pid || wins::pid(hwnd(target.focus)) != pid {
        return None;
    }
    unsafe {
        let ui = editor.automation.as_ref()?;
        let el = ui.GetFocusedElement().ok()?;
        if !belongs_to_target(ui, &el, target) {
            return None;
        }
        let name = el.CurrentName().ok()?.to_string();
        name.starts_with("Opal QA ").then_some((target, name))
    }
}

#[test]
#[ignore = "requires a dedicated Chromium test window (tests/typing-browser.ps1)"]
fn browser_fields() {
    crate::typing_pack::fixture();
    let pid: u32 = std::env::var("OPAL_QA_BROWSER_PID").expect("test PID").parse().unwrap();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
    }
    let cfg = Typing { enabled: true, ..Typing::default() };
    let editor = Editor::new();
    let palette = smooth_core::config::Config::default().look.palette(true, smooth_core::color::rgb(0x8877bb), None, None);
    configure(&cfg, &[], palette, false, Arc::new(|_| {}));
    let mut passed = Vec::new();
    let mut previous = String::new();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(14) {
        std::thread::sleep(Duration::from_millis(32));
        let Some((target, name)) = focused(pid, &editor) else {
            continue;
        };
        if name == previous {
            continue;
        }
        previous = name.clone();
        let kind = &name[8..];
        if kind == "end" {
            break;
        }
        if kind == "input" {
            // Exercise the real ancestor lookup even when this provider returns a PID.
            // Keep the normal ownership checks for every read and edit.
            let ui = editor.automation.as_ref().unwrap();
            let el = unsafe { ui.GetFocusedElement() }.unwrap();
            let reported = unsafe { el.CurrentProcessId() }.unwrap();
            eprintln!("input: Chrome PID {pid}, UI Automation PID {reported}");
            assert!(chrome_window_matches(ui, &el, hwnd(target.owner), pid).unwrap(), "Chrome ancestor did not match the focused window");
        }
        let before = editor.read(target, &cfg, &[]);
        if matches!(kind, "password" | "readonly" | "selected") {
            assert!(before.is_none(), "unexpected access to {kind}");
            passed.push(kind.to_owned());
            continue;
        }
        let Some(before) = before else {
            eprintln!("{kind}: editor unavailable");
            continue;
        };
        let expected_input = match kind {
            "input" => "првиет ",
            "textarea" => "Мы подошли к окном ",
            "chat" => "Я уверен что\u{a0}",
            "rich" => "Она пришёл\u{a0}",
            "hint" => "hel",
            _ => panic!("unexpected fixture field"),
        };
        assert!(before.text == expected_input, "field boundaries are wrong for {kind}");
        let gesture = if kind == "hint" { Gesture::Changed } else { Gesture::Space };
        if focused(pid, &editor) != Some((target, name.clone())) {
            continue;
        }
        let started_edit = Instant::now();
        signal(gesture);
        let mut accepted = kind != "hint";
        let expected = match kind {
            "textarea" => "Мы подошли к окну",
            "chat" => "Я уверен, что",
            "rich" => "Она пришла",
            "hint" => "hello",
            _ => "Привет",
        };
        let mut applied = false;
        let mut observed = "unavailable";
        let mut spaces = Vec::new();
        while started_edit.elapsed() < Duration::from_millis(1700) {
            std::thread::sleep(Duration::from_millis(45));
            if let Some((_, active)) = focused(pid, &editor) {
                if active != name {
                    break;
                }
            } else {
                continue;
            }
            if !accepted {
                let ready = ROUTE.lock().unwrap().as_ref().is_some_and(|r| r.effects.visible());
                if !ready {
                    continue;
                }
                accepted = signal(Gesture::Tab);
                continue;
            }
            if let Some(s) = editor.read(target, &cfg, &[]) {
                if s.text.trim_end() == expected {
                    applied = true;
                    break;
                }
                observed = if s.text == before.text {
                    "unchanged"
                } else if s.text.contains(',') {
                    "comma inserted"
                } else {
                    "other"
                };
                spaces = s.text.chars().filter(|c| c.is_whitespace()).collect();
            }
        }
        if !applied {
            eprintln!("{kind}: replacement not confirmed ({observed}, spaces {spaces:?})");
            continue;
        }
        eprintln!("{kind}: confirmed replacement in {:?}", started_edit.elapsed());
        std::thread::sleep(Duration::from_millis(225));
        if focused(pid, &editor) != Some((target, name.clone())) {
            continue;
        }
        signal(Gesture::Undo);
        let mut reverted = false;
        for _ in 0..16 {
            std::thread::sleep(Duration::from_millis(38));
            if focused(pid, &editor) != Some((target, name.clone())) {
                break;
            }
            if editor.read(target, &cfg, &[]).is_some_and(|s| s.text == before.text) {
                reverted = true;
                break;
            }
        }
        if !reverted {
            eprintln!("{kind}: undo not confirmed");
            continue;
        }
        eprintln!("{kind}: verified undo");
        passed.push(kind.to_string());
    }
    stop();
    if passed.is_empty() {
        let current = Target::current().map(|t| (wins::pid(hwnd(t.owner)), wins::pid(hwnd(t.focus))));
        let focused_pid = unsafe { editor.automation.as_ref().map(|ui| ui.GetFocusedElement().and_then(|el| el.CurrentProcessId())) };
        eprintln!("No fixture fields confirmed. Expected PID {pid}, active/focus PIDs {current:?}, UI Automation PID {focused_pid:?}");
    }
    assert_eq!(passed, FIELDS);
}
