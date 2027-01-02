//! Integration tests use the same initially empty model as the shipped application.
use smooth_core::{config::Typing, packed, typing::Engine};
use std::fs;

#[test]
fn offline_ocr_then_opt_in_install_and_recovery() {
    struct Temp(std::path::PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let dir = std::env::temp_dir().join(format!("opal-model-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&dir).unwrap();
    let dir = Temp(dir);
    let path = dir.0.join(packed::NAME);
    let mut engine = Engine::default();
    let cfg = Typing::default();
    assert!(engine.known("Hello") && engine.known("привет"));
    assert!(engine.predict("Спас", &cfg).rest.is_empty());
    assert!(engine.correct("ghbdtn", &cfg).is_none());
    assert!(packed::load(&path).is_err());
    let mut data = fs::read(packed::BUILD_PACK).unwrap();
    fs::write(&path, b"old").unwrap();
    data[0] ^= 1;
    assert!(packed::install(&path, &data).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"old");
    data[0] ^= 1;
    assert!(packed::install(&path, &data[..packed::SIZE - 1]).is_err());
    assert!(!packed::ready());
    packed::install(&path, &data).unwrap();
    assert!(packed::ready());
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    assert_eq!(fs::read(&path).unwrap(), data);
    assert_eq!(engine.predict("Спас", &cfg).rest, "ибо");
    assert_eq!(engine.correct("ghbdtn", &cfg).unwrap().replacement.to_lowercase(), "привет");
}
