//! Conservative load/idle policy for Tesla M40 GPC core-clock transitions.
//!
//! This module only chooses when to request the existing VBIOS-checked GM200
//! core-clock transition and exact restore path. Hardware access and recovery
//! remain in the kernel adapter. Invalid activity samples never authorize a
//! downshift.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum M40CoreclkAction {
    None,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct M40CoreclkGovernor {
    enabled: bool,
    high: bool,
    idle_delay_ms: u32,
    idle_elapsed_ms: u32,
    faulted: bool,
}

impl M40CoreclkGovernor {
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

    /// None resets idle qualification. It can never cause a downshift.
    pub fn observe(&mut self, busy: Option<bool>, elapsed_ms: u32) -> M40CoreclkAction {
        if !self.is_enabled() || elapsed_ms == 0 {
            return M40CoreclkAction::None;
        }
        match busy {
            None => {
                self.idle_elapsed_ms = 0;
                M40CoreclkAction::None
            }
            Some(true) => {
                self.idle_elapsed_ms = 0;
                if self.high {
                    M40CoreclkAction::None
                } else {
                    M40CoreclkAction::Up
                }
            }
            Some(false) => {
                if !self.high {
                    self.idle_elapsed_ms = 0;
                    return M40CoreclkAction::None;
                }
                self.idle_elapsed_ms = self
                    .idle_elapsed_ms
                    .saturating_add(elapsed_ms)
                    .min(self.idle_delay_ms);
                if self.idle_elapsed_ms >= self.idle_delay_ms {
                    M40CoreclkAction::Down
                } else {
                    M40CoreclkAction::None
                }
            }
        }
    }

    /// Commit a transition only after the hardware path has verified it.
    pub fn transition_succeeded(&mut self, action: M40CoreclkAction) {
        match action {
            M40CoreclkAction::Up => self.high = true,
            M40CoreclkAction::Down => self.high = false,
            M40CoreclkAction::None => return,
        }
        self.idle_elapsed_ms = 0;
    }

    /// Disable future automatic changes after an error. Preserve the conservative
    /// high state when an UP or DOWN transition may have left the PLL changed.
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
    fn busy_requests_immediate_core_boost_from_idle_clock() {
        let mut g = M40CoreclkGovernor::new(true, false, 2_000);
        assert_eq!(g.observe(Some(true), 200), M40CoreclkAction::Up);
        g.transition_succeeded(M40CoreclkAction::Up);
        assert!(g.is_high());
        assert_eq!(g.observe(Some(true), 200), M40CoreclkAction::None);
    }

    #[test]
    fn downshift_requires_full_continuous_idle_delay() {
        let mut g = M40CoreclkGovernor::new(true, true, 2_000);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::None);
        }
        assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::Down);
        g.transition_succeeded(M40CoreclkAction::Down);
        assert!(!g.is_high());
        assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::None);
    }

    #[test]
    fn activity_resets_idle_hysteresis() {
        let mut g = M40CoreclkGovernor::new(true, true, 2_000);
        for _ in 0..9 {
            let _ = g.observe(Some(false), 200);
        }
        assert_eq!(g.observe(Some(true), 200), M40CoreclkAction::None);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::None);
        }
        assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::Down);
    }

    #[test]
    fn invalid_activity_never_authorizes_downshift() {
        let mut g = M40CoreclkGovernor::new(true, true, 2_000);
        for _ in 0..9 {
            let _ = g.observe(Some(false), 200);
        }
        assert_eq!(g.observe(None, 200), M40CoreclkAction::None);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::None);
        }
        assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::Down);
    }

    #[test]
    fn failed_transition_disables_governor_and_retains_uncertain_high_state() {
        let mut g = M40CoreclkGovernor::new(true, false, 2_000);
        assert_eq!(g.observe(Some(true), 200), M40CoreclkAction::Up);
        g.transition_failed(true);
        assert!(g.is_faulted());
        assert!(g.is_high());
        assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::None);
    }

    #[test]
    fn invalid_idle_delay_uses_two_second_default() {
        let mut g = M40CoreclkGovernor::new(true, true, 1);
        for _ in 0..9 {
            assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::None);
        }
        assert_eq!(g.observe(Some(false), 200), M40CoreclkAction::Down);
    }
}
