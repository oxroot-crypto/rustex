//! 嵌套配置的端到端测试：深层对象、映射、数组、可空对象、flatten、合并与深层 JSON Pointer。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::collections::HashMap;

use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use support::{TempFile, assert_env_mapping_error};

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
struct RegionConfig {
    region: Region,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
struct Region {
    name: String,
    cluster: Cluster,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
struct Cluster {
    endpoint: String,
    database: Database,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
struct Database {
    host: String,
    port: u16,
    replicas: Vec<Replica>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
struct Replica {
    host: String,
    weight: u16,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct ServicesConfig {
    services: HashMap<String, Service>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
struct Service {
    host: String,
    nested: ServiceNested,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
struct ServiceNested {
    port: u16,
    enabled: bool,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct OptionalRegion {
    server: Option<Region>,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct OptionalServices {
    services: Option<HashMap<String, Service>>,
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
struct FlattenedConfig {
    #[serde(flatten)]
    inner: FlattenInner,
    extra: String,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Fast,
    Slow,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct EnumLevelConfig {
    level: EnumLevel,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct EnumLevel {
    mode: Mode,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct N1 {
    n2: N2,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct N2 {
    n3: N3,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct N3 {
    n4: N4,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct N4 {
    n5: N5,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct N5 {
    value: String,
}

fn region_schema() -> ConfigSchema {
    ConfigSchema::for_type::<RegionConfig>().unwrap()
}

fn valid_region_json() -> Value {
    json!({
        "region": {
            "name": "eu",
            "cluster": {
                "endpoint": "https://eu.example",
                "database": {
                    "host": "db",
                    "port": 5432,
                    "replicas": [
                        { "host": "r1", "weight": 1 }
                    ]
                }
            }
        }
    })
}

fn open_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({})).unwrap()
}

#[test]
fn deep_nested_schema_generates_defs_chain() {
    let schema = region_schema();
    let document = schema.document();

    for name in ["Region", "Cluster", "Database", "Replica"] {
        assert!(
            document["$defs"].get(name).is_some(),
            "缺少 $defs/{name}: {document}"
        );
    }
    assert_eq!(document["properties"]["region"]["$ref"], "#/$defs/Region");
    assert!(schema.validate(&valid_region_json()).is_ok());
}

#[test]
fn five_level_env_path_maps_to_typed_config() {
    let schema = ConfigSchema::for_type::<N1>().unwrap();

    let config: N1 = ConfigLoader::new(schema)
        .env("APP_", [("APP_N2__N3__N4__N5__VALUE", "deep")])
        .load()
        .unwrap();

    assert_eq!(
        config,
        N1 {
            n2: N2 {
                n3: N3 {
                    n4: N4 {
                        n5: N5 {
                            value: "deep".to_owned()
                        }
                    }
                }
            }
        }
    );
}

#[test]
fn nested_object_and_array_pipeline_from_json_toml_inline_env() {
    let json_file = TempFile::new(
        "json",
        r#"{
            "region": {
                "name": "base",
                "cluster": {
                    "endpoint": "base.example",
                    "database": {
                        "host": "base-db",
                        "port": 1,
                        "replicas": [{ "host": "base-r", "weight": 1 }]
                    }
                }
            }
        }"#,
    );
    let toml_file = TempFile::new(
        "toml",
        concat!(
            "[region]\nname = \"toml\"\n",
            "[region.cluster]\nendpoint = \"toml.example\"\n",
            "[region.cluster.database]\nport = 2\n",
            "[[region.cluster.database.replicas]]\nhost = \"toml-r\"\nweight = 2\n"
        ),
    );
    let schema = region_schema();

    let config: RegionConfig = ConfigLoader::new(schema)
        .file(json_file.path())
        .file(toml_file.path())
        .layer(json!({ "region": { "cluster": { "database": { "host": "inline-db" } } } }))
        .env("APP_", [("APP_REGION__CLUSTER__DATABASE__PORT", "3")])
        .load()
        .unwrap();

    assert_eq!(
        config,
        RegionConfig {
            region: Region {
                name: "toml".to_owned(),
                cluster: Cluster {
                    endpoint: "toml.example".to_owned(),
                    database: Database {
                        host: "inline-db".to_owned(),
                        port: 3,
                        replicas: vec![Replica {
                            host: "toml-r".to_owned(),
                            weight: 2
                        }],
                    },
                },
            },
        }
    );
}

#[test]
fn nested_array_replacement_is_wholesale() {
    let schema = region_schema();
    let base = TempFile::new(
        "json",
        r#"{
            "region": {
                "name": "eu",
                "cluster": {
                    "endpoint": "e",
                    "database": {
                        "host": "db",
                        "port": 1,
                        "replicas": [
                            { "host": "a", "weight": 1 },
                            { "host": "b", "weight": 2 }
                        ]
                    }
                }
            }
        }"#,
    );

    let config: RegionConfig = ConfigLoader::new(schema)
        .file(base.path())
        .layer(json!({
            "region": { "cluster": { "database": { "replicas": [
                { "host": "c", "weight": 3 }
            ] } } }
        }))
        .load()
        .unwrap();

    assert_eq!(
        config.region.cluster.database.replicas,
        vec![Replica {
            host: "c".to_owned(),
            weight: 3
        }]
    );
}

#[test]
fn nested_array_can_be_replaced_by_env_json_text() {
    let schema = region_schema();

    let config: RegionConfig = ConfigLoader::new(schema)
        .layer(valid_region_json())
        .env(
            "APP_",
            [(
                "APP_REGION__CLUSTER__DATABASE__REPLICAS",
                r#"[{"host":"env-r","weight":9}]"#,
            )],
        )
        .load()
        .unwrap();

    assert_eq!(
        config.region.cluster.database.replicas,
        vec![Replica {
            host: "env-r".to_owned(),
            weight: 9
        }]
    );
}

#[test]
fn env_path_through_array_is_rejected() {
    let error = ConfigLoader::new(region_schema())
        .env(
            "APP_",
            [("APP_REGION__CLUSTER__DATABASE__REPLICAS__0__HOST", "r")],
        )
        .load_value()
        .unwrap_err();

    assert_env_mapping_error(
        error,
        "APP_REGION__CLUSTER__DATABASE__REPLICAS__0__HOST",
        "无法映射嵌套环境变量",
    );
}

#[test]
fn map_of_nested_structs_maps_from_env() {
    let schema = ConfigSchema::for_type::<ServicesConfig>().unwrap();

    let config: ServicesConfig = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_SERVICES__API__HOST", "api.example"),
                ("APP_SERVICES__API__NESTED__PORT", "8080"),
                ("APP_SERVICES__API__NESTED__ENABLED", "true"),
                ("APP_SERVICES__Worker__HOST", "worker.example"),
                ("APP_SERVICES__Worker__NESTED__PORT", "9090"),
                ("APP_SERVICES__Worker__NESTED__ENABLED", "false"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config.services["API"],
        Service {
            host: "api.example".to_owned(),
            nested: ServiceNested {
                port: 8080,
                enabled: true
            },
        }
    );
    assert_eq!(
        config.services["Worker"],
        Service {
            host: "worker.example".to_owned(),
            nested: ServiceNested {
                port: 9090,
                enabled: false
            },
        }
    );
}

#[test]
fn nullable_nested_struct_maps_from_env() {
    let schema = ConfigSchema::for_type::<OptionalRegion>().unwrap();

    let config: OptionalRegion = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_SERVER__NAME", "eu"),
                ("APP_SERVER__CLUSTER__ENDPOINT", "https://eu.example"),
                ("APP_SERVER__CLUSTER__DATABASE__HOST", "db"),
                ("APP_SERVER__CLUSTER__DATABASE__PORT", "5432"),
                (
                    "APP_SERVER__CLUSTER__DATABASE__REPLICAS",
                    r#"[{"host":"r1","weight":1}]"#,
                ),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config.server,
        Some(Region {
            name: "eu".to_owned(),
            cluster: Cluster {
                endpoint: "https://eu.example".to_owned(),
                database: Database {
                    host: "db".to_owned(),
                    port: 5432,
                    replicas: vec![Replica {
                        host: "r1".to_owned(),
                        weight: 1
                    }],
                },
            },
        })
    );
}

#[test]
fn nullable_nested_struct_accepts_null_and_json_text() {
    let schema = ConfigSchema::for_type::<OptionalRegion>().unwrap();

    let none: OptionalRegion = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_SERVER", "null")])
        .load()
        .unwrap();
    assert_eq!(none.server, None);

    let text = valid_region_json()["region"].clone().to_string();
    let some: OptionalRegion = ConfigLoader::new(schema)
        .env("APP_", [("APP_SERVER", text)])
        .load()
        .unwrap();
    assert_eq!(some.server.map(|region| region.name), Some("eu".to_owned()));
}

#[test]
fn nullable_nested_map_maps_from_env() {
    let schema = ConfigSchema::for_type::<OptionalServices>().unwrap();

    let config: OptionalServices = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_SERVICES__API__HOST", "api.example"),
                ("APP_SERVICES__API__NESTED__PORT", "8080"),
                ("APP_SERVICES__API__NESTED__ENABLED", "true"),
            ],
        )
        .load()
        .unwrap();

    let services = config.services.expect("services 应为 Some");
    assert_eq!(services["API"].nested.port, 8080);
}

#[test]
fn flattened_struct_properties_map_from_env() {
    let schema = ConfigSchema::for_type::<FlattenedConfig>().unwrap();

    let config: FlattenedConfig = ConfigLoader::new(schema)
        .env(
            "APP_",
            [
                ("APP_NAME", "rustex"),
                ("APP_NESTED__PORT", "8080"),
                ("APP_EXTRA", "extra"),
            ],
        )
        .load()
        .unwrap();

    assert_eq!(
        config,
        FlattenedConfig {
            inner: FlattenInner {
                name: "rustex".to_owned(),
                nested: FlattenNested { port: 8080 },
            },
            extra: "extra".to_owned(),
        }
    );
}

#[test]
fn nested_enum_validates_and_maps_from_env() {
    let schema = ConfigSchema::for_type::<EnumLevelConfig>().unwrap();
    assert!(
        schema
            .validate(&json!({ "level": { "mode": "fast" } }))
            .is_ok()
    );
    assert!(
        schema
            .validate(&json!({ "level": { "mode": "turbo" } }))
            .is_err()
    );

    let config: EnumLevelConfig = ConfigLoader::new(schema)
        .env("APP_", [("APP_LEVEL__MODE", "fast")])
        .load()
        .unwrap();

    assert_eq!(config.level.mode, Mode::Fast);
}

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
fn deep_toml_tables_and_array_of_tables_load() {
    let file = TempFile::new(
        "toml",
        concat!(
            "[region]\nname = \"eu\"\n",
            "[region.cluster]\nendpoint = \"https://eu.example\"\n",
            "[region.cluster.database]\nhost = \"db\"\nport = 5432\n",
            "[[region.cluster.database.replicas]]\nhost = \"r1\"\nweight = 1\n",
            "[[region.cluster.database.replicas]]\nhost = \"r2\"\nweight = 2\n"
        ),
    );
    let schema = region_schema();

    let config: RegionConfig = ConfigLoader::new(schema).file(file.path()).load().unwrap();

    assert_eq!(config.region.cluster.database.replicas.len(), 2);
    assert_eq!(config.region.cluster.database.replicas[1].host, "r2");
}

#[test]
fn nested_validation_reports_deep_paths() {
    let schema = region_schema();
    let violations = schema
        .validate(&json!({
            "region": {
                "name": "eu",
                "cluster": {
                    "endpoint": "e",
                    "database": {
                        "host": "db",
                        "port": "bad",
                        "replicas": [{ "host": "r", "weight": "bad" }],
                        "extra": 1
                    }
                }
            }
        }))
        .expect_err("深层字段应全部失败");
    let paths = violations
        .iter()
        .map(|item| item.instance_path())
        .collect::<Vec<_>>();

    for expected in [
        "/region/cluster/database/port",
        "/region/cluster/database/replicas/0/weight",
        "/region/cluster/database/extra",
    ] {
        assert!(paths.contains(&expected), "缺少路径 {expected}: {paths:?}");
    }
}

#[test]
fn nested_missing_required_field_reports_parent_object() {
    let schema = region_schema();
    let violations = schema
        .validate(&json!({
            "region": {
                "name": "eu",
                "cluster": {
                    "endpoint": "e",
                    "database": {
                        "host": "db",
                        "port": 1
                    }
                }
            }
        }))
        .expect_err("缺少 replicas");
    let violation = violations
        .iter()
        .find(|item| item.message().contains("replicas"))
        .expect("缺少 replicas 违规");

    assert_eq!(violation.instance_path(), "/region/cluster/database");
}

#[test]
fn deep_pointer_escapes_slash_and_tilde() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "a/b": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "c~d": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": { "value": { "type": "integer" } }
                    }
                }
            }
        }
    }))
    .unwrap();

    let violations = schema
        .validate(&json!({ "a/b": { "c~d": { "value": "bad" } } }))
        .expect_err("深层类型错误");
    assert!(
        violations
            .iter()
            .any(|item| item.instance_path() == "/a~1b/c~0d/value")
    );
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
