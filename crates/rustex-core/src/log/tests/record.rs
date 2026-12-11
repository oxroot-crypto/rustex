//! 日志记录测试。

use crate::log::{LogLevel, LogRecord};

#[test]
fn record_preserves_fields() {
    let record = LogRecord::new(1_234, LogLevel::Warn, "app::worker", "job failed");

    assert_eq!(record.timestamp_ms(), 1_234);
    assert_eq!(record.level(), LogLevel::Warn);
    assert_eq!(record.target(), "app::worker");
    assert_eq!(record.message(), "job failed");
}

#[test]
fn record_is_copy_and_eq() {
    let record = LogRecord::new(0, LogLevel::Info, "t", "m");
    let copied = record;

    assert_eq!(record, copied);
    assert_eq!(record, LogRecord::new(0, LogLevel::Info, "t", "m"));
}

#[test]
fn record_accepts_empty_and_unicode_values() {
    let record = LogRecord::new(u64::MAX, LogLevel::Error, "", "错误 🚨\n第二行");

    assert_eq!(record.timestamp_ms(), u64::MAX);
    assert_eq!(record.target(), "");
    assert_eq!(record.message(), "错误 🚨\n第二行");
}
