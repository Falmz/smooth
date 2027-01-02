//! The offline indices borrow slices for the life of the process. Publish
//! them together only after verification and a successful atomic install.
use sha2::{Digest, Sha256};
use std::{io, path::Path, sync::OnceLock};

include!(concat!(env!("OUT_DIR"), "/typing_index.rs"));

pub const NAME: &str = "Opal-Typing.pack";
/// Only used by tests and the local command-line example.
pub const BUILD_PACK: &str = concat!(env!("OUT_DIR"), "/Opal-Typing.pack");
static MODEL: OnceLock<Vec<u8>> = OnceLock::new();

fn decode(bytes: &[u8]) -> io::Result<Vec<u8>> {
    if bytes.len() != SIZE || format!("{:x}", Sha256::digest(bytes)) != SHA256 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, RAW).ok().filter(|v| v.len() == RAW).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

pub fn install(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let model = decode(bytes)?;
    crate::store::write_atomic(path, bytes)?;
    let _ = MODEL.set(model);
    Ok(())
}

pub fn load(path: &Path) -> io::Result<()> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() != SIZE as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::with_capacity(SIZE);
    file.take(SIZE as u64 + 1).read_to_end(&mut bytes)?;
    let _ = MODEL.set(decode(&bytes)?);
    Ok(())
}

pub fn ready() -> bool {
    #[cfg(test)]
    MODEL.get_or_init(|| decode(&std::fs::read(BUILD_PACK).unwrap()).unwrap());
    MODEL.get().is_some()
}

pub(crate) fn asset(file: &str) -> &'static [u8] {
    #[cfg(test)]
    ready();
    &MODEL.get().expect("Typing data must be loaded first")[range(file)]
}

macro_rules! bytes {
    ($file:literal) => {
        $crate::packed::asset($file)
    };
}
macro_rules! text {
    ($file:literal) => {
        std::str::from_utf8($crate::packed::bytes!($file)).expect("verified UTF-8")
    };
}
pub(crate) use {bytes, text};

#[test]
fn rejects_truncated_and_modified_packages_before_replacing_a_file() {
    let mut data = std::fs::read(BUILD_PACK).unwrap();
    assert!(decode(&data[..data.len() - 1]).is_err());
    data[SIZE / 2] ^= 1;
    assert!(decode(&data).is_err());
    assert!(ready());
}
