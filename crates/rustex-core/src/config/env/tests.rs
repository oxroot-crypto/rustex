//! 环境变量层的单元测试。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use schemars::JsonSchema;
use serde_json::{Value, json};

use super::build_layer;
use crate::config::{ConfigError, ConfigSchema};

fn layer(schema: &Value, prefix: &str, vars: &[(&str, &str)]) -> Result<Value, ConfigError> {
    let vars = vars
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect::<Vec<_>>();
    build_layer(schema, prefix, &vars)
}

fn assert_env_reason(error: ConfigError, needle: &str) {
    match error {
        ConfigError::EnvMapping { variable, reason } => {
            assert!(!variable.is_empty());
            assert!(reason.contains(needle), "unexpected reason: {reason}");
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
    #[allow(dead_code)]
    server: DerivedServer,
}

#[derive(JsonSchema)]
struct DerivedServer {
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

    assert_env_reason(error, "多个非 null 分支");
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

    assert_env_reason(error, "组合 schema");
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

    assert_env_reason(error, "PORTS");
}

#[test]
fn ambiguous_env_key_is_rejected() {
    let schema = properties_schema(json!({
        "db_url": { "type": "string" },
        "dburl": { "type": "string" }
    }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_DB_URL", "postgres://db")])
        .expect_err("ambiguous key");

    assert_env_reason(error, "多个");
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
fn empty_env_prefix_is_rejected() {
    let schema = properties_schema(json!({}));

    let error = layer(&schema, "", &[("ANY", "1")]).expect_err("empty prefix");

    assert!(matches!(error, ConfigError::EmptyEnvPrefix));
}

#[test]
fn env_key_without_name_is_rejected() {
    let schema = properties_schema(json!({}));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_", "1")]).expect_err("empty key");

    assert_env_reason(error, "为空");
}

#[test]
fn env_key_with_empty_segment_is_rejected() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "properties": { "port": { "type": "integer" } }
        }
    }));

    let error =
        layer(&schema, "RUSTEX_", &[("RUSTEX_SERVER____PORT", "1")]).expect_err("empty segment");

    assert_env_reason(error, "路径段");
}

#[test]
fn non_matching_env_vars_are_ignored() {
    let schema = properties_schema(json!({}));

    let value = layer(&schema, "RUSTEX_", &[("OTHER__PORT", "1")]).unwrap();

    assert_eq!(value, json!({}));
}

