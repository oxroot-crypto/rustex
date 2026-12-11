//! 环境变量数组与对象容器转换的端到端测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::ConfigLoader;
use serde_json::json;

use crate::support::{assert_env_mapping_code, properties_schema};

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
fn invalid_container_types_are_rejected() {
    let schema = properties_schema(json!({
        "tags": { "type": "array" },
        "meta": { "type": "object" }
    }));

    let array_error = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_TAGS", r#"{"a":1}"#)])
        .load_value()
        .unwrap_err();
    assert_env_mapping_code(array_error, "APP_TAGS", "CONFIG_ENV_INVALID_CONTAINER");

    let object_error = ConfigLoader::new(schema)
        .env("APP_", [("APP_META", "[1,2]")])
        .load_value()
        .unwrap_err();
    assert_env_mapping_code(object_error, "APP_META", "CONFIG_ENV_INVALID_CONTAINER");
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
