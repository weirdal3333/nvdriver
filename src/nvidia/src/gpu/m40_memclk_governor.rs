//! Conservative load/idle policy for the Tesla M40 PMU memory-clock sequencer.
//!
//! This module only chooses when to request an existing, separately validated
//! 405 <-> 3004 MHz transition. Hardware access and PMU error handling stay in
//! the kernel adapter. Invalid activity samples never authorize a downshift.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum M40MemclkAction {
    None,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct M40MemclkGovernor {
    enabled: bool,
    high: bool,
    idle_delay_ms: u32,
    idle_elapsed_ms: u32,
    faulted: bool,
}

impl M40MemclkGovernor {
    pub const DEFAULT_IDLE_DELAY_MS: u32 = 2_000;
    pub const MIN_IDLE_DELAY_MS: u32 = 500;
    pub const MAX_IDLE_DELAY_MS: u32 = 30_000;

    pub const fn new(enabled: bool, initially_high: bool, idle_delay_ms: u32) -> Self {
        let delay = if idle_delay_ms >= Self::MIN_IDLE_DELAY_MS
            && idle_delay_ms <= Self::MAX_IDLE_DELAY_MS
        {
            idle_delay_ms
        } else {
            Self::DEFAULT_IDLE_DELAY_MS
        };
        Self {
            enabled,
            high: initially_high,
            idle_delay_ms: delay,
            idle_elapsed_ms: 0,
            faulted: false,
        }
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled && !self.faulted
    }

    pub const fn is_high(&self) -> bool {
        self.high
    }

    pub const fn is_faulted(&self) -> bool {
        self.faulted
    }

    /// Consume one activity sample. `None` means the MMIO sample was invalid;
    /// it resets idle qualification and must never cause a downshift.
    pub fn observe(&mut self, busy: Option<bool>, elapsed_ms: u32) -> M40MemclkAction {
        if !self.is_enabled() || elapsed_ms == 0 {
            return M40MemclkAction::None;
        }
        match busy {
            None => {
                self.idle_elapsed_ms = 0;
                M40MemclkAction::None
            }
            Some(true) => {
                self.idle_elapsed_ms = 0;
                if self.high {
                    M40MemclkAction::None
                } else {
                    M40MemclkAction::Up
                }
            }
            Some(false) => {
                if !self.high {
                    self.idle_elapsed_ms = 0;
                    return M40MemclkAction::None;
                }
                self.idle_elapsed_ms = self
                    .idle_elapsed_ms
                    .saturating_add(elapsed_ms)
                    .min(self.idle_delay_ms);
                if self.idle_elapsed_ms >= self.idle_delay_ms {
                    M40MemclkAction::Down
                } else {
                    M40MemclkAction::None
                }
            }
        }
    }

    /// Commit a transition only after the PMU script reached END successfully.
    pub fn transition_succeeded(&mut self, action: M40MemclkAction) {
        match action {
            M40MemclkAction::Up => self.high = true,
            M40MemclkAction::Down => self.high = false,
            M40MemclkAction::None => return,
        }
        self.idle_elapsed_ms = 0;
    }

    /// Stop automatic transitions after any PMU error. When a script was sent
    /// but its final state is not fully verified, conservatively retain `high`
    /// so the normal teardown path attempts the existing down/restore sequence.
    pub fn transition_failed(&mut self, assume_high: bool) {
        self.faulted = true;
        if assume_high {
            self.high = true;
        }
        self.idle_elapsed_ms = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_requests_immediate_up_from_idle_clock() {
        let mut g = M40MemclkGovernor::new(true, false, 2_000);
        assert_eq!(g.observe(Some(true), 200), M40MemclkAction::Up);
        g.transition_succeeded(M40MemclkAction::Up);
        assert!(g.is_high());
        assert_eq!(g.observe(Some(true), 200), M40MemclkAction::None);
    }

    #[test]
    fn downshift_requires_full_continuous_idle_delay() {
        let mut g = M40MemclkGovernor::new(true, true, 2_000);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40MemclkAction::None);
        }
        assert_eq!(g.observe(Some(false), 200), M40MemclkAction::Down);
        g.transition_succeeded(M40MemclkAction::Down);
        assert!(!g.is_high());
        assert_eq!(g.observe(Some(false), 200), M40MemclkAction::None);
    }

    #[test]
    fn activity_resets_idle_hysteresis() {
        let mut g = M40MemclkGovernor::new(true, true, 2_000);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40MemclkAction::None);
        }
        assert_eq!(g.observe(Some(true), 200), M40MemclkAction::None);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40MemclkAction::None);
        }
        assert_eq!(g.observe(Some(false), 200), M40MemclkAction::Down);
    }

    #[test]
    fn invalid_activity_sample_cancels_idle_qualification() {
        let mut g = M40MemclkGovernor::new(true, true, 2_000);
        for _ in 0..9 {
            let _ = g.observe(Some(false), 200);
        }
        assert_eq!(g.observe(None, 200), M40MemclkAction::None);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40MemclkAction::None);
        }
        assert_eq!(g.observe(Some(false), 200), M40MemclkAction::Down);
    }

    #[test]
    fn failed_transition_disables_governor_and_can_retain_high_state() {
        let mut g = M40MemclkGovernor::new(true, false, 2_000);
        assert_eq!(g.observe(Some(true), 200), M40MemclkAction::Up);
        g.transition_failed(true);
        assert!(g.is_faulted());
        assert!(g.is_high());
        assert_eq!(g.observe(Some(false), 200), M40MemclkAction::None);
    }

    #[test]
    fn invalid_idle_delay_uses_two_second_default() {
        let mut g = M40MemclkGovernor::new(true, true, 1);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40MemclkAction::None);
        }
        assert_eq!(g.observe(Some(false), 200), M40MemclkAction::Down);
    }
}
