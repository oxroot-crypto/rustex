//! 环境变量重叠路径与防泄漏的端到端测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::{ConfigError, ConfigLoader};
use serde_json::json;

use crate::support::{assert_env_mapping_error, properties_schema};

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
fn path_conflict_message_uses_dot_separated_paths() {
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

    match error {
        ConfigError::EnvMapping { variable, code } => {
            assert_eq!(variable, "APP_SERVER");
            assert_eq!(code.as_str(), "CONFIG_ENV_PATH_CONFLICT");
            assert_eq!(
                code.message(),
                "变量 `APP_SERVER` 与 `APP_SERVER__PORT` 映射到重叠路径（server 与 server.port）"
            );
        }
        other => panic!("unexpected error: {other}"),
    }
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
