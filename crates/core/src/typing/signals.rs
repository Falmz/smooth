use super::context;
use super::Index;
#[cfg(opal_packed)]
use crate::packed::bytes as model_bytes;
#[cfg(not(opal_packed))]
use std::include_bytes as model_bytes;
use std::sync::OnceLock;

// Per-language metadata. Only common words enter the second pass.
// A one-letter extension of another common word competes with the first-pass
// inflection model, so it is not treated as a new lexical stem here.
struct Entry {
    stem_rank: f32,
    stem_use: f32,
    freq: f32,
    n: f32,
    length: usize,
    stem_speech: f32,
}

fn entries(en: bool) -> &'static [Entry] {
    static RU: OnceLock<Vec<Entry>> = OnceLock::new();
    static EN: OnceLock<Vec<Entry>> = OnceLock::new();
    let table = Index::get(en);
    (if en { &EN } else { &RU }).get_or_init(|| {
        let words = context::words(en);
        words
            .iter()
            .enumerate()
            .map(|(id, w)| {
                let length = w.text.chars().count();
                let mut e = Entry { stem_rank: 1e6, stem_use: 0., freq: table.usage[id], n: table.read(2 * id) as f32, length, stem_speech: 0. };
                if w.rank > 0 && w.rank <= 50000 && length >= 5 {
                    let last = w.text.char_indices().next_back().unwrap().0;
                    let stem = &w.text[..last];
                    if let Ok(i) = words.binary_search_by_key(&stem, |w| w.text) {
                        e.stem_rank = if words[i].rank == 0 { 1e6 } else { words[i].rank as f32 };
                        e.stem_use = table.usage[i];
                        e.stem_speech = words[i].count as f32;
                    }
                }
                e
            })
            .collect()
    })
}

fn vecs(rank: u32, en: bool) -> &'static [u8; 56] {
    if rank == 0 || rank > 50000 {
        return &[0; 56];
    }
    let data = if en { model_bytes!("en.vec") } else { model_bytes!("ru.vec") };
    &data.as_chunks::<56>().0[rank as usize - 1]
}
fn dot(a: &[u8; 56], i: usize, b: &[u8; 56], j: usize) -> f32 {
    let mut v = 0;
    for k in 0..28 {
        v += (a[i + k] as i8 as i32) * (b[j + k] as i8 as i32);
    }
    v as f32
}

struct Left {
    rank: u32,
    factor: &'static [u8; 56],
    ctx: context::Context,
    first: usize,
    last: usize,
    freq: f32,
}

impl Left {
    fn new(text: &str, en: bool, idx: &Index) -> Self {
        let ctx = context::Context::new(text, en);
        let w = context::words(en);
        let base = (w.len() + 1) * 2;
        let id = w.binary_search_by_key(&text, |w| w.text);
        let (first, last, freq) = if let Ok(i) = id { (base + idx.read(2 * i + 1) as usize, base + idx.read(2 * i + 3) as usize, idx.read(2 * i) as f32) } else { (0, 0, 0.) };
        Self { ctx, first, last, freq, rank: id.map_or(0, |i| w[i].rank), factor: vecs(id.map_or(0, |i| w[i].rank), en) }
    }
}

#[derive(Default, Clone, Copy)]
struct Stats {
    vals: [f32; 8],
    top: [f32; 8],
    next: [f32; 8],
}
impl Stats {
    fn add(&mut self, s: [f32; 8]) {
        for (i, v) in s.into_iter().enumerate() {
            self.vals[i] += v;
            self.next[i] = self.next[i].max(v.min(self.top[i]));
            self.top[i] = self.top[i].max(v);
        }
    }
}
struct Item {
    id: usize,
    raw: [f32; 8],
    features: [f32; 38],
    estimate: f32,
}

