//! 时钟模块端到端测试。
//!
//! 仅通过 `rustex_core` 公共 API 驱动：固定值边界、系统时间窗口、`Arc` 与
//! trait object 转发、多线程共享，以及与 `log` 模块的组合路径。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use rustex_core::{
    clock::{Clock, FixedClock, SystemClock},
    log::{JsonSink, LogConfig, LogFormat, LogLevelFilter, Logger},
};
use serde_json::Value;

fn system_time_ms(time: SystemTime) -> u64 {
    u64::try_from(
        time.duration_since(UNIX_EPOCH)
            .expect("测试运行时系统时间应晚于 Unix epoch")
            .as_millis(),
    )
    .expect("当前时间毫秒数应可表示为 u64")
}

#[test]
fn fixed_clock_returns_exact_boundary_values_deterministically() {
    let boundaries = [0, 1, 999, 1_000, 86_400_000, 951_782_400_000, u64::MAX];

    for timestamp_ms in boundaries {
        let clock = FixedClock::new(timestamp_ms);
        assert_eq!(clock.timestamp_ms(), timestamp_ms);

        for _ in 0..32 {
            assert_eq!(clock.now_ms(), timestamp_ms);
        }

        let copy = clock;
        assert_eq!(copy, clock);
        assert_eq!(copy.now_ms(), timestamp_ms);
        assert!(format!("{clock:?}").contains("FixedClock"));
    }

    const CONST_CLOCK: FixedClock = FixedClock::new(123);
    assert_eq!(CONST_CLOCK.timestamp_ms(), 123);
}

// 规范例外：该测试专门验证 SystemClock 的真实时间路径；默认测试集不依赖真实时间。
#[test]
#[ignore = "显式例外：验证 SystemClock 真实时间路径，需手动启用"]
fn system_clock_reports_current_unix_millis_within_measured_window() {
    let before = system_time_ms(SystemTime::now());
    let reported = SystemClock.now_ms();
    let after = system_time_ms(SystemTime::now());

    assert!(
        reported >= before,
        "系统时钟返回值 {reported} 早于调用前下界 {before}"
    );
    assert!(
        reported <= after,
        "系统时钟返回值 {reported} 晚于调用后上界 {after}"
    );
    assert!(reported > 0);
}

#[test]
fn arc_and_dyn_clock_forward_calls_exactly_once() {
    #[derive(Debug)]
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

    let counted = Arc::new(CountingClock {
        calls: AtomicUsize::new(0),
        timestamp_ms: 7,
    });

    assert_eq!(counted.now_ms(), 7);
    let erased: Arc<dyn Clock> = counted.clone();
    assert_eq!(erased.now_ms(), 7);
    assert_eq!(counted.calls.load(Ordering::SeqCst), 2);
}

#[test]
fn fixed_clocks_can_be_shared_across_threads() {
    let first: Arc<dyn Clock> = Arc::new(FixedClock::new(42));
    let second: Arc<dyn Clock> = Arc::new(FixedClock::new(7));

    let handles: Vec<_> = (0..8)
        .map(|_| {
            let first = Arc::clone(&first);
            let second = Arc::clone(&second);
            thread::spawn(move || {
                let mut observed = Vec::with_capacity(64);
                for _ in 0..64 {
                    observed.push(first.now_ms());
                    assert_eq!(second.now_ms(), 7);
                }
                observed
            })
        })
        .collect();

    let mut observed = Vec::new();
    for handle in handles {
        observed.extend(handle.join().expect("时钟共享线程不应 panic"));
    }

    assert_eq!(observed.len(), 8 * 64);
    assert!(observed.iter().all(|timestamp| *timestamp == 42));
}

