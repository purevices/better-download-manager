use super::{Connection, ConnectionState, Download, Segment, SegmentState};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
};

pub(super) const MIB: u64 = 1024 * 1024;
const ALIGN: u64 = 64 * 1024;
const UNKNOWN: u64 = u64::MAX;

// All internal ranges are half-open. Only the IPC and HTTP boundaries use
// inclusive ends. An unknown-length stream has no end until a clean EOF.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Span {
    pub start: u64,
    pub end: Option<u64>,
    pub written: u64,
}

impl Span {
    pub fn complete(&self) -> bool {
        self.end
            .is_some_and(|end| end.saturating_sub(self.start) == self.written)
    }

    pub fn detail(&self, index: usize, state: SegmentState, speed_bps: u64) -> Segment {
        Segment {
            index: index as u32,
            start: self.start,
            end: self
                .end
                .unwrap_or(self.start + self.written)
                .saturating_sub(1),
            downloaded: self.written,
            state: if self.complete() {
                SegmentState::Done
            } else {
                state
            },
            speed_bps,
        }
    }
}

pub(super) fn valid_layout(spans: &[Span], size: u64) -> bool {
    let mut cursor = 0;
    for span in spans {
        let Some(end) = span.end else {
            return false;
        };
        if span.start != cursor || end <= cursor || end > size || span.written > end - cursor {
            return false;
        }
        cursor = end;
    }
    cursor == size
}

pub(super) fn initial_layout(total: Option<u64>, connections: u32) -> Vec<Span> {
    let Some(total) = total else {
        return vec![Span {
            start: 0,
            end: None,
            written: 0,
        }];
    };
    if total == 0 {
        return Vec::new();
    }
    let count = u64::from(connections).clamp(1, 4).min((total / MIB).max(1));
    let width = (total / count / ALIGN) * ALIGN;
    (0..count)
        .map(|i| Span {
            start: i * width,
            end: Some(if i + 1 == count {
                total
            } else {
                (i + 1) * width
            }),
            written: 0,
        })
        .collect()
}

pub(super) struct Piece {
    pub start: u64,
    pub end: AtomicU64,
    pub next: AtomicU64,
    pub written: AtomicU64,
    pub remaining: AtomicU64,
    // 0 means unassigned.
    pub owner: AtomicU32,
}

// A speculative GET owns no bytes until its headers have been validated.
// The original stream can keep reading its entire range in the meantime.
pub(super) struct Split {
    victim: Arc<Piece>,
    pub start: u64,
    pub end: u64,
}

impl Piece {
    fn new(span: &Span) -> Arc<Self> {
        let next = span.start + span.written;
        let end = span.end.unwrap_or(UNKNOWN);
        Arc::new(Self {
            start: span.start,
            end: AtomicU64::new(end),
            next: AtomicU64::new(next),
            written: AtomicU64::new(span.written),
            remaining: AtomicU64::new(end - next),
            owner: AtomicU32::new(0),
        })
    }

    fn snapshot(&self) -> Span {
        let end = self.end.load(Relaxed);
        Span {
            start: self.start,
            end: (end != UNKNOWN).then_some(end),
            written: self.written.load(Relaxed),
        }
    }

    // The worker claims bytes from the front, the coordinator steals from the
    // back. Both use the same atomic count so a concurrent split can never
    // double-assign a byte. Called ONLY after reserving a writer channel slot.
    pub fn claim(&self, wanted: usize) -> (u64, usize) {
        let old = self
            .remaining
            .update(Relaxed, Relaxed, |n| n.saturating_sub(wanted as u64));
        let n = old.min(wanted as u64);
        (self.next.fetch_add(n, Relaxed), n as usize)
    }

    pub fn finish_stream(&self) {
        self.end.store(self.next.load(Relaxed), Relaxed);
        self.remaining.store(0, Relaxed);
    }

    fn plan_split(self: &Arc<Self>, victim_speed: u64, thief_speed: u64) -> Option<Split> {
        let end = self.end.load(Relaxed);
        let left = self.remaining.load(Relaxed);
        // Opening another request for under a second of work rarely pays off.
        if end == UNKNOWN || left < (2 * MIB).max(victim_speed) {
            return None;
        }
        // The share of the remainder the victim keeps. A stalled victim keeps
        // the minimum, so the fresh connection takes over most of the work.
        let share = if victim_speed == 0 && thief_speed > 0 {
            0.2
        } else if victim_speed == 0 || thief_speed == 0 {
            0.5
        } else {
            (victim_speed as f64 / (victim_speed as f64 + thief_speed as f64)).clamp(0.2, 0.8)
        };
        let next = end - left;
        let lo = (next + MIB).next_multiple_of(ALIGN);
        let hi = (end - MIB) / ALIGN * ALIGN;
        if lo > hi {
            return None;
        }
        let desired = next + (left as f64 * share) as u64;
        Some(Split {
            victim: self.clone(),
            start: (desired / ALIGN * ALIGN).clamp(lo, hi),
            end,
        })
    }
}

