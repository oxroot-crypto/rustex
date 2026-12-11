//! 嵌套配置端到端测试共享的配置类型与夹具。

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use rustex_core::config::ConfigSchema;

use super::TempFile;

/// 深层区域配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegionConfig {
    pub(crate) region: Region,
}

/// 区域。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Region {
    pub(crate) name: String,
    pub(crate) cluster: Cluster,
}

/// 集群。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cluster {
    pub(crate) endpoint: String,
    pub(crate) database: Database,
}

/// 数据库。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Database {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) replicas: Vec<Replica>,
}

/// 副本。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Replica {
    pub(crate) host: String,
    pub(crate) weight: u16,
}

/// 服务映射配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct ServicesConfig {
    pub(crate) services: std::collections::HashMap<String, Service>,
}

/// 单个服务。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Service {
    pub(crate) host: String,
    pub(crate) nested: ServiceNested,
}

/// 服务嵌套配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ServiceNested {
    pub(crate) port: u16,
    #[serde(rename = "enabled")]
    pub(crate) is_enabled: bool,
}

/// 可空区域配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct OptionalRegion {
    pub(crate) server: Option<Region>,
}

/// 可空服务映射配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct OptionalServices {
    pub(crate) services: Option<std::collections::HashMap<String, Service>>,
}

/// flatten 内部配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct FlattenInner {
    pub(crate) name: String,
    pub(crate) nested: FlattenNested,
}

/// flatten 嵌套配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct FlattenNested {
    pub(crate) port: u16,
}

/// flatten 外层配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct FlattenedConfig {
    #[serde(flatten)]
    pub(crate) inner: FlattenInner,
    pub(crate) extra: String,
}

/// 模式枚举。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    /// 快速模式。
    Fast,
    /// 慢速模式。
    Slow,
}

/// 枚举层级配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct EnumLevelConfig {
    pub(crate) level: EnumLevel,
}

/// 枚举层级。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct EnumLevel {
    pub(crate) mode: Mode,
}

/// 五层嵌套配置第 1 层。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct Level1Config {
    pub(crate) level2: Level2Config,
}

/// 五层嵌套配置第 2 层。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct Level2Config {
    pub(crate) level3: Level3Config,
}

/// 五层嵌套配置第 3 层。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct Level3Config {
    pub(crate) level4: Level4Config,
}

/// 五层嵌套配置第 4 层。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct Level4Config {
    pub(crate) level5: Level5Config,
}

/// 五层嵌套配置第 5 层。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct Level5Config {
    pub(crate) value: String,
}

/// 构造区域配置 schema。
pub(crate) fn region_schema() -> ConfigSchema {
    ConfigSchema::for_type::<RegionConfig>().expect("区域 schema 应可编译")
}

/// 返回一份合法的区域配置 JSON。
pub(crate) fn valid_region_json() -> Value {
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

/// 创建 JSON 与 TOML 两个文件层，供嵌套流水线测试使用。
pub(crate) fn pipeline_files() -> (TempFile, TempFile) {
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
    (json_file, toml_file)
}
