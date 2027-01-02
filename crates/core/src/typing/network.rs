//! Local ranker for short Russian prefixes. Word IDs use the existing
//! frequency ranks. The first 50,001 counts are followed by the input
//! embeddings (words, then suffixes) and output embeddings (words only).
use super::context;
#[cfg(opal_packed)]
use crate::packed::bytes as model_bytes;
#[cfg(not(opal_packed))]
use std::include_bytes as model_bytes;
fn data() -> &'static [u8] {
    model_bytes!("ru_network.bin")
}
const WORDS: usize = 50_001;
const INPUTS: usize = WORDS + 33 * 33;
const N: usize = 96;
fn suffix(w: &str) -> usize {
    let mut chars = w.chars().rev().map(|c| match c {
        'а'..='я' => c as usize - 'а' as usize,
        _ => 32,
    });
    WORDS + chars.next().unwrap_or(0) * 33 + chars.next().unwrap_or(0)
}
fn row(id: usize) -> (f32, &'static [u8; N]) {
    let j = WORDS * 4 + id * (N + 4);
    let factor = f32::from_le_bytes(data()[j..j + 4].try_into().unwrap());
    (factor, data()[j + 4..j + 4 + N].try_into().unwrap())
}
fn freq(id: usize) -> u32 {
    u32::from_le_bytes(data()[4 * id..4 * id + 4].try_into().unwrap())
}
fn vector(id: usize) -> [f32; N] {
    let (amp, vals) = row(id);
    vals.map(|x| (x as i8 as f32) * amp)
}
struct History {
    value: [f32; N],
    known: usize,
}
impl History {
    fn new(before: &str) -> Self {
        let mut ctx = [0; 4];
        let mut tails = [0; 2];
        let words = context::words(false);
        let mut known = 0;
        for (i, w) in before.rsplit(['.', '!', '?', '…', '\n', '\r']).next().unwrap_or_default().split_whitespace().rev().take(4).enumerate() {
            let text = w.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase();
            if let Ok(id) = words.binary_search_by_key(&text.as_str(), |v| v.text) {
                if (1..WORDS as u32).contains(&words[id].rank) {
                    ctx[i] = words[id].rank as usize;
                    known += 1;
                }
            }
            if i < 2 && !text.is_empty() {
                tails[i] = suffix(&text);
            }
        }
        let [a, b, c, d] = ctx.map(vector);
        let [u, v] = tails.map(vector);
        let mut value = [0.; N];
        for i in 0..48 {
            value[i] = a[i] + 0.35 * u[i];
        }
        for i in 48..64 {
            value[i] = b[i] + 0.35 * v[i];
        }
        for i in 64..N {
            value[i] = 0.5 * a[i] + 0.6 * b[i] + 0.55 * c[i] + 0.5 * d[i];
        }
        Self { value, known }
    }
    fn affinity(&self, id: usize) -> f32 {
        let (amp, vals) = row(INPUTS + id);
        let mut v = [0.; 8];
        for (ca, cb) in vals.as_chunks::<8>().0.iter().zip(self.value.as_chunks::<8>().0) {
            for j in 0..8 {
                v[j] += ca[j] as i8 as f32 * cb[j];
            }
        }
        amp * v.iter().sum::<f32>()
    }
}
// Rank *all* in-vocabulary inflections with the prefix. The tree model
// also supplies evidence for its shortlist. Score the others with the
// same smoothed odds as a candidate with no observed support.
fn predict(history: &History, prefix: &str, scores: &[(u32, f32)]) -> (&'static str, f32) {
    let words = context::words(false);
    let start = words.partition_point(|w| w.text < prefix);
    let rows = &words[start..];
    let count = rows.partition_point(|w| w.text.starts_with(prefix));
    let mut logits = Vec::with_capacity(count);
    let mut best = "";
    let mut top = f32::NEG_INFINITY;
    for word in &rows[..count] {
        let r = word.rank as usize;
        if !(1..WORDS).contains(&r) || freq(r) == 0 {
            continue;
        }
        let prior = (1. + freq(r) as f32).ln();
        let z = scores.iter().find(|s| s.0 == word.rank).map_or((0.001_f32 / 1.001 * 0.15).ln(), |s| s.1);
        let score = history.affinity(r) + 0.23 * prior + 0.15 * z;
        if score > top {
            top = score;
            best = &word.text[prefix.len()..];
        }
        logits.push(score);
    }
    let total = logits.iter().map(|&v| (v - top).exp()).sum::<f32>();
    (best, 1. / total.max(1.))
}

pub(super) fn refine(before: &str, prefix: &str, result: &mut String, scores: &[(u32, f32)], register: (f32, f32), recent: usize, bias: f32) {
    let (style, opening) = register;
    let history = History::new(before);
    if recent < 2 || history.known == 0 {
        return;
    }
    let (suffix, probability) = predict(&history, prefix, scores);
    if suffix.is_empty() {
        return;
    }
    if !result.is_empty() {
        // The written corpus underrepresents casual dialogue and spellings
        // with ё. In dialogue only expand a shared stem, never replace it.
        if style < -0.5 && opening > 1. {
            if recent >= 3 && result.chars().count() <= 2 && suffix.starts_with(result.as_str()) && probability + bias >= 0.35 {
                suffix.clone_into(result);
            }
            return;
        }
        if result.contains('ё') || super::completion::unique_tail(before, prefix, false) == Some(result) {
            return;
        }
        let (pairs, triples) = context::Context::new(before, false).associations(&format!("{prefix}{result}"));
        if triples >= 100. {
            return;
        }
        // Keep an attested pair when the written vote is split.
        if recent >= 3 && pairs >= 2. && result.chars().count() > 2 && opening > -0.5 && style < 0.3 && result != suffix && probability + bias < 0.5 {
            return;
        }
    } else if (style < -1.5 && recent <= 3) || recent >= 5 {
        return;
    }
    if probability + bias >= 0.47 {
        suffix.clone_into(result);
    } else {
        result.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_rows_match_the_dictionary() {
        assert_eq!(data().len(), WORDS * 4 + (INPUTS + WORDS) * (N + 4));
        assert_eq!(freq(0), 0);
        assert!((1..WORDS).filter(|&id| freq(id) > 0).count() > 10_000);
        assert!(suffix("ёж") < INPUTS);
        for i in 0..INPUTS + WORDS {
            assert!(row(i).0.is_finite());
        }
    }
    #[test]
    fn uses_only_the_current_sentence() {
        let h = History::new("Одна фраза! в конце");
        assert_eq!(h.known, 2);
        assert_eq!(h.value, History::new("в конце").value);
        assert_eq!(History::new("в конце. ").known, 0);
        let (word, probability) = predict(&h, "нед", &[]);
        assert!(!word.is_empty() && (0.0..=1.0).contains(&probability));
    }
}
