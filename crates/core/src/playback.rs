//! The position inside a playlist follows from the clock alone. Displays that never talk to each other
//! show the same picture at the same time, also after a restart or a long outage.
use crate::model::Playlist;

/// Index of the item on screen, and how long it has been there (milliseconds).
pub fn position(list: &Playlist, since: i64, at: i64) -> Option<(usize, u64)> {
    let total: u64 = list.items.iter().map(|i| i.ms).sum();
    if total == 0 {
        return None;
    }
    let mut rest = (at - since).rem_euclid(total as i64) as u64;
    for (i, item) in list.items.iter().enumerate() {
        if rest < item.ms {
            return Some((i, rest));
        }
        rest -= item.ms;
    }
    unreachable!("the rest is smaller than the sum of all items")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Item;

    fn list(ms: &[u64]) -> Playlist {
        Playlist { name: String::new(), items: ms.iter().map(|&ms| Item { file: String::new(), poster: None, video: false, ms, fit: "cover".into() }).collect() }
    }

    #[test]
    fn walks_through_the_items_and_starts_again() {
        let l = list(&[5000, 0, 3000]);
        let at = |t| position(&l, 1000, t).unwrap();
        assert_eq!((at(1000), at(5999), at(6000), at(8999), at(9000)), ((0, 0), (0, 4999), (2, 0), (2, 2999), (0, 0)));
        assert_eq!(at(1000 + 8000 * 365_000 + 6500), (2, 1500));
        assert_eq!(at(0), (2, 2000)); // a clock that is a little behind
    }

    #[test]
    fn nothing_to_play() {
        assert_eq!(position(&list(&[]), 0, 5), None);
        assert_eq!(position(&list(&[0, 0]), 0, 5), None);
    }
}
