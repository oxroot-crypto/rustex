//! 环境变量错误码的人类可读消息。

use super::{EnvErrorCode, EnvErrorKind};

impl EnvErrorCode {
    /// 返回人类可读的错误原因。
    ///
    /// # Returns
    /// 描述具体失败原因的中文文本；不包含环境变量原始值。
    ///
    /// # Examples
    /// ```
    /// use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
    /// use serde_json::json;
    ///
    /// # fn main() -> Result<(), ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({
    ///     "type": "object",
    ///     "properties": { "port": { "type": "integer" } }
    /// }))?;
    /// let error = ConfigLoader::new(schema)
    ///     .env("APP_", [("APP_PORT", "bad")])
    ///     .load_value()
    ///     .unwrap_err();
    /// match error {
    ///     ConfigError::EnvMapping { code, .. } => {
    ///         assert!(code.message().contains("integer"));
    ///     }
    ///     other => panic!("unexpected error: {other}"),
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn message(&self) -> String {
        match self.kind() {
            EnvErrorKind::EmptyKey => "去掉前缀后变量名为空".to_owned(),
            EnvErrorKind::EmptySegment => "路径段不能为空（层级分隔符为 `__`）".to_owned(),
            EnvErrorKind::PathTooDeep { segments, max } => path_too_deep_message(*segments, *max),
            EnvErrorKind::PropertiesNotObject => "schema 的 `properties` 必须是对象".to_owned(),
            EnvErrorKind::UnknownKey { key, known } => unknown_key_message(key, known),
            EnvErrorKind::UnknownKeyAdditionalPropertiesFalse { key } => {
                unknown_key_additional_false_message(key)
            }
            EnvErrorKind::CompositionNoBranch => "组合 schema 没有可映射的非 null 分支".to_owned(),
            EnvErrorKind::CompositionMultipleBranches => composition_multiple_branches_message(),
            EnvErrorKind::NullableDepthExceeded { max } => nullable_depth_message(*max),
            EnvErrorKind::AmbiguousKey { key, candidates } => {
                ambiguous_key_message(key, candidates)
            }
            EnvErrorKind::AdditionalPropertiesInvalid => {
                "`additionalProperties` 必须是布尔值或对象".to_owned()
            }
            EnvErrorKind::CompositionUnsupported => composition_unsupported_message(),
            EnvErrorKind::NotObject { types } => not_object_message(types),
            EnvErrorKind::RefNotLocal { reference } => ref_not_local_message(reference),
            EnvErrorKind::RefUnresolved { reference } => ref_unresolved_message(reference),
            EnvErrorKind::RefDepthExceeded { max } => ref_depth_message(*max),
            EnvErrorKind::TypeArrayNotString => "schema 的 `type` 数组只能包含字符串".to_owned(),
            EnvErrorKind::TypeInvalid => "schema 的 `type` 必须是字符串或字符串数组".to_owned(),
            EnvErrorKind::PathConflict {
                left_variable,
                right_variable,
                left_path,
                right_path,
            } => path_conflict_message(left_variable, right_variable, left_path, right_path),
            EnvErrorKind::EmptyPath => "环境变量映射路径为空".to_owned(),
            EnvErrorKind::ParentNotObject { segment } => parent_not_object_message(segment),
            EnvErrorKind::NonObjectConflict { segment } => non_object_conflict_message(segment),
            EnvErrorKind::RootNotObject => "环境变量层根节点必须是对象".to_owned(),
            EnvErrorKind::ExpectedNull => "期望 null，仅接受字面量 `null`".to_owned(),
            EnvErrorKind::UnionMismatch { expected } => union_mismatch_message(expected),
            EnvErrorKind::UnsupportedSchemaType { kind } => unsupported_schema_type_message(kind),
            EnvErrorKind::InvalidBoolean => invalid_boolean_message(),
            EnvErrorKind::InvalidInteger => "期望 integer，实际值不是合法十进制整数".to_owned(),
            EnvErrorKind::InvalidNumber => "期望 number，实际值不是合法 JSON 数字".to_owned(),
            EnvErrorKind::InvalidContainer { kind } => invalid_container_message(kind),
        }
    }
}

fn path_too_deep_message(segments: usize, max: usize) -> String {
    format!("路径包含 {segments} 段，超过上限 {max} 段")
}

fn unknown_key_message(key: &str, known: &[String]) -> String {
    if known.is_empty() {
        format!("schema 未声明属性 `{key}`")
    } else {
        format!(
            "schema 未声明属性 `{key}`（已声明：`{}`）",
            known.join("`, `")
        )
    }
}

