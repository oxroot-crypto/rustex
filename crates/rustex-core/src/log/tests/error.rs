//! 错误类型与稳定错误码测试。

use std::{error::Error as _, io};

use crate::{
    error::{ErrorCode, ErrorCodeProvider},
    log::{LogError, LogErrorCode, ParseLogLevelError},
};

#[test]
fn error_codes_are_stable() {
    let cases = [
        (LogErrorCode::Write, "LOG_WRITE"),
        (LogErrorCode::Serialize, "LOG_SERIALIZE"),
        (LogErrorCode::ParseLevel, "LOG_PARSE_LEVEL"),
    ];

    for (code, expected) in cases {
        assert_eq!(code.as_str(), expected);
        assert_eq!(code.to_string(), expected);
        assert_eq!(ErrorCode::from(code), ErrorCode::new(expected));
        assert_eq!(code.error_code().as_str(), expected);
    }
}

#[test]
fn error_code_provider_matches_category() {
    let error = LogError::Write {
        sink: "text",
        source: io::Error::other("boom"),
    };

    assert_eq!(error.code(), LogErrorCode::Write);
    assert_eq!(error.error_code().as_str(), "LOG_WRITE");

    let serialize = LogError::Serialize {
        sink: "json",
        source: serde_json::from_str::<i32>("not json").unwrap_err(),
    };
    assert_eq!(serialize.code(), LogErrorCode::Serialize);
    assert_eq!(serialize.error_code().as_str(), "LOG_SERIALIZE");
}

#[test]
fn write_error_display_includes_sink_and_root_cause() {
    let error = LogError::Write {
        sink: "text",
        source: io::Error::other("disk full"),
    };

    assert_eq!(error.sink(), "text");
    assert_eq!(error.to_string(), "写入日志失败（sink=text）：disk full");
}

#[test]
fn write_error_exposes_io_source() {
    let error = LogError::Write {
        sink: "text",
        source: io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"),
    };

    let source = error.source().expect("Write 错误必须暴露根因");
    assert_eq!(source.to_string(), "pipe closed");
}

#[test]
fn serialize_error_exposes_serde_source() {
    let source = serde_json::from_str::<i32>("not json").unwrap_err();
    let error = LogError::Serialize {
        sink: "json",
        source,
    };

    assert_eq!(error.sink(), "json");
    assert!(error.to_string().contains("序列化日志失败"));
    assert!(error.source().is_some());
}

#[test]
fn log_error_code_display_matches_as_str() {
    for code in [
        LogErrorCode::Write,
        LogErrorCode::Serialize,
        LogErrorCode::ParseLevel,
    ] {
        assert_eq!(code.to_string(), code.as_str());
    }
}

#[test]
fn errors_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<LogError>();
    assert_send_sync::<LogErrorCode>();
    assert_send_sync::<ParseLogLevelError>();
}
