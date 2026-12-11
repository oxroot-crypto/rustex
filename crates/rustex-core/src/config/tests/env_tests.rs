//! 环境变量层的单元测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "env_coercion.rs"]
mod coercion;

#[path = "env_conflicts.rs"]
mod conflicts;

use schemars::JsonSchema;
use serde_json::{Value, json};

use crate::config::{ConfigError, ConfigSchema};

use super::{MAX_PATH_SEGMENTS, build_layer};

fn layer(schema: &Value, prefix: &str, vars: &[(&str, &str)]) -> Result<Value, ConfigError> {
    let vars = vars
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect::<Vec<_>>();
    build_layer(schema, prefix, &vars)
}

fn assert_env_message(error: ConfigError, needle: &str) {
    match error {
        ConfigError::EnvMapping { variable, code } => {
            assert!(!variable.is_empty());
            assert!(
                code.as_str().starts_with("CONFIG_ENV_"),
                "unexpected code: {}",
                code.as_str()
            );
            let message = code.to_string();
            assert!(message.contains(needle), "unexpected message: {message}");
        }
        other => panic!("unexpected error: {other}"),
    }
}

fn assert_env_code(error: ConfigError, expected: &str) {
    match error {
        ConfigError::EnvMapping { variable, code } => {
            assert!(!variable.is_empty());
            assert_eq!(code.as_str(), expected);
        }
        other => panic!("unexpected error: {other}"),
    }
}

fn properties_schema(properties: Value) -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": properties
    })
}

#[derive(JsonSchema)]
struct DerivedConfig {
    // 字段仅用于生成 schema，测试不直接读取。
    #[allow(dead_code)]
    server: DerivedServer,
}

#[derive(JsonSchema)]
struct DerivedServer {
    // 字段仅用于生成 schema，测试不直接读取。
    #[allow(dead_code)]
    port: u16,
}

#[test]
fn env_keys_match_schema_case_insensitively() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {
            "server": { "$ref": "#/$defs/Server" },
            "log-level": { "type": "string" }
        },
        "$defs": {
            "Server": {
                "type": "object",
                "properties": { "port": { "type": "integer" } }
            }
        }
    });

    let value = layer(
        &schema,
        "RUSTEX_",
        &[
            ("RUSTEX_SERVER__PORT", "8080"),
            ("RUSTEX_LOG_LEVEL", "debug"),
        ],
    )
    .unwrap();

    assert_eq!(
        value,
        json!({ "server": { "port": 8080 }, "log-level": "debug" })
    );
}

#[test]
fn derived_schema_refs_are_resolved_for_env() {
    let schema = ConfigSchema::for_type::<DerivedConfig>().unwrap();

    let value = layer(schema.document(), "APP_", &[("APP_SERVER__PORT", "8080")]).unwrap();

    assert_eq!(value, json!({ "server": { "port": 8080 } }));
}

#[test]
fn nullable_object_any_of_is_unwrapped_for_nested_paths() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {
            "server": {
                "anyOf": [
                    { "$ref": "#/$defs/Server" },
                    { "type": "null" }
                ]
            }
        },
        "$defs": {
            "Server": {
                "type": "object",
                "properties": { "port": { "type": "integer" } }
            }
        }
    });

    let value = layer(&schema, "APP_", &[("APP_SERVER__PORT", "8080")]).unwrap();

    assert_eq!(value, json!({ "server": { "port": 8080 } }));
}

#[test]
fn nullable_object_one_of_is_unwrapped_for_nested_paths() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {
            "server": {
                "oneOf": [
                    { "$ref": "#/$defs/Server" },
                    { "type": "null" }
                ]
            }
        },
        "$defs": {
            "Server": {
                "type": "object",
                "properties": { "port": { "type": "integer" } }
            }
        }
    });

    let value = layer(&schema, "APP_", &[("APP_SERVER__PORT", "8080")]).unwrap();

    assert_eq!(value, json!({ "server": { "port": 8080 } }));
}

