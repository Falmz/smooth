//! Opal Typing settings and an isolated practice area.
use super::*;
use crate::typing_pack::Status;

pub(super) fn header(ui: &mut Ui, head: &mut Rect, a: &mut Rect) {
    if ui.st.typing_pack != Status::Ready {
        return;
    }
    let on = ui.st.cfg.typing.enabled;
    let label = if head.w > 365.0 {
        tr("Enable in apps")
    } else if on {
        tr("On")
    } else {
        tr("Off")
    };
    let w = ui.p.measure(label, 13.0, 500) + 72.0;
    head.cut_right(16.0);
    let r = head.cut_right(w).center(w, 36.0);
    ui.text(label, r.inset(10.0, 0.0), 13.0, 500, ui.c.text);
    ui.toggle(r, 10.0, 12.0, on, tr("Enable in apps"), Act::Set(Rc::new(|c| c.typing.enabled ^= true)));

    let selected = match ui.st.typing_pane {
        TypingPane::ConfirmReset | TypingPane::Entries(_, _) => TypingPane::Personal,
        pane => pane,
    };
    let items = [
        (tr("Try it"), TypingPane::Preview),
        (tr("Corrections"), TypingPane::Rules),
        (tr("Suggestions"), TypingPane::Hints),
        (tr("Controls"), TypingPane::Keys),
        (tr("Dictionary"), TypingPane::Personal),
    ]
    .map(|(label, p)| (label.to_string(), p == selected, Act::TypingPane(p)));
    let width: f32 = items.iter().map(|(s, _, _)| ui.p.measure(s, 12.5, 600).ceil() + 14.0).sum();
    for row in items.chunks(if width > a.w { 3 } else { 5 }) {
        ui.segments(a.cut_top(36.0), row);
        a.cut_top(6.0);
    }
    a.cut_top(2.0);
}

fn installer(l: &mut List) {
    let status = l.ui.st.typing_pack;
    let size = format!("{:.1} {}", smooth_core::packed::SIZE as f32 / 1048576.0, tr("MiB"));
    l.note(tr("Get word suggestions, spelling corrections and automatic keyboard layout switching in Russian and English."));
    let title = tr("Russian and English");
    let sub = format!("{} · {size}", tr("Language pack"));
    match status {
        Status::Checking | Status::Unchecked => l.note(tr("Checking the language pack…")),
        Status::Downloading(percent) => {
            if let Some(r) = l.row(title, &sub, 72.0) {
                let ui = &mut l.ui;
                ui.right(&format!("{percent}%"), r, 13.0, 600, ui.c.text);
                let track = rect(r.x, r.bottom() - 5.0, r.w, 3.0);
                ui.material(track, 1.5, ui.c.track);
                if percent > 0 {
                    ui.material(rect(track.x, track.y, track.w * percent as f32 / 100.0, track.h), 1.5, ui.c.accent);
                }
            }
        }
        Status::Ready => (),
        _ => {
            let label = if status == Status::Missing { tr("Download pack") } else { tr("Try again") };
            l.button(title, &sub, label, Act::DownloadTyping);
            match status {
                Status::Failed => l.note(tr("Could not download from GitHub. Check your connection and try again.")),
                Status::Invalid => l.note(tr("The language pack is damaged or incompatible. Download it again.")),
                Status::StorageError => l.note(tr("Could not save the language pack. Check free space and folder permissions.")),
                _ => (),
            }
        }
    }
    l.section(tr("Typing in apps"));
    l.note(if l.ui.st.cfg.typing.enabled {
        tr("Typing was enabled before the update. It will resume after installation with your saved settings.")
    } else {
        tr("Try the practice field after installation. Typing in other apps stays off until you enable it.")
    });
    l.note(tr("Opal downloads data from GitHub once. Your text stays on this PC and suggestions work offline."));
}

