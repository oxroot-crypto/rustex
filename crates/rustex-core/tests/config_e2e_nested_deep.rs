//! 更深层嵌套配置的端到端测试：映射套映射、递归树、flatten 嵌套、深层重命名与自定义容器。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::collections::HashMap;

use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use support::assert_env_mapping_error;

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct DeepLeaf {
    value: String,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct DeepMap {
    groups: HashMap<String, HashMap<String, DeepLeaf>>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct TreeNode {
    value: i32,
    #[serde(default)]
    child: Option<Box<TreeNode>>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct TreeConfig {
    root: TreeNode,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct FlattenInner {
    name: String,
    nested: FlattenNested,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct FlattenNested {
    port: u16,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct Wrapper {
    #[serde(flatten)]
    inner: FlattenInner,
    extra: String,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct NestedFlatten {
    wrapper: Wrapper,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
struct KebabOuter {
    inner_config: KebabInner,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
struct KebabInner {
    log_level: String,
    deep: KebabDeep,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
struct KebabDeep {
    max_retry_count: u8,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct MatrixConfig {
    matrix: Vec<Vec<u16>>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct Replica {
    host: String,
    weight: u16,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct OptionalReplicas {
    replicas: Option<Vec<Replica>>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct NullableItems {
    items: Vec<Option<Replica>>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct NullableMap {
    replicas: HashMap<String, Option<Replica>>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct MapService {
    host: String,
    nested: MapNested,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct MapNested {
    port: u16,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct NullableServiceMap {
    services: HashMap<String, Option<MapService>>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
enum OptionalMode {
    Fast,
    Slow,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct OptionalEnum {
    mode: Option<OptionalMode>,
}

fn open_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({})).unwrap()
}

#[test]
fn map_of_maps_maps_from_env_path() {
    let schema = ConfigSchema::for_type::<DeepMap>().unwrap();

    let config: DeepMap = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_GROUPS__TEAM_A__API__VALUE", "a"),
                ("APP_GROUPS__TEAM_A__WORKER__VALUE", "b"),
                ("APP_GROUPS__TEAM_B__API__VALUE", "c"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(config.groups["TEAM_A"]["API"].value, "a");
    assert_eq!(config.groups["TEAM_A"]["WORKER"].value, "b");
    assert_eq!(config.groups["TEAM_B"]["API"].value, "c");
}

#[test]
fn recursive_tree_maps_finite_deep_env_path() {
    let schema = ConfigSchema::for_type::<TreeConfig>().unwrap();

    let config: TreeConfig = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_ROOT__VALUE", "1"),
                ("APP_ROOT__CHILD__VALUE", "2"),
                ("APP_ROOT__CHILD__CHILD__VALUE", "3"),
            ],
        )
        .load()
        .unwrap();

    let child = config.root.child.expect("第一层 child");
    let grandchild = child.child.expect("第二层 child");
    assert_eq!(config.root.value, 1);
    assert_eq!(child.value, 2);
    assert_eq!(grandchild.value, 3);
    assert!(grandchild.child.is_none());
}

#[test]
fn flatten_inside_nested_object_maps_from_env() {
    let schema = ConfigSchema::for_type::<NestedFlatten>().unwrap();

    let config: NestedFlatten = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_WRAPPER__NAME", "rustex"),
                ("APP_WRAPPER__NESTED__PORT", "8080"),
                ("APP_WRAPPER__EXTRA", "extra"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config,
        NestedFlatten {
            wrapper: Wrapper {
                inner: FlattenInner {
                    name: "rustex".to_owned(),
                    nested: FlattenNested { port: 8080 },
                },
                extra: "extra".to_owned(),
            },
        }
    );
}

#[test]
fn deep_kebab_case_properties_map_from_env() {
    let schema = ConfigSchema::for_type::<KebabOuter>().unwrap();

    let config: KebabOuter = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_INNER_CONFIG__LOG_LEVEL", "debug"),
                ("APP_INNER_CONFIG__DEEP__MAX_RETRY_COUNT", "3"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config,
        KebabOuter {
            inner_config: KebabInner {
                log_level: "debug".to_owned(),
                deep: KebabDeep { max_retry_count: 3 },
            },
        }
    );
}

#[test]
fn nested_arrays_of_arrays_load_from_env_json_text() {
    let schema = ConfigSchema::for_type::<MatrixConfig>().unwrap();

    let config: MatrixConfig = ConfigLoader::new(schema)
        .env("APP_", [("APP_MATRIX", "[[1,2],[3],[4,5,6]]")])
        .load()
        .unwrap();

    assert_eq!(config.matrix, vec![vec![1, 2], vec![3], vec![4, 5, 6]]);
}

#[test]
fn optional_nested_array_accepts_json_text_and_null() {
    let schema = ConfigSchema::for_type::<OptionalReplicas>().unwrap();

    let some: OptionalReplicas = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_REPLICAS", r#"[{"host":"r","weight":1}]"#)])
        .load()
        .unwrap();
    assert_eq!(
        some.replicas,
        Some(vec![Replica {
            host: "r".to_owned(),
            weight: 1
        }])
    );

    let none: OptionalReplicas = ConfigLoader::new(schema)
        .env("APP_", [("APP_REPLICAS", "null")])
        .load()
        .unwrap();
    assert_eq!(none.replicas, None);
}

#[test]
fn array_of_nullable_structs_loads_from_env_json_text() {
    let schema = ConfigSchema::for_type::<NullableItems>().unwrap();

    let config: NullableItems = ConfigLoader::new(schema)
        .env("APP_", [("APP_ITEMS", r#"[{"host":"a","weight":1},null]"#)])
        .load()
        .unwrap();

    assert_eq!(
        config.items,
        vec![
            Some(Replica {
                host: "a".to_owned(),
                weight: 1
            }),
            None,
        ]
    );
}

#[test]
fn map_of_nullable_structs_loads_from_env_json_text() {
    let schema = ConfigSchema::for_type::<NullableMap>().unwrap();

    let config: NullableMap = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_REPLICAS__PRIMARY", r#"{"host":"primary","weight":1}"#),
                ("APP_REPLICAS__DISABLED", "null"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config.replicas["PRIMARY"],
        Some(Replica {
            host: "primary".to_owned(),
            weight: 1
        })
    );
    assert_eq!(config.replicas["DISABLED"], None);
}

#[test]
fn map_of_nullable_structs_maps_deep_env_path() {
    let schema = ConfigSchema::for_type::<NullableServiceMap>().unwrap();

    let config: NullableServiceMap = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_SERVICES__API__HOST", "api"),
                ("APP_SERVICES__API__NESTED__PORT", "8080"),
                ("APP_SERVICES__DISABLED", "null"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config.services["API"],
        Some(MapService {
            host: "api".to_owned(),
            nested: MapNested { port: 8080 },
        })
    );
    assert_eq!(config.services["DISABLED"], None);
}

#[test]
fn optional_nested_enum_accepts_value_and_null() {
    let schema = ConfigSchema::for_type::<OptionalEnum>().unwrap();

    let some: OptionalEnum = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_MODE", "fast")])
        .load()
        .unwrap();
    let none: OptionalEnum = ConfigLoader::new(schema)
        .env("APP_", [("APP_MODE", "null")])
        .load()
        .unwrap();

    assert_eq!(some.mode, Some(OptionalMode::Fast));
    assert_eq!(none.mode, None);
}

#[test]
fn deep_arbitrary_env_path_builds_nested_object() {
    let value = ConfigLoader::new(open_schema())
        .env("APP_", [("APP_A__B__C__D", "1")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "A": { "B": { "C": { "D": 1 } } } }));
}

#[test]
fn deep_parent_child_env_conflict_is_rejected() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "properties": {
            "region": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "cluster": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": { "endpoint": { "type": "string" } }
                    }
                }
            }
        }
    }))
    .unwrap();

    let error = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_REGION__CLUSTER", r#"{"endpoint":"e"}"#),
                ("APP_REGION__CLUSTER__ENDPOINT", "f"),
            ],
        )
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_REGION__CLUSTER", "重叠路径");
}

#[test]
fn deep_unknown_key_reports_known_properties() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "properties": {
            "region": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "cluster": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": { "endpoint": { "type": "string" } }
                    }
                }
            }
        }
    }))
    .unwrap();

    let error = ConfigLoader::new(schema)
        .env("APP_", [("APP_REGION__CLUSTER__ENDPOINTS", "e")])
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(error, "APP_REGION__CLUSTER__ENDPOINTS", "ENDPOINTS");
}

#[test]
fn root_ref_schema_maps_from_env() {
    let schema = ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": "#/$defs/Root",
        "$defs": {
            "Root": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "nested": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": { "value": { "type": "string" } }
                    }
                }
            }
        }
    }))
    .unwrap();

    let value = ConfigLoader::new(schema)
        .env("APP_", [("APP_NESTED__VALUE", "x")])
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "nested": { "value": "x" } }));
}

#[test]
fn root_nullable_object_maps_from_env() {
    let schema = ConfigSchema::for_type::<Option<NestedFlatten>>().unwrap();

    let config: Option<NestedFlatten> = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_WRAPPER__NAME", "rustex"),
                ("APP_WRAPPER__NESTED__PORT", "8080"),
                ("APP_WRAPPER__EXTRA", "extra"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config.map(|value| value.wrapper.inner.name),
        Some("rustex".to_owned())
    );
}
