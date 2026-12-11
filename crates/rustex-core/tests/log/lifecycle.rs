//! 日志生命周期端到端测试：过滤器矩阵、`log_record`、自定义 Sink、Debug 与锁恢复。

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use rustex_core::log::{
    FormatSink, JsonSink, LogConfig, LogFormat, LogLevel, LogLevelFilter, LogRecord, LogSink,
    Logger, TextSink,
};
use serde_json::Value;

use crate::support::{CountingSink, PanicOnceWriter, SharedBuffer};

fn record() -> LogRecord<'static> {
    LogRecord::new(0, LogLevel::Info, "demo", "hello")
}

#[test]
fn config_filter_matrix_controls_all_convenience_methods() {
    let cases = [
        (LogLevelFilter::Off, Vec::new()),
        (LogLevelFilter::Trace, LogLevel::ALL.to_vec()),
        (LogLevelFilter::Debug, LogLevel::ALL[1..].to_vec()),
        (LogLevelFilter::Info, LogLevel::ALL[2..].to_vec()),
        (LogLevelFilter::Warn, LogLevel::ALL[3..].to_vec()),
        (LogLevelFilter::Error, LogLevel::ALL[4..].to_vec()),
    ];

    for (filter, expected_levels) in cases {
        let buffer = SharedBuffer::default();
        let logger = LogConfig::new(filter, LogFormat::Text).build_logger(buffer.clone());

        logger.trace("matrix", "trace").unwrap();
        logger.debug("matrix", "debug").unwrap();
        logger.info("matrix", "info").unwrap();
        logger.warn("matrix", "warn").unwrap();
        logger.error("matrix", "error").unwrap();

        let lines = buffer.lines();
        assert_eq!(
            lines.len(),
            expected_levels.len(),
            "过滤器 {filter} 输出数量不符"
        );
        for (line, level) in lines.iter().zip(expected_levels) {
            assert!(
                line.ends_with(&format!(" {level} matrix: {level}")),
                "过滤器 {filter} 的输出行不符：{line}"
            );
        }
    }
}

#[test]
fn logger_reports_filter_and_enabled_levels() {
    let logger = Logger::new(LogLevelFilter::Warn, TextSink::new(Vec::new()));

    assert_eq!(logger.min_level(), LogLevelFilter::Warn);
    let enabled: Vec<LogLevel> = LogLevel::ALL
        .into_iter()
        .filter(|level| logger.is_enabled(*level))
        .collect();
    assert_eq!(enabled, [LogLevel::Warn, LogLevel::Error]);
}

#[test]
fn log_record_preserves_fields_through_builtin_sinks() {
    let record = LogRecord::new(
        1_709_210_096_789,
        LogLevel::Warn,
        "模块::时钟",
        "line1\nline2 🚀",
    );

    let text_buffer = SharedBuffer::default();
    {
        let logger = Logger::new(LogLevelFilter::Trace, TextSink::new(text_buffer.clone()));
        logger.log_record(&record).unwrap();
    }
    assert_eq!(
        text_buffer.contents(),
        "2024-02-29T12:34:56.789Z warn 模块::时钟: line1\\nline2 🚀\n"
    );

    let json_buffer = SharedBuffer::default();
    {
        let logger = Logger::new(LogLevelFilter::Trace, JsonSink::new(json_buffer.clone()));
        logger.log_record(&record).unwrap();
    }
    let output = json_buffer.contents();
    assert_eq!(output.matches('\n').count(), 1);
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["timestamp_ms"].as_u64(), Some(1_709_210_096_789));
    assert_eq!(value["level"], "warn");
    assert_eq!(value["target"], "模块::时钟");
    assert_eq!(value["message"], "line1\nline2 🚀");
}

#[test]
fn custom_sinks_are_supported_through_arc_and_box() {
    let arc_sink = Arc::new(CountingSink::default());
    let arc_logger = Logger::new(LogLevelFilter::Info, Arc::clone(&arc_sink));
    arc_logger.info("custom", "arc").unwrap();
    assert_eq!(arc_sink.calls(), 1);

    let boxed_sink = Arc::new(CountingSink::default());
    let box_logger = Logger::new(LogLevelFilter::Info, Box::new(Arc::clone(&boxed_sink)));
    box_logger.info("custom", "box").unwrap();
    assert_eq!(boxed_sink.calls(), 1);
}

#[test]
fn debug_output_is_stable_and_does_not_expose_writer() {
    let text = TextSink::new(SharedBuffer::default());
    let json = JsonSink::new(SharedBuffer::default());
    let format_sink = FormatSink::new(LogFormat::Text, SharedBuffer::default());
    let logger = Logger::new(LogLevelFilter::Warn, TextSink::new(SharedBuffer::default()));

    assert_eq!(format!("{text:?}"), "TextSink { .. }");
    assert_eq!(format!("{json:?}"), "JsonSink { .. }");
    let format_debug = format!("{format_sink:?}");
    assert!(format_debug.contains("TextSink { .. }"), "{format_debug}");

    let logger_debug = format!("{logger:?}");
    assert!(logger_debug.contains("Logger"), "{logger_debug}");
    assert!(logger_debug.contains("min_level"), "{logger_debug}");
    assert!(logger_debug.contains("Warn"), "{logger_debug}");
}

#[test]
fn filtered_records_never_touch_sink() {
    let logger = Logger::new(LogLevelFilter::Off, TextSink::new(PanicOnceWriter::new()));

    for level in LogLevel::ALL {
        logger
            .log(level, "filter", "must not be written")
            .expect("被过滤的记录必须直接返回 Ok");
    }
}

#[test]
fn poisoned_sinks_can_return_their_writer_without_panic() {
    let text = TextSink::new(PanicOnceWriter::new());
    let first = catch_unwind(AssertUnwindSafe(|| text.emit(&record())));
    assert!(first.is_err(), "首次写入应按预期 panic");
    assert!(text.into_inner().into_bytes().is_empty());

    let json = JsonSink::new(PanicOnceWriter::new());
    let first = catch_unwind(AssertUnwindSafe(|| json.emit(&record())));
    assert!(first.is_err(), "首次写入应按预期 panic");
    assert!(json.into_inner().into_bytes().is_empty());
}

#[test]
fn poisoned_json_writer_recovers_on_next_emit() {
    let sink = JsonSink::new(PanicOnceWriter::new());
    let first = catch_unwind(AssertUnwindSafe(|| sink.emit(&record())));
    assert!(first.is_err(), "首次写入应按预期 panic");

    sink.emit(&LogRecord::new(0, LogLevel::Info, "poison", "second"))
        .expect("互斥锁中毒后应恢复并继续写入");

    let output = String::from_utf8(sink.into_inner().into_bytes()).unwrap();
    assert_eq!(output.matches('\n').count(), 1);
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["target"], "poison");
    assert_eq!(value["message"], "second");
}

#[test]
fn format_sink_dispatches_inner_format_and_returns_writer() {
    let text = FormatSink::new(LogFormat::Text, Vec::new());
    assert_eq!(text.format(), LogFormat::Text);
    text.emit(&record()).unwrap();
    assert!(
        String::from_utf8(text.into_inner())
            .unwrap()
            .starts_with("1970-01-01T00:00:00.000Z info demo: hello")
    );

    let json = FormatSink::new(LogFormat::Json, Vec::new());
    assert_eq!(json.format(), LogFormat::Json);
    json.emit(&record()).unwrap();
    assert!(
        String::from_utf8(json.into_inner())
            .unwrap()
            .starts_with("{\"timestamp_ms\":0,")
    );
}
