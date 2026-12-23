//! Keyboard-hook input provenance for WinRust.
//!
//! The bar synthesizes keys itself (the released-Win mask, capability probe, virtual-desktop taps, app actions).
//! Every one of those actions is tagged in `dwExtraInfo`, so our own output is recognized explicitly and never updates
//! Win state or triggers a shortcut. Synthetic input from other processes is untrusted: `dwExtraInfo` is caller-chosen
//! and can be forged, so only uninjected input from the OS keyboard path may drive Win shortcuts. Windows' own
//! hardware-specific injected exceptions (Surface Win+PrtSc, precision-touchpad F22) stay in their existing narrow arms.

use super::*;

/// `dwExtraInfo` marker for the keys synthesized by this bar's own masking and action paths.
pub(crate) const SYNTH_TAG: usize = 0x5752_5543;

/// The bar's own synthetic output: tagged probes/masks/releases/actions, plus Unicode text packets (no virtual key).
/// These events are passed through untouched; they are never evidence that the user pressed Win or another hotkey.
pub(super) fn is_own_synthetic(vk: u32, extra: usize) -> bool {
    extra == PROBE_TAG || extra == SYNTH_TAG || vk == 0 || vk == VK_PACKET as u32
}

/// Whether an event may drive Win/Start interception and the configurable shortcut table.
/// Only uninjected, non-synthetic keyboard input qualifies. In particular an injected event with no tag or a foreign
/// tag stays on Windows' side of the hook: another process must not be able to invoke topbar shortcuts this way.
pub(super) fn is_user_input(flags: u32, vk: u32, extra: usize) -> bool {
    flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED) == 0 && !is_own_synthetic(vk, extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_RWIN};

    #[test]
    fn our_tagged_output_and_unicode_packets_are_never_user_input() {
        for (vk, extra) in [(0xE8, SYNTH_TAG), (0xE8, PROBE_TAG), (VK_LWIN as u32, SYNTH_TAG), (b'A' as u32, SYNTH_TAG), (0, 0), (VK_PACKET as u32, 0)] {
            assert!(is_own_synthetic(vk, extra), "vk={vk:#x} extra={extra:#x}");
            assert!(!is_user_input(0, vk, extra));
            assert!(!is_user_input(LLKHF_INJECTED, vk, extra));
        }
    }

    #[test]
    fn injected_input_from_other_processes_is_rejected_even_without_a_tag() {
        // ordinary SendInput, including the flags observed from a remote/macro/automation keyboard
        for flags in [LLKHF_INJECTED, LLKHF_INJECTED | LLKHF_EXTENDED, LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED] {
            for vk in [VK_LWIN as u32, VK_RWIN as u32, b'I' as u32, b'E' as u32] {
                assert!(!is_user_input(flags, vk, 0), "untagged vk={vk:#x} flags={flags:#x}");
                assert!(!is_user_input(flags, vk, 0x1234_5678), "foreign tag vk={vk:#x} flags={flags:#x}");
            }
        }
        assert!(!is_user_input(LLKHF_LOWER_IL_INJECTED, VK_LWIN as u32, 0));
    }

    #[test]
    fn physical_keyboard_events_remain_trusted() {
        for (flags, vk) in [(0, VK_LWIN as u32), (LLKHF_EXTENDED, VK_RWIN as u32), (0, b'I' as u32), (LLKHF_ALTDOWN, b'E' as u32)] {
            assert!(is_user_input(flags, vk, 0));
        }
    }
}
