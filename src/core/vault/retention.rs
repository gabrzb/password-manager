use std::collections::HashSet;

use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};

const DAYS: usize = 7;
const WEEKS: usize = 4;
const MONTHS: usize = 12;

/// Keeps everything from the last 48 hours, then the newest of each recent day, week and month.
pub fn expired(backups: &[Timestamp], now: Timestamp, zone: &TimeZone) -> Vec<Timestamp> {
    let mut newest_first = backups.to_vec();
    newest_first.sort_by(|a, b| b.cmp(a));
    let (mut days, mut weeks, mut months) = (HashSet::new(), HashSet::new(), HashSet::new());
    newest_first.retain(|&at| {
        let date = at.to_zoned_datetime(zone.clone()).date();
        let week = date.iso_week_date();
        let daily = days.len() < DAYS && days.insert(date);
        let weekly = weeks.len() < WEEKS && weeks.insert((week.year(), week.week()));
        let monthly = months.len() < MONTHS && months.insert((date.year(), date.month()));
        !(daily || weekly || monthly || at > now - 48.hours())
    });
    newest_first
}

/// True when no backup was made since the clock last struck `hour`.
pub fn is_due(last: Option<Timestamp>, now: &ZonedDateTime, hour: i8) -> Result<bool, jiff::Error> {
    let today = now.date().at(hour.clamp(0, 23), 0, 0, 0).to_zoned_datetime(now.time_zone().clone())?;
    let slot = if *now < today { today.checked_sub(1.day())? } else { today };
    Ok(last.is_none_or(|at| at < slot.timestamp()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> TimeZone {
        TimeZone::fixed(jiff::tz::offset(-3))
    }

    fn at(text: &str) -> ZonedDateTime {
        text.parse::<jiff::civil::DateTime>().unwrap().to_zoned_datetime(zone()).unwrap()
    }

    #[test]
    fn a_year_of_daily_backups_thins_out() {
        let now = at("2026-12-22T10:00");
        let all: Vec<_> = (0..365).map(|d| now.checked_sub(d.days()).unwrap().timestamp()).collect();
        let gone = expired(&all, now.timestamp(), &zone());
        let kept: Vec<String> = all.iter().filter(|t| !gone.contains(t))
            .map(|t| t.to_zoned_datetime(zone()).date().to_string()).collect();
        assert_eq!(kept, [
            "2026-12-22", "2026-12-21", "2026-12-20", "2026-12-19", "2026-12-18", "2026-12-17", "2026-12-16",
            "2026-12-13", "2026-12-06", "2026-11-30", "2026-10-31", "2026-09-30", "2026-08-31",
            "2026-07-31", "2026-06-30", "2026-05-31", "2026-04-30", "2026-03-31", "2026-02-28", "2026-01-31",
        ]);
    }

    #[test]
    fn recent_and_long_idle_backups_stay() {
        let now = at("2026-12-22T10:00");
        let burst: Vec<_> = (0..20).map(|h| now.checked_sub(h.hours()).unwrap().timestamp()).collect();
        assert!(expired(&burst, now.timestamp(), &zone()).is_empty());
        let old = [at("2020-01-01T10:00").timestamp()];
        assert!(expired(&old, now.timestamp(), &zone()).is_empty());
    }

    #[test]
    fn due_once_per_day_from_the_chosen_hour() {
        let due_at = |hour, last: &str, now: &str| is_due(Some(at(last).timestamp()), &at(now), hour).unwrap();
        assert!(due_at(22, "2026-12-22T09:00", "2026-12-22T22:00"));
        assert!(!due_at(22, "2026-12-21T22:00", "2026-12-22T21:59"));
        assert!(due_at(0, "2026-12-21T23:59", "2026-12-22T00:00"));
        assert!(due_at(99, "2026-12-22T09:00", "2026-12-22T23:00"), "a broken setting must not crash");

        let due = |last: &str, now: &str| due_at(9, last, now);
        assert!(is_due(None, &at("2026-12-22T03:00"), 9).unwrap());
        assert!(!due("2026-12-22T08:00", "2026-12-22T08:59"));
        assert!(due("2026-12-22T08:00", "2026-12-22T09:00"));
        assert!(!due("2026-12-22T09:00", "2026-12-22T23:00"));
        assert!(!due("2026-12-21T09:30", "2026-12-22T08:00"));
        assert!(due("2026-12-20T18:00", "2026-12-22T08:00"));
    }
}
