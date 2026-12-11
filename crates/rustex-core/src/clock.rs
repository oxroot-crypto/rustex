//! 可注入时钟。
//!
//! 为日志等需要时间戳的模块提供统一时间来源。业务代码应依赖 [`Clock`] trait，
//! 而不是直接调用 [`SystemTime::now`]；测试与可复现输出可注入 [`FixedClock`]。
//!
//! 时间单位为 Unix 毫秒（UTC），与 [`SystemTime`] 的语义一致，不处理闰秒。

use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Unix 毫秒时间源。
///
/// 实现必须线程安全且不得阻塞等待外部 I/O；[`Clock::now_ms`] 可被任意线程并发
/// 调用。
///
/// # Examples
///
/// ```
/// use rustex_core::clock::{Clock, FixedClock};
///
/// let clock = FixedClock::new(1_000);
/// assert_eq!(clock.now_ms(), 1_000);
/// ```
pub trait Clock: Send + Sync {
    /// 返回当前 Unix 时间戳（毫秒，UTC）。
    ///
    /// # Returns
    /// 自 1970-01-01T00:00:00Z 起的毫秒数。
    fn now_ms(&self) -> u64;
}

impl<T: Clock + ?Sized> Clock for Arc<T> {
    fn now_ms(&self) -> u64 {
        (**self).now_ms()
    }
}

/// 系统时钟：基于 [`SystemTime::now`] 返回真实时间。
///
/// # 边界
///
/// - 系统时间早于 Unix epoch 时返回 `0`。
/// - 毫秒数超出 [`u64::MAX`] 时饱和为 [`u64::MAX`]。
/// - 不检测系统时钟回拨；需要单调时间的调用方应使用专门的时间源。
///
/// # Examples
///
/// ```
/// use rustex_core::clock::{Clock, SystemClock};
///
/// let now_ms = SystemClock.now_ms();
/// assert!(now_ms > 0);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        unix_millis(SystemTime::now())
    }
}

/// 固定时钟：始终返回构造时给定的时间戳。
///
/// 用于测试、文档示例与需要可复现输出的场景。
///
/// # Examples
///
/// ```
/// use rustex_core::clock::{Clock, FixedClock};
///
/// let clock = FixedClock::new(0);
/// assert_eq!(clock.now_ms(), 0);
/// assert_eq!(clock.timestamp_ms(), 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedClock {
    timestamp_ms: u64,
}

impl FixedClock {
    /// 创建固定时钟。
    ///
    /// # Arguments
    /// * `timestamp_ms` - 固定返回的 Unix 毫秒时间戳，允许 `0` 与 [`u64::MAX`]。
    ///
    /// # Returns
    /// 始终返回该时间戳的时钟。
    pub const fn new(timestamp_ms: u64) -> Self {
        Self { timestamp_ms }
    }

    /// 返回构造时给定的时间戳。
    ///
    /// # Returns
    /// Unix 毫秒时间戳。
    pub const fn timestamp_ms(self) -> u64 {
        self.timestamp_ms
    }
}

impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        self.timestamp_ms
    }
}

/// 把 [`SystemTime`] 转换为 Unix 毫秒；epoch 之前返回 `0`。
fn unix_millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, duration_to_millis)
}

/// 把 [`Duration`] 转换为毫秒；超出 [`u64::MAX`] 时饱和。
fn duration_to_millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    // 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::{
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::{Duration, UNIX_EPOCH},
    };

    use super::{Clock, FixedClock, SystemClock, duration_to_millis, unix_millis};

    #[test]
    fn fixed_clock_returns_configured_timestamp() {
        let clock = FixedClock::new(1_234);

        assert_eq!(clock.now_ms(), 1_234);
        assert_eq!(clock.timestamp_ms(), 1_234);
        assert_eq!(FixedClock::new(0).now_ms(), 0);
        assert_eq!(FixedClock::new(u64::MAX).now_ms(), u64::MAX);
    }

    #[test]
    fn arc_clock_is_forwarded() {
        struct CountingClock {
            calls: AtomicUsize,
            timestamp_ms: u64,
        }

        impl Clock for CountingClock {
            fn now_ms(&self) -> u64 {
                self.calls.fetch_add(1, Ordering::SeqCst);
                self.timestamp_ms
            }
        }

        let clock = Arc::new(CountingClock {
            calls: AtomicUsize::new(0),
            timestamp_ms: 42,
        });
        let shared = Arc::clone(&clock);

        assert_eq!(shared.now_ms(), 42);
        assert_eq!(clock.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn system_time_converts_to_unix_millis() {
        assert_eq!(unix_millis(UNIX_EPOCH), 0);
        assert_eq!(unix_millis(UNIX_EPOCH + Duration::from_millis(1)), 1);
        assert_eq!(
            unix_millis(UNIX_EPOCH + Duration::from_millis(1_999)),
            1_999
        );
    }

    #[test]
    fn pre_epoch_time_maps_to_zero() {
        let before_epoch = UNIX_EPOCH
            .checked_sub(Duration::from_secs(1))
            .expect("Unix epoch 之前的时间应可表示");

        assert_eq!(unix_millis(before_epoch), 0);
    }

    #[test]
    fn large_duration_saturates_to_u64_max() {
        let max = Duration::from_millis(u64::MAX);
        assert_eq!(duration_to_millis(max), u64::MAX);
        assert_eq!(duration_to_millis(max + Duration::from_millis(1)), u64::MAX);
    }

    #[test]
    fn clock_types_are_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}

        assert_send_sync::<SystemClock>();
        assert_send_sync::<FixedClock>();
        assert_send_sync::<Arc<dyn Clock>>();
    }
}
