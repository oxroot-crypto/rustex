//! JSON Schema 构造、编译与校验的端到端测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;

use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::support::TempFile;

#[derive(Debug, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
// 字段仅用于生成 schema，测试不直接读取。
#[allow(dead_code)]
struct DerivedSchema {
    log_level: String,
    #[serde(default)]
    timeout: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Fast,
    Slow,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct ModeConfig {
    mode: Mode,
}

#[derive(Debug, JsonSchema)]
struct MapConfig {
    // 字段仅用于生成 schema，测试不直接读取。
    #[allow(dead_code)]
    limits: HashMap<String, u16>,
}

fn fixture_schema_path() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/config/fixtures/config_schema.json"
    )
    .to_owned()
}

#[test]
fn derived_schema_has_draft_marker_required_and_additional_properties() {
    let schema = ConfigSchema::for_type::<DerivedSchema>().unwrap();
    let document = schema.document();

    let draft = document["$schema"].as_str().unwrap();
    assert!(draft.contains("2020-12"), "unexpected draft: {draft}");
    assert!(
        document["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item == "log-level")
    );
    assert!(document["properties"].get("log-level").is_some());
    assert!(document["properties"].get("timeout").is_some());
    assert_eq!(document["additionalProperties"], false);
}

#[test]
fn derived_schema_validates_nullable_and_rejects_unknown() {
    let schema = ConfigSchema::for_type::<DerivedSchema>().unwrap();

    assert!(schema.validate(&json!({ "log-level": "debug" })).is_ok());
    assert!(
        schema
            .validate(&json!({ "log-level": "debug", "timeout": null }))
            .is_ok()
    );
    assert!(
        schema
            .validate(&json!({ "log-level": "debug", "timeout": "soon" }))
            .is_err()
    );

    let violations = schema
        .validate(&json!({ "log-level": "debug", "extra": 1 }))
        .expect_err("额外字段必须失败");
    assert!(
        violations
            .iter()
            .any(|item| item.instance_path() == "/extra")
    );
}

#[test]
fn generated_document_recompiles_and_validates() {
    let schema = ConfigSchema::for_type::<DerivedSchema>().unwrap();
    let exported = schema.document().clone();

    let recompiled = ConfigSchema::from_json_schema(exported).unwrap();

    assert!(
        recompiled
            .validate(&json!({ "log-level": "debug", "timeout": 30 }))
            .is_ok()
    );
    assert!(recompiled.validate(&json!({})).is_err());
}

#[test]
fn derived_enum_schema_round_trips_through_env() {
    let schema = ConfigSchema::for_type::<ModeConfig>().unwrap();
    assert!(schema.validate(&json!({ "mode": "fast" })).is_ok());
    assert!(schema.validate(&json!({ "mode": "turbo" })).is_err());

    let config: ModeConfig = ConfigLoader::new(schema)
        .env("APP_", [("APP_MODE", "fast")])
        .load()
        .unwrap();
    assert_eq!(config.mode, Mode::Fast);
}

#[test]
fn derived_map_schema_uses_additional_properties_schema() {
    let schema = ConfigSchema::for_type::<MapConfig>().unwrap();
    let limits = &schema.document()["properties"]["limits"];

    assert_eq!(limits["type"], "object");
    assert!(limits.get("additionalProperties").is_some());
    assert!(schema.validate(&json!({ "limits": { "api": 3 } })).is_ok());
    assert!(
        schema
            .validate(&json!({ "limits": { "api": "many" } }))
            .is_err()
    );
}

#[test]
fn from_json_schema_supports_draft_07() {
    let schema = ConfigSchema::from_json_schema(json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "type": "object",
        "required": ["server"],
        "properties": {
            "server": { "$ref": "#/definitions/Server" }
        },
        "definitions": {
            "Server": {
                "type": "object",
                "required": ["port"],
                "properties": { "port": { "type": "integer" } }
            }
        }
    }))
    .unwrap();

    assert!(
        schema
            .validate(&json!({ "server": { "port": 8080 } }))
            .is_ok()
    );
    assert!(schema.validate(&json!({ "server": {} })).is_err());
}

#[test]
fn from_json_schema_supports_draft_2019_09() {
    let schema = ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2019-09/schema",
        "type": "object",
        "required": ["name"],
        "properties": { "name": { "type": "string" } }
    }))
    .unwrap();

    assert!(schema.validate(&json!({ "name": "rustex" })).is_ok());
    assert!(schema.validate(&json!({ "name": 1 })).is_err());
}

#[test]
fn invalid_schema_is_rejected_with_detail() {
    for document in [json!({ "type": 42 }), json!({ "properties": [] })] {
        let error = ConfigSchema::from_json_schema(document).expect_err("schema 必须无效");

        match error {
            ConfigError::InvalidSchema { detail, .. } => assert!(!detail.is_empty()),
            other => panic!("期望 InvalidSchema 错误，实际为 {other:?}"),
        }
    }
}

#[test]
fn remote_and_file_refs_are_rejected_offline() {
    for reference in [
        "https://example.com/schema.json",
        "http://example.com/schema.json",
        "file:///tmp/schema.json",
    ] {
        let error = ConfigSchema::from_json_schema(json!({ "$ref": reference }))
            .expect_err("远程或文件引用必须失败");

        assert!(matches!(error, ConfigError::InvalidSchema { .. }));
    }
}

