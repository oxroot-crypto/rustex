//! 文本 Sink 测试。

use std::{
    io::{self, Write},
    panic::{AssertUnwindSafe, catch_unwind},
};

use crate::{
    error::ErrorCodeProvider,
    log::{LogError, LogErrorCode, LogLevel, LogRecord, LogSink, TextSink},
};

use super::support::{FailingWriter, SharedBuffer, TrackingWriter};

fn record<'a>(target: &'a str, message: &'a str) -> LogRecord<'a> {
    LogRecord::new(0, LogLevel::Info, target, message)
}

#[test]
fn text_sink_writes_exact_line() {
    let sink = TextSink::new(Vec::new());

    sink.emit(&record("demo", "hello")).unwrap();

    assert_eq!(
        String::from_utf8(sink.into_inner()).unwrap(),
        "1970-01-01T00:00:00.000Z info demo: hello\n"
    );
}

#[test]
fn text_sink_escapes_control_characters() {
    let sink = TextSink::new(Vec::new());

    sink.emit(&record("a\nb", "c\rd\te\\f\u{0}g")).unwrap();

    assert_eq!(
        String::from_utf8(sink.into_inner()).unwrap(),
        "1970-01-01T00:00:00.000Z info a\\nb: c\\rd\\te\\\\f\\u{0}g\n"
    );
}

#[test]
fn text_sink_preserves_unicode() {
    let sink = TextSink::new(Vec::new());

    sink.emit(&record("模块::日志", "你好 🚀 café")).unwrap();

    assert_eq!(
        String::from_utf8(sink.into_inner()).unwrap(),
        "1970-01-01T00:00:00.000Z info 模块::日志: 你好 🚀 café\n"
    );
}

#[test]
fn text_sink_flushes_after_each_record() {
    let writer = TrackingWriter::default();
    let sink = TextSink::new(writer.clone());

    sink.emit(&record("demo", "first")).unwrap();
    sink.emit(&record("demo", "second")).unwrap();

    assert_eq!(writer.flush_count(), 2);
    assert_eq!(writer.contents().lines().count(), 2);
}

#[test]
fn text_sink_returns_write_error() {
    let sink = TextSink::new(FailingWriter {
        fail_write: true,
        fail_flush: false,
    });

    let error = sink.emit(&record("demo", "hello")).unwrap_err();

    match error {
        LogError::Write { sink, source } => {
            assert_eq!(sink, "text");
            assert_eq!(source.kind(), io::ErrorKind::BrokenPipe);
        }
        other => panic!("期望 Write 错误，实际为 {other:?}"),
    }
}

#[test]
fn text_sink_returns_flush_error() {
    let sink = TextSink::new(FailingWriter {
        fail_write: false,
        fail_flush: true,
    });

    let error = sink.emit(&record("demo", "hello")).unwrap_err();

    assert_eq!(error.code(), LogErrorCode::Write);
    assert_eq!(error.sink(), "text");
    assert_eq!(error.error_code().as_str(), "LOG_WRITE");
    assert!(error.to_string().contains("flush failed"));
}

#[test]
fn text_sink_recovers_from_poisoned_writer() {
    struct PanicOnceWriter {
        bytes: Vec<u8>,
        panicked: bool,
    }

    impl Write for PanicOnceWriter {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            if !self.panicked {
                self.panicked = true;
                panic!("模拟写入器 panic");
            }
            self.bytes.extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let sink = TextSink::new(PanicOnceWriter {
        bytes: Vec::new(),
        panicked: false,
    });
    let result = catch_unwind(AssertUnwindSafe(|| sink.emit(&record("demo", "first"))));
    assert!(result.is_err());

    sink.emit(&record("demo", "second")).unwrap();

    let writer = sink.into_inner();
    assert_eq!(
        String::from_utf8(writer.bytes).unwrap(),
        "1970-01-01T00:00:00.000Z info demo: second\n"
    );
}

#[test]
fn text_sink_into_inner_returns_writer() {
    let sink = TextSink::new(SharedBuffer::default());

    sink.emit(&record("demo", "hello")).unwrap();

    assert_eq!(
        sink.into_inner().contents(),
        "1970-01-01T00:00:00.000Z info demo: hello\n"
    );
}

#[test]
fn text_sink_output_is_deterministic() {
    let first = TextSink::new(Vec::new());
    let second = TextSink::new(Vec::new());
    let record = record("demo", "same");

    first.emit(&record).unwrap();
    second.emit(&record).unwrap();

    assert_eq!(first.into_inner(), second.into_inner());
}

#[test]
fn built_in_sinks_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<TextSink<Vec<u8>>>();
    assert_send_sync::<TextSink<SharedBuffer>>();
}
