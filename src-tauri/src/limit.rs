use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const FIRST: u64 = 60 * 60;
const LATER: u64 = 2 * FIRST;
const BY_ITSELF: u32 = 3;
const SAME_LIMIT: u64 = FIRST;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Wait {
    pub until: u64,
    pub times: u32,
    pub resume: bool,
    pub picks: Vec<String>,
    pub user: String,
    pub method: String,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Wait {
    pub fn after(last: Option<&Wait>, picks: &[String], user: &str, method: &str, now: u64) -> Wait {
        let times = last.filter(|w| now < w.until + SAME_LIMIT).map_or(0, |w| w.times) + 1;
        let length = if times == 1 { FIRST } else { LATER };
        Wait { until: now + length, times, resume: times <= BY_ITSELF, picks: picks.to_vec(), user: user.into(), method: method.into() }
    }
    pub fn left(&self, now: u64) -> u64 {
        self.until.saturating_sub(now).min(LATER)
    }
    pub fn over(&self, now: u64) -> bool {
        self.left(now) == 0
    }
    pub fn clock_moved_back(&self, now: u64) -> bool {
        self.until > now + LATER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_get_longer_and_stop_resuming() {
        let picks = vec!["wz".to_string()];
        let mut last: Option<Wait> = None;
        let mut seen = vec![];
        for _ in 0..4 {
            let w = Wait::after(last.as_ref(), &picks, "me", "phone", 1000);
            seen.push((w.left(1000), w.resume));
            last = Some(w);
        }
        assert_eq!(seen, [(3600, true), (7200, true), (7200, true), (7200, false)]);
        let w = Wait::after(None, &picks, "me", "phone", 1000);
        assert_eq!((w.left(4599), w.left(4600), w.left(9000)), (1, 0, 0));
        assert!(!w.clock_moved_back(1000) && !Wait { until: 8200, ..w.clone() }.clock_moved_back(1000));
        assert_eq!(Wait::after(Some(&w), &picks, "me", "phone", w.until + SAME_LIMIT).times, 1);
        let far = Wait { until: 99999, ..w };
        assert!(far.clock_moved_back(1000));
        assert_eq!(far.left(1000), 7200);
    }
}
