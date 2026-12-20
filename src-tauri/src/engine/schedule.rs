use chrono::{Datelike, Local, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

/// A daily local-time window, with an exclusive stop. Overnight windows
/// belong to the same schedule on both sides of midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    pub start: u16,
    pub stop: u16,
    pub wake: bool,
}

impl Schedule {
    pub fn validate(self) -> Result<(), String> {
        if self.start >= 1440 || self.stop >= 1440 || self.start == self.stop {
            return Err("Choose different start and stop times within a day.".into());
        }
        Ok(())
    }

    fn contains(self, minute: u16) -> bool {
        if self.start < self.stop {
            (self.start..self.stop).contains(&minute)
        } else {
            minute >= self.start || minute < self.stop
        }
    }

    pub fn open_now(self) -> bool {
        let time = Local::now();
        self.contains((time.hour() * 60 + time.minute()) as u16)
    }

    #[cfg(windows)]
    pub fn next_wake(self) -> Option<i64> {
        if !self.wake {
            return None;
        }
        let now = Local::now();
        // Spring-forward may skip a time. Wake at the first valid minute
        // inside the window instead of sleeping through a whole day.
        for days in 0..=2 {
            let date = now.date_naive() + chrono::Days::new(days);
            for minute in self.start..1440 {
                if !self.contains(minute) {
                    break;
                }
                let time = Local.with_ymd_and_hms(
                    date.year(),
                    date.month(),
                    date.day(),
                    (minute / 60).into(),
                    (minute % 60).into(),
                    0,
                );
                if let Some(time) = time.earliest() {
                    if time > now {
                        return Some(time.timestamp());
                    }
                    break;
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daily_windows_have_exact_boundaries() {
        let day = Schedule {
            start: 60,
            stop: 120,
            wake: false,
        };
        let night = Schedule {
            start: 120,
            stop: 60,
            wake: false,
        };
        for i in 0..1440 {
            assert_eq!(day.contains(i), (60..120).contains(&i));
            assert_ne!(day.contains(i), night.contains(i));
        }
        assert!(Schedule { stop: 60, ..day }.validate().is_err());
        assert!(Schedule { start: 1440, ..day }.validate().is_err());
    }
}
