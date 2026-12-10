//! 配置加载器的单元测试。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::ConfigLoader;
use crate::config::{ConfigError, ConfigFormat, ConfigSchema};

#[derive(Debug, Default, Deserialize, PartialEq)]
struct ServerConfig {
    #[serde(default)]
    host: String,
    #[serde(default)]
    port: u16,
}

#[derive(Debug, Deserialize, PartialEq)]
struct AppConfig {
    name: String,
    port: u16,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    server: ServerConfig,
}

fn app_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "required": ["name", "port"],
        "additionalProperties": false,
        "properties": {
            "name": { "type": "string" },
            "port": { "type": "integer", "minimum": 1, "maximum": 65535 },
            "tags": { "type": "array", "items": { "type": "string" } },
            "server": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "host": { "type": "string" },
                    "port": { "type": "integer", "minimum": 1, "maximum": 65535 }
                }
            }
        }
    }))
    .expect("valid schema")
}

fn loader() -> ConfigLoader {
    ConfigLoader::new(app_schema())
        .layer(json!({
            "name": "rustex",
            "port": 7000,
            "tags": ["core"],
            "server": { "host": "localhost" }
        }))
        .env("RUSTEX_", [("RUSTEX_SERVER__PORT", "9000")])
}

struct TempFile {
    path: PathBuf,
}

impl TempFile {
    fn new(extension: &str, contents: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);

        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "rustex-config-test-{}-{id}.{extension}",
            std::process::id()
        ));
        std::fs::write(&path, contents).expect("write temporary config");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        // 清理失败不应影响测试结论；临时目录由操作系统负责最终回收。
        std::fs::remove_file(&self.path).ok();
    }
}

#[test]
fn json_file_is_loaded() {
    let file = TempFile::new("json", r#"{"name":"rustex","port":7000}"#);

    let config = ConfigLoader::new(app_schema())
        .file(file.path())
        .load::<AppConfig>()
        .unwrap();

    assert_eq!(
        config,
        AppConfig {
            name: "rustex".to_owned(),
            port: 7000,
            tags: Vec::new(),
            server: ServerConfig::default(),
        }
    );
}

#[test]
fn toml_file_is_loaded() {
    let file = TempFile::new(
        "TOML",
        "name = \"rustex\"\nport = 7000\ntags = [\"core\"]\n",
    );

    let config = ConfigLoader::new(app_schema())
        .file(file.path())
        .load::<AppConfig>()
        .unwrap();

    assert_eq!(config.name, "rustex");
    assert_eq!(config.port, 7000);
    assert_eq!(config.tags, vec!["core".to_owned()]);
}

#[test]
fn malformed_json_file_reports_parse_error() {
    let file = TempFile::new("json", "{");

    let error = ConfigLoader::new(app_schema())
        .file(file.path())
        .load_value()
        .expect_err("malformed JSON");

    match error {
        ConfigError::ParseFile {
            path,
            format,
            source,
        } => {
            assert_eq!(path, file.path());
            assert_eq!(format, ConfigFormat::Json);
            assert!(!source.to_string().is_empty());
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn malformed_toml_file_reports_parse_error() {
    let file = TempFile::new("toml", "name = ");

    let error = ConfigLoader::new(app_schema())
        .file(file.path())
        .load_value()
        .expect_err("malformed TOML");

    match error {
        ConfigError::ParseFile {
            path,
            format,
            source,
        } => {
            assert_eq!(path, file.path());
            assert_eq!(format, ConfigFormat::Toml);
            assert!(!source.to_string().is_empty());
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn unsupported_file_extension_is_rejected() {
    let path = std::env::temp_dir().join("rustex-config-test-unsupported.yaml");

    let error = ConfigLoader::new(app_schema())
        .file(&path)
        .load_value()
        .expect_err("unsupported extension");

    match error {
        ConfigError::UnsupportedFormat { path: reported } => assert_eq!(reported, path),
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn missing_file_reports_read_error() {
    let path = std::env::temp_dir().join("rustex-config-test-missing.json");

    let error = ConfigLoader::new(app_schema())
        .file(&path)
        .load_value()
        .expect_err("missing file");

    match error {
        ConfigError::ReadFile {
            path: reported,
            source,
        } => {
            assert_eq!(reported, path);
            assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn later_sources_override_earlier_scalars() {
    let value = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "first", "port": 7000 }))
        .layer(json!({ "name": "second" }))
        .load_value()
        .unwrap();

    assert_eq!(value["name"], "second");
}

#[test]
fn objects_are_deep_merged() {
    let value = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "rustex", "port": 7000, "server": { "host": "a" } }))
        .layer(json!({ "server": { "port": 8080 } }))
        .load_value()
        .unwrap();

    assert_eq!(value["server"], json!({ "host": "a", "port": 8080 }));
}

#[test]
fn arrays_are_replaced_not_merged() {
    let value = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "rustex", "port": 7000, "tags": ["a", "b"] }))
        .layer(json!({ "tags": ["c"] }))
        .load_value()
        .unwrap();

    assert_eq!(value["tags"], json!(["c"]));
}

#[test]
fn validation_runs_on_merged_value() {
    let config = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "rustex" }))
        .layer(json!({ "port": 7000 }))
        .load::<AppConfig>()
        .unwrap();

    assert_eq!(config.name, "rustex");
    assert_eq!(config.port, 7000);
}

