//! 输出格式、转义与错误传播的端到端测试。

use rustex_core::{
    error::ErrorCodeProvider,
    log::{
        JsonSink, LogConfig, LogError, LogErrorCode, LogFormat, LogLevel, LogLevelFilter, LogSink,
        Logger, TextSink,
    },
};
use serde_json::Value;

use crate::support::{FailingWriter, SharedBuffer};

fn render_text() -> String {
    let buffer = SharedBuffer::default();
    let logger = LogConfig::new(LogLevelFilter::Info, LogFormat::Text).build_logger(buffer.clone());
    logger.log_at(0, LogLevel::Info, "demo", "same").unwrap();
    buffer.contents()
}

fn render_json() -> String {
    let buffer = SharedBuffer::default();
    let logger = LogConfig::new(LogLevelFilter::Info, LogFormat::Json).build_logger(buffer.clone());
    logger.log_at(0, LogLevel::Info, "demo", "same").unwrap();
    buffer.contents()
}

#[test]
fn text_and_json_outputs_are_deterministic() {
    assert_eq!(render_text(), render_text());
    assert_eq!(render_json(), render_json());
    assert_eq!(render_text(), "1970-01-01T00:00:00.000Z info demo: same\n");
}

#[test]
fn unicode_and_control_characters_are_preserved_in_json() {
    let buffer = SharedBuffer::default();
    let sink = JsonSink::new(buffer.clone());
    let target = "模块\n::日志";
    let message = "你好 🚀\n\t\"quoted\"\\end\u{0000}\u{0085}";

    sink.emit(&rustex_core::log::LogRecord::new(
        0,
        LogLevel::Info,
        target,
        message,
    ))
    .unwrap();

    let output = buffer.contents();
    assert_eq!(output.matches('\n').count(), 1);
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["target"], target);
    assert_eq!(value["message"], message);
}

#[test]
fn control_characters_never_create_extra_text_lines() {
    let buffer = SharedBuffer::default();
    let sink = TextSink::new(buffer.clone());
    let message = "line1\nline2\rline3\tcontrol\u{0000}\u{0085}";

    sink.emit(&rustex_core::log::LogRecord::new(
        0,
        LogLevel::Info,
        "demo",
        message,
    ))
    .unwrap();

    let output = buffer.contents();
    assert_eq!(output.matches('\n').count(), 1);
    assert!(!output.contains('\r'));
    assert!(output.contains("\\n"));
    assert!(output.contains("\\r"));
    assert!(output.contains("\\t"));
    assert!(output.contains("\\u{0}"));
    assert!(output.contains("\\u{85}"));
}

#[test]
fn writer_failure_surfaces_structured_error() {
    let logger = Logger::new(LogLevelFilter::Info, TextSink::new(FailingWriter));

    let error = logger
        .log_at(0, LogLevel::Info, "demo", "hello")
        .unwrap_err();

    assert_eq!(error.code(), LogErrorCode::Write);
    assert_eq!(error.sink(), "text");
    assert_eq!(error.error_code().as_str(), "LOG_WRITE");
    assert!(error.to_string().contains("write failed"));
    match error {
        LogError::Write { source, .. } => {
            assert_eq!(source.kind(), std::io::ErrorKind::BrokenPipe);
        }
        other => panic!("期望 Write 错误，实际为 {other:?}"),
    }
}

#[test]
fn format_sink_dispatches_text_and_json() {
    let text_buffer = SharedBuffer::default();
    let text_logger =
        LogConfig::new(LogLevelFilter::Info, LogFormat::Text).build_logger(text_buffer.clone());
    text_logger
        .log_at(0, LogLevel::Info, "demo", "hello")
        .unwrap();
    assert!(text_buffer.contents().contains(" info demo: hello"));

    let json_buffer = SharedBuffer::default();
    let json_logger =
        LogConfig::new(LogLevelFilter::Info, LogFormat::Json).build_logger(json_buffer.clone());
    json_logger
        .log_at(0, LogLevel::Info, "demo", "hello")
        .unwrap();
    let value: Value = serde_json::from_str(json_buffer.contents().trim_end()).unwrap();
    assert_eq!(value["level"], "info");
}
