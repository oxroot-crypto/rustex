//! 环境变量映射的端到端测试：schema 路径、`$ref`、额外属性与属性名归一化。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;

use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::support::assert_env_mapping_error;
use crate::support::properties_schema;

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
struct DerivedConfig {
    log_level: String,
    server: DerivedServer,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
struct DerivedServer {
    bind_address: String,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct MapConfig {
    limits: HashMap<String, u16>,
}

#[test]
fn derived_schema_maps_nested_kebab_case_properties() {
    let schema = ConfigSchema::for_type::<DerivedConfig>().unwrap();

    let config: DerivedConfig = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_LOG_LEVEL", "debug"),
                ("APP_SERVER__BIND_ADDRESS", "0.0.0.0"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config,
        DerivedConfig {
            log_level: "debug".to_owned(),
            server: DerivedServer {
                bind_address: "0.0.0.0".to_owned(),
            },
        }
    );
}

#[test]
fn derived_map_schema_maps_dynamic_properties() {
    let schema = ConfigSchema::for_type::<MapConfig>().unwrap();

    let config: MapConfig = ConfigLoader::new(schema)
        .env(
            "APP_",
            [("APP_LIMITS__API", "3"), ("APP_LIMITS__Worker", "5")],
        )
        .load()
        .unwrap();

    assert_eq!(config.limits["API"], 3);
    assert_eq!(config.limits["Worker"], 5);
}

#[test]
fn local_ref_chain_resolves() {
    let schema = ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "additionalProperties": false,
        "properties": { "service": { "$ref": "#/$defs/Service" } },
        "$defs": {
            "Service": { "$ref": "#/$defs/ServiceObject" },
            "ServiceObject": {
                "type": "object",
                "additionalProperties": false,
                "properties": { "port": { "$ref": "#/$defs/Port" } }
            },
            "Port": { "type": "integer", "minimum": 1 }
        }
    }))
    .unwrap();

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_SERVICE__PORT", "8080")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "service": { "port": 8080 } }));
}

#[test]
fn local_ref_with_escaped_pointer_segment_resolves() {
    let schema = ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "additionalProperties": false,
        "properties": { "service": { "$ref": "#/$defs/My~1Service" } },
        "$defs": {
            "My/Service": {
                "type": "object",
                "additionalProperties": false,
                "properties": { "port": { "type": "integer" } }
            }
        }
    }))
    .unwrap();

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_SERVICE__PORT", "8080")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "service": { "port": 8080 } }));
}

#[test]
fn cyclic_local_ref_reports_depth_limit() {
    let schema = ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": { "loop": { "$ref": "#/$defs/A" } },
        "$defs": {
            "A": { "$ref": "#/$defs/B" },
            "B": { "$ref": "#/$defs/A" }
        }
    }))
    .unwrap();

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_LOOP", "1")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_LOOP", "循环引用");
}

#[test]
fn unknown_key_reports_known_properties() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "additionalProperties": false,
            "properties": { "port": { "type": "integer" } }
        }
    }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_SERVER__PORTS", "1")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_SERVER__PORTS", "PORTS");
}

#[test]
fn additional_properties_true_allows_unknown_key() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": true,
        "properties": { "known": { "type": "string" } }
    }))
    .unwrap();

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_EXTRA", "5")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "EXTRA": 5 }));
}

#[test]
fn additional_properties_schema_types_unknown_key() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": { "type": "integer" }
    }))
    .unwrap();

    let value = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_EXTRA", "5")])
        .load_value()
        .unwrap();
    assert_eq!(value, json!({ "EXTRA": 5 }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_EXTRA", "abc")])
        .load_value()
        .unwrap_err();
    assert_env_mapping_error(error, "APP_EXTRA", "integer");
}

#[test]
fn additional_properties_false_rejects_unknown_key() {
    let schema = properties_schema(json!({ "known": { "type": "string" } }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_EXTRA", "5")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_EXTRA", "未声明");
}

#[test]
fn empty_properties_declaration_rejects_all_keys() {
    let schema = properties_schema(json!({}));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "1")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_VALUE", "未声明");
}

#[test]
fn ambiguous_normalized_property_is_rejected() {
    let schema = properties_schema(json!({
        "db_url": { "type": "string" },
        "dburl": { "type": "string" }
    }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_DB_URL", "postgres://db")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_DB_URL", "多个");
}

#[test]
fn exact_property_match_wins_over_normalization() {
    let schema = properties_schema(json!({
        "db_url": { "type": "string" },
        "db-url": { "type": "string" }
    }));

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_db_url", "postgres://db")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "db_url": "postgres://db" }));
}

#[test]
fn actual_property_name_is_used_in_layer() {
    let schema = properties_schema(json!({ "log-level": { "type": "string" } }));

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_LOG_LEVEL", "debug")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "log-level": "debug" }));
}
