//! Bounded jittered retry for transient cross-process write
//! contention (dirty baseline, Git index-lock timeout, staging
//! index.lock collisions). Generic over the operation result so
//! both mutation outcomes and read listings share one policy;
//! unknown-outcome errors are never retried (see
//! `errors::is_busy_retryable`).

use crate::nb::NbError;

use super::errors::is_busy_retryable;

/// Bounded retries after the initial attempt for transient
/// cross-process write contention (see `is_busy_retryable`).
pub(crate) const BUSY_MAX_RETRIES: u32 = 3;

/// Jittered backoff before retry `attempt` (0-based): half the
/// exponential cap plus uniform jitter up to the other half, so
/// concurrent processes desynchronize instead of colliding in
/// lockstep. Caps: ~50-100ms, ~100-200ms, ~200-400ms.
pub(crate) fn busy_backoff(attempt: u32) -> std::time::Duration {
    let cap_ms: u64 = 100 << attempt.min(2);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let half = cap_ms / 2;
    std::time::Duration::from_millis(half + (nanos % (half + 1)))
}

/// Run `make` until it succeeds, fails non-retryably, or the
/// bounded busy-retry budget is exhausted. The factory must be
/// re-runnable (fresh future per attempt); callers keep the
/// dispatch lock for the whole loop via their guard. Only
/// contention-class errors retry (`is_busy_retryable`); genuine
/// conflicts and unknown-outcome errors surface immediately.
pub(crate) async fn with_busy_retry<F, Fut, T>(
    mut make: F,
) -> Result<T, NbError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, NbError>>,
{
    let mut attempt = 0u32;
    loop {
        match make().await {
            Ok(value) => return Ok(value),
            Err(err)
                if attempt < BUSY_MAX_RETRIES && is_busy_retryable(&err) =>
            {
                tokio::time::sleep(busy_backoff(attempt)).await;
                attempt += 1;
            },
            Err(err) => return Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::*;

    fn dirty() -> NbError {
        NbError::DirtyBaseline {
            guidance: "dirty".to_string(),
        }
    }

    #[tokio::test]
    async fn busy_retry_succeeds_after_dirty_baseline_failures() {
        let calls = Arc::new(AtomicUsize::new(0));
        let result = with_busy_retry(|| {
            let calls = Arc::clone(&calls);
            async move {
                let n = calls.fetch_add(1, Ordering::SeqCst);
                if n < 2 { Err(dirty()) } else { Ok(()) }
            }
        })
        .await;
        assert!(result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn busy_retry_exhausts_budget_and_returns_last_error() {
        let calls = Arc::new(AtomicUsize::new(0));
        let result: Result<(), NbError> = with_busy_retry(|| {
            let calls = Arc::clone(&calls);
            async move {
                calls.fetch_add(1, Ordering::SeqCst);
                Err(dirty())
            }
        })
        .await;
        assert!(matches!(result, Err(NbError::DirtyBaseline { .. })));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1 + BUSY_MAX_RETRIES as usize
        );
    }

    #[tokio::test]
    async fn genuine_conflict_is_not_retried() {
        let calls = Arc::new(AtomicUsize::new(0));
        let result: Result<(), NbError> = with_busy_retry(|| {
            let calls = Arc::clone(&calls);
            async move {
                calls.fetch_add(1, Ordering::SeqCst);
                Err(NbError::FingerprintMismatch {
                    target: crate::nb::NoteTarget::selector("nb:f/1.md"),
                    guidance: "re-read".to_string(),
                })
            }
        })
        .await;
        assert!(matches!(result, Err(NbError::FingerprintMismatch { .. })));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn staging_collision_is_retried() {
        let calls = Arc::new(AtomicUsize::new(0));
        let result = with_busy_retry(|| {
            let calls = Arc::clone(&calls);
            async move {
                let n = calls.fetch_add(1, Ordering::SeqCst);
                if n == 0 {
                    Err(NbError::CommandFailed {
                        command: "git add -f -- f/race_note.md".to_string(),
                        stderr: "fatal: Unable to create \
                                 '/nb/.git/index.lock': File exists."
                            .to_string(),
                        exit_code: Some(128),
                    })
                } else {
                    Ok(())
                }
            }
        })
        .await;
        assert!(result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn backoff_caps_grow_with_attempt() {
        for (attempt, lo, hi) in [(0u32, 50u64, 100u64), (2, 200, 400)] {
            let d = busy_backoff(attempt);
            assert!(
                d.as_millis() >= lo as u128 && d.as_millis() <= hi as u128,
                "attempt {attempt}: {d:?} outside {lo}..={hi}ms"
            );
        }
    }
}
