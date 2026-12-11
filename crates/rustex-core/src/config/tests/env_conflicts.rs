//! 环境变量前缀、路径段与冲突检测的单元测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;

use crate::config::ConfigError;

use super::super::layer::insert_path;
use super::{assert_env_message, layer, properties_schema};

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

    assert_env_message(error, "为空");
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

    assert_env_message(error, "路径段");
}

#[test]
fn non_matching_env_vars_are_ignored() {
    let schema = properties_schema(json!({}));

    let value = layer(&schema, "RUSTEX_", &[("OTHER__PORT", "1")]).unwrap();

    assert_eq!(value, json!({}));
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

    assert_env_message(error, "重叠路径");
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

    assert_env_message(error, "重叠路径");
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

    assert_env_message(error, "重叠路径");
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

    assert_env_message(error, "无法映射嵌套环境变量");
}

#[test]
fn insert_path_rejects_defensive_invalid_cases() {
    let empty_path: [String; 0] = [];
    let mut root = json!({});
    assert_eq!(
        insert_path(&mut root, &empty_path, json!(1))
            .expect_err("空路径必须拒绝")
            .as_str(),
        "CONFIG_ENV_EMPTY_PATH"
    );

    let mut root = json!(1);
    assert_eq!(
        insert_path(&mut root, &["a".to_owned(), "b".to_owned()], json!(1))
            .expect_err("父节点不是对象必须拒绝")
            .as_str(),
        "CONFIG_ENV_PARENT_NOT_OBJECT"
    );

    let mut root = json!({ "a": 1 });
    assert_eq!(
        insert_path(&mut root, &["a".to_owned(), "b".to_owned()], json!(1))
            .expect_err("非对象冲突必须拒绝")
            .as_str(),
        "CONFIG_ENV_NON_OBJECT_CONFLICT"
    );

    let mut root = json!([]);
    assert_eq!(
        insert_path(&mut root, &["a".to_owned()], json!(1))
            .expect_err("根节点不是对象必须拒绝")
            .as_str(),
        "CONFIG_ENV_ROOT_NOT_OBJECT"
    );
}
