use parking_lot::Mutex;
use reqwest::Url;
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Notify;

#[derive(Default)]
pub(super) struct Hosts(Mutex<HashMap<String, Arc<Host>>>);

#[derive(Default)]
struct Host {
    endpoint: String,
    state: Mutex<State>,
    changed: Notify,
}

#[derive(Default)]
struct State {
    active: u32,
    reduced: Option<u32>,
    blocked_until: Option<Instant>,
    next_increase: Option<Instant>,
}

pub(super) struct Lease {
    host: Arc<Host>,
    limit: u32,
}

impl Hosts {
    // Per endpoint rather than per job, so parallel downloads share a site's
    // quota. A redirect releases the previous endpoint before acquiring another.
    pub async fn acquire(&self, url: &Url, ceiling: u32) -> Lease {
        let key = format!(
            "{}:{}",
            url.host_str().unwrap_or_default(),
            url.port_or_known_default().unwrap_or_default()
        );
        let host = self
            .0
            .lock()
            .entry(key)
            .or_insert_with_key(|key| {
                Arc::new(Host {
                    endpoint: key.clone(),
                    ..Default::default()
                })
            })
            .clone();
        loop {
            let changed = host.changed.notified();
            let wake = {
                let mut state = host.state.lock();
                let now = Instant::now();
                if state.next_increase.is_some_and(|t| t <= now) {
                    let n = state.reduced.unwrap_or(ceiling).saturating_add(1);
                    state.reduced = (n < ceiling).then_some(n);
                    state.next_increase = state.reduced.map(|_| now + Duration::from_secs(5));
                    transfer_log!(
                        "host-limit {} recovery limit={}",
                        host.endpoint,
                        n.min(ceiling)
                    );
                }
                let limit = state.reduced.unwrap_or(ceiling).min(ceiling);
                if let Some(t) = state.blocked_until.filter(|t| *t > now) {
                    Some(t)
                } else if state.active < limit {
                    state.active += 1;
                    return Lease {
                        host: host.clone(),
                        limit,
                    };
                } else {
                    state.next_increase
                }
            };
            if let Some(t) = wake {
                tokio::select! {
                    _ = changed => {}
                    _ = tokio::time::sleep_until(t.into()) => {}
                }
            } else {
                changed.await;
            }
        }
    }
}

impl Lease {
    pub fn back_off(&self, delay: Duration) {
        let mut state = self.host.state.lock();
        let now = Instant::now();
        let until = now
            .checked_add(delay)
            .unwrap_or_else(|| now + Duration::from_secs(86_400));
        let limit = self.limit.min(state.reduced.unwrap_or(self.limit));
        state.reduced = Some((limit / 2).max(1));
        let deadline = until.max(state.blocked_until.unwrap_or(now));
        state.blocked_until = Some(deadline);
        state.next_increase = deadline.checked_add(Duration::from_secs(5));
        transfer_log!(
            "host-limit {} {limit}->{} backoff={:?}",
            self.host.endpoint,
            state.reduced.unwrap_or(1),
            deadline - now
        );
        drop(state);
        self.host.changed.notify_waiters();
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.host.state.lock().active -= 1;
        self.host.changed.notify_waiters();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn backoff_affects_siblings_but_not_other_hosts() {
        let hosts = Hosts::default();
        let url = Url::parse("http://example.org").expect("URL");
        let other = Url::parse("http://example.net").expect("URL");
        let lease = hosts.acquire(&url, 8).await;
        lease.back_off(Duration::ZERO);
        assert_eq!(hosts.acquire(&url, 8).await.limit, 4);
        assert_eq!(hosts.acquire(&other, 8).await.limit, 8);
        lease.host.state.lock().next_increase = Some(Instant::now());
        assert_eq!(hosts.acquire(&url, 8).await.limit, 5);
    }
}
