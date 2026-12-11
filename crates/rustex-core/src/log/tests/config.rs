//! 日志配置与 Config 模块集成测试。

use std::sync::Arc;

use serde_json::{Value, json};

use crate::{
    clock::FixedClock,
    config::ConfigSchema,
    log::{
        FormatSink, JsonSink, LogConfig, LogFormat, LogLevel, LogLevelFilter, LogRecord, LogSink,
        Logger, TextSink,
    },
};

use super::support::SharedBuffer;

fn record<'a>(target: &'a str, message: &'a str) -> LogRecord<'a> {
    LogRecord::new(0, LogLevel::Info, target, message)
}

#[test]
fn log_config_defaults_to_info_and_text() {
    let config = LogConfig::default();

    assert_eq!(config.level, LogLevelFilter::Info);
    assert_eq!(config.format, LogFormat::Text);
    assert_eq!(
        serde_json::from_str::<LogConfig>("{}").unwrap(),
        LogConfig::default()
    );
    assert_eq!(
        LogConfig::new(LogLevelFilter::Warn, LogFormat::Json),
        LogConfig {
            level: LogLevelFilter::Warn,
            format: LogFormat::Json,
        }
    );
}

#[test]
fn log_config_deserializes_lowercase_names() {
    let config: LogConfig = serde_json::from_str(r#"{"level":"debug","format":"json"}"#).unwrap();

    assert_eq!(config.level, LogLevelFilter::Debug);
    assert_eq!(config.format, LogFormat::Json);
    assert!(serde_json::from_str::<LogConfig>(r#"{"level":"DEBUG"}"#).is_err());
}

#[test]
fn log_config_rejects_unknown_fields() {
    let error = serde_json::from_str::<LogConfig>(r#"{"extra":1}"#).unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn log_config_builds_text_logger() {
    let buffer = SharedBuffer::default();
    let config = LogConfig::new(LogLevelFilter::Info, LogFormat::Text);
    let logger = config.build_logger(buffer.clone());

    logger.log_at(0, LogLevel::Info, "demo", "hello").unwrap();
    logger
        .log_at(0, LogLevel::Trace, "demo", "filtered")
        .unwrap();

    assert_eq!(
        buffer.contents(),
        "1970-01-01T00:00:00.000Z info demo: hello\n"
    );
}

#[test]
fn log_config_builds_json_logger() {
    let buffer = SharedBuffer::default();
    let config = LogConfig::new(LogLevelFilter::Info, LogFormat::Json);
    let logger = config.build_logger(buffer.clone());

    logger.log_at(0, LogLevel::Info, "demo", "hello").unwrap();

    let value: Value = serde_json::from_str(buffer.contents().trim_end()).unwrap();
    assert_eq!(value["level"], "info");
    assert_eq!(value["target"], "demo");
    assert_eq!(value["message"], "hello");
}

#[test]
fn log_config_builds_logger_with_injected_clock() {
    let buffer = SharedBuffer::default();
    let config = LogConfig::new(LogLevelFilter::Debug, LogFormat::Text);
    let clock = Arc::new(FixedClock::new(99));
    let logger = config.build_logger_with_clock(buffer.clone(), clock);

    logger.debug("demo", "hello").unwrap();

    assert_eq!(
        buffer.contents(),
        "1970-01-01T00:00:00.099Z debug demo: hello\n"
    );
}

#[test]
fn log_config_schema_accepts_defaults_and_rejects_invalid_values() {
    let schema = ConfigSchema::for_type::<LogConfig>().unwrap();

    assert!(schema.validate(&json!({})).is_ok());
    assert!(schema.validate(&json!({ "level": "debug" })).is_ok());
    assert!(schema.validate(&json!({ "format": "json" })).is_ok());
    assert!(
        schema
            .validate(&json!({ "level": "debug", "format": "json" }))
            .is_ok()
    );

    assert!(schema.validate(&json!({ "level": "verbose" })).is_err());
    assert!(schema.validate(&json!({ "format": "yaml" })).is_err());
    assert!(schema.validate(&json!({ "extra": 1 })).is_err());
}

#[test]
fn log_format_names_are_stable() {
    assert_eq!(LogFormat::Text.as_str(), "text");
    assert_eq!(LogFormat::Json.as_str(), "json");
    assert_eq!(LogFormat::Text.to_string(), "text");
    assert_eq!(LogFormat::default(), LogFormat::Text);
    assert_eq!(serde_json::to_string(&LogFormat::Json).unwrap(), "\"json\"");
}

#[test]
fn format_sink_dispatches_text_and_json() {
    let text = FormatSink::new(LogFormat::Text, Vec::new());
    assert_eq!(text.format(), LogFormat::Text);
    text.emit(&record("demo", "hello")).unwrap();
    assert!(
        String::from_utf8(text.into_inner())
            .unwrap()
            .starts_with("1970-01-01T00:00:00.000Z info demo: ")
    );

    let json = FormatSink::new(LogFormat::Json, Vec::new());
    assert_eq!(json.format(), LogFormat::Json);
    json.emit(&record("demo", "hello")).unwrap();
    assert!(
        String::from_utf8(json.into_inner())
            .unwrap()
            .starts_with("{\"timestamp_ms\":0,")
    );
}

#[test]
fn format_sink_into_inner_returns_writer() {
    let sink = FormatSink::new(LogFormat::Text, SharedBuffer::default());

    let writer = sink.into_inner();

    assert!(writer.contents().is_empty());
}

#[test]
fn logger_from_config_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<Logger<FormatSink<Vec<u8>>>>();
    assert_send_sync::<Logger<TextSink<Vec<u8>>>>();
    assert_send_sync::<Logger<JsonSink<Vec<u8>>>>();
}