impl Split {
    fn claim(self) -> Option<Arc<Piece>> {
        if self.victim.end.load(Relaxed) != self.end {
            return None;
        }
        // If the original got too far while the helper connected, leave it
        // untouched. Otherwise reserve the exact tail named by the 206.
        let tail = self.end - self.start;
        self.victim
            .remaining
            .try_update(Relaxed, Relaxed, |left| {
                left.checked_sub(tail).filter(|front| *front >= MIB)
            })
            .ok()?;
        self.victim.end.store(self.start, Relaxed);
        Some(Piece::new(&Span {
            start: self.start,
            end: Some(self.end),
            written: 0,
        }))
    }
}

pub(super) struct Slot {
    pub id: u32,
    pub bytes: AtomicU64,
    // The sampler and lifecycle transitions share a lock, never the body loop.
    // info.bytes is the baseline for the current response's next rate sample.
    info: Mutex<Connection>,
}

impl Slot {
    fn new(id: u32, host: &str) -> Arc<Self> {
        Arc::new(Self {
            id,
            bytes: AtomicU64::new(0),
            info: Mutex::new(Connection {
                id,
                host: host.to_owned(),
                remote_addr: None,
                speed_bps: 0,
                bytes: 0,
                state: ConnectionState::Idle,
            }),
        })
    }

    pub fn connecting(&self) {
        // Keep the last known peer while a reused slot waits for admission.
        self.info.lock().state = ConnectionState::Connecting;
    }

    pub fn connected(&self, response: &reqwest::Response) -> StreamGuard<'_> {
        let mut info = self.info.lock();
        info.remote_addr = response.remote_addr().map(|a| a.to_string());
        info.host = response.url().host_str().unwrap_or_default().to_string();
        info.bytes = self.bytes.load(Relaxed);
        info.speed_bps = 0;
        info.state = ConnectionState::Active;
        StreamGuard(self)
    }

    pub fn failed(&self) {
        self.info.lock().state = ConnectionState::Failed;
    }

    pub fn idle(&self) {
        self.info.lock().state = ConnectionState::Idle;
    }

    pub fn active_speed(&self) -> Option<u64> {
        let info = self.info.lock();
        (info.state == ConnectionState::Active).then_some(info.speed_bps)
    }

    fn sample(&self, elapsed: f64, alpha: f64) {
        let mut info = self.info.lock();
        if info.state == ConnectionState::Active {
            let current = self.bytes.load(Relaxed);
            let rate = current.saturating_sub(info.bytes) as f64 / elapsed;
            info.bytes = current;
            info.speed_bps = smooth(info.speed_bps as f64, rate, alpha).round() as u64;
        }
    }

    fn detail(&self) -> Connection {
        let mut info = self.info.lock().clone();
        info.bytes = self.bytes.load(Relaxed);
        if info.state != ConnectionState::Active {
            info.speed_bps = 0;
        }
        info
    }
}

// The body owns the Active state, including during writer/limiter waits.
// Closing, failing or cancelling the body all release it before finalization.
pub(super) struct StreamGuard<'a>(&'a Slot);

impl Drop for StreamGuard<'_> {
    fn drop(&mut self) {
        self.0.idle();
    }
}

pub(super) struct Live {
    pub pieces: RwLock<Vec<Arc<Piece>>>,
    pub slots: Vec<Arc<Slot>>,
    pub received: AtomicU64,
}

impl Live {
    pub fn new(spans: &[Span], slots: u32, host: &str) -> Arc<Self> {
        Arc::new(Self {
            pieces: RwLock::new(spans.iter().map(Piece::new).collect()),
            slots: (1..=slots).map(|id| Slot::new(id, host)).collect(),
            received: AtomicU64::new(spans.iter().map(|s| s.written).sum()),
        })
    }

    pub fn snapshot(&self) -> Vec<Span> {
        self.pieces
            .read()
            .iter()
            .map(|piece| piece.snapshot())
            .collect()
    }