pub(super) fn rows(l: &mut List) {
    if l.ui.st.typing_pack != Status::Ready {
        return installer(l);
    }
    let t = &l.ui.st.cfg.typing;
    match l.ui.st.typing_pane {
        TypingPane::Preview => preview(l),
        TypingPane::Rules => {
            l.toggle(tr("Switch keyboard layout"), tr("Fix ghbdtn → привет or руддщ → hello and switch between Russian and English"), t.layout, |c| c.typing.layout ^= true);
            l.toggle(tr("Mixed layouts"), tr("Repair words with both Cyrillic and Latin letters"), t.mixed_layout, |c| c.typing.mixed_layout ^= true);
            l.toggle(tr("Correct typos"), tr("Fix misspellings at the end of a word"), t.typos, |c| c.typing.typos ^= true);
            l.toggle(tr("Russian commas"), tr("Add missing commas"), t.commas, |c| c.typing.commas ^= true);
            l.toggle(tr("Russian grammar"), tr("Correct grammatical case and word endings"), t.grammar, |c| c.typing.grammar ^= true);
            l.toggle(tr("Spacing"), tr("Fix missing and extra spaces"), t.spaces, |c| c.typing.spaces ^= true);
            l.toggle(tr("Check the previous word"), tr("Use the next word to reconsider a correction"), t.second_look, |c| c.typing.second_look ^= true);
            l.toggle(tr("Capital letters"), tr("Capitalise the first word of a sentence"), t.capitals, |c| c.typing.capitals ^= true);
            slider(l, tr("Sensitivity"), tr("Higher values allow more corrections"), Slide::TypingSensitivity, t.sensitivity as f32 / 100.0, format!("{}%", t.sensitivity));
        }
        TypingPane::Hints => {
            l.toggle(tr("Suggest word endings"), tr("Show a completion near the cursor while typing"), t.suggestions, |c| c.typing.suggestions ^= true);
            l.toggle(tr("Suggest full phrases"), tr("Suggest several words at once after a space"), t.phrases, |c| c.typing.phrases ^= true);
            l.toggle(tr("Confirm corrections"), tr("Wait for the accept key before replacing text"), t.confirm, |c| c.typing.confirm ^= true);
            slider(l, tr("Suggestion delay"), "", Slide::TypingDelay, (t.delay_ms as f32 - 5.0) / 495.0, format!("{} {}", t.delay_ms, tr("ms")));
            slider(l, tr("Opacity"), "", Slide::TypingOpacity, (t.opacity as f32 - 30.0) / 70.0, format!("{}%", t.opacity));
            let items = [
                (tr("Glow"), TypingEffect::Glow),
                (tr("Stroke"), TypingEffect::Stroke),
                (tr("Watercolour"), TypingEffect::Watercolor),
                (tr("Echo"), TypingEffect::Echo),
                (tr("Off"), TypingEffect::Off),
            ];
            l.section(tr("Correction effect"));
            let r = l.a.cut_top(36.0);
            if !l.dry {
                let segments = items.map(|(label, e)| (label.to_string(), t.effect == e, Act::Set(Rc::new(move |c| c.typing.effect = e))));
                l.ui.segments(r, &segments);
            }
            l.a.cut_top(6.0);
            l.toggle(tr("Power saving"), tr("Disable animations and wait at least 120 ms for a suggestion"), t.eco, |c| c.typing.eco ^= true);
        }
        TypingPane::Keys => {
            l.pick(tr("Accept suggestion"), "", picks!(t.accept, typing.accept; "Tab" => TypingAccept::Tab, "→" => TypingAccept::Right, tr("Right Alt") => TypingAccept::RightAlt));
            l.note(tr("Use the same key to confirm a correction. Esc hides the suggestion."));
            l.toggle(tr("Double Shift"), tr("Tap Shift twice to undo or redo a correction"), t.undo, |c| c.typing.undo ^= true);
            l.toggle(tr("Undo with Backspace"), tr("Press Backspace just after a correction to restore the original word"), t.backspace_undo, |c| c.typing.backspace_undo ^= true);
            l.toggle(tr("Correct on Enter"), tr("Check the final word when starting a new line in a multiline editor"), t.on_enter, |c| c.typing.on_enter ^= true);
            l.toggle(tr("Switch language with Ctrl"), tr("Tap Ctrl on its own to switch between Russian and English"), t.ctrl_switch, |c| c.typing.ctrl_switch ^= true);
        }
        TypingPane::Personal | TypingPane::Entries(_, _) => personal(l),
        TypingPane::ConfirmReset => {
            l.section(tr("Clear your dictionary?"));
            l.note(tr("All your personal words will be removed. App exclusions will stay in place."));
            l.button(tr("Keep the words"), "", tr("Cancel"), Act::TypingPane(TypingPane::Personal));
            l.button(tr("Remove all saved words"), "", tr("Delete"), Act::Set(Rc::new(|c| c.typing.dictionary.clear())));
        }
    }
}

