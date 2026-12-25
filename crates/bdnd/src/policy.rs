//! Retry policies, rate/bandwidth limiters, injectable clocks, and cancellation tokens.

use crate::error::Error;
use async_trait::async_trait;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{Mutex, Notify};

/// Decides whether and how long to wait before retrying a failed request.
pub trait RetryPolicy: Send + Sync {
    /// Given a 1-based `attempt` and the error from that attempt, return the delay before retrying
    /// or `None` to stop retrying.
    fn next_delay(&self, attempt: u32, err: &Error) -> Option<Duration>;
}

/// Never retry failed requests.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoRetry;

impl RetryPolicy for NoRetry {
    fn next_delay(&self, _attempt: u32, _err: &Error) -> Option<Duration> {
        None
    }
}

/// Exponential backoff retry policy with optional jitter and configurable status/errno sets.
#[derive(Debug, Clone)]
pub struct ExponentialBackoff {
    max_attempts: u32,
    base_delay: Duration,
    max_delay: Duration,
    jitter: bool,
    retry_api_codes: BTreeSet<i64>,
    retry_http_statuses: BTreeSet<u16>,
}

impl Default for ExponentialBackoff {
    fn default() -> Self {
        Self {
            max_attempts: 4,
            base_delay: Duration::from_millis(250),
            max_delay: Duration::from_secs(15),
            jitter: true,
            retry_api_codes: [-1, 31034, 31043, 36000, 36012].into_iter().collect(),
            retry_http_statuses: [408, 429, 500, 502, 503, 504].into_iter().collect(),
        }
    }
}

impl ExponentialBackoff {
    pub fn new(max_attempts: u32) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            ..Self::default()
        }
    }

    pub fn max_attempts(mut self, max_attempts: u32) -> Self {
        self.max_attempts = max_attempts.max(1);
        self
    }

    pub fn base_delay(mut self, delay: Duration) -> Self {
        self.base_delay = delay;
        self
    }

    pub fn max_delay(mut self, delay: Duration) -> Self {
        self.max_delay = delay;
        self
    }

    pub fn jitter(mut self, enabled: bool) -> Self {
        self.jitter = enabled;
        self
    }

    pub fn retry_api_codes(mut self, codes: impl IntoIterator<Item = i64>) -> Self {
        self.retry_api_codes = codes.into_iter().collect();
        self
    }

    pub fn retry_http_statuses(mut self, statuses: impl IntoIterator<Item = u16>) -> Self {
        self.retry_http_statuses = statuses.into_iter().collect();
        self
    }

    fn should_retry(&self, err: &Error) -> bool {
        match err {
            Error::Transport(_) => true,
            Error::HttpStatus { status, .. } => self.retry_http_statuses.contains(status),
            Error::Api { code, .. } => self.retry_api_codes.contains(code),
            _ => false,
        }
    }
}

impl RetryPolicy for ExponentialBackoff {
    fn next_delay(&self, attempt: u32, err: &Error) -> Option<Duration> {
        if attempt >= self.max_attempts || !self.should_retry(err) {
            return None;
        }
        let exp = 1u32
            .checked_shl(attempt.saturating_sub(1))
            .unwrap_or(u32::MAX);
        let raw = self.base_delay.saturating_mul(exp).min(self.max_delay);
        if !self.jitter || raw.is_zero() {
            return Some(raw);
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos() as u64;
        let mix = nanos ^ ((attempt as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let frac = 0.5 + ((mix % 1000) as f64) / 2000.0; // [0.5, 1.0)
        Some(Duration::from_secs_f64((raw.as_secs_f64() * frac).max(0.0)))
    }
}

/// Closure-based [`RetryPolicy`].
pub struct FnRetryPolicy<F>(pub F);

impl<F> RetryPolicy for FnRetryPolicy<F>
where
    F: Fn(u32, &Error) -> Option<Duration> + Send + Sync,
{
    fn next_delay(&self, attempt: u32, err: &Error) -> Option<Duration> {
        (self.0)(attempt, err)
    }
}

/// Async rate/bandwidth limiter.
#[async_trait]
pub trait RateLimiter: Send + Sync {
    /// Wait until `units` permits (requests or bytes) are available.
    async fn acquire(&self, units: u64);
}

/// Unlimited no-op rate limiter.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoRateLimit;

#[async_trait]
impl RateLimiter for NoRateLimit {
    async fn acquire(&self, _units: u64) {}
}

#[derive(Debug)]
struct BucketState {
    tokens: f64,
    last: Instant,
}

/// Async token-bucket limiter supporting both requests/sec and bytes/sec throttling.
#[derive(Debug)]
pub struct TokenBucket {
    rate_per_sec: f64,
    capacity: f64,
    state: Mutex<BucketState>,
}

impl TokenBucket {
    /// Create a token bucket refilling at `rate_per_sec` with burst capacity `capacity`.
    pub fn new(rate_per_sec: f64, capacity: f64) -> Self {
        let rate = rate_per_sec.max(0.1);
        let cap = capacity.max(1.0);
        Self {
            rate_per_sec: rate,
            capacity: cap,
            state: Mutex::new(BucketState {
                tokens: cap,
                last: Instant::now(),
            }),
        }
    }

    /// Limit requests per second (with burst equal to `1.0` token).
    pub fn requests_per_sec(rps: f64) -> Self {
        Self::new(rps, 1.0)
    }

    /// Limit transfer bandwidth in bytes per second.
    pub fn bytes_per_sec(bps: u64) -> Self {
        let rate = (bps.max(1024)) as f64;
        Self::new(rate, rate)
    }
}

#[async_trait]
impl RateLimiter for TokenBucket {
    async fn acquire(&self, units: u64) {
        let needed = (units as f64).min(self.capacity);
        loop {
            let wait = {
                let mut st = self.state.lock().await;
                let now = Instant::now();
                let elapsed = now.duration_since(st.last).as_secs_f64();
                st.tokens = (st.tokens + elapsed * self.rate_per_sec).min(self.capacity);
                st.last = now;
                if st.tokens >= needed {
                    st.tokens -= needed;
                    return;
                }
                let deficit = needed - st.tokens;
                Duration::from_secs_f64(deficit / self.rate_per_sec)
            };
            tokio::time::sleep(wait).await;
        }
    }
}

/// Injectable clock for deterministic signing and tests.
pub trait Clock: Send + Sync {
    /// Current Unix timestamp in seconds.
    fn now_unix_secs(&self) -> u64;
}

/// System wall-clock implementation of [`Clock`].
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}

/// Fixed constant clock (useful for deterministic wire tests).
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub u64);

impl Clock for FixedClock {
    fn now_unix_secs(&self) -> u64 {
        self.0
    }
}

/// Cooperative cancellation token shared across async transfers and polling loops.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    inner: Arc<CancelInner>,
}

#[derive(Debug, Default)]
struct CancelInner {
    cancelled: AtomicBool,
    notify: Notify,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// Signal cancellation to all listeners holding clones of this token.
    pub fn cancel(&self) {
        self.inner.cancelled.store(true, Ordering::SeqCst);
        self.inner.notify.notify_waiters();
    }

    /// Check whether cancellation has been signalled.
    pub fn is_cancelled(&self) -> bool {
        self.inner.cancelled.load(Ordering::SeqCst)
    }

    /// Resolve once cancellation is signalled.
    pub async fn cancelled(&self) {
        while !self.is_cancelled() {
            self.inner.notify.notified().await;
        }
    }
}
