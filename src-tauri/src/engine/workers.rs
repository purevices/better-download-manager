use super::{
    disk::{MAX_CHUNK, Message},
    http::{self, Failure, Reply, Source, Validators},
    limiter::Limiter,
    live::{Live, Piece, Slot, Split},
};
use reqwest::Client;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use tokio::{sync::mpsc, task::JoinSet, time::MissedTickBehavior};
use tokio_util::sync::CancellationToken;

pub(super) struct Pool {
    pub source: Source,
    pub live: Arc<Live>,
    pub total: Option<u64>,
    pub validators: Validators,
    pub limiter: Arc<Limiter>,
    pub file_limiter: Arc<Limiter>,
    pub writer: mpsc::Sender<Message>,
    /// Reference point for `split_resume_ms`.
    pub epoch: Instant,
    /// Splitting is paused until this many ms after `epoch` (0 = allowed).
    /// A pause, not a permanent switch: one declined helper or retried range
    /// must not leave the rest of the file without work stealing.
    pub split_resume_ms: AtomicU64,
}

/// How long speculative splits pause after a declined helper or a retry.
const SPLIT_PAUSE: Duration = Duration::from_secs(10);
/// An active connection that delivers no bytes for this long is reconnected,
/// even when it is the only one left (the median rule needs two or more).
const STALL: Duration = Duration::from_secs(3);
const MAX_REPLACEMENTS: u32 = 5;

enum Work {
    Assigned(Arc<Piece>),
    Helper(Split),
}

impl Pool {
    fn splits_allowed(&self) -> bool {
        self.epoch.elapsed().as_millis() as u64 >= self.split_resume_ms.load(Relaxed)
    }

    fn pause_splits(&self, at_least: Duration) {
        let until = (self.epoch.elapsed() + at_least.max(SPLIT_PAUSE)).as_millis() as u64;
        self.split_resume_ms.fetch_max(until, Relaxed);
    }

    // No per-chunk engine/state lock. The queue permit must be acquired before
    // claiming any bytes, so cancelling a worker cannot leave an unwritten gap.
    async fn pump(&self, slot: &Slot, piece: &Arc<Piece>, mut reply: Reply) -> Result<(), Failure> {
        let _stream = slot.connected(&reply.response);
        transfer_log!(
            "active slot={} remote={:?} offset={}",
            slot.id,
            reply.response.remote_addr(),
            piece.next.load(Relaxed)
        );
        while piece.remaining.load(Relaxed) > 0 {
            let chunk = reply
                .response
                .chunk()
                .await
                .inspect_err(|_| reply.lease.back_off(Duration::from_millis(300)))?;
            let Some(mut bytes) = chunk else {
                if self.total.is_none() {
                    piece.finish_stream();
                    break;
                }
                return Err(Failure::transient(
                    "The connection closed before the range was complete.",
                ));
            };
            while !bytes.is_empty() {
                let wanted = bytes
                    .len()
                    .min(MAX_CHUNK)
                    .min(piece.remaining.load(Relaxed) as usize);
                if wanted == 0 {
                    return Ok(());
                }
                let limit = self.limiter.grant(&self.file_limiter, wanted).await;
                let blocked =
                    (cfg!(debug_assertions) && self.writer.capacity() == 0).then(Instant::now);
                let permit = self
                    .writer
                    .reserve()
                    .await
                    .map_err(|_| Failure::fatal("The file writer stopped."))?;
                if let Some(start) = blocked
                    && start.elapsed() >= Duration::from_millis(100)
                {
                    transfer_log!("writer wait slot={} {:?}", slot.id, start.elapsed());
                }
                let (offset, size) = piece.claim(limit);
                if size == 0 {
                    return Ok(());
                }
                permit.send(Message::Data {
                    piece: piece.clone(),
                    offset,
                    bytes: bytes.split_to(size),
                });
                slot.bytes.fetch_add(size as u64, Relaxed);
                self.live.received.fetch_add(size as u64, Relaxed);
            }
        }
        Ok(())
    }

