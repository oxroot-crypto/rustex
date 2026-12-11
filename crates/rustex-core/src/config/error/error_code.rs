//! 配置错误的稳定机器可读代码。

use std::fmt;

use crate::error::ErrorCode;

/// 配置错误的稳定机器可读代码。
///
/// 代码与 [`ConfigError`](super::ConfigError) 的错误类别一一对应；人类可读消息
/// 请使用错误的 `Display` 输出。调用方可通过 [`crate::error::ErrorCodeProvider`]
/// 获取与模块无关的统一错误码。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ConfigErrorCode {
    /// JSON Schema 无法编译，或引用了离线模式下不可解析的资源。
    InvalidSchema,
    /// 配置文件读取失败。
    ReadFile,
    /// 配置文件扩展名不受支持。
    UnsupportedFormat,
    /// 配置文件超过大小上限。
    FileTooLarge,
    /// 配置层输入嵌套深度超过上限。
    MergeDepthExceeded,
    /// 配置文件解析失败。
    ParseFile,
    /// 合并后的配置未通过 schema 校验。
    Validation,
    /// 环境变量无法映射到 schema 或无法按声明类型转换。
    EnvMapping,
    /// 环境变量前缀为空。
    EmptyEnvPrefix,
    /// 已通过 schema 校验的值无法反序列化为目标类型。
    Deserialize,
}

impl ConfigErrorCode {
    /// 返回稳定的字符串代码。
    ///
    /// # Returns
    /// 形如 `CONFIG_INVALID_SCHEMA` 的大写下划线代码；发布后不得随意变更。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSchema => "CONFIG_INVALID_SCHEMA",
            Self::ReadFile => "CONFIG_READ_FILE",
            Self::UnsupportedFormat => "CONFIG_UNSUPPORTED_FORMAT",
            Self::FileTooLarge => "CONFIG_FILE_TOO_LARGE",
            Self::MergeDepthExceeded => "CONFIG_MERGE_DEPTH_EXCEEDED",
            Self::ParseFile => "CONFIG_PARSE_FILE",
            Self::Validation => "CONFIG_VALIDATION",
            Self::EnvMapping => "CONFIG_ENV_MAPPING",
            Self::EmptyEnvPrefix => "CONFIG_EMPTY_ENV_PREFIX",
            Self::Deserialize => "CONFIG_DESERIALIZE",
        }
    }
}

impl fmt::Display for ConfigErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<ConfigErrorCode> for ErrorCode {
    fn from(code: ConfigErrorCode) -> Self {
        Self::new(code.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::ConfigErrorCode;
    use crate::error::ErrorCode;

    #[test]
    fn codes_are_stable_upper_snake_case() {
        let cases = [
            (ConfigErrorCode::InvalidSchema, "CONFIG_INVALID_SCHEMA"),
            (ConfigErrorCode::ReadFile, "CONFIG_READ_FILE"),
            (
                ConfigErrorCode::UnsupportedFormat,
                "CONFIG_UNSUPPORTED_FORMAT",
            ),
            (ConfigErrorCode::FileTooLarge, "CONFIG_FILE_TOO_LARGE"),
            (
                ConfigErrorCode::MergeDepthExceeded,
                "CONFIG_MERGE_DEPTH_EXCEEDED",
            ),
            (ConfigErrorCode::ParseFile, "CONFIG_PARSE_FILE"),
            (ConfigErrorCode::Validation, "CONFIG_VALIDATION"),
            (ConfigErrorCode::EnvMapping, "CONFIG_ENV_MAPPING"),
            (ConfigErrorCode::EmptyEnvPrefix, "CONFIG_EMPTY_ENV_PREFIX"),
            (ConfigErrorCode::Deserialize, "CONFIG_DESERIALIZE"),
        ];

        for (code, expected) in cases {
            assert_eq!(code.as_str(), expected);
            assert_eq!(code.to_string(), expected);
            assert_eq!(ErrorCode::from(code), ErrorCode::new(expected));
        }
    }
}
