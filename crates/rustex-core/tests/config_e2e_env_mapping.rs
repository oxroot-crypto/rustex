//! 环境变量层的端到端测试：schema 路径映射、前缀、冲突与防泄漏。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::collections::HashMap;

use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use support::assert_env_mapping_error;

fn properties_schema(properties: Value) -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "additionalProperties": false,
        "properties": properties
    }))
    .unwrap()
}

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
fn empty_prefix_is_rejected_even_without_variables() {
    let schema = ConfigSchema::from_json_schema(json!({})).unwrap();

    let error = ConfigLoader::new(schema)
        .env("", std::iter::empty::<(&str, &str)>())
        .load_value()
        .unwrap_err();

    assert!(matches!(error, ConfigError::EmptyEnvPrefix));
}

#[test]
fn prefix_matching_is_case_sensitive() {
    let schema = ConfigSchema::from_json_schema(json!({})).unwrap();

    let value = ConfigLoader::new(schema)
        .env("APP_", [("app_VALUE", "ignored")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({}));
}

#[test]
fn empty_key_after_prefix_is_rejected() {
    let schema = ConfigSchema::from_json_schema(json!({})).unwrap();

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_", "1")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_", "为空");
}

#[test]
fn empty_path_segment_is_rejected() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "additionalProperties": false,
            "properties": { "port": { "type": "integer" } }
        }
    }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_SERVER____PORT", "1")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_SERVER____PORT", "路径段");
}

#[test]
fn nested_scalar_schema_is_rejected() {
    let schema = properties_schema(json!({ "port": { "type": "integer" } }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_PORT__VALUE", "1")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_PORT__VALUE", "无法映射嵌套环境变量");
}

#[test]
fn composition_schemas_are_rejected() {
    let cases = [
        (
            "allOf",
            vec![json!({
                "type": "object",
                "properties": { "port": { "type": "integer" } }
            })],
        ),
        (
            "anyOf",
            vec![
                json!({
                    "type": "object",
                    "properties": { "port": { "type": "integer" } }
                }),
                json!({
                    "type": "object",
                    "properties": { "host": { "type": "string" } }
                }),
            ],
        ),
        (
            "oneOf",
            vec![
                json!({
                    "type": "object",
                    "properties": { "port": { "type": "integer" } }
                }),
                json!({
                    "type": "object",
                    "properties": { "host": { "type": "string" } }
                }),
            ],
        ),
    ];

    for (keyword, branches) in cases {
        let mut server = serde_json::Map::new();
        server.insert(keyword.to_owned(), json!(branches));
        let schema = properties_schema(json!({ "server": server }));

        let error = ConfigLoader::new(schema)
            .env("APP_", [("APP_SERVER__PORT", "1")])
            .load_value()
            .unwrap_err();

        assert_env_mapping_error(error, "APP_SERVER__PORT", "组合 schema");
    }
}

#[test]
fn parent_child_conflict_is_rejected() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "additionalProperties": false,
            "properties": { "port": { "type": "integer" } }
        }
    }));

    let error = ConfigLoader::new(schema)
        .env(
            "APP_",
            [("APP_SERVER", r#"{"port":1}"#), ("APP_SERVER__PORT", "2")],
        )
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_SERVER", "重叠路径");
}

#[test]
fn duplicate_normalized_paths_are_rejected_in_any_order() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "additionalProperties": false,
            "properties": { "port": { "type": "integer" } }
        }
    }));

    for vars in [
        [("APP_SERVER__PORT", "1"), ("APP_server__port", "2")],
        [("APP_server__port", "2"), ("APP_SERVER__PORT", "1")],
    ] {
        let error = ConfigLoader::new(schema.clone())
            .env("APP_", vars)
            .load_value()
            .unwrap_err();
        assert_env_mapping_error(error, vars[0].0, "重叠路径");
    }
}

#[test]
fn duplicate_variable_names_are_rejected() {
    let schema = properties_schema(json!({ "value": { "type": "integer" } }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "1"), ("APP_VALUE", "2")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_VALUE", "重叠路径");
}

#[test]
fn env_mapping_errors_never_echo_values() {
    const SECRET: &str = "super-secret-42";
    let cases = [
        (
            properties_schema(json!({ "secret": { "type": "integer" } })),
            "APP_SECRET",
            SECRET,
        ),
        (
            properties_schema(json!({ "secret": { "type": "boolean" } })),
            "APP_SECRET",
            SECRET,
        ),
        (
            properties_schema(json!({ "secret": { "type": "array" } })),
            "APP_SECRET",
            SECRET,
        ),
        (
            properties_schema(json!({ "known": { "type": "string" } })),
            "APP_SECRET",
            SECRET,
        ),
        (
            properties_schema(json!({
                "server": {
                    "type": "object",
                    "additionalProperties": false,
                    "properties": { "port": { "type": "integer" } }
                }
            })),
            "APP_SERVER____PORT",
            SECRET,
        ),
    ];

    for (schema, variable, secret) in cases {
        let error = ConfigLoader::new(schema)
            .env("APP_", [(variable, secret)])
            .load_value()
            .unwrap_err();
        let display = error.to_string();
        let debug = format!("{error:?}");
        assert!(display.contains(variable), "错误信息缺少变量名：{display}");
        assert!(!display.contains(secret), "错误信息泄漏了变量值：{display}");
        assert!(!debug.contains(secret), "Debug 输出泄漏了变量值：{debug}");
    }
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

#[test]
fn env_variables_without_prefix_are_ignored() {
    let schema = ConfigSchema::from_json_schema(json!({})).unwrap();

    let value = ConfigLoader::new(schema)
        .env("APP_", [("OTHER_VALUE", "1")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({}));
}
