//! Opal Typing. A bounded, offline word engine. No keyboard access or I/O.
//! The caller owns the editing session and must re-check the suffix before applying a fix.
use crate::config::Typing;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

mod approximate;
mod completion;
mod context;
mod guard;
mod morph;
mod punctuation;
mod spelling;
#[cfg(test)]
mod tests;
mod verbs;
mod vocabulary;
mod written;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Ru,
    En,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub original: String,
    pub replacement: String,
    pub layout: Option<Language>,
}

#[derive(Clone, Debug, Default)]
pub struct Prediction {
    pub rest: String,
    /// Relative likelihood of each next character, including a space for a completed word.
    pub keys: Vec<(char, f32)>,
}

#[derive(Debug, Default)]
struct Lexicon {
    words: HashMap<&'static str, f32>,
    phrases: HashMap<&'static str, Vec<&'static str>>,
    joins: HashMap<String, String>,
}

impl Lexicon {
    fn new() -> Self {
        let mut lex = Self::default();
        for list in [include_str!("typing/ru.txt"), include_str!("typing/en.txt")] {
            // Rank avoids giving the larger English corpus more influence in mixed text.
            for (rank, line) in list.lines().enumerate() {
                if let Some((word, _)) = line.split_once(' ') {
                    if word == "потомучто" {
                        continue;
                    }
                    lex.words.insert(word, (256.0 / (256.0 + rank as f32)).sqrt());
                }
            }
        }
        for word in include_str!("typing/extra.txt").split_whitespace() {
            lex.words.entry(word).or_insert(0.23);
        }
        for line in include_str!("typing/phrases.txt").lines() {
            if let Some((lead, tail)) = line.split_once('|') {
                lex.phrases.entry(lead).or_default().push(tail);
                let phrase = format!("{lead} {tail}");
                for w in lead.split_whitespace().chain(tail.split_whitespace()) {
                    lex.words.entry(w).or_insert(0.25);
                }
                let joined = phrase.replace(' ', "");
                if !lex.words.contains_key(joined.as_str()) && joined.chars().count() >= 6 {
                    lex.joins.insert(joined, phrase);
                }
            }
        }
        lex
    }

    fn after(&self, before: &str) -> &[&'static str] {
        let sentence = before.rsplit(['.', '!', '?', '\n', '\r', '…']).next().unwrap_or_default();
        let mut lead = String::new();
        for w in sentence.split_whitespace().rev().take(4) {
            let w = w.trim_matches([',', '"', '«', '»', '(', ')', ':']).to_lowercase();
            if !w.chars().all(letter) {
                break;
            }
            if !lead.is_empty() {
                lead.insert(0, ' ');
            }
            lead.insert_str(0, &w);
        }
        loop {
            if let Some(c) = self.phrases.get(lead.as_str()) {
                return c;
            }
            let Some((_, rest)) = lead.split_once(' ') else { return &[] };
            lead = rest.into();
        }
    }
}

#[derive(Clone, Debug)]
pub struct Engine {
    review: approximate::Review,
    lex: Arc<Lexicon>,
}

impl Default for Engine {
    fn default() -> Self {
        static BASE: OnceLock<Arc<Lexicon>> = OnceLock::new();
        Self { review: approximate::Review::default(), lex: BASE.get_or_init(|| Arc::new(Lexicon::new())).clone() }
    }
}

fn letter(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, 'А'..='я' | 'ё' | 'Ё')
}

fn personal(w: &str) -> bool {
    w.len() <= 100 && w.starts_with(letter) && w.ends_with(letter) && w.chars().all(|c| letter(c) || matches!(c, '-' | '\'' | '’'))
}

/// Ignore URLs, mixed identifiers and commands, even when the last part looks like a word.
fn split(text: &str) -> Option<(&str, &str)> {
    let n = text.trim_end_matches(|c: char| !c.is_whitespace()).len();
    let head = text[n..].trim_start_matches(['«', '“', '"', '(']);
    if head.len() > 96 || head.chars().count() > 48 || head.chars().any(|c| !letter(c) && !"[];',-’".contains(c)) {
        return None;
    }
    let before = &text[..text.len() - head.len()];
    let prev = text[..n].split_whitespace().next_back().unwrap_or_default();
    if matches!(prev.to_lowercase().trim_end_matches([':', '=']), "password" | "пароль" | "token" | "токен" | "pin" | "пин" | "secret") {
        return None;
    }
    Some((before, head))
}

