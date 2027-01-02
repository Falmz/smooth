//! Decide between a whole word and a shared stem for short, contextual prefixes.
//! The key distribution is independent: it still includes every plausible word.
#[cfg(opal_packed)]
use crate::packed::text as model_text;
use std::collections::HashMap;
#[cfg(not(opal_packed))]
use std::include_str as model_text;
use std::sync::OnceLock;

fn pairs() -> &'static HashMap<&'static str, &'static str> {
    static PAIRS: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    PAIRS.get_or_init(|| model_text!("collocations.txt").lines().filter_map(|line| line.split_once('|')).collect())
}

pub(super) fn unique_tail(before: &str, prefix: &str, needs_context: bool) -> Option<&'static str> {
    let sentence = before.rsplit(['\r', '\n', '.', '!', '?', '…']).next()?;
    let mut words = sentence.split_whitespace().rev().take(2).map(|s| s.trim_matches([',', '"', '«', '»', '(', ')', ':']).to_lowercase());
    let last = words.next()?;
    let pair = words.next().map(|prev| format!("{prev} {last}"));
    for lead in pair.as_deref().into_iter().chain([last.as_str()]) {
        if needs_context && lead.chars().count() < 4 {
            continue;
        }
        let Some(options) = pairs().get(lead) else { continue };
        let mut tails = options.split_whitespace().filter_map(|word| word.strip_prefix(prefix)).filter(|tail| !tail.is_empty());
        if let Some(tail) = tails.next() {
            // A shorter context must not break a tie in the more specific one.
            return tails.next().is_none().then_some(tail);
        }
    }
    None
}

#[derive(Default)]
pub(super) struct Candidate {
    pub tail: &'static str,
    pub pairs: f32,
    pub triples: f32,
    pub contextual: bool,
}

impl Candidate {
    pub fn choose(&self, before: &str, prefix: &str, fallback: String, share: f32, runner_up: f32, bias: f32) -> String {
        let short = prefix.chars().count() == 2;
        let tentative = fallback.is_empty();
        // A frequent phrase or a personal spelling has already been handled by the caller.
        if let Some(tail) = unique_tail(before, prefix, short && tentative) {
            if (tentative || share < 0.5 || tail.starts_with(&fallback)) && (bias >= 0.0 || !tentative || share > -bias) {
                return tail.to_owned();
            }
        }

        // Two letters alone can match hundreds of words. To introduce a new
        // suggestion here we also require evidence from the previous two words.
        let confidence = share + bias;
        let clear_lead = confidence > 0.22 && runner_up < 0.70 && (self.pairs >= 2.0 || runner_up < 0.35);
        let repeated_phrase = self.triples >= 3.0 && confidence > 0.15 && runner_up < 0.5;
        let extends_stem = !tentative && self.pairs >= 2.0 && confidence > 0.32 && self.tail.starts_with(&fallback);
        let frequent_pair = !tentative && self.pairs >= 10.0 && confidence > 0.15 && runner_up < 0.6;
        if self.contextual && self.tail.chars().count() >= 2 && (!tentative || !short || self.triples > 0.0 && confidence > 0.2) && (clear_lead || repeated_phrase || extends_stem || frequent_pair) {
            return self.tail.to_owned();
        }
        // Avoid a one- or two-letter fragment when there is little agreement.
        let unsupported = self.pairs == 0.0 && (short || self.tail.chars().next() != fallback.chars().next());
        if fallback.chars().count() < 3 && (unsupported || confidence < 0.10 && runner_up > 0.70) {
            return String::new();
        }
        fallback
    }
}

/// Strong two-word cues for short messages. If several continuations
/// match, leave the choice to the statistical models.
pub(super) fn conversation(before: &str, prefix: &str) -> Option<&'static str> {
    static TABLE: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let table = TABLE.get_or_init(|| model_text!("conversation.txt").lines().filter_map(|s| s.split_once('|')).collect());
    let mut it = before.rsplit(['\r', '\n', '.', '!', '?', '…']).next()?.split_whitespace().rev().map(|w| w.trim_matches([',', '"', '«', '»', '(', ')', ':']).to_lowercase());
    let last = it.next()?;
    let lead = format!("{} {last}", it.next()?);
    let mut suffixes = table.get(lead.as_str())?.split_whitespace().filter_map(|w| w.strip_prefix(prefix)).filter(|s| !s.is_empty());
    let top = suffixes.next()?;
    suffixes.next().is_none().then_some(top)
}
