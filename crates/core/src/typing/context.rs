//! Offline word counts and conditional frequencies. Only a sorted ID range for
//! the immediate left context is consulted. No history survives a request.
#[cfg(opal_packed)]
use crate::packed::bytes as model_bytes;
#[cfg(opal_packed)]
use crate::packed::text as dictionary;
#[cfg(not(opal_packed))]
use std::include_bytes as model_bytes;
#[cfg(not(opal_packed))]
use std::include_str as dictionary;
use std::sync::OnceLock;

#[derive(Copy, Clone)]
pub(super) struct Word {
    pub text: &'static str,
    pub rank: u32,
    pub count: u32,
}

struct Model {
    words: Vec<Word>,
    data: Vec<[u8; 10]>,
}

fn key(row: &[u8; 10]) -> u64 {
    u64::from_le_bytes(row[..8].try_into().unwrap())
}

impl Model {
    fn load(words: &'static str, bytes: &'static [u8]) -> Self {
        let words = words
            .lines()
            .map(|line| {
                let mut parts = line.split(' ');
                let text = parts.next().unwrap();
                let rank = parts.next().unwrap().parse().unwrap();
                let count = parts.next().unwrap().parse().unwrap();
                Word { text, rank, count }
            })
            .collect();
        // The build script stores sorted IDs as differences. The low bit
        // distinguishes singletons from repeated sequences.
        let mut data = Vec::with_capacity(bytes.len() / 3);
        let mut bytes = bytes.iter().copied();
        let mut id = 0u64;
        while let Some(mut part) = bytes.next() {
            let mut delta = (part & 127) as u64;
            let mut shift = 7;
            while part >= 128 {
                part = bytes.next().unwrap();
                delta |= ((part & 127) as u64) << shift;
                shift += 7;
            }
            id += delta >> 1;
            let count = if delta & 1 == 0 {
                1
            } else {
                match bytes.next().unwrap() {
                    128 => u16::from_le_bytes([bytes.next().unwrap(), bytes.next().unwrap()]),
                    n => n as u16,
                }
            };
            let mut row = [0u8; 10];
            row[..8].copy_from_slice(&id.to_le_bytes());
            row[8..].copy_from_slice(&count.to_le_bytes());
            data.push(row);
        }
        Self { words, data }
    }
    fn id(&self, w: &str) -> usize {
        self.words.binary_search_by_key(&w, |x| x.text).map_or(0, |i| i + 1)
    }
    fn range(&'static self, id: usize) -> &'static [[u8; 10]] {
        if id == 0 {
            return &[];
        }
        let first = self.data.partition_point(|r| key(r) >> 20 < id as u64);
        let rows = &self.data[first..];
        &rows[..rows.partition_point(|r| key(r) >> 20 == id as u64)]
    }
}

fn model(en: bool) -> &'static Model {
    static RU: OnceLock<Model> = OnceLock::new();
    static EN: OnceLock<Model> = OnceLock::new();
    if en {
        EN.get_or_init(|| Model::load(dictionary!("en_context.txt"), model_bytes!("en_context.bin")))
    } else {
        RU.get_or_init(|| Model::load(dictionary!("ru_context.txt"), model_bytes!("ru_context.bin")))
    }
}

pub(super) fn words(en: bool) -> &'static [Word] {
    &model(en).words
}

pub(super) fn lookup(w: &str) -> Option<Word> {
    let m = model(w.is_ascii());
    m.id(w).checked_sub(1).map(|i| m.words[i])
}

pub(super) struct Context {
    model: &'static Model,
    pair: &'static [[u8; 10]],
    triple: &'static [[u8; 10]],
    pub prev_count: f32,
}

fn count(rows: &[[u8; 10]], id: usize) -> f32 {
    let Ok(i) = rows.binary_search_by_key(&id, |row| key(row) as usize & 0xfffff) else { return 0.0 };
    u16::from_le_bytes([rows[i][8], rows[i][9]]) as f32
}

impl Context {
    pub fn new(before: &str, en: bool) -> Self {
        let model = model(en);
        let mut last = before.rsplit(['\r', '\n', '.', '!', '?', '…']).next().unwrap_or_default().split_whitespace().rev();
        let mut pop = || last.next().map_or(0, |w| model.id(&w.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase()));
        let b = pop();
        let a = pop();
        let pair = model.range(b);
        let triple = if a != 0 && b != 0 { model.range((a << 20) | b) } else { &[] };
        let prev_count = if b == 0 { 0.0 } else { model.words[b - 1].count as f32 };
        Self { model, pair, triple, prev_count }
    }
    pub fn stats(&self, id: usize) -> (f32, f32) {
        (count(self.pair, id), count(self.triple, id))
    }
    pub fn associations(&self, w: &str) -> (f32, f32) {
        self.stats(self.model.id(w))
    }
    pub fn candidates(&self, prefix: &str) -> impl Iterator<Item = (Word, f32, f32)> + '_ {
        let start = self.model.words.partition_point(|w| w.text < prefix);
        let rows = &self.model.words[start..];
        let n = rows.partition_point(|w| w.text.starts_with(prefix));
        rows[..n].iter().enumerate().map(move |(i, &w)| {
            let (b, t) = self.stats(start + i + 1);
            (w, b, t)
        })
    }
}

// Wordfreq frequency bin (lower means more common). Unknown spelling is
// weak evidence only; it does not by itself make a token a typo.
pub(super) fn usage(word: &str) -> Option<u16> {
    let data = model_bytes!("usage.bin").as_chunks::<8>().0;
    let hash = word.bytes().fold(14695981039346656037u64, |h, c| (h ^ c as u64).wrapping_mul(1099511628211)) & 0xffffffffffff;
    let id = data.binary_search_by_key(&hash, |r| u64::from_le_bytes(*r) >> 16).ok()?;
    Some(u64::from_le_bytes(data[id]) as u16)
}
