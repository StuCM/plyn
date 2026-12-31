//! **Reflex: 4K is never converted.** The user's servers belong to someone else and stop a stream
//! that converts 4K, after it has started. So a 4K file is resolved as if Force Direct Play were on,
//! which is already the mode that asks the server for the original or refuses; nothing else in the
//! planner knows this rule. It follows the file that will play, so a 1080p version of the same film
//! still converts.
//!
//! Off until the product turns it on ([`never_convert_four_k`], the app's boot), and captured into the
//! resolve's environment like every other setting, since the worker reads no global.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use plx_data::metadata::PlayingItem;
use plx_plex::plex::session::DirectPlayMode;

use super::plan::ResolveEnv;

/// 4K by either edge: a widescreen film is 3840 wide and well under 2160 high, and an open-matte or
/// 4:3 one is tall and narrow. The same bounds the original Reflex refuses on.
pub fn is_four_k(width: i64, height: i64) -> bool {
    width >= 2500 || height >= 1400
}

static NEVER_CONVERT: AtomicBool = AtomicBool::new(false);

/// Turn the rule on or off for every later resolve.
pub fn never_convert_four_k(on: bool) {
    NEVER_CONVERT.store(on, Relaxed);
}

pub fn never_converts_four_k() -> bool {
    NEVER_CONVERT.load(Relaxed)
}

/// The environment a 4K file resolves under, `None` when `playing` is not one.
pub(super) fn never_convert(env: &ResolveEnv, playing: Option<&PlayingItem>) -> Option<ResolveEnv> {
    let item = playing.filter(|_| env.never_convert_four_k)?;
    (is_four_k(item.width, item.height) && env.direct_play_mode != DirectPlayMode::Forced)
        .then(|| ResolveEnv { direct_play_mode: DirectPlayMode::Forced, ..env.clone() })
}
