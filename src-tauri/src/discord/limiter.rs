//! Rate limit of activity updates.
//!
//! Discord allows 5 updates in 20 seconds. On top of that, changes the core
//! makes by itself (rotation, variables) go out at most once in 15 seconds,
//! while the first one after a pause goes out at once.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const WINDOW: Duration = Duration::from_secs(20);
pub const WINDOW_UPDATES: usize = 5;
pub const AUTO_GAP: Duration = Duration::from_secs(15);

/// Who asked for the update.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trigger {
    /// The core itself: rotation, variables.
    Auto,
    /// The user, or a new connection that needs the activity again.
    User,
}

#[derive(Default)]
pub struct Limiter {
    /// Send times of the last updates, oldest first.
    sent: VecDeque<Instant>,
}

impl Limiter {
    /// The earliest moment an update of this kind may go out.
    pub fn next_allowed(&self, trigger: Trigger, now: Instant) -> Instant {
        let mut at = now;
        if self.sent.len() >= WINDOW_UPDATES
            && let Some(oldest) = self.sent.get(self.sent.len() - WINDOW_UPDATES)
        {
            at = at.max(*oldest + WINDOW);
        }
        if trigger == Trigger::Auto
            && let Some(last) = self.sent.back()
        {
            at = at.max(*last + AUTO_GAP);
        }
        at
    }

    pub fn record(&mut self, at: Instant) {
        self.sent.push_back(at);
        while self.sent.len() > WINDOW_UPDATES {
            self.sent.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn first_update_goes_at_once() {
        let now = Instant::now();
        let limiter = Limiter::default();
        assert_eq!(limiter.next_allowed(Trigger::Auto, now), now);
        assert_eq!(limiter.next_allowed(Trigger::User, now), now);
    }

    #[test]
    fn auto_updates_wait_15_seconds() {
        let start = Instant::now();
        let mut limiter = Limiter::default();
        limiter.record(start);
        assert_eq!(
            limiter.next_allowed(Trigger::Auto, start + secs(1)),
            start + secs(15)
        );
        // After a pause the next auto update goes at once.
        assert_eq!(
            limiter.next_allowed(Trigger::Auto, start + secs(40)),
            start + secs(40)
        );
    }

    #[test]
    fn user_updates_follow_5_in_20_seconds() {
        let start = Instant::now();
        let mut limiter = Limiter::default();
        for i in 0..5 {
            let at = start + secs(i);
            assert_eq!(limiter.next_allowed(Trigger::User, at), at);
            limiter.record(at);
        }
        // The sixth waits until the first leaves the 20 second window.
        assert_eq!(
            limiter.next_allowed(Trigger::User, start + secs(5)),
            start + secs(20)
        );
        limiter.record(start + secs(20));
        assert_eq!(
            limiter.next_allowed(Trigger::User, start + secs(20)),
            start + secs(21)
        );
    }

    #[test]
    fn auto_updates_never_break_the_window() {
        let start = Instant::now();
        let mut limiter = Limiter::default();
        let mut now = start;
        let mut sent = Vec::new();
        for _ in 0..20 {
            now = limiter.next_allowed(Trigger::Auto, now);
            limiter.record(now);
            sent.push(now);
        }
        for pair in sent.windows(2) {
            assert!(pair[1] - pair[0] >= AUTO_GAP);
        }
    }
}
