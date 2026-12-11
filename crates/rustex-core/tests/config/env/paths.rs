//! 环境变量前缀、路径段与组合 schema 的端到端测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
use serde_json::json;

use crate::support::{assert_env_mapping_code, assert_env_mapping_error, properties_schema};

/// 远超 FC-PRE-008 规定上限（64）的路径深度，用于验证结构化拒绝。
const OVER_LIMIT_DEPTH: usize = 1024;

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
fn nullable_composition_without_a_non_null_branch_is_rejected() {
    let schema = properties_schema(json!({
        "server": {
            "anyOf": [
                { "type": "null" },
                { "type": ["null"] }
            ]
        }
    }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_SERVER__PORT", "1")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_code(
        error,
        "APP_SERVER__PORT",
        "CONFIG_ENV_COMPOSITION_NO_BRANCH",
    );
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

#[test]
fn env_path_depth_over_limit_is_rejected() {
    let schema = ConfigSchema::from_json_schema(json!({})).unwrap();
    let mut variable = String::from("APP_ROOT");
    for _ in 1..OVER_LIMIT_DEPTH {
        variable.push_str("__NESTED");
    }

    let error = ConfigLoader::new(schema)
        .env("APP_", [(variable.as_str(), "1")])
        .load_value()
        .expect_err("超深路径必须返回结构化错误，而不是栈溢出");

    assert_env_mapping_code(error, variable.as_str(), "CONFIG_ENV_PATH_TOO_DEEP");
}
