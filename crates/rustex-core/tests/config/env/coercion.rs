//! 环境变量标量、联合类型与 `null` 转换的端到端测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::support::{assert_env_mapping_code, properties_schema};

/// 长字符串边界测试使用的字符数量。
const LONG_STRING_LEN: usize = 100_000;

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct Bounds {
    min: i64,
    max: i64,
    umax: u64,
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
    assert_env_mapping_code(error, "APP_UMAX", "CONFIG_ENV_INVALID_INTEGER");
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
    assert_env_mapping_code(error, "APP_RATIO", "CONFIG_ENV_INVALID_NUMBER");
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
    assert_env_mapping_code(error, "APP_VALUE", "CONFIG_ENV_UNION_MISMATCH");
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
    assert_env_mapping_code(error, "APP_VALUE", "CONFIG_ENV_EXPECTED_NULL");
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
fn nullable_union_and_any_of_accept_padded_null() {
    let schema = properties_schema(json!({
        "timeout": { "type": ["integer", "null"] },
        "label": { "anyOf": [ { "type": "string" }, { "type": "null" } ] }
    }));

    let value = ConfigLoader::new(schema)
        .env(
            "APP_",
            [("APP_TIMEOUT", " null "), ("APP_LABEL", "\tnull\n")],
        )
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "timeout": null, "label": null }));
}

#[test]
fn special_characters_and_long_strings_are_preserved() {
    let schema = properties_schema(json!({ "value": { "type": "string" } }));
    let payload = "../\0<script>alert('x')</script>'; DROP TABLE users; -- 🚀";
    let loaded = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_VALUE", payload)])
        .load_value()
        .unwrap();
    assert_eq!(loaded["value"], payload);

    let long_value = "x".repeat(LONG_STRING_LEN);
    let loaded = ConfigLoader::new(schema)
        .env("APP_", [("APP_VALUE", long_value.as_str())])
        .load_value()
        .unwrap();
    assert_eq!(loaded["value"], long_value);
}
