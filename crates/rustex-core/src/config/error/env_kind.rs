//! 环境变量映射失败的具体原因。

/// `EnvErrorCode` 的内部具体原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EnvErrorKind {
    /// 去掉前缀后变量名为空。
    EmptyKey,
    /// 路径中出现空段。
    EmptySegment,
    /// 路径段数超过上限。
    PathTooDeep {
        /// 实际段数。
        segments: usize,
        /// 允许的最大段数。
        max: usize,
    },
    /// schema 的 `properties` 不是对象。
    PropertiesNotObject,
    /// schema 未声明该属性，但已声明其他属性。
    UnknownKey {
        /// 未知属性名。
        key: String,
        /// schema 已声明的属性名。
        known: Vec<String>,
    },
    /// schema 未声明属性，且 `additionalProperties` 为 `false`。
    UnknownKeyAdditionalPropertiesFalse {
        /// 未知属性名。
        key: String,
    },
    /// 组合 schema 没有可映射的非 null 分支。
    CompositionNoBranch,
    /// 组合 schema 包含多个非 null 分支。
    CompositionMultipleBranches,
    /// 可空组合 schema 的展开层数超过上限。
    NullableDepthExceeded {
        /// 允许的最大展开层数。
        max: usize,
    },
    /// 属性名归一化后匹配到多个 schema 属性。
    AmbiguousKey {
        /// 原始路径段。
        key: String,
        /// 归一化后命中的候选属性名。
        candidates: Vec<String>,
    },
    /// `additionalProperties` 的声明非法。
    AdditionalPropertiesInvalid,
    /// 路径映射不支持当前组合 schema。
    CompositionUnsupported,
    /// 当前 schema 类型无法映射嵌套环境变量。
    NotObject {
        /// schema 声明的类型列表。
        types: String,
    },
    /// `$ref` 不是同文档本地引用。
    RefNotLocal {
        /// 实际引用字符串。
        reference: String,
    },
    /// `$ref` 指向的本地节点不存在。
    RefUnresolved {
        /// 实际引用字符串。
        reference: String,
    },
    /// `$ref` 解析层数超过上限。
    RefDepthExceeded {
        /// 允许的最大解析层数。
        max: usize,
    },
    /// `type` 数组包含非字符串元素。
    TypeArrayNotString,
    /// `type` 声明不是字符串或字符串数组。
    TypeInvalid,
    /// 多条环境变量映射到重叠路径。
    PathConflict {
        /// 左侧变量名。
        left_variable: String,
        /// 右侧变量名。
        right_variable: String,
        /// 左侧映射路径。
        left_path: String,
        /// 右侧映射路径。
        right_path: String,
    },
    /// 映射路径为空。
    EmptyPath,
    /// 路径段的父节点不是对象。
    ParentNotObject {
        /// 路径段。
        segment: String,
    },
    /// 路径段与已有非对象值冲突。
    NonObjectConflict {
        /// 路径段。
        segment: String,
    },
    /// 环境变量层根节点不是对象。
    RootNotObject,
    /// 期望 `null`，但值不是 `null` 字面量。
    ExpectedNull,
    /// 联合类型无法匹配任何可解析类型。
    UnionMismatch {
        /// 期望的类型列表。
        expected: String,
    },
    /// schema 声明了不支持的类型名。
    UnsupportedSchemaType {
        /// 不支持的类型名。
        kind: String,
    },
    /// 值不是合法布尔值。
    InvalidBoolean,
    /// 值不是合法十进制整数。
    InvalidInteger,
    /// 值不是合法 JSON 数字。
    InvalidNumber,
    /// 值不是合法 JSON 容器。
    InvalidContainer {
        /// 容器类型（`array` 或 `object`）。
        kind: String,
    },
}