    async fn open_range(&self, client: &Client, start: u64, stop: u64) -> Result<Reply, Failure> {
        let reply = self
            .source
            .get(client, Some((start, stop - 1)), self.validators.if_range())
            .await?;
        http::check_range(
            &reply.response,
            start,
            stop - 1,
            self.total,
            Some(&self.validators),
        )?;
        Ok(reply)
    }

    async fn range(
        &self,
        client: &Client,
        slot: &Slot,
        piece: &Arc<Piece>,
        mut first: Option<Reply>,
    ) -> Result<(), Failure> {
        for attempt in 0..http::TRIES {
            let start = piece.next.load(Relaxed);
            let stop = piece.end.load(Relaxed);
            if start >= stop {
                return Ok(());
            }
            if start != piece.start && self.validators.if_range().is_none() {
                return Err(Failure {
                    kind: http::Kind::RangeIgnored,
                    code: None,
                    message: "The interrupted response has no validator. Restarting from zero."
                        .into(),
                });
            }
            let result = async {
                let reply = if let Some(reply) = first.take() {
                    reply
                } else {
                    slot.connecting();
                    transfer_log!(
                        "request slot={} bytes={start}..{stop} attempt={}",
                        slot.id,
                        attempt + 1
                    );
                    self.open_range(client, start, stop).await?
                };
                self.pump(slot, piece, reply).await
            }
            .await;
            let Err(error) = result else {
                return Ok(());
            };
            slot.failed();
            transfer_log!(
                "failed slot={} status={:?} kind={:?}",
                slot.id,
                error.code,
                error.kind
            );
            if attempt + 1 < http::TRIES
                && let Some(delay) = error.delay(attempt)
            {
                // Let required ranges recover without adding more requests.
                self.pause_splits(delay + Duration::from_secs(2));
                tokio::time::sleep(delay).await;
                continue;
            }
            return Err(error);
        }
        Err(Failure::fatal("Retry limit reached."))
    }

    async fn helper(
        &self,
        client: &Client,
        slot: &Slot,
        split: Split,
    ) -> Option<(Arc<Piece>, Reply)> {
        transfer_log!(
            "trial slot={} bytes={}..{}",
            slot.id,
            split.start,
            split.end
        );
        let reply = self
            .open_range(client, split.start, split.end)
            .await
            .inspect_err(|e| {
                transfer_log!(
                    "declined trial slot={} status={:?} kind={:?}",
                    slot.id,
                    e.code,
                    e.kind
                );
            })
            .ok()?;
        let piece = self.live.commit_split(slot, split)?;
        Some((piece, reply))
    }

