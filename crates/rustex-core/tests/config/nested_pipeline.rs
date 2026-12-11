//! 嵌套配置流水线与校验的端到端测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::{ConfigLoader, ConfigSchema};
use serde_json::json;

use crate::support::TempFile;
use crate::support::nested::*;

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
fn nested_object_and_array_pipeline_from_json_toml_inline_env() {
    let (json_file, toml_file) = pipeline_files();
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
