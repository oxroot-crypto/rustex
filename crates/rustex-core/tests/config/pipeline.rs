//! 配置加载的端到端流水线测试：schema → 文件 → 内联层 → 环境变量 → 合并 → 校验 → 反序列化。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::support::{E2eConfig, E2eFeatures, E2eServer, TempFile};

const BASE_JSON: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/config/fixtures/e2e/base.json"
);
const OVERLAY_TOML: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/config/fixtures/e2e/overlay.toml"
);

fn full_loader() -> ConfigLoader {
    let schema = ConfigSchema::for_type::<E2eConfig>().unwrap();
    ConfigLoader::new(schema)
        .file(BASE_JSON)
        .file(OVERLAY_TOML)
        .layer(json!({ "server": { "host": "inline.example" } }))
        .env(
            "RUSTEX_",
            [
                ("RUSTEX_SERVER__HOST", "env.example"),
                ("RUSTEX_TAGS", r#"["env","overrides"]"#),
            ],
        )
}

fn required_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "required": ["name", "port"],
        "additionalProperties": false,
        "properties": {
            "name": { "type": "string" },
            "port": { "type": "integer", "minimum": 1, "maximum": 65535 }
        }
    }))
    .unwrap()
}

fn open_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({})).unwrap()
}

#[test]
fn full_pipeline_from_files_inline_env_to_typed_config() {
    let config: E2eConfig = full_loader().load().unwrap();

    assert_eq!(
        config,
        E2eConfig {
            name: "rustex".to_owned(),
            port: 7100,
            tags: vec!["env".to_owned(), "overrides".to_owned()],
            server: E2eServer {
                host: "env.example".to_owned(),
                port: 8100,
            },
            description: Some("基础配置 🚀".to_owned()),
            features: E2eFeatures { beta_enabled: true },
        }
    );
}

#[test]
fn full_pipeline_merged_value_is_exact() {
    let value = full_loader().load_value().unwrap();

    assert_eq!(
        value,
        json!({
            "name": "rustex",
            "port": 7100,
            "tags": ["env", "overrides"],
            "server": { "host": "env.example", "port": 8100 },
            "description": "基础配置 🚀",
            "features": { "beta": true }
        })
    );
}

#[test]
fn load_equals_load_value_then_deserialize() {
    let loaded: E2eConfig = full_loader().load().unwrap();
    let value = full_loader().load_value().unwrap();
    let deserialized: E2eConfig = serde_json::from_value(value).unwrap();

    assert_eq!(loaded, deserialized);
}

