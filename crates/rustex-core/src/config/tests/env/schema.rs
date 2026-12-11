//! 环境变量 layer 的 schema 解析辅助函数测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;

use super::super::{
    has_composition, is_null_only_schema, match_property, nullable_variant_branches,
    resolve_object_schema,
};

#[test]
fn null_only_schema_detection_is_exact() {
    assert!(is_null_only_schema(&json!({ "const": null })));
    assert!(!is_null_only_schema(&json!({ "const": "x" })));
    assert!(is_null_only_schema(&json!({ "enum": [null] })));
    assert!(!is_null_only_schema(&json!({ "enum": [null, "x"] })));
    assert!(!is_null_only_schema(&json!({ "enum": ["x"] })));
    assert!(is_null_only_schema(&json!({ "type": "null" })));
    assert!(!is_null_only_schema(&json!({ "type": "string" })));
    assert!(is_null_only_schema(&json!({ "type": ["null"] })));
    assert!(!is_null_only_schema(&json!({ "type": ["null", "string"] })));
    assert!(!is_null_only_schema(&json!({ "type": [] })));
    assert!(!is_null_only_schema(&json!({})));
}

#[test]
fn nullable_variant_branches_require_a_pure_composition_wrapper() {
    let branches = json!([{ "type": "null" }]);

    assert!(nullable_variant_branches(&json!({ "anyOf": branches })).is_some());
    assert!(nullable_variant_branches(&json!({ "oneOf": branches })).is_some());

    for (keyword, value) in [
        ("type", json!("object")),
        ("properties", json!({})),
        ("additionalProperties", json!(false)),
        ("allOf", json!([])),
    ] {
        let mut schema = serde_json::Map::new();
        schema.insert(keyword.to_owned(), value);
        schema.insert("anyOf".to_owned(), branches.clone());

        assert!(
            nullable_variant_branches(&serde_json::Value::Object(schema)).is_none(),
            "{keyword} 存在时不得作为可空包装展开"
        );
    }
}

#[test]
fn composition_detection_requires_at_least_one_keyword() {
    for keyword in ["allOf", "anyOf", "oneOf"] {
        assert!(has_composition(&json!({ keyword: [] })), "{keyword}");
    }
    assert!(!has_composition(&json!({ "type": "object" })));
    assert!(!has_composition(&json!({})));
}

#[test]
fn nullable_composition_with_no_non_null_branch_is_rejected() {
    let schema = json!({
        "anyOf": [
            { "type": "null" },
            { "type": ["null"] }
        ]
    });

    let error = resolve_object_schema(&schema, &schema).expect_err("全 null 分支必须拒绝");
    assert_eq!(error.as_str(), "CONFIG_ENV_COMPOSITION_NO_BRANCH");
}

#[test]
fn property_matching_prefers_exact_then_normalized_names() {
    let properties = serde_json::from_value(json!({
        "db_url": { "type": "string" },
        "db-url": { "type": "string" },
        "log-level": { "type": "string" }
    }))
    .unwrap();

    let (name, _) = match_property(&properties, "db_url").unwrap().unwrap();
    assert_eq!(name, "db_url");

    let (name, _) = match_property(&properties, "log-level").unwrap().unwrap();
    assert_eq!(name, "log-level");

    let error = match_property(&properties, "dburl").unwrap_err();
    assert_eq!(error.as_str(), "CONFIG_ENV_AMBIGUOUS_KEY");
    let message = error.message();
    assert!(message.contains("db_url"), "{message}");
    assert!(message.contains("db-url"), "{message}");
    assert!(!message.contains("log-level"), "{message}");
}
