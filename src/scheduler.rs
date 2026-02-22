use anyhow::Result;
use chrono::Utc;
use std::time::Duration;
use tokio::time;

pub struct Scheduler {
    interval_minutes: u64,
}

impl Scheduler {
    pub fn new(interval_minutes: u64) -> Self {
        log::info!("Scheduler initialized with {} minute intervals", interval_minutes);
        Self { interval_minutes }
    }

    /// Run a function at regular intervals
    /// This is an async function that will run forever until cancelled
    pub async fn run_interval<F, Fut>(&self, mut callback: F) -> Result<()>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let mut interval = time::interval(Duration::from_secs(self.interval_minutes * 60));

        // First tick completes immediately
        interval.tick().await;

        loop {
            let start_time = Utc::now();
            log::info!("⏰ Scheduler triggered at {}", start_time.format("%Y-%m-%d %H:%M:%S UTC"));

            // Execute the callback
            match callback().await {
                Ok(_) => {
                    log::info!("✅ Interval task completed successfully");
                }
                Err(e) => {
                    log::error!("❌ Interval task failed: {}", e);
                    // Continue running even if one iteration fails
                }
            }

            let end_time = Utc::now();
            let duration = end_time.signed_duration_since(start_time);
            log::info!("Task duration: {:.2} seconds", duration.num_milliseconds() as f64 / 1000.0);

            // Wait for next interval
            let next_run = start_time + chrono::Duration::minutes(self.interval_minutes as i64);
            log::info!("⏳ Next run scheduled for: {}", next_run.format("%Y-%m-%d %H:%M:%S UTC"));
            
            interval.tick().await;
        }
    }

    /// Run a function exactly N times at regular intervals, then stop
    pub async fn run_n_times<F, Fut>(&self, n: u32, mut callback: F) -> Result<()>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        // If `interval_minutes` is zero, treat this as "run immediately N times" (useful for tests)
        if self.interval_minutes == 0 {
            for i in 0..n {
                let start_time = Utc::now();
                log::info!(
                    "⏰ Scheduler triggered ({}/{}) at {}",
                    i + 1,
                    n,
                    start_time.format("%Y-%m-%d %H:%M:%S UTC")
                );

                // Execute the callback
                match callback().await {
                    Ok(_) => {
                        log::info!("✅ Interval task completed successfully ({}/{})", i + 1, n);
                    }
                    Err(e) => {
                        log::error!("❌ Interval task failed: {}", e);
                    }
                }

                let end_time = Utc::now();
                let duration = end_time.signed_duration_since(start_time);
                log::info!("Task duration: {:.2} seconds", duration.num_milliseconds() as f64 / 1000.0);
            }

            log::info!("🏁 Completed all {} scheduled runs", n);
            return Ok(());
        }

        let mut interval = time::interval(Duration::from_secs(self.interval_minutes * 60));

        // First tick completes immediately
        interval.tick().await;

        for i in 0..n {
            let start_time = Utc::now();
            log::info!(
                "⏰ Scheduler triggered ({}/{}) at {}",
                i + 1,
                n,
                start_time.format("%Y-%m-%d %H:%M:%S UTC")
            );

            // Execute the callback
            match callback().await {
                Ok(_) => {
                    log::info!("✅ Interval task completed successfully ({}/{})", i + 1, n);
                }
                Err(e) => {
                    log::error!("❌ Interval task failed: {}", e);
                    // Continue to next iteration even if one fails
                }
            }

            let end_time = Utc::now();
            let duration = end_time.signed_duration_since(start_time);
            log::info!("Task duration: {:.2} seconds", duration.num_milliseconds() as f64 / 1000.0);

            // Don't wait after the last iteration
            if i < n - 1 {
                let next_run = start_time + chrono::Duration::minutes(self.interval_minutes as i64);
                log::info!(
                    "⏳ Next run ({}/{}) scheduled for: {}",
                    i + 2,
                    n,
                    next_run.format("%Y-%m-%d %H:%M:%S UTC")
                );
                interval.tick().await;
            }
        }

        log::info!("🏁 Completed all {} scheduled runs", n);
        Ok(())
    }

    /// Run immediately once (useful for testing)
    pub async fn run_once<F, Fut>(callback: F) -> Result<()>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let start_time = Utc::now();
        log::info!("⏰ Running single execution at {}", start_time.format("%Y-%m-%d %H:%M:%S UTC"));

        let result = callback().await;

        let end_time = Utc::now();
        let duration = end_time.signed_duration_since(start_time);
        log::info!("Task duration: {:.2} seconds", duration.num_milliseconds() as f64 / 1000.0);

        result
    }

    pub fn get_interval_minutes(&self) -> u64 {
        self.interval_minutes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    #[tokio::test]
    async fn test_run_once() {
        let counter = Arc::new(AtomicU32::new(0));
        let counter_clone = Arc::clone(&counter);

        let result = Scheduler::run_once(|| async move {
            counter_clone.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .await;

        assert!(result.is_ok());
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn test_run_n_times() {
        let scheduler = Scheduler::new(0); // 0 minutes for instant execution
        let counter = Arc::new(AtomicU32::new(0));
        let counter_clone = Arc::clone(&counter);

        let result = scheduler
            .run_n_times(3, || {
                let counter = Arc::clone(&counter_clone);
                async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                }
            })
            .await;

        assert!(result.is_ok());
        assert_eq!(counter.load(Ordering::SeqCst), 3);
    }
}
