//! Offline confidence estimation for Russian and English word completion.
//! The learner and source corpora are only used at generation time.
use super::context;
#[cfg(opal_packed)]
use crate::packed::bytes as model_bytes;
use crate::typing::{common_completion, completion};
#[cfg(not(opal_packed))]
use std::include_bytes as model_bytes;

#[path = "network.rs"]
mod network;

// A tree is stored in preorder. Nodes have a u16 feature index, a u16
// offset to the right branch and a little-endian f32 split or leaf value.
fn probability(features: &[f32; 55]) -> f32 {
    let mut model = model_bytes!("rank.bin");
    let mut sum = 0.;
    while !model.is_empty() {
        let bytes = u32::from_le_bytes(model[..4].try_into().unwrap()) as usize;
        model = &model[4..];
        let (tree, rest) = model.split_at(bytes);
        model = rest;
        let mut nodes = tree;
        loop {
            let feature = u16::from_le_bytes(nodes[..2].try_into().unwrap());
            let value = f32::from_le_bytes(nodes[4..8].try_into().unwrap());
            if feature == u16::MAX {
                sum += value;
                break;
            }
            let offset = if features[feature as usize] <= value { 1 } else { u16::from_le_bytes(nodes[2..4].try_into().unwrap()) as usize };
            nodes = &nodes[8 * offset..];
        }
    }
    1. / (1. + (-sum).exp())
}

fn prior(en: bool, rank: u32, standalone: bool) -> f32 {
    let weights = if en { model_bytes!("en.weights") } else { model_bytes!("ru.weights") };
    let j = (rank as usize - 1) * 4 + if standalone { 0 } else { 2 };
    u16::from_le_bytes(weights[j..j + 2].try_into().unwrap()) as f32 / 1024.
}

// The first 50,000 entries store Q10 priors by word rank. The byte
// following that table for each lexical ID describes sentence openings.
fn calibration(en: bool) -> &'static [u8] {
    if en {
        model_bytes!("en_completion.bin")
    } else {
        model_bytes!("ru_completion.bin")
    }
}

fn isolated_prior(en: bool, rank: u32) -> f32 {
    let j = (rank as usize - 1) * 2;
    u16::from_le_bytes(calibration(en)[j..j + 2].try_into().unwrap()) as f32 / 1024.
}

#[derive(Default)]
struct Choice {
    scores: Vec<(u32, f32)>,
    best: &'static str,
    top: f32,
    total: f32,
    probability: f32,
    breadth: f32,
    strongest: f32,
    candidates: f32,
    written_pair: f32,
    triples: f32,
    local_share: f32,
}

impl Choice {
    fn select(before: &str, prefix: &str) -> Self {
        let en = prefix.is_ascii();
        let standalone = before.trim().is_empty();
        let isolated = standalone && prefix.chars().count() < 4;
        let mut choice = Self::default();
        let contextual = !en && !standalone && prefix.chars().count() < 4;
        super::signals::rows(before, prefix, |w, rank, features| {
            let p = probability(features);
            let odds = p / (1.00001 - p);
            let initial = prior(en, rank, standalone);
            if contextual {
                let smoothed = ((p + 0.001) / (1.001 - p) * initial.max(0.15)).ln();
                choice.scores.push((rank, smoothed));
            }
            let score = if isolated {
                let support = (odds * initial).sqrt();
                choice.breadth += support;
                choice.strongest = choice.strongest.max(support);
                choice.candidates = features[38];
                odds * isolated_prior(en, rank)
            } else {
                odds * initial
            };
            choice.total += score;
            if score > choice.top {
                choice.top = score;
                choice.probability = p;
                choice.best = &w[prefix.len()..];
                choice.written_pair = features[11];
                choice.triples = features[13];
                choice.local_share = features[44];
            }
        });
        choice
    }
    fn confidence(&self) -> f32 {
        (self.probability * self.top / (self.total + 1e-8)).sqrt()
    }
}