#[test]
fn env_json_object_deep_merges_with_file_layer() {
    let schema = ConfigSchema::for_type::<E2eConfig>().unwrap();
    let config: E2eConfig = ConfigLoader::new(schema)
        .file(BASE_JSON)
        .env("RUSTEX_", [("RUSTEX_SERVER", r#"{"port":9000}"#)])
        .load()
        .unwrap();

    assert_eq!(config.server.host, "localhost");
    assert_eq!(config.server.port, 9000);
}

#[test]
fn env_json_array_replaces_file_array() {
    let schema = ConfigSchema::for_type::<E2eConfig>().unwrap();
    let config: E2eConfig = ConfigLoader::new(schema)
        .file(BASE_JSON)
        .env("RUSTEX_", [("RUSTEX_TAGS", r#"["env-only"]"#)])
        .load()
        .unwrap();

    assert_eq!(config.tags, vec!["env-only".to_owned()]);
}

#[test]
fn null_overlay_replaces_value_and_deserializes_to_none() {
    #[derive(Debug, Deserialize, JsonSchema, PartialEq)]
    struct NullableConfig {
        #[serde(default)]
        timeout: Option<u64>,
    }

    let schema = ConfigSchema::for_type::<NullableConfig>().unwrap();
    let config: NullableConfig = ConfigLoader::new(schema)
        .layer(json!({ "timeout": 30 }))
        .layer(json!({ "timeout": null }))
        .load()
        .unwrap();

    assert_eq!(config, NullableConfig { timeout: None });
}

#[test]
fn required_fields_can_be_split_across_layers() {
    let value = ConfigLoader::new(required_schema())
        .layer(json!({ "name": "rustex" }))
        .layer(json!({ "port": 8080 }))
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "name": "rustex", "port": 8080 }));
}

#[test]
fn last_added_source_wins_across_source_kinds() {
    let file = TempFile::new("json", r#"{"value":"file"}"#);

    let value = ConfigLoader::new(open_schema())
        .layer(json!({ "value": "inline-first" }))
        .file(file.path())
        .env("APP_", [("APP_VALUE", "env")])
        .layer(json!({ "value": "inline-last" }))
        .load_value()
        .unwrap();

    assert_eq!(value["value"], "inline-last");
}

#[test]
fn validation_runs_only_after_all_layers_are_merged() {
    let schema = required_schema();
    let config: serde_json::Value = ConfigLoader::new(schema.clone())
        .layer(json!({ "name": 1 }))
        .layer(json!({ "name": "rustex", "port": 8080 }))
        .load()
        .unwrap();
    assert_eq!(config["name"], "rustex");

    let error = ConfigLoader::new(schema)
        .layer(json!({ "name": 1 }))
        .layer(json!({ "port": 8080 }))
        .load_value()
        .unwrap_err();
    let violations = error.violations().expect("应为校验错误");
    assert!(
        violations
            .iter()
            .any(|item| item.instance_path() == "/name")
    );
}

#[test]
fn non_object_root_layers_follow_replace_semantics() {
    let array = ConfigLoader::new(open_schema())
        .layer(json!({ "a": 1 }))
        .layer(json!([1, 2, 3]))
        .load_value()
        .unwrap();
    assert_eq!(array, json!([1, 2, 3]));

    let object = ConfigLoader::new(open_schema())
        .layer(json!([1, 2, 3]))
        .layer(json!({ "b": 2 }))
        .load_value()
        .unwrap();
    assert_eq!(object, json!({ "b": 2 }));
}

#[test]
fn empty_loader_validates_empty_object() {
    let open = ConfigLoader::new(open_schema()).load_value().unwrap();
    assert_eq!(open, json!({}));

    let error = ConfigLoader::new(required_schema())
        .load_value()
        .unwrap_err();
    let violations = error.violations().expect("应为校验错误");
    assert!(
        violations
            .iter()
            .any(|item| item.message().contains("name"))
    );
}

#[test]
fn later_env_layers_override_earlier_env_layers() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": false,
        "properties": { "value": { "type": "string" } }
    }))
    .unwrap();

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "first")])
        .env("APP_", [("APP_VALUE", "second")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "value": "second" }));
}

#[test]
fn env_layers_follow_layer_precedence_without_cross_layer_conflict() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "server": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "host": { "type": "string" },
                    "port": { "type": "integer" }
                }
            }
        }
    }))
    .unwrap();

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_SERVER", r#"{"host":"localhost","port":1}"#)])
        .env("APP_", [("APP_SERVER__PORT", "2")])
        .load_value()
        .unwrap();

    assert_eq!(
        value,
        json!({ "server": { "host": "localhost", "port": 2 } })
    );
}

#[test]
fn layer_input_value_is_not_mutated() {
    let source = json!({ "server": { "host": "original" } });

    let value = ConfigLoader::new(open_schema())
        .layer(source.clone())
        .layer(json!({ "server": { "port": 1 } }))
        .load_value()
        .unwrap();

    assert_eq!(source, json!({ "server": { "host": "original" } }));
    assert_eq!(value["server"], json!({ "host": "original", "port": 1 }));
}

#[test]
fn file_source_is_read_lazily_at_load_time() {
    let file = TempFile::new("json", r#"{"name":"rustex","port":7000}"#);
    let path = file.path().to_path_buf();
    let loader = ConfigLoader::new(required_schema()).file(&path);
    drop(file);

    let error = loader.load_value().unwrap_err();

    match error {
        ConfigError::ReadFile { path: reported, .. } => assert_eq!(reported, path),
        other => panic!("期望 ReadFile 错误，实际为 {other:?}"),
    }
}
