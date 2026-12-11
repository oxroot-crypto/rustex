//! 深层嵌套配置端到端测试共享的配置类型。

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::Deserialize;

/// 深层叶子。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct DeepLeaf {
    pub(crate) value: String,
}

/// 映射套映射配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct DeepMap {
    pub(crate) groups: HashMap<String, HashMap<String, DeepLeaf>>,
}

/// 递归树节点。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct TreeNode {
    pub(crate) value: i32,
    #[serde(default)]
    pub(crate) child: Option<Box<TreeNode>>,
}

/// 递归树配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct TreeConfig {
    pub(crate) root: TreeNode,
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
pub(crate) struct Wrapper {
    #[serde(flatten)]
    pub(crate) inner: FlattenInner,
    pub(crate) extra: String,
}

/// 嵌套 flatten 配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct NestedFlatten {
    pub(crate) wrapper: Wrapper,
}

/// kebab-case 外层配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(crate) struct KebabOuter {
    pub(crate) inner_config: KebabInner,
}

/// kebab-case 内层配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(crate) struct KebabInner {
    pub(crate) log_level: String,
    pub(crate) deep: KebabDeep,
}

/// kebab-case 深层配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(crate) struct KebabDeep {
    pub(crate) max_retry_count: u8,
}

/// 矩阵配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct MatrixConfig {
    pub(crate) matrix: Vec<Vec<u16>>,
}

/// 副本。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct Replica {
    pub(crate) host: String,
    pub(crate) weight: u16,
}

/// 可空副本列表。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct OptionalReplicas {
    pub(crate) replicas: Option<Vec<Replica>>,
}

/// 可空元素列表。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct NullableItems {
    pub(crate) items: Vec<Option<Replica>>,
}

/// 可空映射。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct NullableMap {
    pub(crate) replicas: HashMap<String, Option<Replica>>,
}

/// 映射服务。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct MapService {
    pub(crate) host: String,
    pub(crate) nested: MapNested,
}

/// 映射服务嵌套配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct MapNested {
    pub(crate) port: u16,
}

/// 可空服务映射。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct NullableServiceMap {
    pub(crate) services: HashMap<String, Option<MapService>>,
}

/// 可空模式枚举。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OptionalMode {
    /// 快速模式。
    Fast,
    /// 慢速模式。
    Slow,
}

/// 可空枚举配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
pub(crate) struct OptionalEnum {
    pub(crate) mode: Option<OptionalMode>,
}
