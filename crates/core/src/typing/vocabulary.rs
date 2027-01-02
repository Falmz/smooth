//! Additional vocabulary for messages, technical discussions and everyday writing.
#[cfg(opal_packed)]
use crate::packed::bytes as model_bytes;
#[cfg(opal_packed)]
use crate::packed::text as model_text;
use std::collections::{HashMap, HashSet};
#[cfg(not(opal_packed))]
use std::include_bytes as model_bytes;
#[cfg(not(opal_packed))]
use std::include_str as model_text;
use std::sync::OnceLock;

pub(super) fn term(w: &str) -> bool {
    static TERMS: OnceLock<(HashSet<&'static str>, HashSet<&'static str>)> = OnceLock::new();
    let (words, roots) = TERMS.get_or_init(|| {
        let mut words = HashSet::new();
        let mut roots = HashSet::new();
        for x in model_text!("community.txt").split_whitespace() {
            words.insert(x);
            if x.is_ascii() {
                continue;
            }
            for suffix in ["ить", "ать", "нуть", "еть", "ять", "овать", "а", "я", "о", "ы", "ь", "й", "иться", "аться"] {
                if let Some(stem) = x.strip_suffix(suffix).filter(|s| s.chars().count() >= 4) {
                    roots.insert(stem);
                }
            }
        }
        (words, roots)
    });
    if words.contains(w) {
        return true;
    }
    if w.is_ascii() {
        return ["s", "es", "ed", "ing", "er", "ers"].iter().any(|s| w.strip_suffix(s).is_some_and(|r| words.contains(r)));
    }
    let inflected = |base: &str| {
        base.char_indices().skip(3).any(|(i, _)| {
            let (root, suffix) = base.split_at(i);
            (words.contains(root) || roots.contains(root))
                && matches!(
                    suffix,
                    "а" | "я"
                        | "у"
                        | "ю"
                        | "ы"
                        | "и"
                        | "е"
                        | "ом"
                        | "ем"
                        | "ой"
                        | "ов"
                        | "ах"
                        | "ей"
                        | "ам"
                        | "ами"
                        | "ку"
                        | "ки"
                        | "ок"
                        | "ка"
                        | "ик"
                        | "ики"
                        | "ить"
                        | "ите"
                        | "ил"
                        | "ила"
                        | "или"
                        | "ит"
                        | "ят"
                        | "ишь"
                        | "им"
                        | "ись"
                        | "ился"
                        | "илась"
                        | "иться"
                        | "нуть"
                        | "нул"
                        | "нули"
                        | "нула"
                        | "ни"
                        | "ал"
                        | "ала"
                        | "али"
                        | "ай"
                        | "аю"
                        | "аешь"
                        | "ают"
                        | "ает"
                        | "ануть"
                        | "анули"
                        | "анул"
                        | "овый"
                        | "овая"
                        | "ово"
                        | "овые"
                        | "ский"
                        | "ская"
                        | "ские"
                        | "ного"
                        | "ный"
                        | "но"
                )
        })
    };
    if inflected(w) {
        return true;
    }
    ["за", "по", "про", "пере", "от", "раз", "с", "на", "вы", "при", "до"].iter().any(|p| w.strip_prefix(p).is_some_and(|base| base.len() >= 8 && (words.contains(base) || inflected(base))))
}

pub(super) fn spelling(w: &str) -> Option<&'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for line in model_text!("english_typos.txt").lines().chain(model_text!("orthography.txt").lines()) {
            let mut parts = line.split_whitespace();
            if let Some(correct) = parts.next() {
                for error in parts {
                    map.insert(error, correct);
                }
            }
        }
        map
    })
    .get(w)
    .copied()
}

pub(super) fn separate(w: &str) -> Option<String> {
    if let Some(verb) = w.strip_prefix("не").filter(|v| v.len() >= 6 && super::morph::is_verb(v) && !super::morph::known(w)) {
        return Some(format!("не {verb}"));
    }
    for part in ["то", "нибудь", "либо"] {
        if let Some(root) = w.strip_suffix(part).filter(|r| {
            matches!(
                *r,
                "кто"
                    | "что"
                    | "куда"
                    | "когда"
                    | "почему"
                    | "как"
                    | "где"
                    | "зачем"
                    | "какой"
                    | "какая"
                    | "какие"
                    | "который"
                    | "кому"
                    | "кого"
                    | "чем"
                    | "отчего"
                    | "чего"
            )
        }) {
            return Some(format!("{root}-{part}"));
        }
    }
    const SPLIT:&str="потому что|для того|так как|как раз|всё равно|все равно|всё-таки|все-таки|из-за|из-под|так же как|то же самое|друг друга|друг другу|мало ли|к тому же|так что|как будто|будто бы|как бы|со мной|у меня|со всеми|на самом деле|в смысле|с утра|ни за что|до сих пор|до встречи|до завтра|до свидания|добрый вечер|добрый день|доброе утро|спокойной ночи|в том числе|как минимум|в любом случае|в конце концов|по-прежнему|в общем|по-моему|в связи|в течение|к сожалению|может быть|вряд ли|как только|в отличие|во сколько|без проблем|в порядке|на связи|по крайней мере|a lot|of course|as well|in the|on the|to the|at the|for the|by the|with the|it is|is not|it was|thank you|see you|good luck|good morning|take care|have a|let me|how are you|no problem|all right|no one|as soon as|at least|in fact|for example|by the way";
    static SPACES: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    SPACES.get_or_init(|| SPLIT.split('|').map(|s| (s.replace([' ', '-'], ""), s)).collect()).get(w).map(|s| (*s).into())
}

