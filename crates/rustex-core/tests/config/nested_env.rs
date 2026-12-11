//! 嵌套配置环境变量映射的端到端测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::{ConfigLoader, ConfigSchema};
use serde_json::json;

use crate::support::assert_env_mapping_error;
use crate::support::nested::*;

#[test]
fn five_level_env_path_maps_to_typed_config() {
    let schema = ConfigSchema::for_type::<Level1Config>().unwrap();

    let config: Level1Config = ConfigLoader::new(schema)
        .env(
            "APP_",
            [("APP_LEVEL2__LEVEL3__LEVEL4__LEVEL5__VALUE", "deep")],
        )
        .load()
        .unwrap();

    assert_eq!(
        config,
        Level1Config {
            level2: Level2Config {
                level3: Level3Config {
                    level4: Level4Config {
                        level5: Level5Config {
                            value: "deep".to_owned()
                        }
                    }
                }
            }
        }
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
                is_enabled: true
            },
        }
    );
    assert_eq!(
        config.services["Worker"],
        Service {
            host: "worker.example".to_owned(),
            nested: ServiceNested {
                port: 9090,
                is_enabled: false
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