    pub async fn transfer(
        self: Arc<Self>,
        stream: Option<Reply>,
        first_client: Client,
        initial: usize,
    ) -> Result<(), Failure> {
        if self.total == Some(0) {
            return Ok(());
        }
        if let Some(reply) = stream {
            let slot = &self.live.slots[0];
            let piece = self
                .live
                .assign(slot)
                .ok_or_else(|| Failure::fatal("Missing stream segment."))?;
            return self.pump(slot, &piece, reply).await;
        }
        let mut controls: Vec<Control> = (0..self.live.slots.len())
            .map(|_| Control::default())
            .collect();
        controls[0].client = Some(first_client);
        let mut workers = JoinSet::new();
        let mut ramp = Ramp::new(
            initial.min(controls.len()),
            self.live.received.load(Relaxed),
            self.total,
        );
        let mut monitor = tokio::time::interval(Duration::from_millis(250));
        monitor.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut preferred = None;
        loop {
            // Do not wait for a speculative request if its donor finished.
            if self.total == Some(self.live.received.load(Relaxed)) {
                return Ok(());
            }
            while workers.len() < ramp.target {
                let Some(index) = preferred
                    .take()
                    .or_else(|| controls.iter().position(|w| w.stop.is_none()))
                else {
                    break;
                };
                let slot = self.live.slots[index].clone();
                let work = if let Some(piece) = self.live.assign(&slot) {
                    Work::Assigned(piece)
                } else if self.splits_allowed()
                    && self.live.active_count() == workers.len()
                    && let Some(split) = self.live.plan_split(&slot)
                {
                    // At most one speculative request pending. Never split a
                    // range while another worker is connecting or in backoff.
                    Work::Helper(split)
                } else {
                    break;
                };
                let control = &mut controls[index];
                let client = match &control.client {
                    Some(client) => client.clone(),
                    None => {
                        let client = http::client()?;
                        control.client = Some(client.clone());
                        client
                    }
                };
                let stop = CancellationToken::new();
                control.stop = Some(stop.clone());
                control.slow_since = None;
                slot.connecting();
                let pool = self.clone();
                workers.spawn(async move {
                    let (piece, first) = match work {
                        Work::Assigned(piece) => (piece, None),
                        Work::Helper(split) => {
                            let Some((piece, reply)) = pool.helper(&client, &slot, split).await
                            else {
                                // No bytes depended on this request. Keep the
                                // donor running and avoid further speculation.
                                pool.pause_splits(SPLIT_PAUSE);
                                return (index, None, Ok(()));
                            };
                            (piece, Some(reply))
                        }
                    };
                    let result = tokio::select! {
                        biased;
                        _ = stop.cancelled() => Ok(()),
                        result = pool.range(&client, &slot, &piece, first) => result,
                    };
                    (index, Some(piece), result)
                });
            }
            if workers.is_empty() {
                return Ok(());
            }
            tokio::select! {
                next = workers.join_next() => {
                    let Some(next) = next else { continue; };
                    let (index, piece, result) = next.map_err(|e| Failure::fatal(format!("Worker stopped: {e}")))?;
                    if let Some(piece) = piece {
                        piece.owner.store(0, Relaxed);
                        transfer_log!("idle slot={} remaining={}", index + 1, piece.remaining.load(Relaxed));
                    }
                    controls[index].stop = None;
                    self.live.slots[index].idle();
                    result?;
                    preferred = Some(index);
                }
                _ = monitor.tick() => {
                    if self.limiter.enabled() || self.file_limiter.enabled() { continue; }
                    replace_stragglers(&self.live, &mut controls, Instant::now());
                    if self.splits_allowed() {
                        // A disappointing trial lowers the target for the next
                        // assignment. Let its validated body run to completion.
                        ramp.sample(Instant::now(), self.live.received.load(Relaxed), self.live.active_count(), controls.len());
                    }
                }
            }
        }
    }
}

#[derive(Default)]
struct Control {
    client: Option<Client>,
    stop: Option<CancellationToken>,
    slow_since: Option<Instant>,
    /// Bytes seen on this slot and when they last changed.
    progress: Option<(u64, Instant)>,
    replaced: u32,
}

fn replace(slot: &Slot, control: &mut Control, why: &str) {
    transfer_log!("{why} slot={}", slot.id);
    if let Some(stop) = &control.stop {
        stop.cancel();
    }
    // A fresh pool ensures that a replacement uses a new TCP connection.
    control.client = None;
    control.slow_since = None;
    control.progress = None;
    control.replaced += 1;
}

fn replace_stragglers(live: &Live, controls: &mut [Control], now: Instant) {
    // 1. Zero progress: catches a lone stalled tail long before the 30 s
    //    socket read timeout, which the relative rule below cannot see.
    for (slot, control) in live.slots.iter().zip(controls.iter_mut()) {
        if slot.active_speed().is_none() {
            control.progress = None;
            continue;
        }
        let bytes = slot.bytes.load(Relaxed);
        match control.progress {
            Some((seen, since)) if seen == bytes => {
                if control.replaced < MAX_REPLACEMENTS && now.duration_since(since) >= STALL {
                    replace(slot, control, "stall-replace");
                }
            }
            _ => control.progress = Some((bytes, now)),
        }
    }
    // 2. Relative: far slower than the median of the other connections.
    let mut speeds: Vec<_> = live.slots.iter().filter_map(|s| s.active_speed()).collect();
    if speeds.len() < 2 {
        for control in controls {
            control.slow_since = None;
        }
        return;
    }
    speeds.sort_unstable();
    let median = speeds[speeds.len() / 2];
    for (slot, control) in live.slots.iter().zip(controls) {
        let Some(speed) = slot.active_speed().filter(|s| *s < median / 4) else {
            control.slow_since = None;
            continue;
        };
        if control.replaced < 3
            && now.duration_since(*control.slow_since.get_or_insert(now)) >= Duration::from_secs(4)
        {
            transfer_log!("slow speed={speed} median={median}");
            replace(slot, control, "slow-replace");
        }
    }
}

