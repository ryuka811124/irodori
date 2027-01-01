//! Which layout belongs on the screen at a given moment. Every display works this out for itself,
//! so changes of the schedule happen on time even when the network is down.
use chrono::{DateTime, Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::model::{Programme, Slot};

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Now {
    pub layout: Option<String>,
    pub slot: Option<String>,
    /// Playlists start at their first item at this moment (Unix milliseconds).
    pub since: i64,
}

/// The stretch of `slot` that began on `day`, in Unix milliseconds: start inclusive, end exclusive.
pub fn stretch(slot: &Slot, day: NaiveDate, utc_offset: i32) -> Option<(i64, i64)> {
    let allowed = day >= slot.from && slot.until.is_none_or(|u| day <= u) && slot.days & (1 << day.weekday().num_days_from_monday()) != 0;
    if !allowed {
        return None;
    }
    let midnight = day.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis() - i64::from(utc_offset) * MINUTE;
    let (start, end) = (i64::from(slot.start) * MINUTE, i64::from(slot.end) * MINUTE);
    Some((midnight + start, midnight + if end <= start { end + DAY } else { end }))
}

pub fn local_day(at: i64, utc_offset: i32) -> NaiveDate {
    DateTime::from_timestamp_millis(at + i64::from(utc_offset) * MINUTE).expect("a time within the calendar").date_naive()
}

/// The layout for this moment. The higher priority wins, then the one that began later, then the smaller id:
/// every display comes to the same answer.
pub fn now(p: &Programme, at: i64) -> Now {
    let today = local_day(at, p.utc_offset);
    let yesterday = today.checked_sub_days(Days::new(1)).expect("a time within the calendar");
    let mut best: Option<(&Slot, i64)> = None;
    for slot in p.schedule.iter().filter(|s| p.layouts.contains_key(&s.layout)) {
        for day in [yesterday, today] {
            let Some((start, end)) = stretch(slot, day, p.utc_offset) else { continue };
            if at < start || at >= end {
                continue;
            }
            let better = best.is_none_or(|(b, since)| (slot.priority, start, &b.id) > (b.priority, since, &slot.id));
            if better {
                best = Some((slot, start));
            }
        }
    }
    match best {
        Some((slot, since)) => Now { layout: Some(slot.layout.clone()), slot: Some(slot.id.clone()), since },
        None => {
            let midnight = today.and_hms_opt(0, 0, 0).expect("midnight exists").and_utc().timestamp_millis() - i64::from(p.utc_offset) * MINUTE;
            Now { layout: p.fallback.clone().filter(|l| p.layouts.contains_key(l)), slot: None, since: midnight }
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::model::Layout;

    fn at(s: &str) -> i64 {
        DateTime::parse_from_rfc3339(s).unwrap().timestamp_millis()
    }
    fn slot(id: &str, days: u8, start: u16, end: u16, priority: u8) -> Slot {
        Slot { id: id.into(), layout: id.into(), from: "2027-01-01".parse().unwrap(), until: None, days, start, end, priority }
    }
    fn programme(schedule: Vec<Slot>) -> Programme {
        let layouts = schedule.iter().map(|s| s.layout.clone()).chain(["base".into()]).map(|l| (l, Layout::default())).collect();
        Programme { utc_offset: 540, fallback: Some("base".into()), layouts, schedule, ..Default::default() }
    }
    fn shown(p: &Programme, t: &str) -> String {
        now(p, at(t)).layout.unwrap()
    }

    #[test]
    fn start_is_included_and_end_is_not() {
        let p = programme(vec![slot("lunch", 127, 11 * 60, 14 * 60, 1)]);
        assert_eq!(shown(&p, "2027-01-04T10:59:59+09:00"), "base");
        assert_eq!(shown(&p, "2027-01-04T11:00:00+09:00"), "lunch");
        assert_eq!(shown(&p, "2027-01-04T13:59:59+09:00"), "lunch");
        assert_eq!(shown(&p, "2027-01-04T14:00:00+09:00"), "base");
    }

    #[test]
    fn a_night_slot_goes_on_after_midnight_and_over_the_week_end() {
        let p = programme(vec![slot("night", 0b100_0000, 22 * 60, 6 * 60, 1)]); // Sundays
        assert_eq!(shown(&p, "2027-01-03T23:30:00+09:00"), "night");
        assert_eq!(shown(&p, "2027-01-04T05:59:00+09:00"), "night"); // Monday morning
        assert_eq!(shown(&p, "2027-01-04T22:30:00+09:00"), "base");
        assert_eq!(shown(&p, "2027-01-03T03:00:00+09:00"), "base"); // Saturday night has none
    }

    #[test]
    fn dates_are_local_dates() {
        let mut s = slot("day", 127, 0, 0, 1);
        (s.from, s.until) = ("2027-01-10".parse().unwrap(), Some("2027-01-10".parse().unwrap()));
        let p = programme(vec![s]);
        assert_eq!(shown(&p, "2027-01-09T23:59:59+09:00"), "base");
        assert_eq!(shown(&p, "2027-01-10T00:00:00+09:00"), "day"); // still the 9th in UTC
        assert_eq!(shown(&p, "2027-01-11T00:00:00+09:00"), "base");
    }

    #[test]
    fn priority_then_later_start_then_id() {
        let p = programme(vec![slot("b", 127, 540, 1080, 1), slot("sale", 127, 600, 720, 5), slot("a", 127, 540, 1080, 1), slot("late", 127, 780, 840, 1)]);
        assert_eq!(shown(&p, "2027-01-04T09:30:00+09:00"), "a");
        assert_eq!(shown(&p, "2027-01-04T10:30:00+09:00"), "sale");
        assert_eq!(shown(&p, "2027-01-04T13:30:00+09:00"), "late");
    }

    #[test]
    fn a_slot_without_its_layout_is_ignored() {
        let mut p = programme(vec![slot("gone", 127, 0, 0, 9)]);
        p.layouts.remove("gone");
        assert_eq!(shown(&p, "2027-01-04T09:30:00+09:00"), "base");
    }

    proptest! {
        /// Shuffling the slots must not change what is shown, and the answer must really cover the moment.
        #[test]
        fn order_does_not_matter(specs in prop::collection::vec((1u8..128, 0u16..1440, 0u16..1440, 0u8..4), 0..8), minute in 0i64..20_160, turn in 0usize..8) {
            let slots: Vec<Slot> = specs.iter().enumerate().map(|(i, &(d, s, e, p))| slot(&format!("s{i}"), d, s, e, p)).collect();
            let t = at("2027-01-04T00:00:00+09:00") + minute * MINUTE;
            let a = now(&programme(slots.clone()), t);
            let mut turned = slots.clone();
            turned.rotate_left(if slots.is_empty() { 0 } else { turn % slots.len() });
            prop_assert_eq!(&a, &now(&programme(turned), t));
            if let Some(id) = &a.slot {
                let s = slots.iter().find(|s| &s.id == id).unwrap();
                let covers = |s: &Slot| [local_day(t, 540), local_day(t, 540).pred_opt().unwrap()].iter().filter_map(|&d| stretch(s, d, 540)).any(|(b, e)| b <= t && t < e);
                prop_assert!(covers(s));
                prop_assert!(slots.iter().filter(|o| covers(o)).all(|o| o.priority <= s.priority));
            }
        }
    }
}
