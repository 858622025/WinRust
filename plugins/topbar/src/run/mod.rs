//! topbar: run (keyboard hook, virtual desktops, Run dialog, and Win-key suppression).
use super::*;

use i18n::shortcuts::{self as sc, Action};
use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize};

mod claims;
mod desktops;
mod hook;
mod hook_match;
mod hook_shortcuts;
mod synth;
#[cfg(test)]
mod run_tests;

pub(super) static WIN_ALONE: AtomicBool = AtomicBool::new(false);
pub(super) static REMOTE_FG: AtomicBool = AtomicBool::new(false);

const PROBE_TAG: usize = 0x5752_5442;
static CLAIMS: std::sync::Mutex<claims::Claims> = std::sync::Mutex::new(claims::Claims::new());
static WIN_DOWN: AtomicU8 = AtomicU8::new(0); // LWin 1, RWin 2, from every event the hook sees
// Modifier state from the hook's own real down/up sequence (left bit 1, right bit 2). Shortcut matching must not use
// GetAsyncKeyState here: after the bar masks a release with SendInput, that snapshot can keep reporting the modifier
// as down even though its real key-up was already seen. A stale Win+Alt then made a plain T press look like Win+Alt+T.
static ALT_HELD: AtomicU8 = AtomicU8::new(0);
static CTRL_HELD: AtomicU8 = AtomicU8::new(0);
static SHIFT_HELD: AtomicU8 = AtomicU8::new(0);
static SWALLOWED_WIN: AtomicU8 = AtomicU8::new(0); // LWin 1, RWin 2 swallowed at key-down when SendInput was blocked
static CHORD_NEEDS_E8: AtomicBool = AtomicBool::new(false);
static SENDINPUT_BLOCKED: AtomicBool = AtomicBool::new(false);
static SUPPRESS_STOCK_START_UNTIL: AtomicU64 = AtomicU64::new(0);
static PREV_DESKTOP: AtomicUsize = AtomicUsize::new(usize::MAX);

pub(crate) use desktops::run_box;
pub(crate) use synth::{allow_fg, is_stock_start, launcher_hwnd, suppressing_stock_start, update_remote_fg};
pub(crate) use desktops::{desktops_menu, step_desktops};
pub(crate) use hook::kb_hook;

/// Records ownership of a key whose real down the hook swallowed. The first call for a physical press wins; repeats
/// keep the existing record so their action fires only once.
pub(super) fn claim_key(vk: u32) -> bool { CLAIMS.lock().unwrap_or_else(|e| e.into_inner()).claim(vk) }
fn release_claimed(vk: u32) -> bool { CLAIMS.lock().unwrap_or_else(|e| e.into_inner()).release(vk) }
fn has_claims() -> bool { !CLAIMS.lock().unwrap_or_else(|e| e.into_inner()).is_empty() }

/// Updates exactly one modifier family from a real hook event and leaves the other two untouched. Generic
/// VK_MENU/CONTROL/SHIFT covers both sides; a specific left/right key changes only its own bit so one side can be
/// released while the other remains held.
pub(super) fn modifier_state_after(alt: u8, ctrl: u8, shift: u8, vk: u32, down: bool) -> (u8, u8, u8) {
    let apply = |seen: u8, bit: u8| if down { seen | bit } else { seen & !bit };
    match vk as u16 {
        VK_MENU => (apply(alt, 3), ctrl, shift),
        VK_LMENU => (apply(alt, 1), ctrl, shift),
        VK_RMENU => (apply(alt, 2), ctrl, shift),
        VK_CONTROL => (alt, apply(ctrl, 3), shift),
        VK_LCONTROL => (alt, apply(ctrl, 1), shift),
        VK_RCONTROL => (alt, apply(ctrl, 2), shift),
        VK_SHIFT => (alt, ctrl, apply(shift, 3)),
        VK_LSHIFT => (alt, ctrl, apply(shift, 1)),
        VK_RSHIFT => (alt, ctrl, apply(shift, 2)),
        _ => (alt, ctrl, shift),
    }
}

/// Called after every event. Once no modifier or claimed key is physically down there is no chord left to remember:
/// clear pending Win-tap, masked-release retry and swallowed-modifier bookkeeping. Timed stock-Start suppression is a
/// short OS guard, not key memory, and expires on its own clock. Alt+Tab's SWITCHING is owned by the switcher window.
pub(super) fn clear_memory_when_neutral() {
    let neutral = ALT_HELD.load(Relaxed) | CTRL_HELD.load(Relaxed) | SHIFT_HELD.load(Relaxed) | WIN_DOWN.load(Relaxed) == 0 && !has_claims();
    if neutral {
        WIN_ALONE.store(false, Relaxed);
        CHORD_NEEDS_E8.store(false, Relaxed);
        SWALLOWED_WIN.store(0, Relaxed);
    }
}