struct Ramp {
    target: usize,
    total: Option<u64>,
    last_time: Instant,
    last_bytes: u64,
    warmup_rate: Option<f64>,
    warmup_secs: f64,
    baseline: Option<f64>,
    settled: bool,
}

impl Ramp {
    fn new(initial: usize, bytes: u64, total: Option<u64>) -> Self {
        Self {
            target: initial,
            total,
            last_time: Instant::now(),
            last_bytes: bytes,
            warmup_rate: None,
            warmup_secs: 0.0,
            baseline: None,
            settled: false,
        }
    }

    // Don't mistake TCP slow start for a benefit from an additional worker.
    // Once the initial streams level off, each trial must improve rate by 7%.
    fn sample(&mut self, now: Instant, bytes: u64, active: usize, ceiling: usize) {
        let elapsed = now.duration_since(self.last_time);
        if self.settled || elapsed < Duration::from_secs(1) {
            return;
        }
        let rate = bytes.saturating_sub(self.last_bytes) as f64 / elapsed.as_secs_f64();
        self.last_time = now;
        self.last_bytes = bytes;
        if active < self.target || rate <= 0.0 {
            self.warmup_rate = None;
            return;
        }
        if self.baseline.is_none()
            && self
                .warmup_rate
                .replace(rate)
                .is_none_or(|before| rate > before * 1.25)
        {
            self.warmup_secs += elapsed.as_secs_f64();
            return;
        }
        if self.baseline.is_some_and(|before| rate <= before * 1.07) {
            self.target = self.target.saturating_sub(1).max(1);
            transfer_log!("ramp settle target={} rate={rate:.0} B/s", self.target);
            self.settled = true;
            return;
        }
        // Budget at least as much time for a cold connection to get up to
        // speed as the original streams needed on this path.
        let enough_work = self
            .total
            .is_some_and(|n| n.saturating_sub(bytes) as f64 >= self.warmup_secs.max(1.5) * rate);
        if self.target < ceiling && enough_work {
            self.target += 1;
            transfer_log!("ramp trial target={} rate={rate:.0} B/s", self.target);
            self.baseline = Some(rate);
        } else {
            self.settled = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trial_must_improve_throughput_by_seven_percent() {
        let mut ramp = Ramp::new(2, 0, Some(100_000));
        let step = Duration::from_secs(1);
        let now = ramp.last_time;
        ramp.sample(now + step, 100, 2, 8);
        ramp.sample(now + 2 * step, 1100, 2, 8);
        assert_eq!(ramp.target, 2, "initial flows are still accelerating");
        ramp.sample(now + 3 * step, 2100, 2, 8);
        assert_eq!(ramp.target, 3);
        ramp.sample(now + 4 * step, 3250, 3, 8);
        assert_eq!(ramp.target, 4);
        ramp.sample(now + 5 * step, 4420, 4, 8);
        assert_eq!(ramp.target, 3);
        assert!(ramp.settled);
        ramp.sample(now + 6 * step, 7000, 3, 8);
        assert_eq!(ramp.target, 3);
    }

    #[test]
    fn no_cold_trial_when_existing_streams_are_nearly_done() {
        let mut ramp = Ramp::new(2, 0, Some(3_000));
        let now = ramp.last_time;
        ramp.sample(now + Duration::from_secs(1), 1_000, 2, 8);
        ramp.sample(now + Duration::from_secs(2), 2_000, 2, 8);
        assert_eq!(ramp.target, 2);
        assert!(ramp.settled);

        // Three seconds of slow start. Two seconds of remaining work
        // exceeds the minimum threshold but cannot amortize that startup.
        let mut ramp = Ramp::new(2, 0, Some(46_000));
        let now = ramp.last_time;
        for (i, bytes) in [1_000, 6_000, 16_000, 26_000].into_iter().enumerate() {
            ramp.sample(now + Duration::from_secs(i as u64 + 1), bytes, 2, 8);
        }
        assert_eq!(ramp.target, 2);
        assert!(ramp.settled);
    }
}