fn unknown_key_additional_false_message(key: &str) -> String {
    format!("schema 未声明属性 `{key}`，且 `additionalProperties` 为 false")
}

fn composition_multiple_branches_message() -> String {
    "组合 schema 包含多个非 null 分支，无法按路径展开".to_owned()
}

fn nullable_depth_message(max: usize) -> String {
    format!("可空组合 schema 解析层数过深（上限 {max} 层）")
}

fn ambiguous_key_message(key: &str, candidates: &[String]) -> String {
    format!(
        "路径段 `{key}` 归一化后匹配到多个 schema 属性：`{}`",
        candidates.join("`, `")
    )
}

fn composition_unsupported_message() -> String {
    "环境变量路径映射不支持 `allOf` 或未展开的 `anyOf`/`oneOf` 组合 schema".to_owned()
}

fn not_object_message(types: &str) -> String {
    format!("当前 schema 类型为 `{types}`，无法映射嵌套环境变量")
}

fn ref_not_local_message(reference: &str) -> String {
    format!("仅支持同文档本地 `$ref`，实际引用为 `{reference}`")
}

fn ref_unresolved_message(reference: &str) -> String {
    format!("无法解析 `$ref`：`{reference}`")
}

fn ref_depth_message(max: usize) -> String {
    format!("`$ref` 解析超过 {max} 层，可能存在循环引用")
}

fn path_conflict_message(
    left_variable: &str,
    right_variable: &str,
    left_path: &str,
    right_path: &str,
) -> String {
    format!(
        "变量 `{left_variable}` 与 `{right_variable}` 映射到重叠路径（{left_path} 与 {right_path}）"
    )
}

fn parent_not_object_message(segment: &str) -> String {
    format!("路径 `{segment}` 的父节点不是对象")
}

fn non_object_conflict_message(segment: &str) -> String {
    format!("路径 `{segment}` 与已有非对象值冲突")
}

fn union_mismatch_message(expected: &str) -> String {
    format!("期望类型 `{expected}`，实际值无法解析为其中任一类型")
}

fn unsupported_schema_type_message(kind: &str) -> String {
    format!("不支持的 schema 类型 `{kind}`")
}

fn invalid_boolean_message() -> String {
    "期望 boolean，仅接受 true/false（大小写不敏感）".to_owned()
}

fn invalid_container_message(kind: &str) -> String {
    format!("期望 {kind}，实际值不是合法 JSON {kind}")
}

#[cfg(test)]
mod tests {
    // 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::{EnvErrorCode, EnvErrorKind};

    fn message(kind: EnvErrorKind) -> String {
        EnvErrorCode::from(kind).message()
    }

    #[test]
    fn error_messages_are_exact_for_contextual_errors() {
        assert_eq!(
            message(EnvErrorKind::PathTooDeep {
                segments: 65,
                max: 64,
            }),
            "路径包含 65 段，超过上限 64 段"
        );
        assert_eq!(
            message(EnvErrorKind::UnknownKeyAdditionalPropertiesFalse {
                key: "extra".to_owned(),
            }),
            "schema 未声明属性 `extra`，且 `additionalProperties` 为 false"
        );
        assert_eq!(
            message(EnvErrorKind::NullableDepthExceeded { max: 32 }),
            "可空组合 schema 解析层数过深（上限 32 层）"
        );
        assert_eq!(
            message(EnvErrorKind::RefNotLocal {
                reference: "http://example.com/schema".to_owned(),
            }),
            "仅支持同文档本地 `$ref`，实际引用为 `http://example.com/schema`"
        );
        assert_eq!(
            message(EnvErrorKind::RefUnresolved {
                reference: "#/missing".to_owned(),
            }),
            "无法解析 `$ref`：`#/missing`"
        );
        assert_eq!(
            message(EnvErrorKind::ParentNotObject {
                segment: "server".to_owned(),
            }),
            "路径 `server` 的父节点不是对象"
        );
        assert_eq!(
            message(EnvErrorKind::NonObjectConflict {
                segment: "server".to_owned(),
            }),
            "路径 `server` 与已有非对象值冲突"
        );
        assert_eq!(
            message(EnvErrorKind::UnionMismatch {
                expected: "string".to_owned(),
            }),
            "期望类型 `string`，实际值无法解析为其中任一类型"
        );
        assert_eq!(
            message(EnvErrorKind::UnsupportedSchemaType {
                kind: "custom".to_owned(),
            }),
            "不支持的 schema 类型 `custom`"
        );
    }
}
