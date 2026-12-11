//! JSON Schema 构造、编译与校验的单元测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::*;

const SCHEMA_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/config/fixtures/config_schema.json"
);

#[derive(Debug, Deserialize, JsonSchema)]
// 字段仅用于生成 schema，测试不直接读取。
#[allow(dead_code)]
struct DerivedConfig {
    name: String,
    port: u16,
}

#[test]
fn invalid_schema_is_rejected() {
    let error = ConfigSchema::from_json_schema(json!({ "type": 42 }))
        .expect_err("schema type must be a string or array");

    assert!(matches!(error, ConfigError::InvalidSchema { .. }));
}

#[test]
fn invalid_schema_error_contains_detail() {
    let error = ConfigSchema::from_json_schema(json!({ "type": 42 })).expect_err("invalid schema");

    match error {
        ConfigError::InvalidSchema { detail, .. } => assert!(!detail.is_empty()),
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn for_type_generates_valid_schema() {
    let schema = ConfigSchema::for_type::<DerivedConfig>().expect("generated schema");

    assert!(
        schema
            .validate(&json!({ "name": "rustex", "port": 8080 }))
            .is_ok()
    );
    assert!(
        schema
            .validate(&json!({ "name": "rustex", "port": "bad" }))
            .is_err()
    );
}

#[test]
fn for_type_generates_draft_2020_12_schema() {
    let schema = ConfigSchema::for_type::<DerivedConfig>().expect("generated schema");

    let draft = schema
        .document()
        .get("$schema")
        .and_then(Value::as_str)
        .expect("draft marker");
    assert!(draft.contains("2020-12"), "unexpected draft: {draft}");
}

#[test]
fn remote_ref_schema_is_rejected_offline() {
    let error = ConfigSchema::from_json_schema(json!({
        "$ref": "https://example.com/remote-schema.json"
    }))
    .expect_err("remote references must not be resolved");

    assert!(matches!(error, ConfigError::InvalidSchema { .. }));
}

#[test]
fn validation_violation_contains_json_pointers() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "properties": {
            "port": { "type": "integer", "maximum": 65535 }
        }
    }))
    .expect("valid schema");

    let violations = schema
        .validate(&json!({ "port": 70000 }))
        .expect_err("port exceeds maximum");

    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].instance_path(), "/port");
    assert!(violations[0].schema_path().contains("/maximum"));
    assert!(!violations[0].message().is_empty());
}

#[test]
fn all_validation_violations_are_collected() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name", "port"],
        "properties": {
            "name": { "type": "string" },
            "port": { "type": "integer" }
        }
    }))
    .expect("valid schema");

    let violations = schema
        .validate(&json!({ "name": 1, "port": "bad" }))
        .expect_err("both fields are invalid");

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
fn schema_from_json_file_is_loaded() {
    let schema = ConfigSchema::from_json_file(SCHEMA_FIXTURE).expect("schema fixture");

    assert!(schema.validate(&json!({ "name": "rustex" })).is_ok());
    assert!(schema.validate(&json!({})).is_err());
}

#[test]
fn schema_from_missing_file_reports_read_error() {
    let missing = format!("{SCHEMA_FIXTURE}.missing");
    let error = ConfigSchema::from_json_file(missing).expect_err("missing schema file");

    assert!(matches!(error, ConfigError::ReadFile { .. }));
}

#[test]
fn additional_properties_violations_point_to_each_extra_field() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": false,
        "properties": { "known": { "type": "integer" } }
    }))
    .expect("valid schema");

    let violations = schema
        .validate(&json!({ "known": 1, "a/b": 2, "a~b": 3 }))
        .expect_err("extra properties");

    let paths = violations
        .iter()
        .map(|item| item.instance_path())
        .collect::<Vec<_>>();
    assert!(paths.contains(&"/a~1b"), "unexpected paths: {paths:?}");
    assert!(paths.contains(&"/a~0b"), "unexpected paths: {paths:?}");
}

#[test]
fn schema_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<ConfigSchema>();
}

#[test]
fn empty_unexpected_properties_fall_back_to_object_violation() {
    let violations =
        additional_property_violations("/server", "/additionalProperties", "额外字段", &[]);

    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].instance_path(), "/server");
}

#[test]
fn additional_properties_are_expanded_per_field() {
    let unexpected = vec!["a/b".to_owned(), "a~b".to_owned()];

    let violations =
        additional_property_violations("/server", "/additionalProperties", "额外字段", &unexpected);
    let paths = violations
        .iter()
        .map(|item| item.instance_path())
        .collect::<Vec<_>>();

    assert_eq!(paths, vec!["/server/a~1b", "/server/a~0b"]);
}
