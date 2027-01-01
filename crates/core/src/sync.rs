//! What a display has to fetch, keep and delete to get from what it has to what it should show.
use std::collections::BTreeSet;
use std::time::Duration;

use crate::model::Programme;

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// Small files first: a new programme with one long video still shows progress early.
    pub fetch: Vec<(String, u64)>,
    pub bytes: u64,
}

/// The files of `next` that are not in the cache yet.
pub fn plan(next: &Programme, cached: &BTreeSet<String>) -> Plan {
    let mut fetch: Vec<(String, u64)> = next.files.iter().filter(|(sha, _)| !cached.contains(*sha)).map(|(sha, f)| (sha.clone(), f.size)).collect();
    fetch.sort_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0)));
    Plan { bytes: fetch.iter().map(|f| f.1).sum(), fetch }
}

/// Cached files that no programme in use needs any more.
pub fn garbage(cached: &BTreeSet<String>, in_use: &[&Programme]) -> Vec<String> {
    cached.iter().filter(|sha| !in_use.iter().any(|p| p.files.contains_key(*sha))).cloned().collect()
}

/// How long to wait before attempt number `n` (from 0). The ceiling doubles up to `cap`, and the wait is a random
/// part of it: when the network comes back, hundreds of displays must not all call in the same second.
pub fn backoff(n: u32, base: Duration, cap: Duration, random: f64) -> Duration {
    let ceiling = base.saturating_mul(1 << n.min(16)).min(cap);
    ceiling.mul_f64(0.1 + 0.9 * random.clamp(0.0, 1.0))
}

/// Difference between the server's clock and ours, from the quickest of the last exchanges.
/// A quick answer leaves the least room for error.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    samples: Vec<(i64, i64)>, // round trip, offset
}

impl Clock {
    /// `sent` and `received` are times of our clock, `server` is the server's time in the answer.
    pub fn add(&mut self, sent: i64, server: i64, received: i64) {
        if received < sent {
            return; // our clock was set back in between
        }
        self.samples.push((received - sent, server - (sent + received) / 2));
        if self.samples.len() > 8 {
            self.samples.remove(0);
        }
    }

    pub fn offset(&self) -> i64 {
        self.samples.iter().min_by_key(|s| s.0).map_or(0, |s| s.1)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::model::File;

    fn programme(files: &[(&str, u64)]) -> Programme {
        Programme { files: files.iter().map(|&(n, size)| (n.into(), File { size, mime: "image/webp".into() })).collect(), ..Default::default() }
    }
    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|s| (*s).into()).collect()
    }

    #[test]
    fn fetches_only_what_is_missing_small_files_first() {
        let p = plan(&programme(&[("a", 9), ("b", 500), ("c", 3), ("d", 7)]), &set(&["d", "old"]));
        assert_eq!(p, Plan { fetch: vec![("c".into(), 3), ("a".into(), 9), ("b".into(), 500)], bytes: 512 });
        assert_eq!(plan(&programme(&[("d", 7)]), &set(&["d"])), Plan::default());
    }

    #[test]
    fn keeps_the_files_of_the_running_programme_while_the_next_one_arrives() {
        let (running, next) = (programme(&[("a", 1), ("b", 1)]), programme(&[("b", 1), ("c", 1)]));
        assert_eq!(garbage(&set(&["a", "b", "c", "x"]), &[&running, &next]), vec!["x".to_string()]);
        assert_eq!(garbage(&set(&["a", "b", "c", "x"]), &[&next]), vec!["a".to_string(), "x".into()]);
    }

    #[test]
    fn the_clock_trusts_the_quickest_answer() {
        let mut c = Clock::default();
        assert_eq!(c.offset(), 0);
        c.add(1000, 6400, 1800); // slow on the way back
        c.add(2000, 7010, 2020);
        c.add(3000, 8900, 3900);
        c.add(9000, 1, 8000); // impossible
        assert_eq!(c.offset(), 5000);
    }

    proptest! {
        #[test]
        fn waits_grow_but_stay_inside_their_limits(n in 0u32..100, r in 0.0f64..1.0) {
            let (base, cap) = (Duration::from_millis(500), Duration::from_secs(30));
            let w = backoff(n, base, cap, r);
            prop_assert!(w >= base / 10 && w <= cap);
            prop_assert!(w <= backoff(n + 1, base, cap, r));
        }
    }

    #[test]
    fn three_hundred_displays_spread_their_return() {
        let waits: Vec<u64> = (0..300).map(|i| backoff(6, Duration::from_millis(500), Duration::from_secs(30), f64::from(i) / 300.0).as_secs()).collect();
        let most = (0..30).map(|s| waits.iter().filter(|&&w| w == s).count()).max().unwrap();
        assert!(most <= 12, "{most} displays in one second");
    }
}