fn slider(l: &mut List, title: &str, sub: &str, slide: Slide, value: f32, display: String) {
    let width = (l.a.w * 0.42).min(245.0);
    if let Some(mut q) = l.row(title, sub, width) {
        l.ui.right(&display, q.cut_right(60.0), 12.5, 600, l.ui.c.dim);
        let r = q.cut_right(width - 60.0);
        l.ui.slider(r.center(r.w, 28.0), value, None, title, slide);
    }
}

fn preview(l: &mut List) {
    let r = l.a.cut_top(320.0).inset(0.0, 3.0);
    if !l.dry {
        let ui = &mut l.ui;
        let c = ui.c;
        let st = ui.st;
        let text = st.draft(Field::TypingDemo);
        let result = &st.typing_result;
        let keys = &st.typing_keys;
        let ru = keys
            .iter()
            .find(|(ch, _)| ch.is_alphabetic())
            .map(|&(ch, _)| ch)
            .or_else(|| text.chars().rev().find(|c| c.is_alphabetic()))
            .map_or_else(smooth_core::i18n::russian, |ch| matches!(ch, 'А'..='я' | 'ё' | 'Ё'));
        ui.material(r, ROW_RADIUS, c.card);
        let mut a = r.inset(ROW_PAD, 12.0);
        let mut top = a.cut_top(24.0);
        ui.right(if ru { "RU" } else { "EN" }, top.cut_right(40.0), 12.0, 600, c.accent);
        ui.text(tr("Practice field"), top, 14.0, 600, c.text);
        a.cut_top(9.0);
        let mut row = a.cut_top(42.0);
        let accepting = !result.is_empty();
        let label = if !accepting {
            "Enter"
        } else if result.starts_with(text) {
            tr("Accept  ↵")
        } else {
            result.rsplit_once(' ').filter(|(head, _)| !head.is_empty() && text.starts_with(head)).map_or(result.as_str(), |(_, tail)| tail)
        };
        let w = (ui.p.measure(label, 13.0, 600) + 32.0).clamp(90.0, (a.w * 0.42).max(90.0));
        let button = row.cut_right(w);
        row.cut_right(10.0);
        ui.field(row, Field::TypingDemo, tr("Try “tha”, “спас” or “ghbdtn”"), None, 16.0);
        if accepting {
            if let Some(rest) = result.strip_prefix(text) {
                let mut hint = row.inset(14.0, 0.0);
                hint.cut_left(ui.p.measure(text, 16.0, 400) + 3.0);
                if hint.w > 5.0 {
                    ui.text(rest, hint, 16.0, 500, c.accent);
                }
            }
            let spot = ui.button(button, None, label, Kind::Primary, Act::Submit(Field::TypingDemo));
            spot.detail = result.clone();
        } else {
            ui.material(button, 14.0, c.track);
            ui.center(label, button, 13.0, 600, c.faint);
        }
        a.cut_top(18.0);
        ui.p.fill(a.cut_top(1.0), 0.0, c.line);
        a.cut_top(9.0);
        let mut head = a.cut_top(26.0);
        if let Some((ch, p)) = keys.first() {
            let key = if *ch == ' ' { tr("Space").into() } else { ch.to_uppercase().to_string() };
            let stat = format!("{}   {:.0}%", key, 100.0 * p);
            ui.right(&stat, head.cut_right(116.0), 13.0, 600, c.accent);
        }
        ui.text(tr("Live keyboard"), head, 14.0, 600, c.text);
        a.cut_top(8.0);
        let layout = if ru { ["ёйцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"] } else { ["qwertyuiop", "asdfghjkl", "zxcvbnm"] };
        let step = (a.w / layout[0].chars().count() as f32).min(51.0);
        for letters in layout.into_iter().chain([" "]) {
            let n = letters.chars().count();
            let line = if n == 1 { a.cut_top(24.0).center(4.0 * step, 24.0) } else { a.cut_top(36.0).center(n as f32 * step, 36.0) };
            for (key, ch) in line.columns(n, 0.0).into_iter().zip(letters.chars()) {
                let key = key.inset(2.5, 2.5);
                let prob = keys.iter().find(|(k, _)| *k == ch).map_or(0.0, |(_, p)| p.clamp(0.0, 1.0));
                let strength = if prob > 0.0 { 0.24 + 0.76 * prob.sqrt() } else { 0.0 };
                ui.material(key, 9.0, c.track.mix(c.accent, strength));
                ui.center(
                    &if ch == ' ' { tr("Space").into() } else { ch.to_uppercase().to_string() },
                    key,
                    13.0,
                    if prob > 0.0 { 600 } else { 400 },
                    if strength > 0.65 {
                        c.on_accent
                    } else if prob > 0.0 {
                        c.text
                    } else {
                        c.dim
                    },
                );
            }
        }
        ui.center(tr("Brighter keys are more likely to come next"), a, 12.0, 400, c.dim);
    }
    l.note(tr("The keyboard only shows predictions for the practice field. Press Enter to try a suggestion even when the module is off."));
    l.section(tr("Typing in apps"));
    l.note(tr("Russian and English are processed on this PC. Opal skips recognised password fields and full-screen games. Add other apps to the exclusions in Dictionary."));
}