/// A word can also be the stem of a frequent compound. Only consider a
/// longer variant if the dictionary votes for a space were inconclusive.
pub(in crate::typing) fn compound(prefix: &str, sensitivity: u8) -> Option<&'static str> {
    let choice = Choice::select("", prefix);
    if choice.confidence() + (sensitivity as f32 - 50.) * 0.002 < 0.76 || choice.best.chars().count() < 2 {
        return None;
    }
    let word = format!("{prefix}{}", choice.best);
    let stem = context::usage(prefix).unwrap_or(1200);
    let expanded = context::usage(&word).unwrap_or(1200);
    (expanded <= stem + 80 && common_completion(prefix) == 1.).then_some(choice.best)
}

/// Decide whether to keep a phrase, finish a word, or wait for one more letter.
/// This only changes the visible suggestion. It never changes a key probability.
pub(in crate::typing) fn apply(rank: &super::Ranking, before: &str, prefix: &str, result: &mut String, sensitivity: u8) {
    let len = prefix.chars().count();
    let en = prefix.is_ascii();
    let standalone = rank.recent == 0;
    let bias = (sensitivity as f32 - 50.) * 0.002;
    // Keep established greetings and explicit collocations once the stem is clear.
    if standalone && !result.is_empty() && (len >= 4 || len == 3 && (en || result.chars().count() > 3)) && common_completion(&format!("{prefix}{result}")) >= 12. {
        return;
    }
    if len < 4 && rank.recent == 1 {
        return;
    }
    let choice = Choice::select(if standalone { "" } else { before }, prefix);
    let new = choice.best;
    let confidence = choice.confidence() + bias;
    if len >= 4 {
        if standalone {
            // Don't replace an almost complete, common greeting with a different word.
            if len < 6 && result.is_empty() && context::Context::new("", en).candidates(prefix).any(|(w, _, _)| w.text.chars().count() == len + 1 && common_completion(w.text) >= 3.) {
                return;
            }
        } else if !result.is_empty() {
            // The written model may favour an unrelated proper name or a
            // different inflection over a well-attested conversation pair.
            let text = format!("{prefix}{result}");
            let (pairs, triples) = context::Context::new(before, en).associations(&text);
            if triples > 0. || rank.style < -1.5 || (pairs >= 5. && confidence < 0.6) || completion::unique_tail(before, prefix, false) == Some(result) {
                return;
            }
        }

        // Do not propose a single trailing letter at the start of a short word.
        if !new.is_empty() {
            if confidence >= (if standalone { 0.15 } else { 0.23 }) && (!standalone || len >= 6 || new.chars().count() > 1) {
                new.clone_into(result);
            } else if result != new {
                result.clear();
            }
        }
        return;
    }
    if standalone {
        // In English penalize crowded prefixes. Russian inflections can split
        // the evidence among several forms, so correct for that dilution.
        let (support, threshold) = if en {
            (choice.probability / (1. + choice.candidates).powf(0.4), if len == 2 { 0.0125 } else { 0.0212 })
        } else {
            let spread = (choice.breadth / choice.strongest.max(1e-8)).sqrt();
            (choice.probability * spread, if len == 2 { 0.285 } else { 0.335 })
        };
        if support >= threshold * (1. - 3. * bias) {
            new.clone_into(result)
        } else {
            result.clear()
        }
        return;
    }

    let register = register(before, rank);
    short_choice(rank, before, prefix, result, &choice, register, bias);
    if !en {
        network::refine(before, prefix, result, &choice.scores, register, rank.recent, bias);
    }
}