#[test]
fn unresolved_local_ref_is_rejected() {
    let error = ConfigSchema::from_json_schema(json!({
        "$ref": "#/$defs/Missing"
    }))
    .expect_err("未解析的本地引用必须失败");

    assert!(matches!(error, ConfigError::InvalidSchema { .. }));
}

#[test]
fn local_ref_schema_compiles_and_validates() {
    let schema = ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": { "service": { "$ref": "#/$defs/Service" } },
        "$defs": {
            "Service": {
                "type": "object",
                "required": ["port"],
                "properties": { "port": { "type": "integer" } }
            }
        }
    }))
    .unwrap();

    assert!(
        schema
            .validate(&json!({ "service": { "port": 8080 } }))
            .is_ok()
    );
    assert!(schema.validate(&json!({ "service": {} })).is_err());
}

#[test]
fn boolean_schemas_are_supported() {
    let accept_all = ConfigSchema::from_json_schema(json!(true)).unwrap();
    assert!(accept_all.validate(&json!({ "anything": [1, 2] })).is_ok());

    let reject_all = ConfigSchema::from_json_schema(json!(false)).unwrap();
    assert!(reject_all.validate(&json!({})).is_err());
}

#[test]
fn empty_schema_accepts_any_value() {
    let schema = ConfigSchema::from_json_schema(json!({})).unwrap();

    for value in [json!(null), json!(1), json!([1, 2]), json!({ "a": 1 })] {
        assert!(schema.validate(&value).is_ok(), "value = {value}");
    }
}

#[test]
fn validation_collects_all_violations() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name", "port"],
        "additionalProperties": false,
        "properties": {
            "name": { "type": "string" },
            "port": { "type": "integer", "minimum": 1 }
        }
    }))
    .unwrap();

    let violations = schema
        .validate(&json!({ "name": 1, "port": 0, "extra": true }))
        .expect_err("三个字段均违规");

    assert!(violations.len() >= 3);
    for path in ["/name", "/port", "/extra"] {
        assert!(
            violations.iter().any(|item| item.instance_path() == path),
            "缺少路径 {path}: {violations:?}"
        );
    }
}

#[test]
fn violation_paths_escape_slash_tilde_and_unicode() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": { "type": "integer" }
    }))
    .unwrap();

    let violations = schema
        .validate(&json!({ "a/b": "x", "a~b": "y", "配置": "z" }))
        .expect_err("三个值均违规");
    let paths = violations
        .iter()
        .map(|item| item.instance_path())
        .collect::<Vec<_>>();

    for expected in ["/a~1b", "/a~0b", "/配置"] {
        assert!(paths.contains(&expected), "缺少路径 {expected}: {paths:?}");
    }
}

#[test]
fn missing_required_violation_uses_root_pointer() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name"],
        "properties": { "name": { "type": "string" } }
    }))
    .unwrap();

    let violations = schema.validate(&json!({})).expect_err("缺少必填字段");
    let root = violations
        .iter()
        .find(|item| item.instance_path().is_empty())
        .expect("根路径违规");

    assert!(root.to_string().starts_with("<root>:"));
}

#[test]
fn schema_from_json_file_loads_and_validates() {
    let schema = ConfigSchema::from_json_file(fixture_schema_path()).unwrap();

    assert!(schema.validate(&json!({ "name": "rustex" })).is_ok());
    assert!(schema.validate(&json!({})).is_err());
    assert!(
        schema
            .validate(&json!({ "name": "rustex", "extra": 1 }))
            .is_err()
    );
}

#[test]
fn schema_from_missing_file_reports_read_error() {
    let missing = format!("{}.missing", fixture_schema_path());

    let error = ConfigSchema::from_json_file(missing).expect_err("schema 文件不存在");

    assert!(matches!(error, ConfigError::ReadFile { .. }));
}

#[test]
fn schema_from_malformed_file_reports_parse_error() {
    let file = TempFile::new("json", "{");

    let error = ConfigSchema::from_json_file(file.path()).expect_err("schema 文件格式错误");

    assert!(matches!(error, ConfigError::ParseFile { .. }));
}

#[test]
fn schema_from_invalid_document_reports_invalid_schema() {
    let file = TempFile::new("json", r#"{"type":42}"#);

    let error = ConfigSchema::from_json_file(file.path()).expect_err("schema 文档无效");

    assert!(matches!(error, ConfigError::InvalidSchema { .. }));
}

#[test]
fn schema_from_non_utf8_file_reports_read_error() {
    let file = TempFile::new("json", [0xFF_u8, 0xFE]);

    let error = ConfigSchema::from_json_file(file.path()).expect_err("schema 文件不是 UTF-8");

    assert!(matches!(error, ConfigError::ReadFile { .. }));
}

#[test]
fn document_returns_original_schema() {
    let document = json!({
        "type": "object",
        "properties": { "name": { "type": "string" } }
    });
    let schema = ConfigSchema::from_json_schema(document.clone()).unwrap();

    assert_eq!(schema.document(), &document);
}

#[test]
fn schema_clone_remains_valid() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name"],
        "properties": { "name": { "type": "string" } }
    }))
    .unwrap();
    let clone = schema.clone();

    assert!(clone.validate(&json!({ "name": "rustex" })).is_ok());
    assert!(schema.validate(&json!({})).is_err());
}