#[test]
fn nested_nullable_wrappers_are_unwrapped() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {
            "server": {
                "anyOf": [
                    {
                        "anyOf": [
                            { "$ref": "#/$defs/Server" },
                            { "type": "null" }
                        ]
                    },
                    { "type": "null" }
                ]
            }
        },
        "$defs": {
            "Server": {
                "type": "object",
                "properties": { "port": { "type": "integer" } }
            }
        }
    });

    let value = layer(&schema, "APP_", &[("APP_SERVER__PORT", "8080")]).unwrap();

    assert_eq!(value, json!({ "server": { "port": 8080 } }));
}

#[test]
fn multi_branch_any_of_is_rejected() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {
            "server": {
                "anyOf": [
                    {
                        "type": "object",
                        "properties": { "port": { "type": "integer" } }
                    },
                    {
                        "type": "object",
                        "properties": { "host": { "type": "string" } }
                    }
                ]
            }
        }
    });

    let error = layer(&schema, "APP_", &[("APP_SERVER__PORT", "1")])
        .expect_err("多分支组合 schema 必须拒绝");

    assert_env_message(error, "多个非 null 分支");
}

#[test]
fn all_of_is_rejected_for_nested_paths() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {
            "server": {
                "allOf": [{
                    "type": "object",
                    "properties": { "port": { "type": "integer" } }
                }]
            }
        }
    });

    let error = layer(&schema, "APP_", &[("APP_SERVER__PORT", "1")]).expect_err("allOf 必须拒绝");

    assert_env_message(error, "组合 schema");
}

#[test]
fn unknown_env_key_is_rejected() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "properties": { "port": { "type": "integer" } }
        }
    }));

    let error =
        layer(&schema, "RUSTEX_", &[("RUSTEX_SERVER__PORTS", "1")]).expect_err("unknown key");

    assert_env_message(error, "PORTS");
}

#[test]
fn ambiguous_env_key_is_rejected() {
    let schema = properties_schema(json!({
        "db_url": { "type": "string" },
        "dburl": { "type": "string" }
    }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_DB_URL", "postgres://db")])
        .expect_err("ambiguous key");

    assert_env_message(error, "多个");
}

#[test]
fn additional_properties_env_keys_are_supported() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {},
        "additionalProperties": {
            "type": "object",
            "additionalProperties": { "type": "integer" }
        }
    });

    let value = layer(&schema, "RUSTEX_", &[("RUSTEX_FEATURE_A__LIMIT", "3")]).unwrap();

    assert_eq!(value, json!({ "FEATURE_A": { "LIMIT": 3 } }));
}

#[test]
fn env_path_depth_limit_is_enforced() {
    assert_eq!(MAX_PATH_SEGMENTS, 64, "契约 FC-PRE-008 规定上限为 64");
    let schema = json!({});

    // BVA 三点采样：Bound-1、Bound 必须成功，Bound+1 必须失败。
    for depth in [MAX_PATH_SEGMENTS - 1, MAX_PATH_SEGMENTS] {
        let variable = variable_with_depth(depth);
        let value = layer(&schema, "APP_", &[(variable.as_str(), "1")]).unwrap();
        let pointer = format!("/ROOT{}", "/NESTED".repeat(depth - 1));
        assert_eq!(value.pointer(&pointer), Some(&json!(1)), "depth = {depth}");
    }

    let over_limit = variable_with_depth(MAX_PATH_SEGMENTS + 1);
    let error =
        layer(&schema, "APP_", &[(over_limit.as_str(), "1")]).expect_err("超过路径深度上限");

    assert_env_code(error, "CONFIG_ENV_PATH_TOO_DEEP");
}

/// 构造 `APP_ROOT__NESTED...` 形式的变量名，共 `depth` 个路径段。
fn variable_with_depth(depth: usize) -> String {
    let mut name = String::from("APP_ROOT");
    for _ in 1..depth {
        name.push_str("__NESTED");
    }
    name
}
