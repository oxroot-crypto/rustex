//! 环境变量值转换的端到端测试：类型、边界、联合类型与无 type 推断。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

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
struct Bounds {
    min: i64,
    max: i64,
    umax: u64,
}

#[test]
fn integer_boolean_number_array_and_object_are_coerced() {
    let schema = properties_schema(json!({
        "port": { "type": "integer" },
        "enabled": { "type": "boolean" },
        "ratio": { "type": "number" },
        "tags": { "type": "array", "items": { "type": "string" } },
        "meta": { "type": "object" }
    }));

    let value = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_PORT", "8080"),
                ("APP_ENABLED", "TRUE"),
                ("APP_RATIO", "0.5"),
                ("APP_TAGS", r#"["a","b"]"#),
                ("APP_META", r#"{"retries":3}"#),
            ],
        )
        .load_value()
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
}

#[test]
fn explicit_string_is_not_coerced() {
    let schema = properties_schema(json!({ "id": { "type": "string" } }));

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_ID", "true")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "id": "true" }));
}

#[test]
fn integer_boundaries_and_overflow() {
    let schema = ConfigSchema::for_type::<Bounds>().unwrap();
    let min = i64::MIN.to_string();
    let max = i64::MAX.to_string();
    let umax = u64::MAX.to_string();
    let value = ConfigLoader::new(schema.clone())
        .env(
            "APP_",
            [
                ("APP_MIN", min.as_str()),
                ("APP_MAX", max.as_str()),
                ("APP_UMAX", umax.as_str()),
            ],
        )
        .load_value()
        .unwrap();
    assert_eq!(value["min"], i64::MIN);
    assert_eq!(value["max"], i64::MAX);
    assert_eq!(value["umax"], u64::MAX);

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_UMAX", "18446744073709551616")])
        .load_value()
        .unwrap_err();
    assert_env_mapping_error(error, "APP_UMAX", "integer");
}

#[test]
fn integer_accepts_whitespace_plus_sign_and_leading_zeros() {
    let schema = properties_schema(json!({ "value": { "type": "integer" } }));

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "  +0042  ")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "value": 42 }));
}

#[test]
fn number_accepts_exponent_and_rejects_overflow() {
    let schema = properties_schema(json!({ "ratio": { "type": "number" } }));

    let value = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_RATIO", " 1e2 ")])
        .load_value()
        .unwrap();
    assert_eq!(value, json!({ "ratio": 100.0 }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_RATIO", "1e309")])
        .load_value()
        .unwrap_err();
    assert_env_mapping_error(error, "APP_RATIO", "number");
}

#[test]
fn boolean_is_case_insensitive_and_trims() {
    let schema = properties_schema(json!({ "flag": { "type": "boolean" } }));

    let truthy = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_FLAG", " TrUe ")])
        .load_value()
        .unwrap();
    let falsy = ConfigLoader::new(schema)
        .env("APP_", [("APP_FLAG", "fAlSe")])
        .load_value()
        .unwrap();

    assert_eq!(truthy, json!({ "flag": true }));
    assert_eq!(falsy, json!({ "flag": false }));
}

#[test]
fn string_preserves_raw_whitespace_and_numeric_looking_text() {
    let schema = properties_schema(json!({
        "message": { "type": "string" },
        "code": { "type": "string" }
    }));

    let value = ConfigLoader::new(schema)
        .env(
            "APP_",
            [("APP_MESSAGE", "  原样 🚀  "), ("APP_CODE", "007")],
        )
        .load_value()
        .unwrap();

    assert_eq!(value["message"], "  原样 🚀  ");
    assert_eq!(value["code"], "007");
}

#[test]
fn array_and_object_trim_surrounding_whitespace() {
    let schema = properties_schema(json!({
        "tags": { "type": "array", "items": { "type": "integer" } },
        "meta": { "type": "object" }
    }));

    let value = ConfigLoader::new(schema)
        .env(
            "APP_",
            [("APP_TAGS", "  [1, 2]  "), ("APP_META", "  {\"a\":1}  ")],
        )
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "tags": [1, 2], "meta": { "a": 1 } }));
}

#[test]
fn union_prefers_parseable_json_then_falls_back_to_string() {
    let schema = properties_schema(json!({
        "value": { "type": ["integer", "string"] }
    }));

    let numeric = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_VALUE", "12")])
        .load_value()
        .unwrap();
    let textual = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_VALUE", "twelve")])
        .load_value()
        .unwrap();
    let parsed_other_type = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "true")])
        .load_value()
        .unwrap();

    assert_eq!(numeric, json!({ "value": 12 }));
    assert_eq!(textual, json!({ "value": "twelve" }));
    assert_eq!(parsed_other_type, json!({ "value": "true" }));
}

