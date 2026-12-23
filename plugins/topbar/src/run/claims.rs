//! Per-physical-key ownership records for the low-level keyboard hook.
//!
//! A key is entered here only when the bar actually swallows its real key-down. Its matching real key-up consumes exactly
//! that entry and is swallowed too; every other release passes through. This replaces single-slot "last handled key"
//! and stale swallow lists: holds, auto-repeat and rollover cannot overwrite each other, and once modifiers and claimed
//! keys are all physically up the ledger is empty and the hook's chord memory can be cleared completely.

const KEYS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Claims {
    down: [bool; KEYS],
    count: usize,
}

impl Claims {
    pub(super) const fn new() -> Self { Self { down: [false; KEYS], count: 0 } }

    /// Records a swallowed key-down. True only for the first physical press; auto-repeat keeps the existing record.
    pub(super) fn claim(&mut self, vk: u32) -> bool {
        let Some(slot) = self.down.get_mut(vk as usize).filter(|_| vk < KEYS as u32) else { return false };
        if *slot { return false; }
        *slot = true;
        self.count += 1;
        true
    }

    /// True when this release belongs to a swallowed key-down. The record is removed immediately.
    pub(super) fn release(&mut self, vk: u32) -> bool {
        let Some(slot) = self.down.get_mut(vk as usize).filter(|_| vk < KEYS as u32) else { return false };
        if !*slot { return false; }
        *slot = false;
        self.count = self.count.saturating_sub(1);
        true
    }

    pub(super) fn is_empty(&self) -> bool { self.count == 0 }
    pub(super) fn occupied(&self) -> Vec<u8> { self.down.iter().enumerate().filter_map(|(i, &on)| on.then_some(i as u8)).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_do_not_create_new_claims_and_only_the_matching_up_releases() {
        let mut c = Claims::new();
        assert!(c.claim(b'T' as u32));
        assert!(!c.claim(b'T' as u32), "key repeat belongs to the same press");
        assert!(c.claim(b'I' as u32), "a second held shortcut gets its own record");
        assert!(!c.release(b'T' as u32 + 1), "another key's up never releases T");
        assert_eq!(c.count, 2);
        assert!(c.release(b'T' as u32));
        assert!(!c.release(b'T' as u32), "one up cannot release twice");
        assert!(c.claim(b'T' as u32), "a fresh press after release is a fresh claim");
        assert!(c.release(b'T' as u32));
        assert!(c.release(b'I' as u32));
        assert!(c.is_empty());
    }

    #[test]
    fn unmatched_keys_never_modify_the_ledger_and_invalid_vks_are_safe() {
        let mut c = Claims::new();
        assert!(!c.release(b'T' as u32));
        assert!(c.is_empty());
        assert!(!c.claim(256));
        assert!(!c.release(256));
        assert!(c.is_empty());
        assert!(c.claim(255));
        assert!(c.release(255));
    }
}
