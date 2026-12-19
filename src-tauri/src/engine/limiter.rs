use super::{Settings, SpeedMode};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{Semaphore, watch};

// A single bucket for the whole engine. A new rate replaces the bucket and
// wakes outstanding acquisitions (including very low byte-per-second limits).
pub(super) struct Limiter {
    rate: AtomicU64,
    bucket: watch::Sender<Arc<Bucket>>,
}

struct Bucket {
    rate: u64,
    tokens: Semaphore,
}

impl Bucket {
    fn new(rate: u64) -> Arc<Self> {
        Arc::new(Self {
            rate,
            tokens: Semaphore::new(0),
        })
    }
}

impl Limiter {
    pub fn new() -> Arc<Self> {
        let (bucket, _) = watch::channel(Bucket::new(0));
        Arc::new(Self {
            rate: AtomicU64::new(0),
            bucket,
        })
    }

    pub fn set(&self, rate: u64) {
        if self.rate.load(Ordering::Relaxed) == rate {
            return;
        }
        let bucket = Bucket::new(rate);
        self.bucket.send_replace(bucket.clone());
        self.rate.store(rate, Ordering::Release);
        if rate == 0 {
            return;
        }

        let weak = Arc::downgrade(&bucket);
        tokio::spawn(async move {
            let mut last = Instant::now();
            let mut fraction = 0.0;
            let mut tick = tokio::time::interval(Duration::from_millis(20));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            while let Some(bucket) = weak.upgrade() {
                tick.tick().await;
                let now = Instant::now();
                let credit = rate as f64 * now.duration_since(last).as_secs_f64() + fraction;
                last = now;
                fraction = credit.fract();
                // At most 100 ms of idle credit. Bound counts even on a bogus
                // UI setting, as Tokio reserves several high bits internally.
                let capacity = (rate / 10).clamp(1, Semaphore::MAX_PERMITS as u64) as usize;
                let add = (credit as usize)
                    .min(capacity.saturating_sub(bucket.tokens.available_permits()));
                if add != 0 {
                    bucket.tokens.add_permits(add);
                }
            }
        });
    }

    pub fn enabled(&self) -> bool {
        self.rate.load(Ordering::Relaxed) != 0
    }

    // Never reserve more than 50 ms at once, to share fairly between sockets.
    pub async fn grant(&self, wanted: usize) -> usize {
        if !self.enabled() {
            return wanted;
        }
        let mut rx = self.bucket.subscribe();
        loop {
            let bucket = rx.borrow_and_update().clone();
            if bucket.rate == 0 {
                return wanted;
            }
            let size = wanted.min((bucket.rate / 20).clamp(1, 64 * 1024) as usize);
            tokio::select! {
                permit = bucket.tokens.acquire_many(size as u32) => {
                    if let Ok(permit) = permit {
                        permit.forget();
                        return size;
                    }
                }
                _ = rx.changed() => {}
            }
        }
    }
}

// Measure the unshaped aggregate rate. If a new installation starts directly
// in Low/Medium, sample a short warm-up instead of assuming a connection speed.
#[derive(Default)]
pub(super) struct Capacity {
    peak: u64,
    samples: u32,
}

impl Capacity {
    pub fn sample(&mut self, rate: u64, limited: bool) {
        if !limited && rate != 0 {
            self.peak = self.peak.max(rate);
            self.samples = self.samples.saturating_add(1);
        }
    }

    pub fn limit(&self, settings: &Settings) -> u64 {
        let explicit = settings
            .speed_limit_bps
            .filter(|_| settings.speed_limit_enabled);
        let factor = match settings.speed_mode {
            SpeedMode::High => return explicit.unwrap_or_default(),
            SpeedMode::Medium => 0.60,
            SpeedMode::Low => 0.25,
        };
        let base = if self.samples >= 15 {
            Some(self.peak)
        } else {
            explicit
        };
        base.map(|n| {
            ((n as f64 * factor) as u64)
                .max(1)
                .min(explicit.unwrap_or(u64::MAX))
        })
        .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_modes_also_respect_the_hard_cap() {
        let mut c = Capacity::default();
        for _ in 0..20 {
            c.sample(1_000, false);
        }
        c.sample(4_000, true);
        let mut s = Settings {
            speed_mode: SpeedMode::Medium,
            ..Default::default()
        };
        assert_eq!(c.limit(&s), 600);
        s.speed_mode = SpeedMode::Low;
        assert_eq!(c.limit(&s), 250);
        s.speed_limit_enabled = true;
        s.speed_limit_bps = Some(100);
        assert_eq!(c.limit(&s), 100);
    }
}