#[test]
fn union_without_string_rejects_unparseable_text() {
    let schema = properties_schema(json!({
        "value": { "type": ["integer", "boolean"] }
    }));

    let parsed = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_VALUE", "true")])
        .load_value()
        .unwrap();
    assert_eq!(parsed, json!({ "value": true }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "abc")])
        .load_value()
        .unwrap_err();
    assert_env_mapping_error(error, "APP_VALUE", "任一类型");
}

#[test]
fn nullable_union_accepts_null_and_value() {
    let schema = properties_schema(json!({
        "timeout": { "type": ["integer", "null"] }
    }));

    let null_value = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_TIMEOUT", "null")])
        .load_value()
        .unwrap();
    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_TIMEOUT", "30")])
        .load_value()
        .unwrap();

    assert_eq!(null_value, json!({ "timeout": null }));
    assert_eq!(value, json!({ "timeout": 30 }));
}

#[test]
fn nullable_any_of_string_is_coerced_as_string() {
    let schema = properties_schema(json!({
        "value": { "anyOf": [ { "type": "string" }, { "type": "null" } ] }
    }));

    let text = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_VALUE", "42")])
        .load_value()
        .unwrap();
    let null = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "null")])
        .load_value()
        .unwrap();

    assert_eq!(text, json!({ "value": "42" }));
    assert_eq!(null, json!({ "value": null }));
}

#[test]
fn only_null_type_accepts_literal_null_and_rejects_other() {
    let schema = properties_schema(json!({ "value": { "type": "null" } }));

    let null_value = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_VALUE", "null")])
        .load_value()
        .unwrap();
    assert_eq!(null_value, json!({ "value": null }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "nil")])
        .load_value()
        .unwrap_err();
    assert_env_mapping_error(error, "APP_VALUE", "null");
}

#[test]
fn string_enum_infers_string_without_type() {
    let schema = properties_schema(json!({
        "mode": { "enum": ["fast", "slow"] },
        "code": { "enum": ["1", "2"] }
    }));

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_MODE", "fast"), ("APP_CODE", "1")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "mode": "fast", "code": "1" }));
    assert!(value["code"].is_string());
}

#[test]
fn numeric_const_infers_json_number_without_type() {
    let schema = properties_schema(json!({ "count": { "const": 7 } }));

    let value = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_COUNT", "7")])
        .load_value()
        .unwrap();
    assert_eq!(value, json!({ "count": 7 }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_COUNT", "8")])
        .load_value()
        .unwrap_err();
    assert!(matches!(error, ConfigError::Validation { .. }));
}

#[test]
fn numeric_enum_and_string_const_are_inferred_without_type() {
    let schema = properties_schema(json!({
        "level": { "enum": [1, 2] },
        "code": { "const": "007" }
    }));

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_LEVEL", "1"), ("APP_CODE", "007")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "level": 1, "code": "007" }));
    assert!(value["level"].is_number());
    assert!(value["code"].is_string());
}

#[test]
fn no_type_parses_json_then_keeps_string() {
    let schema = properties_schema(json!({ "value": {} }));

    let numeric = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_VALUE", "42")])
        .load_value()
        .unwrap();
    let textual = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", "hello")])
        .load_value()
        .unwrap();

    assert_eq!(numeric, json!({ "value": 42 }));
    assert_eq!(textual, json!({ "value": "hello" }));
}

#[test]
fn invalid_container_types_are_rejected() {
    let schema = properties_schema(json!({
        "tags": { "type": "array" },
        "meta": { "type": "object" }
    }));

    let array_error = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_TAGS", r#"{"a":1}"#)])
        .load_value()
        .unwrap_err();
    assert_env_mapping_error(array_error, "APP_TAGS", "array");

    let object_error = ConfigLoader::new(schema)
        .env("APP_", [("APP_META", "[1,2]")])
        .load_value()
        .unwrap_err();
    assert_env_mapping_error(object_error, "APP_META", "object");
}

#[test]
fn container_contents_are_validated_after_coercion() {
    let schema = properties_schema(json!({
        "tags": { "type": "array", "items": { "type": "integer" } }
    }));

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_TAGS", r#"["1","2"]"#)])
        .load_value()
        .unwrap_err();

    let violations = error.violations().expect("应为校验错误");
    assert!(
        violations
            .iter()
            .any(|item| item.instance_path().starts_with("/tags/"))
    );
}