#[test]
fn injected_clock_is_read_once_per_emitted_record_in_order() {
    #[derive(Debug)]
    struct SequenceClock {
        timestamps: Vec<u64>,
        next: AtomicUsize,
    }

    impl Clock for SequenceClock {
        fn now_ms(&self) -> u64 {
            let index = self.next.fetch_add(1, Ordering::SeqCst);
            *self
                .timestamps
                .get(index)
                .expect("日志调用次数不得超过 SequenceClock 预置时间戳数量")
        }
    }

    let clock = Arc::new(SequenceClock {
        timestamps: vec![1_000, 2_000, 3_000],
        next: AtomicUsize::new(0),
    });
    let mut buffer = Vec::new();
    {
        let logger = Logger::with_clock(
            LogLevelFilter::Info,
            JsonSink::new(&mut buffer),
            clock.clone(),
        );
        logger.info("clock", "first").unwrap();
        logger.warn("clock", "second").unwrap();
        logger.error("clock", "third").unwrap();
        logger.trace("clock", "filtered").unwrap();
    }

    let output = String::from_utf8(buffer).unwrap();
    let values: Vec<Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let timestamps: Vec<u64> = values
        .iter()
        .map(|value| value["timestamp_ms"].as_u64().unwrap())
        .collect();

    assert_eq!(timestamps, [1_000, 2_000, 3_000]);
    assert_eq!(clock.next.load(Ordering::SeqCst), 3);
}

#[test]
fn fixed_clock_drives_text_and_json_loggers_exactly() {
    let clock: Arc<dyn Clock> = Arc::new(FixedClock::new(1_709_210_096_789));

    let mut text = Vec::new();
    {
        let logger = LogConfig::new(LogLevelFilter::Info, LogFormat::Text)
            .build_logger_with_clock(&mut text, Arc::clone(&clock));
        logger.info("clock", "tick").unwrap();
    }
    assert_eq!(
        String::from_utf8(text).unwrap(),
        "2024-02-29T12:34:56.789Z info clock: tick\n"
    );

    let mut json = Vec::new();
    {
        let logger = LogConfig::new(LogLevelFilter::Warn, LogFormat::Json)
            .build_logger_with_clock(&mut json, Arc::clone(&clock));
        logger.info("clock", "filtered").unwrap();
        logger.warn("clock", "tick").unwrap();
    }
    let output = String::from_utf8(json).unwrap();
    assert_eq!(output.matches('\n').count(), 1);
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["timestamp_ms"].as_u64(), Some(1_709_210_096_789));
    assert_eq!(value["level"], "warn");
    assert_eq!(value["target"], "clock");
    assert_eq!(value["message"], "tick");
}

// 规范例外：该测试专门验证 Logger::new 的默认 SystemClock；默认测试集不依赖真实时间。
#[test]
#[ignore = "显式例外：验证 Logger::new 默认 SystemClock，需手动启用"]
fn logger_default_clock_uses_real_wall_clock() {
    let before = system_time_ms(SystemTime::now());
    let mut buffer = Vec::new();
    {
        let logger = Logger::new(LogLevelFilter::Info, JsonSink::new(&mut buffer));
        logger.info("clock", "real").unwrap();
    }
    let after = system_time_ms(SystemTime::now());

    let output = String::from_utf8(buffer).unwrap();
    assert_eq!(output.matches('\n').count(), 1);
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    let timestamp = value["timestamp_ms"].as_u64().unwrap();

    assert!(
        timestamp >= before && timestamp <= after,
        "默认 SystemClock 时间戳 {timestamp} 应落在 [{before}, {after}]"
    );
}

#[test]
fn fixed_clock_u64_max_flows_through_text_and_json_without_panic() {
    let clock: Arc<dyn Clock> = Arc::new(FixedClock::new(u64::MAX));

    let mut text = Vec::new();
    {
        let logger = LogConfig::new(LogLevelFilter::Info, LogFormat::Text)
            .build_logger_with_clock(&mut text, Arc::clone(&clock));
        logger.info("clock", "max").unwrap();
    }
    assert_eq!(
        String::from_utf8(text).unwrap(),
        "584556019-04-03T14:25:51.615Z info clock: max\n"
    );

    let mut json = Vec::new();
    {
        let logger = LogConfig::new(LogLevelFilter::Info, LogFormat::Json)
            .build_logger_with_clock(&mut json, Arc::clone(&clock));
        logger.info("clock", "max").unwrap();
    }
    let output = String::from_utf8(json).unwrap();
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["timestamp_ms"].as_u64(), Some(u64::MAX));
    assert_eq!(value["message"], "max");
}

#[test]
fn clock_trait_objects_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync + ?Sized>() {}

    assert_send_sync::<dyn Clock>();
    assert_send_sync::<FixedClock>();
    assert_send_sync::<SystemClock>();
}