fn protected(word: &str, cfg: &Typing) -> bool {
    cfg.dictionary.iter().any(|s| s.to_lowercase() == word)
}

fn common_completion(word: &str) -> f32 {
    // Words disproportionately useful when typing in a messenger.
    match word {
        "привет" | "спасибо" | "пожалуйста" | "здравствуйте" | "сегодня" | "завтра" | "сейчас" | "клавиатура" | "автоисправление" | "hello" | "please" | "thanks" | "tomorrow" => {
            12.0
        }
        "добрый" | "программа" | "настройки" | "программирование" | "встретимся" | "отлично" | "конечно" | "вечером" | "computer" | "morning" | "keyboard" | "settings" => {
            3.0
        }
        _ => 1.0,
    }
}

#[derive(Default)]
struct Votes {
    by_key: HashMap<char, f32>,
    total: f32,
    best: String,
    top: f32,
    second: f32,
    short: Vec<(&'static str, f32)>,
    candidate: completion::Candidate,
}

impl Votes {
    fn add(&mut self, rest: &str, weight: f32) {
        let key = rest.chars().next().unwrap_or(' ').to_lowercase().next().unwrap_or(' ');
        *self.by_key.entry(key).or_default() += weight;
        self.total += weight;
        if weight > self.top {
            self.second = self.top;
            self.best = rest.into();
            self.top = weight;
        } else if weight > self.second {
            self.second = weight;
        }
    }
    fn finish(mut self, before: &str, prefix: &str, in_context: bool, cfg: &Typing) -> Prediction {
        let prefix_len = prefix.chars().count();
        let prior = !before.trim().is_empty();
        if self.total <= 0.0 {
            return Prediction::default();
        }
        let mut keys: Vec<_> = self.by_key.into_iter().map(|(c, weight)| (c, weight / self.total)).collect();
        keys.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
        let flexible = (cfg.sensitivity as f32 - 50.) * 0.003;
        let certainty = self.top / self.total;
        let margin = self.second / self.top;
        let mut enough = if in_context {
            certainty > 0.36 - flexible
        } else {
            match prefix_len {
                0 | 1 => false,
                2 if !prior => false,
                3 if !prior => certainty > 0.13 - flexible && margin < 0.86 + flexible,
                2 | 3 => certainty > 0.33 - flexible && margin < 0.55 + flexible,
                _ => certainty > 0.12 - flexible && margin < 0.94 + flexible,
            }
        };
        if !in_context && prior && !self.short.is_empty() {
            // Closely related inflected words may split the vote. Offer their
            // shared stem when the full form isn't sufficiently certain.
            let (next, mass) = keys[0];
            if next != ' ' && mass > 0.42 - flexible && (!enough || certainty < 0.5) {
                self.short.retain(|(s, _)| s.starts_with(next));
                if let Some(&(top, _)) = self.short.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
                    let mut common = next.len_utf8();
                    for (idx, ch) in top.char_indices().skip(1) {
                        let end = idx + ch.len_utf8();
                        let support: f32 = self.short.iter().filter(|(s, _)| s.starts_with(&top[..end])).map(|(_, v)| v).sum();
                        if support < mass * self.total * 0.72 {
                            break;
                        }
                        common = end;
                    }
                    self.best = top[..common].to_owned();
                    enough = true;
                }
            }
        }
        let tail = self.best.chars().count();
        let useful = tail >= 2 || tail == 1 && (prior && (prefix_len != 4 || certainty > 0.6 - flexible) || prefix_len >= 6);
        let offer = cfg.suggestions && useful && enough;
        let mut rest = if offer { self.best } else { String::new() };
        if cfg.suggestions && !in_context && prior && (2..=3).contains(&prefix_len) {
            rest = self.candidate.choose(before, prefix, rest, certainty, margin, flexible);
        }
        Prediction { rest, keys }
    }
}