#[test]
fn env_integer_boolean_and_array_are_coerced() {
    let schema = properties_schema(json!({
        "port": { "type": "integer" },
        "enabled": { "type": "boolean" },
        "ratio": { "type": "number" },
        "tags": { "type": "array", "items": { "type": "string" } },
        "meta": { "type": "object" }
    }));

    let value = layer(
        &schema,
        "RUSTEX_",
        &[
            ("RUSTEX_PORT", "8080"),
            ("RUSTEX_ENABLED", "TRUE"),
            ("RUSTEX_RATIO", "0.5"),
            ("RUSTEX_TAGS", r#"["a","b"]"#),
            ("RUSTEX_META", r#"{"retries":3}"#),
        ],
    )
    .unwrap();

    assert_eq!(
        value,
        json!({
            "port": 8080,
            "enabled": true,
            "ratio": 0.5,
            "tags": ["a", "b"],
            "meta": { "retries": 3 }
        })
    );
    assert!(value["port"].is_i64() || value["port"].is_u64());
}

#[test]
fn env_explicit_string_is_not_coerced() {
    let schema = properties_schema(json!({
        "id": { "type": "string" }
    }));

    let value = layer(&schema, "RUSTEX_", &[("RUSTEX_ID", "8080")]).unwrap();

    assert_eq!(value, json!({ "id": "8080" }));
}

#[test]
fn invalid_env_number_is_rejected() {
    let schema = properties_schema(json!({ "ratio": { "type": "number" } }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_RATIO", "abc")]).expect_err("bad number");

    assert_env_reason(error, "number");
}

#[test]
fn invalid_env_boolean_is_rejected() {
    let schema = properties_schema(json!({ "enabled": { "type": "boolean" } }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_ENABLED", "yes")]).expect_err("bad boolean");

    assert_env_reason(error, "boolean");
}

#[test]
fn invalid_env_array_is_rejected() {
    let schema = properties_schema(json!({
        "tags": { "type": "array", "items": { "type": "string" } }
    }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_TAGS", "[1,")]).expect_err("bad array");

    assert_env_reason(error, "array");
}

#[test]
fn union_type_tries_json_then_falls_back_to_string() {
    let schema = properties_schema(json!({
        "value": { "type": ["integer", "string"] }
    }));

    let numeric = layer(&schema, "RUSTEX_", &[("RUSTEX_VALUE", "12")]).unwrap();
    let textual = layer(&schema, "RUSTEX_", &[("RUSTEX_VALUE", "twelve")]).unwrap();

    assert_eq!(numeric, json!({ "value": 12 }));
    assert_eq!(textual, json!({ "value": "twelve" }));
}

#[test]
fn nullable_env_value_accepts_json_null() {
    let schema = properties_schema(json!({
        "timeout": { "type": ["integer", "null"] }
    }));

    let value = layer(&schema, "RUSTEX_", &[("RUSTEX_TIMEOUT", "null")]).unwrap();

    assert_eq!(value, json!({ "timeout": null }));
}

#[test]
fn nullable_any_of_string_preserves_numeric_looking_text() {
    let schema = properties_schema(json!({
        "value": { "anyOf": [ { "type": "string" }, { "type": "null" } ] }
    }));

    let text = layer(&schema, "APP_", &[("APP_VALUE", "42")]).unwrap();
    let null = layer(&schema, "APP_", &[("APP_VALUE", "null")]).unwrap();

    assert_eq!(text, json!({ "value": "42" }));
    assert_eq!(null, json!({ "value": null }));
}

#[test]
fn nullable_any_of_object_rejects_non_json_text() {
    let schema = properties_schema(json!({
        "value": { "anyOf": [ { "type": "object" }, { "type": "null" } ] }
    }));

    let error = layer(&schema, "APP_", &[("APP_VALUE", "not-json")]).expect_err("bad object");

    assert_env_reason(error, "object");
}

#[test]
fn conflicting_env_paths_are_rejected() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "properties": { "port": { "type": "integer" } }
        }
    }));

    let error = layer(
        &schema,
        "RUSTEX_",
        &[("RUSTEX_SERVER__PORT", "1"), ("RUSTEX_server__port", "2")],
    )
    .expect_err("duplicate path");

    assert_env_reason(error, "重叠路径");
}

#[test]
fn conflict_detection_is_order_independent() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "properties": { "port": { "type": "integer" } }
        }
    }));

    let error = layer(
        &schema,
        "RUSTEX_",
        &[("RUSTEX_server__port", "2"), ("RUSTEX_SERVER__PORT", "1")],
    )
    .expect_err("duplicate path in reverse order");

    assert_env_reason(error, "重叠路径");
}

#[test]
fn parent_child_env_conflict_is_rejected() {
    let schema = properties_schema(json!({
        "server": {
            "type": "object",
            "properties": { "port": { "type": "integer" } }
        }
    }));

    let error = layer(
        &schema,
        "RUSTEX_",
        &[
            ("RUSTEX_SERVER", r#"{"port":1}"#),
            ("RUSTEX_SERVER__PORT", "2"),
        ],
    )
    .expect_err("parent/child conflict");

    assert_env_reason(error, "重叠路径");
}

#[test]
fn env_error_does_not_echo_value() {
    let schema = properties_schema(json!({ "secret": { "type": "integer" } }));

    let error =
        layer(&schema, "RUSTEX_", &[("RUSTEX_SECRET", "super-secret")]).expect_err("bad integer");

    let display = error.to_string();
    assert!(display.contains("RUSTEX_SECRET"));
    assert!(!display.contains("super-secret"));
}

#[test]
fn nested_scalar_schema_is_rejected() {
    let schema = properties_schema(json!({ "port": { "type": "integer" } }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_PORT__VALUE", "1")])
        .expect_err("scalar cannot have children");

    assert_env_reason(error, "无法映射嵌套环境变量");
}