fn short_choice(rank: &super::Ranking, before: &str, prefix: &str, result: &mut String, choice: &Choice, (style, opening): (f32, f32), bias: f32) {
    let en = prefix.is_ascii();
    let len = prefix.chars().count();
    let new = choice.best;
    let confidence = choice.confidence() + bias;
    conversational(rank, before, prefix, result, choice, style, bias);

    // Treat the dialogue and written models as independent votes. Give an
    // explicit combination priority over either statistical model.
    if !result.is_empty() && completion::unique_tail(before, prefix, false) == Some(result) {
        return;
    }
    let mut dialogue = opening >= 0.15 || (style < -1. && opening > -0.5 && result.is_empty());
    if !result.is_empty() && result != new {
        let ctx = context::Context::new(before, en);
        let (pairs, triples) = ctx.associations(&format!("{prefix}{result}"));
        let local = ((1. + pairs) * (1. + triples) / (1. + ctx.prev_count)).ln();
        let established = opening + 0.3 * (local + 4.) >= 0.65 || rank.recent <= 2 || opening >= 1.5 || triples >= 12. || pairs >= 150. || (new.starts_with(result.as_str()) && style < -2.);
        dialogue = established && (opening >= -0.4 || (triples >= 2. && pairs >= 0.1 * ctx.prev_count));
        if dialogue {
            // Resolve a short shared stem when a longer context is available.
            // Avoid shortening a complete inflection to a competing stem.
            // Russian adjectives and verbs can share a longer stem
            // across inflections. Wait for an additional context word.
            let sufficient_context = if en { 3 } else { 4 };
            let extend = rank.recent >= sufficient_context && new.starts_with(result.as_str()) && result.chars().count() <= 2 && confidence >= 0.18;
            let weak_pair = pairs < 10. && confidence >= 0.55;
            let competing_phrase = triples > 0. && triples < 50. && confidence > 0.6;
            let prefer_written = rank.recent >= 3 && choice.written_pair > 0. && (weak_pair || competing_phrase) && !result.starts_with(new);
            if extend || prefer_written {
                new.clone_into(result);
            } else if rank.recent >= 3 && pairs == 0. && confidence < 0.18 && result.chars().count() == 1 {
                result.clear();
            }
            return;
        }
    }
    let short_context = (rank.recent <= 2 && opening > -0.4) || (opening >= 0.4 && style < -0.7) || new.is_empty();
    if (short_context && dialogue) || (result.is_empty() && opening >= 0.15 && style < -1.) {
        return;
    }

    // A high share of the pair counts can come from just one occurrence.
    // Require more evidence then, and reward recurring three-word sequences.
    let (short_cutoff, contextual_cutoff) = match (en, len) {
        (true, 2) => (0.28, 0.325),
        (true, _) => (0.41, 0.42),
        (false, 2) => (0.37, 0.37),
        _ => (0.68, 0.60),
    };
    let show = if short_context {
        confidence >= short_cutoff
    } else {
        let adjustment = ((1. + choice.triples) / (1. + 8. * choice.local_share)).powf(0.1);
        confidence * adjustment >= contextual_cutoff
    };
    if show {
        new.clone_into(result);
    } else {
        result.clear();
    }
}

fn conversational(rank: &super::Ranking, before: &str, prefix: &str, result: &mut String, choice: &Choice, style: f32, bias: f32) {
    let len = prefix.chars().count();
    let en = prefix.is_ascii();
    let new = choice.best;
    let confidence = choice.confidence() + bias;
    if result.is_empty() {
        if let Some(phrase) = completion::conversation(before, prefix) {
            phrase.clone_into(result);
            return;
        }
    }
    let casual = style < -0.7;
    let old = result.as_str();
    let mut keep = false;
    if !old.is_empty() {
        let ctx = context::Context::new(before, en);
        let word = format!("{prefix}{old}");
        let (pairs, triples) = ctx.associations(&word);
        let stats = context::words(en);
        let id = stats.binary_search_by_key(&word.as_str(), |x| x.text);
        let printed = id.map_or(0., |i| rank.index.pair(rank.first, rank.last, i));
        // A recurring three-word phrase is stronger evidence than a single
        // lexical neighbour, even if it was not seen in the written corpus.
        if triples >= 5. && pairs >= 0.015 * printed {
            return;
        }
        let anchored = triples > 0. && (triples >= 0.05 * pairs || (pairs > printed && triples >= 2.)) && (pairs >= 0.1 * ctx.prev_count || pairs > printed);
        // A familiar phrase and a well-supported shared stem can be useful in a
        // message even if the written model prefers a different inflection.
        keep = (style < 1.3 && completion::unique_tail(before, prefix, false).is_some())
            || (casual && (new != old || confidence > 0.30))
            || (anchored && style < -0.2)
            || (rank.recent <= 2 && pairs >= 2. && style < 1.3)
            || (style < -0.6 && (id.is_err() || new.starts_with(old)) && old.chars().count() <= 2);
    }
    if keep {
        if confidence >= 0.65 && new.starts_with(old) {
            new.clone_into(result)
        }
        return;
    }
    let threshold = if old.is_empty() && casual {
        0.65
    } else {
        match (en, len) {
            (true, 2) => 0.30,
            (true, _) => 0.41,
            (false, 2) => 0.385,
            _ => 0.68,
        }
    };
    if confidence >= threshold {
        new.clone_into(result)
    } else {
        result.clear()
    }
}