pub(super) fn rows(before: &str, prefix: &str, mut apply: impl FnMut(&'static str, u32, &[f32; 55])) {
    let en = prefix.is_ascii();
    let len = prefix.chars().count();
    let table = Index::get(en);
    let meta = entries(en);
    let w = context::words(en);
    let ctx = context::Context::new(before, en);
    let sentence = before.rsplit(['.', '!', '?', '…', '\n', '\r']).next().unwrap_or_default();
    let prev: Vec<_> = sentence.split_whitespace().rev().take(4).map(|s| Left::new(&s.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase(), en, table)).collect();
    let recent = prev.first();
    let pf = recent.map_or(0., |p| p.freq);
    let st = w.partition_point(|x| x.text < prefix);
    // Track the mass and the two largest values over the entire prefix.
    // Pruning expensive tree evaluations must not inflate confidence.
    let mut total = Stats::default();
    let mut items = Vec::new();
    for (off, word) in w[st..].iter().take_while(|x| x.text.starts_with(prefix)).enumerate() {
        let i = st + off;
        let e = &meta[i];
        if word.rank == 0 || word.rank > 50000 || e.length < 5 || e.length <= len || e.stem_rank <= 50000. {
            continue;
        }
        let f = e.freq;
        let n = e.n;
        let spoken = word.count as f32;
        let r = word.rank as f32;
        let z = recent.map_or(0., |p| table.pair(p.first, p.last, i));
        let (b, t) = ctx.stats(i + 1);
        let mut skip: f32 = 0.;
        let mut related = 0.;
        for p in prev.iter().skip(1) {
            let rel = table.pair(p.first, p.last, i) / (1. + p.freq * 0.001).sqrt() + p.ctx.stats(i + 1).0 / (1. + p.ctx.prev_count * 0.001).sqrt();
            related += rel;
            skip = skip.max(rel);
        }
        let common = 1. / (300. + r);
        let prior = (f + 0.0001).sqrt() * (0.00001 + common).sqrt() * (1. + n).powf(0.18);
        let written = z / ((1. + pf / 30000.) * (1. + pf * n / 250000000.)).sqrt();
        let speech = b / ((1. + ctx.prev_count / 15000.) * (1. + ctx.prev_count * spoken / 7000000.)).sqrt();
        let local = written + speech + 6. * t;
        // Latent left and right context vectors, stored as two sets of 28 signed bytes.
        let word_vectors = vecs(word.rank, en);
        let mut syntax = 0.;
        let mut earlier = 0f32;
        let mut similar = 0f32;
        for (j, p) in prev.iter().enumerate() {
            if j == 0 {
                syntax = dot(p.factor, 0, word_vectors, 28);
            } else {
                earlier = earlier.max(dot(p.factor, 0, word_vectors, 28));
            }
            similar = similar.max(dot(p.factor, 0, word_vectors, 0) + dot(p.factor, 28, word_vectors, 28));
        }
        // Each table holds 50k class IDs, 50k densities and two 224x224 transition tables.
        let classes = if en { model_bytes!("en.pos") } else { model_bytes!("ru.pos") };
        let j = word.rank as usize - 1;
        let target = classes[j] as usize;
        let density = classes[j + 50000] as f32;
        let mut forward = 0.;
        let mut reverse = 0.;
        let mut distant = 0.;
        if let Some(p) = recent.filter(|p| p.rank > 0 && p.rank <= 50000) {
            let source = classes[p.rank as usize - 1] as usize;
            forward = classes[100000 + source * 224 + target] as f32;
            reverse = classes[100000 + 224 * 224 + target * 224 + source] as f32;
        }
        if let Some(p) = prev.get(1).filter(|p| p.rank > 0 && p.rank <= 50000) {
            let source = classes[p.rank as usize - 1] as usize;
            distant = classes[100000 + source * 224 + target] as f32;
        }
        let compat = ((forward + reverse - 355.) / 45.).clamp(-2., 2.).exp();
        let estimate = (local + skip * 0.2 + 1. + prior * 100.) * prior.sqrt() * (1. + syntax.max(0.) / 3000.) * compat;
        let typical = syntax.max(0.) * prior;
        let raw = [f, n, spoken, common, prior, local, related, estimate];
        total.add(raw);
        items.push(Item {
            id: i,
            raw,
            features: [
                en as u8 as f32,
                len as f32,
                prev.len() as f32,
                pf,
                ctx.prev_count,
                e.length as f32,
                (e.length - len) as f32,
                r,
                e.stem_rank,
                e.stem_use,
                e.stem_speech,
                z,
                b,
                t,
                skip,
                f,
                n,
                spoken,
                prior,
                local,
                related,
                estimate,
                n / (1. + spoken),
                f / (1e-8 + e.stem_use),
                syntax,
                earlier,
                similar,
                typical,
                syntax * local,
                syntax / (1. + n * 0.01),
                density,
                forward,
                reverse,
                distant,
                compat,
                compat * prior,
                compat * syntax,
                compat * local,
            ],
            estimate,
        });
    }
    let count = items.len();
    if count > 12 {
        items.select_nth_unstable_by(12, |x, y| y.estimate.total_cmp(&x.estimate).then(x.id.cmp(&y.id)));
        items.truncate(12);
    }
    for each in items {
        // Same feature order at training and inference. See tools/typing_rows.rs.
        let mut f = [0.; 55];
        f[..38].copy_from_slice(&each.features);
        f[38] = count as f32;
        for (k, val) in each.raw.iter().enumerate() {
            let other = if *val == total.top[k] { total.next[k] } else { total.top[k] };
            f[39 + k] = val / (1e-10 + total.vals[k]);
            f[47 + k] = val / (1e-10 + other);
        }
        apply(w[each.id].text, w[each.id].rank, &f);
    }
}