fn personal(l: &mut List) {
    let t = &l.ui.st.cfg.typing;
    l.toggle(tr("Learn from repeated undos"), tr("Undo the same correction again to save the original word locally"), t.learn, |c| c.typing.learn ^= true);
    let title = format!("{}   ·   {} / {}", tr("Personal words"), t.dictionary.len(), Typing::MAX_WORDS);
    l.section(&title);
    add(l, Field::TypingWord, tr("Add or find a word in Russian or English"));
    if !t.dictionary.is_empty() {
        entries(l, Field::TypingWord, &t.dictionary);
        l.button(tr("Clear personal words"), "", tr("Clear dictionary"), Act::TypingPane(TypingPane::ConfirmReset));
    }
    l.section(tr("Excluded apps"));
    add(l, Field::TypingExcluded, tr("App name or path, e.g. game.exe"));
    entries(l, Field::TypingExcluded, &t.excluded);
    l.note(tr("Opal Typing is disabled in these apps. Only the executable name is saved."));
}

fn add(l: &mut List, f: Field, hint: &str) {
    let mut r = l.a.cut_top(45.0).inset(0.0, 4.0);
    if !l.dry {
        let label = tr("Add");
        let w = l.ui.p.measure(label, 13.0, 600) + 32.0;
        let button = r.cut_right(w);
        r.cut_right(8.0);
        l.ui.field(r, f, hint, None, 13.0);
        l.ui.button(button, None, label, Kind::Normal, Act::Submit(f)).detail = hint.into();
    }
}

fn entries(l: &mut List, f: Field, items: &[String]) {
    const PAGE: usize = 6;
    let query = l.ui.st.draft(f).trim().to_lowercase();
    let matches: Vec<_> = items.iter().rev().filter(|s| query.is_empty() || s.to_lowercase().contains(&query)).collect();
    let pages = matches.len().div_ceil(PAGE);
    let at = match l.ui.st.typing_pane {
        TypingPane::Entries(field, i) if field == f => i.min(pages.saturating_sub(1)),
        _ => 0,
    };
    if pages > 1 {
        let r = l.a.cut_top(36.0);
        if !l.dry {
            let ui = &mut l.ui;
            ui.center(&format!("{} / {}", at + 1, pages), r, 13.0, 500, ui.c.dim);
            if at > 0 {
                ui.icon_button(r.center(30.0, 30.0).offset(-58.0, 0.0), g::LEFT, tr("Previous page"), Act::TypingPane(TypingPane::Entries(f, at - 1)));
            }
            if at + 1 < pages {
                ui.icon_button(r.center(30.0, 30.0).offset(58.0, 0.0), g::RIGHT, tr("Next page"), Act::TypingPane(TypingPane::Entries(f, at + 1)));
            }
        }
    }
    for name in matches.into_iter().skip(at * PAGE).take(PAGE) {
        let mut r = l.a.cut_top(38.0).inset(0.0, 2.0);
        if l.dry {
            continue;
        }
        let ui = &mut l.ui;
        ui.material(r, 11.0, ui.c.card);
        r = r.inset(12.0, 0.0);
        let remove = r.cut_right(28.0);
        ui.text(name, r, 13.0, 400, ui.c.text);
        let word = name.clone();
        let action = Act::Set(Rc::new(move |c| {
            let list = if f == Field::TypingWord { &mut c.typing.dictionary } else { &mut c.typing.excluded };
            list.retain(|s| s != &word);
        }));
        ui.icon_button(remove.center(28.0, 28.0), g::CLOSE, tr("Remove"), action).detail = name.clone();
    }
}
