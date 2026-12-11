//! Logger 过滤、时钟与调度测试。

use std::sync::Arc;

use crate::log::{LogError, LogLevel, LogLevelFilter, LogRecord, Logger, TextSink};

use super::support::{CountingClock, CountingSink, FailingSink, OwnedRecord};

#[test]
fn filtered_records_do_not_reach_sink() {
    let sink = Arc::new(CountingSink::default());
    let logger = Logger::new(LogLevelFilter::Info, Arc::clone(&sink));

    logger.log_at(0, LogLevel::Trace, "t", "trace").unwrap();
    logger.log_at(0, LogLevel::Debug, "t", "debug").unwrap();

    assert_eq!(sink.calls(), 0);
    assert!(sink.records().is_empty());
}

#[test]
fn enabled_records_reach_sink_exactly_once() {
    let sink = Arc::new(CountingSink::default());
    let logger = Logger::new(LogLevelFilter::Info, Arc::clone(&sink));

    logger
        .log_at(1_234, LogLevel::Warn, "app::worker", "job failed")
        .unwrap();

    assert_eq!(sink.calls(), 1);
    assert_eq!(
        sink.records(),
        vec![OwnedRecord {
            timestamp_ms: 1_234,
            level: LogLevel::Warn,
            target: "app::worker".to_owned(),
            message: "job failed".to_owned(),
        }]
    );
}

#[test]
fn sink_errors_are_propagated_unchanged() {
    let logger = Logger::new(LogLevelFilter::Trace, FailingSink);

    let error = logger.info("demo", "hello").unwrap_err();

    match error {
        LogError::Write { sink, source } => {
            assert_eq!(sink, "test");
            assert_eq!(source.to_string(), "sink failed");
        }
        other => panic!("期望 Write 错误，实际为 {other:?}"),
    }
}

#[test]
fn disabled_log_does_not_read_clock() {
    let clock = Arc::new(CountingClock::new(42));
    let sink = Arc::new(CountingSink::default());
    let logger = Logger::with_clock(LogLevelFilter::Off, Arc::clone(&sink), clock.clone());

    logger.error("demo", "not logged").unwrap();

    assert_eq!(clock.calls(), 0);
    assert_eq!(sink.calls(), 0);
}

#[test]
fn enabled_log_reads_clock_exactly_once() {
    let clock = Arc::new(CountingClock::new(42));
    let sink = Arc::new(CountingSink::default());
    let logger = Logger::with_clock(LogLevelFilter::Info, Arc::clone(&sink), clock.clone());

    logger.info("demo", "hello").unwrap();

    assert_eq!(clock.calls(), 1);
    assert_eq!(sink.calls(), 1);
    assert_eq!(sink.records()[0].timestamp_ms, 42);
}

#[test]
fn log_at_uses_supplied_timestamp() {
    let clock = Arc::new(CountingClock::new(42));
    let sink = Arc::new(CountingSink::default());
    let logger = Logger::with_clock(LogLevelFilter::Trace, Arc::clone(&sink), clock.clone());

    logger.log_at(7, LogLevel::Info, "demo", "hello").unwrap();

    assert_eq!(clock.calls(), 0);
    assert_eq!(sink.records()[0].timestamp_ms, 7);
}

#[test]
fn log_record_preserves_record() {
    let sink = Arc::new(CountingSink::default());
    let logger = Logger::new(LogLevelFilter::Trace, Arc::clone(&sink));
    let record = LogRecord::new(u64::MAX, LogLevel::Error, "raw", "message");

    logger.log_record(&record).unwrap();

    assert_eq!(
        sink.records(),
        vec![OwnedRecord {
            timestamp_ms: u64::MAX,
            level: LogLevel::Error,
            target: "raw".to_owned(),
            message: "message".to_owned(),
        }]
    );
}

#[test]
fn convenience_methods_use_expected_levels() {
    let sink = Arc::new(CountingSink::default());
    let logger = Logger::new(LogLevelFilter::Trace, Arc::clone(&sink));

    logger.trace("t", "trace").unwrap();
    logger.debug("t", "debug").unwrap();
    logger.info("t", "info").unwrap();
    logger.warn("t", "warn").unwrap();
    logger.error("t", "error").unwrap();

    let levels: Vec<LogLevel> = sink
        .records()
        .into_iter()
        .map(|record| record.level)
        .collect();
    assert_eq!(levels, LogLevel::ALL.to_vec());
}

#[test]
fn is_enabled_matches_filter() {
    let logger = Logger::new(LogLevelFilter::Warn, TextSink::new(Vec::new()));

    assert_eq!(logger.min_level(), LogLevelFilter::Warn);
    assert!(!logger.is_enabled(LogLevel::Info));
    assert!(logger.is_enabled(LogLevel::Warn));
    assert!(logger.is_enabled(LogLevel::Error));
}

#[test]
fn logger_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<Logger<TextSink<Vec<u8>>>>();
}

#[test]
fn arc_sink_is_forwarded() {
    let sink = Arc::new(CountingSink::default());
    let logger = Logger::new(LogLevelFilter::Trace, Arc::clone(&sink));

    logger.log_at(0, LogLevel::Info, "t", "m").unwrap();

    assert_eq!(sink.calls(), 1);
}