    pub fn detail(&self) -> (Vec<Segment>, Vec<Connection>) {
        let mut connections: Vec<_> = self.slots.iter().map(|s| s.detail()).collect();
        let segments = self
            .pieces
            .read()
            .iter()
            .enumerate()
            .map(|(i, piece)| {
                let owner = piece.owner.load(Relaxed);
                let (state, speed) = match owner.checked_sub(1).map(|i| &connections[i as usize]) {
                    Some(c) if c.state == ConnectionState::Active => {
                        (SegmentState::Active, c.speed_bps)
                    }
                    Some(c) if c.state == ConnectionState::Failed => (SegmentState::Failed, 0),
                    _ => (SegmentState::Idle, 0),
                };
                piece.snapshot().detail(i, state, speed)
            })
            .collect();
        connections.retain(|c| c.state != ConnectionState::Idle);
        (segments, connections)
    }

    pub fn active_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.active_speed().is_some())
            .count()
    }

    pub fn assign(&self, slot: &Slot) -> Option<Arc<Piece>> {
        let pieces = self.pieces.read();
        let piece = pieces
            .iter()
            .filter(|p| p.owner.load(Relaxed) == 0 && p.remaining.load(Relaxed) > 0)
            .max_by_key(|p| p.remaining.load(Relaxed))
            .cloned()?;
        piece.owner.store(slot.id, Relaxed);
        Some(piece)
    }

    pub fn plan_split(&self, slot: &Slot) -> Option<Split> {
        let pieces = self.pieces.read();
        let victim = pieces.iter().max_by_key(|p| p.remaining.load(Relaxed))?;
        let owner = victim.owner.load(Relaxed).checked_sub(1)?;
        // A stalled victim (speed 0) is exactly the one that needs help.
        let victim_speed = self.slots[owner as usize].active_speed()?;
        victim.plan_split(victim_speed, slot.info.lock().speed_bps)
    }

    pub fn commit_split(&self, slot: &Slot, split: Split) -> Option<Arc<Piece>> {
        let mut pieces = self.pieces.write();
        let index = pieces.iter().position(|p| Arc::ptr_eq(p, &split.victim))?;
        let owner = split.victim.owner.load(Relaxed).checked_sub(1)?;
        self.slots[owner as usize].active_speed()?;
        let tail = split.claim()?;
        transfer_log!(
            "split slot={} -> {} tail={}..{}",
            owner + 1,
            slot.id,
            tail.start,
            tail.end.load(Relaxed)
        );
        tail.owner.store(slot.id, Relaxed);
        pieces.insert(index + 1, tail.clone());
        Some(tail)
    }
}

// The actor samples these counters at 10 Hz. Network tasks only touch atomics.
pub(super) struct Meter {
    previous: u64,
    speed: f64,
    eta_speed: f64,
    measured: f64,
    idle: f64,
}

impl Meter {
    pub fn new(live: &Live) -> Self {
        Self {
            previous: live.received.load(Relaxed),
            speed: 0.0,
            eta_speed: 0.0,
            measured: 0.0,
            idle: 0.0,
        }
    }

    pub fn sample(&mut self, live: &Live, elapsed: f64) {
        let elapsed = elapsed.max(0.001);
        let alpha = 1.0 - (-elapsed / 1.35).exp();
        let bytes = live.received.load(Relaxed);
        let sample = bytes.saturating_sub(self.previous) as f64 / elapsed;
        self.previous = bytes;
        self.idle = if sample == 0.0 {
            self.idle + elapsed
        } else {
            0.0
        };
        if self.idle >= 1.5 {
            // A long gap (e.g. Retry-After) ends this measurement window.
            self.speed = 0.0;
            self.eta_speed = 0.0;
            self.measured = 0.0;
        } else if sample > 0.0 || self.measured > 0.0 {
            self.speed = smooth(self.speed, sample, alpha);
            self.measured += elapsed;
            // Normalize by the weight of the samples actually seen. A tiny
            // first packet must not seed several seconds of near-zero speed.
            const TAU: f64 = 3.5;
            let weight = (-elapsed / TAU).exp_m1() / (-self.measured / TAU).exp_m1();
            self.eta_speed += weight * (sample - self.eta_speed);
        }
        for slot in &live.slots {
            slot.sample(elapsed, alpha);
        }
    }

    fn estimate(&self, total: Option<u64>, received: u64) -> Option<u64> {
        const MAX_ETA_SECS: u64 = 30 * 24 * 60 * 60;
        if self.measured < 1.0 || self.eta_speed < 1024.0 {
            return None;
        }
        let remaining = total?.saturating_sub(received);
        let seconds = (remaining as f64 / self.eta_speed).ceil() as u64;
        Some(seconds.min(MAX_ETA_SECS))
    }

    pub fn apply(&self, live: &Live, download: &mut Download, active: usize) {
        download.downloaded_bytes = live.received.load(Relaxed);
        download.connections = active as u32;
        if active == 0 {
            download.speed_bps = 0;
            download.eta_secs = None;
        } else {
            download.speed_bps = self.speed.round() as u64;
            download.eta_secs = self.estimate(download.total_bytes, download.downloaded_bytes);
        }
    }
}

