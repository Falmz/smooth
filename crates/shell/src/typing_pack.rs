//! Optional data only. Loading a profile never starts a download.
use crate::jobs::{Link, Msg};
use smooth_core::{packed, release::REPO};
use smooth_platform::web;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Unchecked,
    Missing,
    Checking,
    Downloading(u8),
    Failed,
    Invalid,
    StorageError,
    Ready,
}

fn path() -> PathBuf {
    crate::app::file(packed::NAME)
}

pub fn load() -> Status {
    match packed::load(&path()) {
        Ok(()) => Status::Ready,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Status::Missing,
        Err(_) => Status::Invalid,
    }
}

fn download(link: &Link) -> Status {
    let url = format!("https://github.com/{REPO}/releases/download/v{}/{}", env!("CARGO_PKG_VERSION"), packed::NAME);
    let mut progress = 0;
    let Ok(bytes) = web::fetch(&url, packed::SIZE, |n| {
        let percent = (100 * n / packed::SIZE) as u8;
        if percent >= progress + 2 {
            progress = percent;
            link.send(Msg::TypingPack(Status::Downloading(percent)));
        }
    }) else {
        return Status::Failed;
    };
    link.send(Msg::TypingPack(Status::Checking));
    match packed::install(&path(), &bytes) {
        Ok(()) => Status::Ready,
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Status::Invalid,
        Err(_) => Status::StorageError,
    }
}

impl crate::app::App {
    pub fn typing_package(&mut self, fetch: bool) {
        use Status::*;
        self.st.typing_pack = match (self.st.typing_pack, fetch) {
            (Unchecked, false) => Checking,
            (Missing | Failed | Invalid | StorageError, true) => Downloading(0),
            _ => return,
        };
        self.dirty |= crate::views::topic::VIEW;
        let link = self.link.clone();
        if std::thread::Builder::new()
            .name("Typing package".into())
            .spawn(move || {
                link.send(Msg::TypingPack(if fetch { download(&link) } else { load() }));
            })
            .is_err()
        {
            self.st.typing_pack = Failed;
        }
    }
}

#[cfg(test)]
pub fn fixture() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| packed::load(std::path::Path::new(packed::BUILD_PACK)).unwrap());
}