pub(super) fn listed(word: &str) -> bool {
    if word.is_ascii() {
        return false;
    }
    let data: &[u8] = model_bytes!("ru_titles.bin");
    let hash = word.bytes().fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619));
    data.as_chunks::<4>().0.binary_search_by_key(&hash, |r| u32::from_le_bytes(*r)).is_ok()
}

// Look for a plausible lemma before changing a rare form. Only long stems
// count, otherwise almost every short typo would have an unrelated match.
pub(super) fn derived(word: &str) -> bool {
    if word.is_ascii() {
        return false;
    }
    for suffix in ["ого", "ой", "ых", "ая", "ые", "ое", "ый", "ом", "ам", "ах", "у", "е", "а", "ов", "и", "ы", "ями", "ами", "ям", "ей", "ем", "ю", "ь", "я"]
    {
        if let Some(base) = word.strip_suffix(suffix).filter(|s| s.chars().count() >= 4) {
            if ["", "а", "ь", "я"].into_iter().any(|ending| listed(&format!("{base}{ending}"))) {
                return true;
            }
            break;
        }
    }
    false
}

// A phonetic or doubled-letter error may occur in raw frequency lists.
// Prefer only a much better attested form and only for a local edit.
pub(super) fn phonetic(w: &str, rank: Option<u16>) -> Option<&'static str> {
    use super::context::{lookup, usage};
    if w.chars().count() < 5 || rank.is_some_and(|n| n < 595) {
        return None;
    }
    let mut result = (None, 0i32);
    let mut consider = |variant: String| {
        if let Some(candidate) = lookup(&variant) {
            if candidate.rank == 0 || candidate.rank > 80000 {
                return;
            }
            let Some(f) = usage(candidate.text) else { return };
            let strength = rank.unwrap_or(790) as i32 - f as i32;
            if strength >= 145 && strength > result.1 && (candidate.count >= 5 || f < 580) {
                result = (Some(candidate.text), strength)
            }
        }
    };
    for (i, c) in w.char_indices() {
        let left = &w[..i];
        let right = &w[i + c.len_utf8()..];
        if left.ends_with(c) || right.starts_with(c) {
            consider(format!("{left}{right}"))
        }
        if !"aeiouёауеиыоюяэ".contains(c) {
            consider(format!("{left}{c}{c}{right}"))
        }
        let sounds = match c {
            'е' | 'и' | 'я' => "еия",
            'о' | 'а' | 'ё' => "оаё",
            'з' | 'с' => "зс",
            'д' | 'т' => "дт",
            'ф' | 'в' => "фв",
            'б' | 'п' => "бп",
            'г' | 'к' => "гк",
            'ш' | 'ж' => "шж",
            'a' | 'i' | 'e' | 'o' | 'u' => "aieou",
            _ => "",
        };
        for x in sounds.chars().filter(|x| *x != c) {
            consider(format!("{left}{x}{right}"));
        }
        if !left.is_empty() && !right.is_empty() {
            for x in (if w.is_ascii() { "eaionrh" } else { "ъьстнлйюву" }).chars() {
                consider(format!("{left}{x}{c}{right}"));
            }
            if "еийотьюну".contains(c) {
                consider(format!("{left}{right}"))
            }
        }
    }
    result.0
}

// Confusable spellings can both be real words. Require a strong local
// collocation from the external corpus and avoid guessing without evidence.
pub(super) fn confusion(before: &str, word: &str) -> Option<&'static str> {
    let prev = before.split_whitespace().next_back()?.to_lowercase();
    if word == "then"
        && matches!(
            prev.as_str(),
            "more" | "less" | "rather" | "other" | "better" | "worse" | "later" | "sooner" | "further" | "bigger" | "faster" | "longer" | "stronger" | "younger" | "older" | "higher" | "lower"
        )
    {
        return Some("than");
    }
    if word == "advise" && matches!(prev.as_str(), "his" | "your" | "any" | "her" | "their" | "some" | "more" | "much" | "good" | "bad" | "enough" | "useful" | "professional" | "practical") {
        return Some("advice");
    }
    if word == "loose" && prev == "to" {
        return Some("lose");
    }
    let reverse = match word {
        "affect" => "effect",
        "advice" => "advise",
        "their" => "there",
        "form" => "from",
        "from" => "form",
        "quite" => "quiet",
        "were" => "where",
        "then" => "than",
        "loose" => "lose",
        "to" => "too",
        "write" => "right",

        "weather" => "whether",
        "except" => "accept",
        "peace" => "piece",
        "here" => "hear",
        "its" => "it's",
        _ => return None,
    };
    let ctx = super::context::Context::new(before, true);
    let (b, t) = ctx.associations(reverse);
    let (old, old3) = ctx.associations(word);
    (old3 == 0. && ((t >= 5. && old == 0.) || (b >= 15. && old == 0. && matches!(word, "form" | "from" | "affect" | "quite" | "their" | "loose")))).then_some(reverse)
}
