//! 配置错误语义的端到端测试：Display、source 链、违规访问器与 API 导出。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::error::Error;

use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
use serde::Deserialize;
use serde_json::json;

use crate::support::TempFile;

#[derive(Debug, Deserialize)]
// 字段仅用于反序列化校验，测试不直接读取。
#[allow(dead_code)]
struct PortConfig {
    port: u16,
}

fn integer_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": false,
        "properties": { "secret": { "type": "integer" } }
    }))
    .unwrap()
}

fn validation_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name", "port"],
        "additionalProperties": false,
        "properties": {
            "name": { "type": "string" },
            "port": { "type": "integer" }
        }
    }))
    .unwrap()
}

#[test]
fn read_file_error_exposes_path_and_source() {
    let file = TempFile::new("json", "");
    let path = file.path().to_path_buf();
    drop(file);

    let error = ConfigLoader::new(validation_schema())
        .file(&path)
        .load_value()
        .unwrap_err();

    let display = error.to_string();
    assert!(display.contains(&path.display().to_string()));
    assert!(matches!(&error, ConfigError::ReadFile { .. }));
    let cause = Error::source(&error).expect("必须保留读取根因").to_string();
    assert!(display.contains(&cause), "Display 缺少根因：{display}");
    assert!(error.violations().is_none());
}

#[test]
fn parse_file_error_exposes_path_format_and_source() {
    let file = TempFile::new("json", "{");
    let error = ConfigLoader::new(validation_schema())
        .file(file.path())
        .load_value()
        .unwrap_err();

    let display = error.to_string();
    assert!(display.contains(&file.path().display().to_string()));
    assert!(display.contains("JSON"));
    assert!(matches!(&error, ConfigError::ParseFile { .. }));
    let source = Error::source(&error).expect("必须保留解析根因");
    assert!(!source.to_string().is_empty());
    assert!(
        display.contains(&source.to_string()),
        "Display 缺少根因：{display}"
    );
}

#[test]
fn unsupported_format_error_exposes_path() {
    let error = ConfigLoader::new(validation_schema())
        .file("config.yaml")
        .load_value()
        .unwrap_err();

    let display = error.to_string();
    assert!(display.contains("config.yaml"));
    assert!(display.contains("仅支持 .json / .toml"));
    assert!(matches!(&error, ConfigError::UnsupportedFormat { .. }));
    assert!(error.violations().is_none());
}

#[test]
fn invalid_schema_error_exposes_detail_and_has_no_source() {
    let error = ConfigSchema::from_json_schema(json!({ "type": 42 })).unwrap_err();

    match &error {
        ConfigError::InvalidSchema { detail } => assert!(!detail.is_empty()),
        other => panic!("期望 InvalidSchema 错误，实际为 {other:?}"),
    }
    assert!(error.to_string().contains("JSON Schema 无效"));
    assert!(Error::source(&error).is_none());
    assert!(error.violations().is_none());
}

#[test]
fn validation_error_exposes_count_and_violations() {
    let error = ConfigLoader::new(validation_schema())
        .layer(json!({ "name": 1, "port": "bad" }))
        .load_value()
        .unwrap_err();

    let display = error.to_string();
    assert!(display.contains("2 项"), "unexpected display: {display}");
    let violations = error.violations().expect("应为校验错误");
    assert!(violations.len() >= 2);
    assert!(violations.iter().all(|item| !item.message().is_empty()));
    assert!(Error::source(&error).is_none());
}

#[test]
fn violation_display_marks_root_and_nested_paths() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name"],
        "properties": { "name": { "type": "string" } }
    }))
    .unwrap();

    let root = schema.validate(&json!({})).unwrap_err();
    assert!(
        root.iter()
            .any(|item| item.to_string().starts_with("<root>:"))
    );

    let nested = schema.validate(&json!({ "name": 1 })).unwrap_err();
    let violation = nested
        .iter()
        .find(|item| item.instance_path() == "/name")
        .expect("/name 违规");
    assert!(violation.to_string().contains("/name:"));
    assert!(!violation.schema_path().is_empty());
    assert_eq!(violation.clone(), (*violation).clone());
}

#[test]
fn env_mapping_error_exposes_variable_and_code_without_value() {
    const SECRET: &str = "super-secret-42";
    let error = ConfigLoader::new(integer_schema())
        .env("APP_", [("APP_SECRET", SECRET)])
        .load_value()
        .unwrap_err();

    let display = error.to_string();
    assert!(display.contains("APP_SECRET"));
    assert!(display.contains("CONFIG_ENV_INVALID_INTEGER"));
    assert!(display.contains("integer"));
    assert!(!display.contains(SECRET));
    assert!(!format!("{error:?}").contains(SECRET));
    assert!(Error::source(&error).is_none());
    assert!(error.violations().is_none());

    match error {
        ConfigError::EnvMapping { variable, code } => {
            assert_eq!(variable, "APP_SECRET");
            assert_eq!(code.as_str(), "CONFIG_ENV_INVALID_INTEGER");
            assert!(code.message().contains("integer"));
        }
        other => panic!("期望 EnvMapping 错误，实际为 {other:?}"),
    }
}

#[test]
fn empty_env_prefix_error_display() {
    let schema = ConfigSchema::from_json_schema(json!({})).unwrap();
    let error = ConfigLoader::new(schema)
        .env("", std::iter::empty::<(&str, &str)>())
        .load_value()
        .unwrap_err();

    assert!(error.to_string().contains("前缀不能为空"));
    assert!(error.violations().is_none());
}

#[test]
fn deserialize_error_exposes_serde_source() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["port"],
        "properties": { "port": { "type": "string" } }
    }))
    .unwrap();

    let error = ConfigLoader::new(schema)
        .layer(json!({ "port": "8080" }))
        .load::<PortConfig>()
        .unwrap_err();

    assert!(error.to_string().contains("反序列化失败"));
    let source = Error::source(&error).expect("必须保留 serde 根因");
    assert!(source.to_string().contains("invalid type"));
    assert!(error.violations().is_none());
}

#[test]
fn errors_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    fn assert_coded<T: rustex_core::CodedError>() {}

    assert_send_sync::<ConfigError>();
    assert_send_sync::<rustex_core::ConfigViolation>();
    assert_send_sync::<ConfigSchema>();
    assert_send_sync::<ConfigLoader>();
    assert_coded::<ConfigError>();
}

#[test]
fn config_error_codes_are_stable() {
    use rustex_core::error::ErrorCodeProvider;

    assert_eq!(
        ConfigError::EmptyEnvPrefix.code().as_str(),
        "CONFIG_EMPTY_ENV_PREFIX"
    );
    assert_eq!(
        ConfigError::EmptyEnvPrefix.error_code().as_str(),
        "CONFIG_EMPTY_ENV_PREFIX"
    );
}

#[test]
fn crate_root_reexports_config_api() {
    fn assert_api(
        _: Option<rustex_core::ConfigSchema>,
        _: Option<rustex_core::ConfigLoader>,
        _: Option<rustex_core::ConfigError>,
        _: Option<rustex_core::ConfigViolation>,
    ) {
    }

    assert_api(None, None, None, None);
    assert_eq!(rustex_core::ConfigFormat::Json.to_string(), "JSON");
    assert_eq!(rustex_core::ConfigFormat::Toml.to_string(), "TOML");
}