fn register(before: &str, rank: &super::Ranking) -> (f32, f32) {
    // Frequent conversational words provide a soft prior, never a completion.
    const ADDRESS: &str = "я мне мной меня мой моя мою моё мое мои моего своих свой свою нам нас мы тебе тебя тобой ты вы вам вас вами твой твои твоя ваш наши наш
        давай давайте пожалуйста спасибо привет он она у него неё ему ее её ей уже нужно надо завтра сегодня сейчас вчера просто ещё еще не хочу могу да нет будет
        i i'm me us my our we you your their he she it his her him hi please thanks let's will would can could should want need today tomorrow yesterday just";
    // In a message, pronouns and direct requests give extra weight to spoken
    // usage. Names, headings and acronyms are stronger clues for written text.
    let mut direct = false;
    let mut capitals = false;
    let sentence = before.rsplit(['.', '!', '?', '…', '\n', '\r']).next().unwrap_or_default();
    let first = sentence.split_whitespace().next().unwrap_or_default();
    for word in sentence.split_whitespace().rev().take(6) {
        capitals |= word != "I" && word.starts_with(char::is_uppercase);
        if !direct {
            let normalized = word.to_lowercase();
            direct = ADDRESS.split_whitespace().any(|part| part == normalized);
        }
    }
    let style = 0.45 * rank.style + 0.55 * rank.mean + if capitals { 1.5 } else { 0. } - if direct { 0.5 } else { 0. };
    let w = first.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase();
    let en = w.is_ascii();
    let initial = context::words(en).binary_search_by_key(&w.as_str(), |word| word.text).map_or(-0.5, |i| (calibration(en)[100000 + i] as f32 - 192.) / 32.);
    (style, initial - 0.55 * style - if capitals { 1.8 } else { 0. })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_node(bytes: &[u8]) -> usize {
        let feature = u16::from_le_bytes(bytes[..2].try_into().unwrap());
        let step = u16::from_le_bytes(bytes[2..4].try_into().unwrap()) as usize;
        assert!(f32::from_le_bytes(bytes[4..8].try_into().unwrap()).is_finite());
        if feature == u16::MAX {
            assert_eq!(step, 0);
            return 8;
        }
        assert!(feature < 55);
        let right = 8 + check_node(&bytes[8..]);
        assert_eq!(right, step * 8);
        right + check_node(&bytes[right..])
    }

    #[test]
    fn embedded_trees_have_valid_branches_and_features() {
        let mut bytes = model_bytes!("rank.bin");
        let mut count = 0;
        while !bytes.is_empty() {
            let size = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
            let (tree, rest) = bytes[4..].split_at(size);
            assert_eq!(check_node(tree), size);
            bytes = rest;
            count += 1;
        }
        assert_eq!(count, 125);
    }

    #[test]
    fn calibration_matches_the_vocabulary_and_rank_order() {
        for en in [false, true] {
            let words = context::words(en);
            assert_eq!(calibration(en).len(), 2 * 50000 + words.len());
            for w in words {
                if (1..=50000).contains(&w.rank) {
                    assert!(isolated_prior(en, w.rank) > 0.);
                }
            }
        }
    }

    #[test]
    fn lookup_tables_cover_every_common_word() {
        for (vectors, classes, weights) in [(model_bytes!("ru.vec"), model_bytes!("ru.pos"), model_bytes!("ru.weights")), (model_bytes!("en.vec"), model_bytes!("en.pos"), model_bytes!("en.weights"))]
        {
            assert_eq!(vectors.len(), 50000 * 56);
            assert_eq!(classes.len(), 100000 + 2 * 224 * 224);
            assert!(classes[..50000].iter().all(|&id| id < 224));
            assert_eq!(weights.len(), 50000 * 4);
            assert!(weights.as_chunks::<2>().0.iter().all(|pair| *pair != [0, 0]));
        }
    }
}
