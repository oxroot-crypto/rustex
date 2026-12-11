//! 嵌套配置合并语义的端到端测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::ConfigLoader;
use serde_json::json;

use crate::support::open_schema;

#[test]
fn nested_merge_preserves_siblings_and_replaces_arrays() {
    let value = ConfigLoader::new(open_schema())
        .layer(json!({
            "a": { "b": { "c": 1, "d": 2 }, "e": 3 },
            "items": [{ "id": 1, "tags": ["a"] }]
        }))
        .layer(json!({
            "a": { "b": { "c": 5 } },
            "items": [{ "id": 2 }]
        }))
        .load_value()
        .unwrap();

    assert_eq!(
        value,
        json!({
            "a": { "b": { "c": 5, "d": 2 }, "e": 3 },
            "items": [{ "id": 2 }]
        })
    );
}

#[test]
fn nested_null_and_scalar_replacements_follow_merge_rules() {
    let value = ConfigLoader::new(open_schema())
        .layer(json!({ "a": { "b": { "c": 1 } } }))
        .layer(json!({ "a": { "b": { "c": null } } }))
        .layer(json!({ "a": { "b": "scalar" } }))
        .load_value()
        .unwrap();
    assert_eq!(value, json!({ "a": { "b": "scalar" } }));

    let back = ConfigLoader::new(open_schema())
        .layer(json!({ "a": { "b": "scalar" } }))
        .layer(json!({ "a": { "b": { "c": 2, "d": null } } }))
        .load_value()
        .unwrap();
    assert_eq!(back, json!({ "a": { "b": { "c": 2, "d": null } } }));
}

#[test]
fn nested_map_objects_deep_merge_across_layers() {
    let value = ConfigLoader::new(open_schema())
        .layer(json!({ "services": { "api": { "host": "a", "port": 1 } } }))
        .layer(json!({ "services": { "api": { "port": 2 } } }))
        .load_value()
        .unwrap();

    assert_eq!(
        value,
        json!({ "services": { "api": { "host": "a", "port": 2 } } })
    );
}