fn smooth(old: f64, sample: f64, alpha: f64) -> f64 {
    if old == 0.0 {
        sample
    } else {
        old + (sample - old) * alpha
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eta_tracks_remaining_bytes_after_a_slow_start() {
        let live = Live::new(&[], 1, "example.test");
        let mut meter = Meter::new(&live);
        let total = 100 * MIB;
        let mut received = 0;
        let mut last = u64::MAX;
        // Start with a single small packet, ramp for a second, then 8 MiB/s.
        for step in 1..=88 {
            received += match step {
                1 => 1024,
                2..=8 => (step - 1) * MIB / 8,
                _ => MIB,
            };
            live.received.store(received, Relaxed);
            meter.sample(&live, 0.125);
            let eta = meter.estimate(Some(total), received);
            if step < 8 {
                assert_eq!(eta, None);
                continue;
            }
            let eta = eta.expect("measured for a second");
            assert!(eta <= last, "ETA grew from {last} to {eta} at step {step}");
            last = eta;
            if step >= 32 {
                let expected = (total - received).div_ceil(8 * MIB);
                assert!(
                    eta.abs_diff(expected) <= 1,
                    "expected {expected}s, got {eta}s"
                );
            }
        }
    }

    #[test]
    fn eta_needs_recent_traffic_and_a_known_size() {
        let live = Live::new(&[], 1, "example.test");
        let mut meter = Meter::new(&live);
        meter.sample(&live, 10.0);
        live.received.store(10, Relaxed);
        meter.sample(&live, 1.0);
        assert_eq!(meter.estimate(Some(100 * MIB), 10), None);
        meter.sample(&live, 2.0);
        live.received.fetch_add(9 * MIB + MIB / 4, Relaxed);
        meter.sample(&live, 1.0);
        assert_eq!(meter.estimate(None, meter.previous), None);
        assert_eq!(meter.estimate(Some(100 * MIB), 50 * MIB), Some(6));
        assert_eq!(meter.estimate(Some(u64::MAX), 0), Some(30 * 86400));
        meter.sample(&live, 1.5);
        assert_eq!(meter.estimate(Some(100 * MIB), meter.previous), None);
        live.received.fetch_add(3 * MIB / 2, Relaxed);
        meter.sample(&live, 0.5);
        assert_eq!(meter.estimate(Some(100 * MIB), meter.previous), None);
        live.received.fetch_add(3 * MIB / 2, Relaxed);
        meter.sample(&live, 0.5);
        assert_eq!(meter.estimate(Some(100 * MIB), 85 * MIB), Some(5));
    }

    #[test]
    fn splitting_conserves_capacity_and_respects_alignment() {
        let total = 8 * MIB + 53;
        let piece = Piece::new(&initial_layout(Some(total), 1)[0]);
        assert_eq!(piece.claim(1123), (0, 1123));
        let plan = piece.plan_split(1, 4).expect("splittable piece");
        assert_eq!(piece.remaining.load(Relaxed), total - 1123);
        let tail = plan.claim().expect("valid tail");
        assert!(tail.start.is_multiple_of(ALIGN));
        assert!(tail.start >= 1123 + MIB && tail.start < 3 * MIB);
        assert_eq!(piece.claim(usize::MAX), (1123, tail.start as usize - 1123));
        assert_eq!(piece.claim(10), (tail.start, 0));
        assert_eq!(tail.remaining.load(Relaxed), total - tail.start);
        assert!(piece.plan_split(0, 0).is_none());
    }

    #[test]
    fn a_late_helper_cannot_steal_bytes_already_claimed() {
        let total = 8 * MIB;
        let piece = Piece::new(&initial_layout(Some(total), 1)[0]);
        assert!(piece.plan_split(total + 1, 0).is_none());
        let plan = piece.plan_split(1, 1).expect("half");
        piece.claim(5 * MIB as usize);
        assert!(plan.claim().is_none());
        assert_eq!(piece.end.load(Relaxed), total);
        assert_eq!(piece.remaining.load(Relaxed), 3 * MIB);
    }

    #[test]
    fn no_gaps_or_tiny_initial_ranges() {
        for n in [0, 1, MIB - 1, 2 * MIB - 1, 3 * MIB + 12, 1024 * MIB] {
            let spans = initial_layout(Some(n), 16);
            assert!(valid_layout(&spans, n));
            assert!(spans.len() <= 4);
            assert!(spans.iter().all(|s| s.start.is_multiple_of(ALIGN)));
        }
    }
}
