//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
#[cfg(opal_packed)]
pub mod packed;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod typing;
pub mod typing_check;
pub mod usage;
pub mod video;

pub use smooth_shapes::{color, geom, rect, Rect};

/// Product name shown in the UI and by the executable.
pub const APP: &str = "Opal";
/// Stable identity for the existing profile, startup entry and pre-Opal update probes.
pub const LEGACY_ID: &str = "Smooth";
