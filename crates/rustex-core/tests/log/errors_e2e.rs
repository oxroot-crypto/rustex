//! 日志错误路径端到端测试：所有入口的写 / flush 失败、错误码、根因与恢复能力。

use std::{io, str::FromStr};

use rustex_core::{
    error::{ErrorCode, ErrorCodeProvider},
    log::{
        FormatSink, JsonSink, LogError, LogErrorCode, LogFormat, LogLevel, LogLevelFilter,
        LogRecord, LogSink, Logger, TextSink,
    },
};
use serde_json::Value;

use crate::support::{FailOnceWriter, FailingWriter, FlushFailingWriter};

fn record() -> LogRecord<'static> {
    LogRecord::new(0, LogLevel::Info, "demo", "hello")
}

fn assert_write_error(error: &LogError, expected_sink: &str, expected_kind: io::ErrorKind) {
    assert_eq!(error.code(), LogErrorCode::Write);
    assert_eq!(error.sink(), expected_sink);
    assert_eq!(error.error_code().as_str(), "LOG_WRITE");

    let source = std::error::Error::source(&error).expect("写错误必须暴露根因");
    let io_error = source
        .downcast_ref::<io::Error>()
        .expect("写错误根因必须是 io::Error");
    assert_eq!(io_error.kind(), expected_kind);
}

#[test]
fn all_text_entry_points_propagate_write_errors() {
    let logger = Logger::new(LogLevelFilter::Trace, TextSink::new(FailingWriter));
    let record = record();

    let results = [
        logger.log(LogLevel::Info, "demo", "hello"),
        logger.trace("demo", "hello"),
        logger.debug("demo", "hello"),
        logger.info("demo", "hello"),
        logger.warn("demo", "hello"),
        logger.error("demo", "hello"),
        logger.log_at(0, LogLevel::Info, "demo", "hello"),
        logger.log_record(&record),
    ];

    for result in results {
        let error = result.expect_err("写入器失败时入口必须返回错误");
        assert_write_error(&error, "text", io::ErrorKind::BrokenPipe);
    }
}

#[test]
fn text_flush_failure_is_structured() {
    let logger = Logger::new(LogLevelFilter::Info, TextSink::new(FlushFailingWriter));

    let error = logger
        .info("demo", "hello")
        .expect_err("flush 失败必须返回错误");

    assert_write_error(&error, "text", io::ErrorKind::Other);
    assert!(error.to_string().contains("flush failed"));
}

#[test]
fn json_write_and_flush_failures_are_structured() {
    let write_logger = Logger::new(LogLevelFilter::Info, JsonSink::new(FailingWriter));
    let error = write_logger
        .info("demo", "hello")
        .expect_err("写入失败必须返回错误");
    assert_write_error(&error, "json", io::ErrorKind::BrokenPipe);

    let flush_logger = Logger::new(LogLevelFilter::Info, JsonSink::new(FlushFailingWriter));
    let error = flush_logger
        .info("demo", "hello")
        .expect_err("flush 失败必须返回错误");
    assert_write_error(&error, "json", io::ErrorKind::Other);
    assert!(error.to_string().contains("flush failed"));
}

#[test]
fn format_sink_reports_the_selected_backend() {
    for (format, expected_sink) in [(LogFormat::Text, "text"), (LogFormat::Json, "json")] {
        let sink = FormatSink::new(format, FailingWriter);
        let error = sink.emit(&record()).expect_err("写入失败必须返回错误");
        assert_write_error(&error, expected_sink, io::ErrorKind::BrokenPipe);
    }
}

#[test]
fn sinks_remain_usable_after_transient_write_failure() {
    let text = TextSink::new(FailOnceWriter::new());
    assert!(text.emit(&record()).is_err());
    text.emit(&record()).expect("瞬时错误后应能继续写入");
    assert_eq!(
        String::from_utf8(text.into_inner().into_bytes()).unwrap(),
        "1970-01-01T00:00:00.000Z info demo: hello\n"
    );

    let json = JsonSink::new(FailOnceWriter::new());
    assert!(json.emit(&record()).is_err());
    json.emit(&record()).expect("瞬时错误后应能继续写入");
    let output = String::from_utf8(json.into_inner().into_bytes()).unwrap();
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["message"], "hello");
}

#[test]
fn error_code_conversions_are_stable_for_every_category() {
    let cases = [
        (LogErrorCode::Write, "LOG_WRITE"),
        (LogErrorCode::Serialize, "LOG_SERIALIZE"),
        (LogErrorCode::ParseLevel, "LOG_PARSE_LEVEL"),
    ];

    for (code, expected) in cases {
        assert_eq!(code.as_str(), expected);
        assert_eq!(code.to_string(), expected);
        assert_eq!(code.error_code().as_str(), expected);
        assert_eq!(ErrorCode::from(code).as_str(), expected);
    }
}

#[test]
fn invalid_level_inputs_return_stable_parse_errors() {
    for input in ["", " ", "verbose", "info level", "INFO!"] {
        let level_error = LogLevel::from_str(input).expect_err("非法级别必须被拒绝");
        assert_eq!(level_error.input(), input);
        assert_eq!(level_error.code(), LogErrorCode::ParseLevel);
        assert_eq!(level_error.error_code().as_str(), "LOG_PARSE_LEVEL");

        let filter_error = LogLevelFilter::from_str(input).expect_err("非法过滤器必须被拒绝");
        assert_eq!(filter_error.input(), input);
        assert_eq!(filter_error.code(), LogErrorCode::ParseLevel);
        assert_eq!(filter_error.error_code().as_str(), "LOG_PARSE_LEVEL");
    }
}