#[test]
fn all_validation_violations_are_collected() {
    let error = ConfigLoader::new(app_schema())
        .layer(json!({ "name": 1, "port": "bad" }))
        .load_value()
        .expect_err("two invalid fields");

    let violations = error.violations().expect("validation error");
    assert!(violations.len() >= 2);
    assert!(
        violations
            .iter()
            .any(|item| item.instance_path() == "/name")
    );
    assert!(
        violations
            .iter()
            .any(|item| item.instance_path() == "/port")
    );
}

#[test]
fn missing_required_property_is_rejected() {
    let error = ConfigLoader::new(app_schema())
        .layer(json!({ "port": 7000 }))
        .load_value()
        .expect_err("missing name");

    let violations = error.violations().expect("validation error");
    assert!(
        violations
            .iter()
            .any(|item| item.message().contains("name"))
    );
}

#[test]
fn extra_property_is_rejected_when_schema_disallows() {
    let error = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "rustex", "port": 7000, "extra": true }))
        .load_value()
        .expect_err("extra property");

    let violations = error.violations().expect("validation error");
    assert!(
        violations
            .iter()
            .any(|item| item.instance_path() == "/extra")
    );
}

#[test]
fn load_equals_deserializing_load_value() {
    let loaded = loader().load::<AppConfig>().unwrap();
    let value = loader().load_value().unwrap();
    let from_value = serde_json::from_value::<AppConfig>(value).unwrap();

    assert_eq!(loaded, from_value);
}

#[test]
fn load_value_is_validated() {
    let error = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "rustex", "port": 70_000 }))
        .load_value()
        .expect_err("port out of range");

    assert!(matches!(error, ConfigError::Validation { .. }));
}

#[test]
fn validation_failure_returns_no_value() {
    let result = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "rustex", "port": 70_000 }))
        .load::<AppConfig>();

    assert!(matches!(result, Err(ConfigError::Validation { .. })));
}

#[test]
fn deserialize_failure_reports_error() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name", "port"],
        "properties": {
            "name": { "type": "string" },
            "port": { "type": "string" }
        }
    }))
    .unwrap();

    let error = ConfigLoader::new(schema)
        .layer(json!({ "name": "rustex", "port": "8080" }))
        .load::<AppConfig>()
        .expect_err("string cannot deserialize to u16");

    match error {
        ConfigError::Deserialize { source } => {
            assert!(source.to_string().contains("invalid type"));
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn unicode_values_are_preserved() {
    let value = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "Rustex 🚀 配置", "port": 7000 }))
        .load_value()
        .unwrap();

    assert_eq!(value["name"], "Rustex 🚀 配置");
}

#[test]
fn load_value_is_deterministic() {
    let first = loader().load_value().unwrap();
    let second = loader().load_value().unwrap();

    assert_eq!(first, second);
}

#[test]
fn empty_loader_returns_empty_object_for_open_schema() {
    let schema = ConfigSchema::from_json_schema(json!({ "type": "object" })).unwrap();

    let value = ConfigLoader::new(schema).load_value().unwrap();

    assert_eq!(value, json!({}));
}

#[test]
fn env_from_process_ignores_unrelated_variables() {
    let config = ConfigLoader::new(app_schema())
        .layer(json!({ "name": "rustex", "port": 7000 }))
        .env_from_process("RUSTEX_TEST_PREFIX_6F0C9A_")
        .load::<AppConfig>()
        .unwrap();

    assert_eq!(config.name, "rustex");
    assert_eq!(config.port, 7000);
}

#[test]
fn derived_schema_supports_end_to_end_loading() {
    #[derive(Debug, Deserialize, JsonSchema, PartialEq)]
    struct DerivedConfig {
        name: String,
        port: u16,
    }

    let schema = ConfigSchema::for_type::<DerivedConfig>().unwrap();
    let config = ConfigLoader::new(schema)
        .layer(json!({ "name": "rustex" }))
        .env("APP_", [("APP_PORT", "8080")])
        .load::<DerivedConfig>()
        .unwrap();

    assert_eq!(
        config,
        DerivedConfig {
            name: "rustex".to_owned(),
            port: 8080,
        }
    );
}
