//! Generate the optional, data-only Typing download and its trusted index.
//! No lengths, paths or instructions are read from a downloaded archive.
use sha2::{Digest, Sha256};
use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    // Standalone rustc training tools still read the unpacked inputs directly.
    println!("cargo::rustc-check-cfg=cfg(opal_packed)");
    println!("cargo::rustc-cfg=opal_packed");
    println!("cargo::rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let mut raw = Vec::new();
    let mut index = String::new();
    for file in [
        "collocations.txt",
        "community.txt",
        "conversation.txt",
        "english_typos.txt",
        "forms.txt",
        "orthography.txt",
        "protected.txt",
        "en_context.txt",
        "ru_context.txt",
        "en_context.bin",
        "ru_context.bin",
        "en_completion.bin",
        "ru_completion.bin",
        "en_written.bin",
        "ru_written.bin",
        "ru_network.bin",
        "ru_titles.bin",
        "usage.bin",
        "rank.bin",
        "en.vec",
        "ru.vec",
        "en.pos",
        "ru.pos",
        "en.weights",
        "ru.weights",
    ] {
        let path = format!("src/typing/{file}");
        println!("cargo::rerun-if-changed={path}");
        let start = raw.len();
        raw.extend(fs::read(path)?);
        let end = raw.len();
        index.push_str(&format!("{file:?} => {start}..{end},\n"));
    }
    let bytes = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 1);
    fs::write(out.join("Opal-Typing.pack"), &bytes)?;
    fs::write(
        out.join("typing_index.rs"),
        format!(
            "pub const SIZE: usize = {};\nconst RAW: usize = {};\npub const SHA256: &str = \"{:x}\";\n\
         fn range(file: &str) -> std::ops::Range<usize> {{ match file {{ {index} _ => unreachable!(\"unknown typing resource\") }} }}",
            bytes.len(),
            raw.len(),
            Sha256::digest(&bytes)
        ),
    )
}
