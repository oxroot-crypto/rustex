//! 日志公共 API 全链路测试：配置加载、格式分派与文件输出。

use std::{fs, fs::File, sync::Arc};

use rustex_core::{
    clock::FixedClock,
    config::{ConfigLoader, ConfigSchema},
    log::{JsonSink, LogConfig, LogFormat, LogLevel, LogLevelFilter, Logger, TextSink},
};
use serde_json::Value;

use crate::support::{SharedBuffer, TempFile};

#[test]
fn log_level_from_config_string_controls_output() {
    let schema = ConfigSchema::for_type::<LogConfig>().unwrap();
    let config: LogConfig = ConfigLoader::new(schema)
        .env("APP_", [("APP_LEVEL", "debug"), ("APP_FORMAT", "text")])
        .load()
        .unwrap();

    assert_eq!(config.level, LogLevelFilter::Debug);
    assert_eq!(config.format, LogFormat::Text);

    let buffer = SharedBuffer::default();
    let logger = config.build_logger(buffer.clone());

    logger.trace("demo", "trace").unwrap();
    logger.debug("demo", "debug").unwrap();
    logger.info("demo", "info").unwrap();

    let lines = buffer.lines();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].ends_with(" debug demo: debug"));
    assert!(lines[1].ends_with(" info demo: info"));
}

#[test]
fn logger_writes_enabled_levels_and_skips_disabled_levels() {
    let buffer = SharedBuffer::default();
    let logger = LogConfig::new(LogLevelFilter::Warn, LogFormat::Text).build_logger(buffer.clone());

    logger
        .log_at(0, LogLevel::Info, "demo", "filtered")
        .unwrap();
    logger.log_at(0, LogLevel::Warn, "demo", "warn").unwrap();
    logger.log_at(0, LogLevel::Error, "demo", "error").unwrap();

    let lines = buffer.lines();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].ends_with(" warn demo: warn"));
    assert!(lines[1].ends_with(" error demo: error"));
}

#[test]
fn log_config_loads_from_toml_and_builds_logger() {
    let file = TempFile::new("rustex-log.toml");
    fs::write(file.path(), "level = \"warn\"\nformat = \"json\"\n").unwrap();

    let schema = ConfigSchema::for_type::<LogConfig>().unwrap();
    let config: LogConfig = ConfigLoader::new(schema).file(file.path()).load().unwrap();
    assert_eq!(config.level, LogLevelFilter::Warn);
    assert_eq!(config.format, LogFormat::Json);

    let buffer = SharedBuffer::default();
    let logger = config.build_logger(buffer.clone());
    logger.info("demo", "filtered").unwrap();
    logger.warn("demo", "emitted").unwrap();

    let value: Value = serde_json::from_str(buffer.contents().trim_end()).unwrap();
    assert_eq!(value["level"], "warn");
    assert_eq!(value["message"], "emitted");
    assert_eq!(buffer.lines().len(), 1);
}

#[test]
fn text_sink_writes_to_file() {
    let file = TempFile::new("text.log");
    let writer = File::create(file.path()).unwrap();
    {
        let logger = Logger::new(LogLevelFilter::Info, TextSink::new(writer));
        logger
            .log_at(0, LogLevel::Info, "demo", "file output")
            .unwrap();
    }

    assert_eq!(
        file.read_to_string(),
        "1970-01-01T00:00:00.000Z info demo: file output\n"
    );
}

#[test]
fn json_sink_writes_to_file() {
    let file = TempFile::new("json.log");
    let writer = File::create(file.path()).unwrap();
    {
        let logger = Logger::new(LogLevelFilter::Info, JsonSink::new(writer));
        logger
            .log_at(0, LogLevel::Info, "demo", "file output")
            .unwrap();
    }

    let output = file.read_to_string();
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["timestamp_ms"], 0);
    assert_eq!(value["level"], "info");
    assert_eq!(value["message"], "file output");
}

#[test]
fn text_sink_writes_multiple_records_to_file_in_order() {
    let file = TempFile::new("multi-text.log");
    let writer = File::create(file.path()).unwrap();
    {
        let logger = Logger::new(LogLevelFilter::Trace, TextSink::new(writer));
        logger
            .log_at(1_000, LogLevel::Info, "file", "first")
            .unwrap();
        logger
            .log_at(2_000, LogLevel::Warn, "file", "second")
            .unwrap();
        logger
            .log_at(3_000, LogLevel::Error, "file", "third")
            .unwrap();
    }

    assert_eq!(
        file.read_to_string(),
        concat!(
            "1970-01-01T00:00:01.000Z info file: first\n",
            "1970-01-01T00:00:02.000Z warn file: second\n",
            "1970-01-01T00:00:03.000Z error file: third\n",
        )
    );
}

#[test]
fn json_sink_writes_multiple_records_to_file_in_order() {
    let file = TempFile::new("multi-json.log");
    let writer = File::create(file.path()).unwrap();
    {
        let logger = Logger::new(LogLevelFilter::Trace, JsonSink::new(writer));
        logger
            .log_at(1_000, LogLevel::Info, "file", "first")
            .unwrap();
        logger
            .log_at(2_000, LogLevel::Warn, "file", "second")
            .unwrap();
        logger
            .log_at(3_000, LogLevel::Error, "file", "third")
            .unwrap();
    }

    let output = file.read_to_string();
    let values: Vec<Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(values.len(), 3);
    assert_eq!(
        values
            .iter()
            .map(|value| value["timestamp_ms"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [1_000, 2_000, 3_000]
    );
    assert_eq!(
        values
            .iter()
            .map(|value| value["level"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["info", "warn", "error"]
    );
}

#[test]
fn logger_uses_injected_clock_for_convenience_methods() {
    let buffer = SharedBuffer::default();
    let config = LogConfig::new(LogLevelFilter::Debug, LogFormat::Text);
    let clock = Arc::new(FixedClock::new(1_234));
    let logger = config.build_logger_with_clock(buffer.clone(), clock);

    logger.debug("demo", "hello").unwrap();

    assert_eq!(
        buffer.contents(),
        "1970-01-01T00:00:01.234Z debug demo: hello\n"
    );
}
