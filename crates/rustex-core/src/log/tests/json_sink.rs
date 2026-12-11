//! JSON Lines Sink 测试。

use std::io;

use serde_json::Value;

use crate::{
    error::ErrorCodeProvider,
    log::{JsonSink, LogError, LogErrorCode, LogLevel, LogRecord, LogSink},
};

use super::support::{FailingWriter, SharedBuffer, TrackingWriter};

fn record<'a>(target: &'a str, message: &'a str) -> LogRecord<'a> {
    LogRecord::new(0, LogLevel::Info, target, message)
}

#[test]
fn json_sink_writes_exact_line() {
    let sink = JsonSink::new(Vec::new());

    sink.emit(&record("demo", "hello")).unwrap();

    assert_eq!(
        String::from_utf8(sink.into_inner()).unwrap(),
        "{\"timestamp_ms\":0,\"level\":\"info\",\"target\":\"demo\",\"message\":\"hello\"}\n"
    );
}

#[test]
fn json_sink_escapes_control_characters() {
    let sink = JsonSink::new(Vec::new());
    let message = "line\nnext\r\t\\\"quoted\"";
    let target = "a\nb";

    sink.emit(&record(target, message)).unwrap();

    let output = String::from_utf8(sink.into_inner()).unwrap();
    assert_eq!(output.lines().count(), 1);
    assert!(output.contains("\\n"));
    assert!(output.contains("\\r"));
    assert!(output.contains("\\t"));
    assert!(output.contains("\\\\"));

    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["target"], target);
    assert_eq!(value["message"], message);
}

#[test]
fn json_sink_preserves_unicode() {
    let sink = JsonSink::new(Vec::new());
    let message = "你好 🚀 café — Ελληνικά";
    let target = "模块::日志";

    sink.emit(&record(target, message)).unwrap();

    let output = String::from_utf8(sink.into_inner()).unwrap();
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["target"], target);
    assert_eq!(value["message"], message);
}

#[test]
fn json_sink_flushes_after_each_record() {
    let writer = TrackingWriter::default();
    let sink = JsonSink::new(writer.clone());

    sink.emit(&record("demo", "first")).unwrap();
    sink.emit(&record("demo", "second")).unwrap();

    assert_eq!(writer.flush_count(), 2);
    assert_eq!(writer.contents().lines().count(), 2);
}

#[test]
fn json_sink_returns_write_error() {
    let sink = JsonSink::new(FailingWriter {
        fail_write: true,
        fail_flush: false,
    });

    let error = sink.emit(&record("demo", "hello")).unwrap_err();

    match error {
        LogError::Write { sink, source } => {
            assert_eq!(sink, "json");
            assert_eq!(source.kind(), io::ErrorKind::BrokenPipe);
        }
        other => panic!("期望 Write 错误，实际为 {other:?}"),
    }
}

#[test]
fn json_sink_returns_flush_error() {
    let sink = JsonSink::new(FailingWriter {
        fail_write: false,
        fail_flush: true,
    });

    let error = sink.emit(&record("demo", "hello")).unwrap_err();

    assert_eq!(error.code(), LogErrorCode::Write);
    assert_eq!(error.sink(), "json");
    assert_eq!(error.error_code().as_str(), "LOG_WRITE");
    assert!(error.to_string().contains("flush failed"));
}

#[test]
fn json_sink_into_inner_returns_writer() {
    let sink = JsonSink::new(SharedBuffer::default());

    sink.emit(&record("demo", "hello")).unwrap();

    let value: Value = serde_json::from_str(sink.into_inner().contents().trim_end()).unwrap();
    assert_eq!(value["message"], "hello");
}

#[test]
fn json_sink_output_is_deterministic() {
    let first = JsonSink::new(Vec::new());
    let second = JsonSink::new(Vec::new());
    let record = record("demo", "same");

    first.emit(&record).unwrap();
    second.emit(&record).unwrap();

    assert_eq!(first.into_inner(), second.into_inner());
}

#[test]
fn json_sink_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<JsonSink<Vec<u8>>>();
    assert_send_sync::<JsonSink<SharedBuffer>>();
}
