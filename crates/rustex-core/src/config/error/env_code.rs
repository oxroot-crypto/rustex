//! 环境变量映射失败的结构化错误码。
//!
//! 具体失败原因由内部 `EnvErrorKind` 表示，人类可读消息由
//! [`EnvErrorCode::message`] 生成；错误码只包含变量名、schema 路径与类型等
//! 元数据，绝不包含环境变量原始值。

use std::fmt;

use crate::error::{ErrorCode, ErrorCodeProvider};

use super::env_kind::EnvErrorKind;

/// 环境变量映射失败的结构化错误码。
///
/// 通过 [`EnvErrorCode::as_str`] 获取稳定的机器可读代码，通过
/// [`EnvErrorCode::message`] 或 [`Display`](fmt::Display) 获取人类可读原因。
/// 错误码只包含变量名、schema 路径与类型等元数据，绝不包含环境变量原始值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvErrorCode(EnvErrorKind);

impl EnvErrorCode {
    /// 由内部原因构造错误码。
    pub(crate) fn new(kind: EnvErrorKind) -> Self {
        Self(kind)
    }

    /// 返回内部原因，供消息格式化使用。
    pub(crate) fn kind(&self) -> &EnvErrorKind {
        &self.0
    }

    /// 返回稳定的机器可读错误码。
    ///
    /// # Returns
    /// 形如 `CONFIG_ENV_INVALID_INTEGER` 的大写下划线代码；发布后不得随意变更。
    pub fn as_str(&self) -> &'static str {
        match self.kind() {
            EnvErrorKind::EmptyKey => "CONFIG_ENV_EMPTY_KEY",
            EnvErrorKind::EmptySegment => "CONFIG_ENV_EMPTY_SEGMENT",
            EnvErrorKind::PathTooDeep { .. } => "CONFIG_ENV_PATH_TOO_DEEP",
            EnvErrorKind::PropertiesNotObject => "CONFIG_ENV_PROPERTIES_NOT_OBJECT",
            EnvErrorKind::UnknownKey { .. } => "CONFIG_ENV_UNKNOWN_KEY",
            EnvErrorKind::UnknownKeyAdditionalPropertiesFalse { .. } => {
                "CONFIG_ENV_UNKNOWN_KEY_ADDITIONAL_PROPERTIES_FALSE"
            }
            EnvErrorKind::CompositionNoBranch => "CONFIG_ENV_COMPOSITION_NO_BRANCH",
            EnvErrorKind::CompositionMultipleBranches => "CONFIG_ENV_COMPOSITION_MULTIPLE_BRANCHES",
            EnvErrorKind::NullableDepthExceeded { .. } => "CONFIG_ENV_NULLABLE_DEPTH_EXCEEDED",
            EnvErrorKind::AmbiguousKey { .. } => "CONFIG_ENV_AMBIGUOUS_KEY",
            EnvErrorKind::AdditionalPropertiesInvalid => "CONFIG_ENV_ADDITIONAL_PROPERTIES_INVALID",
            EnvErrorKind::CompositionUnsupported => "CONFIG_ENV_COMPOSITION_UNSUPPORTED",
            EnvErrorKind::NotObject { .. } => "CONFIG_ENV_NOT_OBJECT",
            EnvErrorKind::RefNotLocal { .. } => "CONFIG_ENV_REF_NOT_LOCAL",
            EnvErrorKind::RefUnresolved { .. } => "CONFIG_ENV_REF_UNRESOLVED",
            EnvErrorKind::RefDepthExceeded { .. } => "CONFIG_ENV_REF_DEPTH_EXCEEDED",
            EnvErrorKind::TypeArrayNotString => "CONFIG_ENV_TYPE_ARRAY_NOT_STRING",
            EnvErrorKind::TypeInvalid => "CONFIG_ENV_TYPE_INVALID",
            EnvErrorKind::PathConflict { .. } => "CONFIG_ENV_PATH_CONFLICT",
            EnvErrorKind::EmptyPath => "CONFIG_ENV_EMPTY_PATH",
            EnvErrorKind::ParentNotObject { .. } => "CONFIG_ENV_PARENT_NOT_OBJECT",
            EnvErrorKind::NonObjectConflict { .. } => "CONFIG_ENV_NON_OBJECT_CONFLICT",
            EnvErrorKind::RootNotObject => "CONFIG_ENV_ROOT_NOT_OBJECT",
            EnvErrorKind::ExpectedNull => "CONFIG_ENV_EXPECTED_NULL",
            EnvErrorKind::UnionMismatch { .. } => "CONFIG_ENV_UNION_MISMATCH",
            EnvErrorKind::UnsupportedSchemaType { .. } => "CONFIG_ENV_UNSUPPORTED_SCHEMA_TYPE",
            EnvErrorKind::InvalidBoolean => "CONFIG_ENV_INVALID_BOOLEAN",
            EnvErrorKind::InvalidInteger => "CONFIG_ENV_INVALID_INTEGER",
            EnvErrorKind::InvalidNumber => "CONFIG_ENV_INVALID_NUMBER",
            EnvErrorKind::InvalidContainer { .. } => "CONFIG_ENV_INVALID_CONTAINER",
        }
    }
}

impl fmt::Display for EnvErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "[{}] {}", self.as_str(), self.message())
    }
}

#[cfg(test)]
#[path = "../tests/error/env_code.rs"]
mod tests;

impl From<EnvErrorKind> for EnvErrorCode {
    fn from(kind: EnvErrorKind) -> Self {
        Self::new(kind)
    }
}

impl ErrorCodeProvider for EnvErrorCode {
    fn error_code(&self) -> ErrorCode {
        ErrorCode::new(self.as_str())
    }
}