impl Engine {
    /// Tests only the built-in dictionary, without consulting the personal one.
    pub fn known(&self, word: &str) -> bool {
        self.lex.words.contains_key(word.to_lowercase().as_str())
    }

    /// The text includes all separators already typed. The returned tail has no trailing space.
    pub fn predict(&mut self, text: &str, cfg: &Typing) -> Prediction {
        #[cfg(opal_packed)]
        if !crate::packed::ready() {
            return Prediction::default();
        }
        let Some((before, typed)) = split(text) else { return Prediction::default() };
        if (typed.is_empty() && !cfg.phrases) || (!typed.is_empty() && !personal(typed)) || typed.chars().skip(1).any(char::is_uppercase) || text.trim().is_empty() {
            return Prediction::default();
        }
        let prefix = typed.to_lowercase();
        let len = prefix.chars().count();
        let mut votes = Votes::default();
        let mut has_context = false;
        for &phrase in self.lex.after(before) {
            let head = phrase.split_whitespace().next().unwrap_or_default();
            if !head.starts_with(&prefix) || head == prefix {
                continue;
            }
            has_context = true;
            let completion = if cfg.phrases { phrase } else { head };
            votes.add(&completion[prefix.len()..], 4000.0);
        }
        let standalone = before.trim().is_empty();
        let mut ranking = (cfg.suggestions && !has_context && len >= 2).then(|| written::Ranking::new(before, prefix.is_ascii()));
        if !prefix.is_empty() {
            let context = context::Context::new(before, prefix.is_ascii());
            let strength = (5000. / (1000. + context.prev_count)).sqrt();
            let start = context::words(prefix.is_ascii()).partition_point(|w| w.text < prefix.as_str());
            for (i, (entry, b, t)) in context.candidates(&prefix).enumerate() {
                let w = entry.text;
                if w.len() == prefix.len() && len < 4 {
                    continue;
                }
                let n = entry.count as f32;
                let freq = if entry.rank == 0 { 0.0 } else { 1. / (120. + entry.rank as f32) };
                let backoff = (freq * 14. + n.sqrt() * 0.00025).max(0.00015);
                let salience = (1. + context.prev_count * n / 7_000_000.).sqrt();
                let local = (b * 0.036 * strength / salience + t.sqrt() * t.sqrt().sqrt() * 0.32) / (1. + n * 0.00003);
                if let Some(rank) = &mut ranking {
                    if w.len() > prefix.len() {
                        rank.add(start + i, entry, backoff, local, b, standalone);
                    }
                }
                let preference = if len >= 4 {
                    if entry.rank > 0 && entry.rank <= 60000 {
                        1.0
                    } else {
                        0.55
                    }
                } else {
                    1.0
                };
                let weight = (backoff + local) * common_completion(w) * preference;
                if (2..=3).contains(&len) && !before.is_empty() {
                    if weight > votes.top {
                        votes.candidate = completion::Candidate { tail: &w[prefix.len()..], pairs: b, triples: t, contextual: b > 0. && local >= backoff };
                    }
                    votes.short.push((&w[prefix.len()..], weight));
                }
                votes.add(&w[prefix.len()..], weight);
            }
            // A custom spelling can have internal capitals, e.g. BatteryHub.
            if len >= 2 {
                for w in cfg.dictionary.iter().filter(|w| personal(w)) {
                    if w.to_lowercase().starts_with(&prefix) {
                        votes.add(&w[prefix.len()..], 2000.0);
                        has_context = true;
                    }
                }
            }
        }
        let mut result = votes.finish(before, &prefix, has_context, cfg);
        if let Some(rank) = ranking.filter(|_| !has_context) {
            let space = result.keys.first().filter(|&&(key, _)| key == ' ').map_or(0., |&(_, p)| p);
            if space < 0.4 {
                rank.refine(&prefix, standalone, &mut result.rest, cfg.sensitivity);
                written::precision::apply(&rank, before, &prefix, &mut result.rest, cfg.sensitivity);
            } else if standalone && len >= 4 && space < 0.8 && result.rest.is_empty() {
                if let Some(tail) = written::precision::compound(&prefix, cfg.sensitivity) {
                    tail.clone_into(&mut result.rest);
                }
            }
        }
        result
    }
}
