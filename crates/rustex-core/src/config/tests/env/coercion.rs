//! 环境变量值类型转换的单元测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;

use super::{assert_env_code, assert_env_message, layer, properties_schema};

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
fn integer_boundary_neighbors_are_enforced() {
    let schema = properties_schema(json!({ "value": { "type": "integer" } }));

    let at_min = layer(
        &schema,
        "APP_",
        &[("APP_VALUE", i64::MIN.to_string().as_str())],
    )
    .unwrap();
    assert_eq!(at_min["value"].as_i64(), Some(i64::MIN));

    let above_min = layer(
        &schema,
        "APP_",
        &[("APP_VALUE", (i64::MIN + 1).to_string().as_str())],
    )
    .unwrap();
    assert_eq!(above_min["value"].as_i64(), Some(i64::MIN + 1));

    let below_max = layer(
        &schema,
        "APP_",
        &[("APP_VALUE", (u64::MAX - 1).to_string().as_str())],
    )
    .unwrap();
    assert_eq!(below_max["value"].as_u64(), Some(u64::MAX - 1));

    let at_max = layer(
        &schema,
        "APP_",
        &[("APP_VALUE", u64::MAX.to_string().as_str())],
    )
    .unwrap();
    assert_eq!(at_max["value"].as_u64(), Some(u64::MAX));

    let below_min = (i128::from(i64::MIN) - 1).to_string();
    let error = layer(&schema, "APP_", &[("APP_VALUE", below_min.as_str())]).expect_err("下界越界");
    assert_env_code(error, "CONFIG_ENV_INVALID_INTEGER");

    let above_max = (u128::from(u64::MAX) + 1).to_string();
    let error = layer(&schema, "APP_", &[("APP_VALUE", above_max.as_str())]).expect_err("上界越界");
    assert_env_code(error, "CONFIG_ENV_INVALID_INTEGER");
}

#[test]
fn invalid_env_number_is_rejected() {
    let schema = properties_schema(json!({ "ratio": { "type": "number" } }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_RATIO", "abc")]).expect_err("bad number");

    assert_env_message(error, "number");
}

#[test]
fn invalid_env_boolean_is_rejected() {
    let schema = properties_schema(json!({ "enabled": { "type": "boolean" } }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_ENABLED", "yes")]).expect_err("bad boolean");

    assert_env_message(error, "boolean");
}

#[test]
fn invalid_env_array_is_rejected() {
    let schema = properties_schema(json!({
        "tags": { "type": "array", "items": { "type": "string" } }
    }));

    let error = layer(&schema, "RUSTEX_", &[("RUSTEX_TAGS", "[1,")]).expect_err("bad array");

    assert_env_message(error, "array");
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
fn nullable_null_accepts_surrounding_whitespace() {
    let schema = properties_schema(json!({
        "timeout": { "type": ["integer", "null"] }
    }));

    let value = layer(&schema, "RUSTEX_", &[("RUSTEX_TIMEOUT", " null ")]).unwrap();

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

    assert_env_message(error, "object");
}

#[test]
fn nullable_any_of_null_accepts_surrounding_whitespace() {
    let schema = properties_schema(json!({
        "value": { "anyOf": [ { "type": "string" }, { "type": "null" } ] }
    }));

    let value = layer(&schema, "APP_", &[("APP_VALUE", "\tnull\n")]).unwrap();

    assert_eq!(value, json!({ "value": null }));
}
