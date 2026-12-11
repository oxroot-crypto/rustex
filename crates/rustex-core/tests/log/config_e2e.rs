//! 日志配置端到端测试：默认值、文件与环境变量分层、schema 拒绝与关闭过滤器。
//!
//! 全部通过 `rustex_core::config` 与 `rustex_core::log` 公共 API 驱动。

use std::{fs, sync::Arc};

use rustex_core::{
    config::{ConfigError, ConfigErrorCode, ConfigLoader, ConfigSchema},
    error::ErrorCodeProvider,
    log::{LogConfig, LogFormat, LogLevel, LogLevelFilter},
};
use serde_json::Value;

use crate::support::{CountingClock, SharedBuffer, TempFile};

fn log_schema() -> ConfigSchema {
    ConfigSchema::for_type::<LogConfig>().expect("LogConfig 应能生成 schema")
}

#[test]
fn empty_layers_use_documented_defaults() {
    let config: LogConfig = ConfigLoader::new(log_schema())
        .load()
        .expect("空配置应使用默认值");

    assert_eq!(config.level, LogLevelFilter::Info);
    assert_eq!(config.format, LogFormat::Text);
    assert_eq!(config, LogConfig::default());
}

#[test]
fn json_file_is_overridden_by_env_layer_and_builds_json_logger() {
    let file = TempFile::new("log-config.json");
    fs::write(file.path(), r#"{"level":"warn","format":"text"}"#).expect("应能写入 JSON 配置");

    let config: LogConfig = ConfigLoader::new(log_schema())
        .file(file.path())
        .env("APP_", [("APP_LEVEL", "debug"), ("APP_FORMAT", "json")])
        .load()
        .expect("后添加的环境变量层应覆盖文件层");

    assert_eq!(config.level, LogLevelFilter::Debug);
    assert_eq!(config.format, LogFormat::Json);

    let buffer = SharedBuffer::default();
    let logger = config.build_logger(buffer.clone());
    logger.trace("config", "trace").unwrap();
    logger.debug("config", "debug").unwrap();
    logger.info("config", "info").unwrap();

    let lines = buffer.lines();
    assert_eq!(lines.len(), 2, "trace 必须被 Debug 过滤器过滤");
    for (line, expected_level) in lines.iter().zip(["debug", "info"]) {
        let value: Value = serde_json::from_str(line).expect("每行应为合法 JSON");
        assert_eq!(value["level"], expected_level);
        assert_eq!(value["target"], "config");
        assert_eq!(value["message"], expected_level);
    }
}

#[test]
fn invalid_enum_names_are_rejected_on_env_path_with_stable_code() {
    let cases = [
        ("APP_LEVEL", "verbose", "/level"),
        ("APP_LEVEL", "INFO", "/level"),
        ("APP_FORMAT", "yaml", "/format"),
        ("APP_FORMAT", "JSON", "/format"),
    ];

    for (name, value, expected_pointer) in cases {
        let error = ConfigLoader::new(log_schema())
            .env("APP_", [(name, value)])
            .load::<LogConfig>()
            .expect_err("非法枚举值必须被 schema 拒绝");

        assert!(
            matches!(error, ConfigError::Validation { .. }),
            "{name}={value} 应产生 Validation 错误：{error:?}"
        );
        assert_eq!(error.code(), ConfigErrorCode::Validation);
        assert_eq!(error.error_code().as_str(), "CONFIG_VALIDATION");
        let violations = error.violations().expect("Validation 错误必须携带违规列表");
        assert!(
            violations
                .iter()
                .any(|violation| violation.instance_path() == expected_pointer),
            "{name}={value} 的违规路径应包含 {expected_pointer}：{violations:?}"
        );
    }
}

#[test]
fn invalid_format_from_toml_file_is_rejected_with_pointer() {
    let file = TempFile::new("log-invalid.toml");
    fs::write(file.path(), "format = \"yaml\"\n").expect("应能写入 TOML 配置");

    let error = ConfigLoader::new(log_schema())
        .file(file.path())
        .load::<LogConfig>()
        .expect_err("非法 format 必须被 schema 拒绝");

    assert_eq!(error.code(), ConfigErrorCode::Validation);
    let violations = error.violations().expect("Validation 错误必须携带违规列表");
    assert!(
        violations
            .iter()
            .any(|violation| violation.instance_path() == "/format"),
        "违规路径应指向 /format：{violations:?}"
    );
}

#[test]
fn unknown_fields_are_rejected_with_extra_property_pointer() {
    let file = TempFile::new("log-unknown.toml");
    fs::write(file.path(), "level = \"info\"\nextra = 1\n").expect("应能写入 TOML 配置");

    let error = ConfigLoader::new(log_schema())
        .file(file.path())
        .load::<LogConfig>()
        .expect_err("未知字段必须被 schema 拒绝");

    assert_eq!(error.code(), ConfigErrorCode::Validation);
    let violations = error.violations().expect("Validation 错误必须携带违规列表");
    assert!(
        violations
            .iter()
            .any(|violation| violation.instance_path() == "/extra"),
        "违规路径应指向 /extra：{violations:?}"
    );
}

#[test]
fn unknown_env_key_is_rejected_by_log_schema() {
    let error = ConfigLoader::new(log_schema())
        .env("APP_", [("APP_EXTRA", "1")])
        .load::<LogConfig>()
        .expect_err("未知环境变量键必须被拒绝");

    assert!(
        matches!(error, ConfigError::EnvMapping { .. }),
        "未知环境变量键应产生 EnvMapping 错误：{error:?}"
    );
    assert_eq!(error.error_code().as_str(), "CONFIG_ENV_MAPPING");
}

#[test]
fn off_filter_from_env_never_reads_clock_or_writes() {
    let config: LogConfig = ConfigLoader::new(log_schema())
        .env("APP_", [("APP_LEVEL", "off")])
        .load()
        .expect("off 是合法过滤器");

    let clock = Arc::new(CountingClock::new(1_234));
    let buffer = SharedBuffer::default();
    let logger = config.build_logger_with_clock(buffer.clone(), clock.clone());

    for level in LogLevel::ALL {
        logger.log(level, "config", level.as_str()).unwrap();
    }

    assert_eq!(clock.calls(), 0, "Off 过滤器不得读取时钟");
    assert!(buffer.contents().is_empty(), "Off 过滤器不得写出任何记录");
}
