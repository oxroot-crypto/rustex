//! 配置基础设施的错误与校验违规类型。
//!
//! 配置错误使用三层错误码：crate 级 [`crate::error::ErrorCode`] 用于跨模块统一
//! 识别，[`ConfigErrorCode`] 表示错误类别，[`EnvErrorCode`] 表示环境变量映射的
//! 具体原因。所有人类可读消息都由错误类型的 `Display` 生成，业务路径不直接
//! 抛出裸字符串。

mod env_code;
mod env_kind;
mod env_message;
mod error_code;

pub use env_code::EnvErrorCode;
pub(crate) use env_kind::EnvErrorKind;
pub use error_code::ConfigErrorCode;

use std::{error::Error, fmt, io, path::PathBuf};

use crate::config::ConfigFormat;
use crate::error::{ErrorCode, ErrorCodeProvider};

/// 单条 JSON Schema 校验违规。
///
/// 实例路径与 schema 路径均为 JSON Pointer（RFC 6901），根路径为空字符串；
/// [`Display`](fmt::Display) 会把根路径展示为 `<root>`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigViolation {
    instance_path: String,
    schema_path: String,
    message: String,
}

impl ConfigViolation {
    /// 构造一条校验违规。
    pub(crate) fn new(
        instance_path: impl Into<String>,
        schema_path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            instance_path: instance_path.into(),
            schema_path: schema_path.into(),
            message: message.into(),
        }
    }

    /// 返回违规对应的实例 JSON Pointer；根路径为空字符串。
    ///
    /// # Returns
    /// 指向实例节点的 JSON Pointer（RFC 6901）；根节点为空字符串。
    pub fn instance_path(&self) -> &str {
        &self.instance_path
    }

    /// 返回触发违规的 schema JSON Pointer。
    ///
    /// # Returns
    /// 指向 schema 节点的 JSON Pointer（RFC 6901）。
    pub fn schema_path(&self) -> &str {
        &self.schema_path
    }

    /// 返回校验器给出的错误消息。
    ///
    /// # Returns
    /// 校验器生成的错误消息文本。
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ConfigViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let instance = display_pointer(&self.instance_path);
        let schema = display_pointer(&self.schema_path);
        write!(formatter, "{instance}: {} (schema: {schema})", self.message)
    }
}

/// 配置基础设施的统一错误类型。
///
/// 所有可预期失败都必须以本类型返回，调用方可通过 [`ConfigError::violations`]
/// 获取校验失败的完整违规列表。
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// JSON Schema 无法编译，或引用了离线模式下不可解析的资源。
    ///
    /// `detail` 保留底层校验器的可读原因，`source()` 保留完整根因链；调用方可按需
    /// 读取两者。
    #[error("JSON Schema 无效：{detail}")]
    InvalidSchema {
        /// 底层校验器给出的原因摘要。
        detail: String,
        /// 底层 schema 编译错误。
        #[source]
        source: Box<dyn Error + Send + Sync + 'static>,
    },

    /// 配置文件读取失败。
    #[error("读取配置文件 `{}` 失败：{source}", .path.display())]
    ReadFile {
        /// 读取失败的文件路径。
        path: PathBuf,
        /// 底层 I/O 错误。
        #[source]
        source: io::Error,
    },

    /// 配置文件扩展名不受支持。
    #[error("配置文件 `{}` 的扩展名不受支持（仅支持 .json / .toml）", .path.display())]
    UnsupportedFormat {
        /// 扩展名不受支持的文件路径。
        path: PathBuf,
    },

    /// 配置文件超过大小上限。
    #[error(
        "配置文件 `{}` 过大（{} 字节，上限 {} 字节）",
        .path.display(),
        .actual_bytes,
        .max_bytes
    )]
    FileTooLarge {
        /// 超限文件路径。
        path: PathBuf,
        /// 允许的最大字节数。
        max_bytes: u64,
        /// 实际字节数。
        actual_bytes: u64,
    },

    /// 配置层输入嵌套深度超过上限。
    #[error("配置层嵌套深度 {depth} 超过上限 {max}")]
    MergeDepthExceeded {
        /// 实际嵌套深度。
        depth: usize,
        /// 允许的最大深度。
        max: usize,
    },

    /// 配置文件解析失败。
    #[error("解析配置文件 `{}` 失败（{}）：{source}", .path.display(), format)]
    ParseFile {
        /// 解析失败的文件路径。
        path: PathBuf,
        /// 文件格式。
        format: ConfigFormat,
        /// 底层解析或转换错误。
        #[source]
        source: Box<dyn Error + Send + Sync + 'static>,
    },

    /// 合并后的配置未通过 schema 校验。
    #[error("配置校验失败（{} 项）：{}", .violations.len(), format_violations(.violations))]
    Validation {
        /// 全部校验违规，按校验器输出顺序排列。
        violations: Vec<ConfigViolation>,
    },

    /// 环境变量无法映射到 schema 或无法按声明类型转换。
    ///
    /// 错误消息只包含变量名与结构化错误码，绝不包含变量原始值，避免密钥泄漏。
    #[error("环境变量 `{variable}` 无法映射到配置：{code}")]
    EnvMapping {
        /// 环境变量名。
        variable: String,
        /// 具体失败原因与稳定错误码。
        code: EnvErrorCode,
    },

    /// 环境变量前缀为空。
    #[error("环境变量前缀不能为空")]
    EmptyEnvPrefix,

    /// 已通过 schema 校验的值无法反序列化为目标类型。
    #[error("配置反序列化失败：{source}")]
    Deserialize {
        /// serde 给出的根因。
        #[source]
        source: serde_json::Error,
    },
}

impl ConfigError {
    /// 若错误为校验失败，返回全部违规项；其他错误返回 `None`。
    ///
    /// # Returns
    /// 校验失败时返回按校验器输出顺序排列的违规切片；其他错误返回 `None`。
    ///
    /// # Examples
    /// ```
    /// use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
    /// use serde_json::json;
    ///
    /// # fn main() -> Result<(), ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({
    ///     "type": "object",
    ///     "required": ["name"]
    /// }))?;
    /// let error = ConfigLoader::new(schema).load_value().unwrap_err();
    /// assert!(error.violations().is_some());
    /// # Ok(())
    /// # }
    /// ```
    pub fn violations(&self) -> Option<&[ConfigViolation]> {
        match self {
            Self::Validation { violations } => Some(violations),
            _ => None,
        }
    }

    /// 返回该错误的稳定机器可读代码。
    ///
    /// # Returns
    /// 与错误类别对应的 [`ConfigErrorCode`]；同一类别在后续版本中保持稳定。
    pub const fn code(&self) -> ConfigErrorCode {
        match self {
            Self::InvalidSchema { .. } => ConfigErrorCode::InvalidSchema,
            Self::ReadFile { .. } => ConfigErrorCode::ReadFile,
            Self::UnsupportedFormat { .. } => ConfigErrorCode::UnsupportedFormat,
            Self::FileTooLarge { .. } => ConfigErrorCode::FileTooLarge,
            Self::MergeDepthExceeded { .. } => ConfigErrorCode::MergeDepthExceeded,
            Self::ParseFile { .. } => ConfigErrorCode::ParseFile,
            Self::Validation { .. } => ConfigErrorCode::Validation,
            Self::EnvMapping { .. } => ConfigErrorCode::EnvMapping,
            Self::EmptyEnvPrefix => ConfigErrorCode::EmptyEnvPrefix,
            Self::Deserialize { .. } => ConfigErrorCode::Deserialize,
        }
    }
}

impl ErrorCodeProvider for ConfigError {
    fn error_code(&self) -> ErrorCode {
        self.code().into()
    }
}

fn display_pointer(pointer: &str) -> &str {
    if pointer.is_empty() {
        "<root>"
    } else {
        pointer
    }
}

fn format_violations(violations: &[ConfigViolation]) -> String {
    violations
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCodeProvider;

    #[test]
    fn violation_display_marks_root() {
        let violation = ConfigViolation::new("", "", "缺少必填字段");

        assert_eq!(
            violation.to_string(),
            "<root>: 缺少必填字段 (schema: <root>)"
        );
    }

    #[test]
    fn read_file_display_includes_root_cause() {
        let error = ConfigError::ReadFile {
            path: PathBuf::from("missing.json"),
            source: io::Error::other("文件不存在"),
        };

        let display = error.to_string();
        assert!(display.contains("missing.json"));
        assert!(display.contains("文件不存在"));
    }

    #[test]
    fn parse_file_display_includes_root_cause() {
        let error = ConfigError::ParseFile {
            path: PathBuf::from("bad.json"),
            format: ConfigFormat::Json,
            source: Box::new(io::Error::other("解析根因")),
        };

        let display = error.to_string();
        assert!(display.contains("bad.json"));
        assert!(display.contains("JSON"));
        assert!(display.contains("解析根因"));
    }

    #[test]
    fn file_too_large_display_includes_path_and_sizes() {
        let error = ConfigError::FileTooLarge {
            path: PathBuf::from("huge.json"),
            max_bytes: 8,
            actual_bytes: 9,
        };

        let display = error.to_string();
        assert!(display.contains("huge.json"));
        assert!(display.contains('9'));
        assert!(display.contains('8'));
        assert_eq!(error.code(), ConfigErrorCode::FileTooLarge);
    }

    #[test]
    fn merge_depth_display_includes_depths() {
        let error = ConfigError::MergeDepthExceeded {
            depth: 129,
            max: 128,
        };

        let display = error.to_string();
        assert!(display.contains("129"));
        assert!(display.contains("128"));
        assert_eq!(error.code(), ConfigErrorCode::MergeDepthExceeded);
    }

    #[test]
    fn validation_error_lists_every_violation() {
        let error = ConfigError::Validation {
            violations: vec![
                ConfigViolation::new("/name", "/properties/name/type", "类型错误"),
                ConfigViolation::new("/port", "/properties/port/maximum", "超出范围"),
            ],
        };

        let display = error.to_string();
        assert!(display.contains("2 项"));
        assert!(display.contains("/name"));
        assert!(display.contains("/port"));
        assert_eq!(error.violations().map(<[ConfigViolation]>::len), Some(2));
    }

    #[test]
    fn non_validation_error_has_no_violations() {
        assert!(ConfigError::EmptyEnvPrefix.violations().is_none());
    }

    #[test]
    fn error_code_is_stable_for_each_category() {
        let cases = [
            (
                ConfigError::EmptyEnvPrefix,
                ConfigErrorCode::EmptyEnvPrefix,
                "CONFIG_EMPTY_ENV_PREFIX",
            ),
            (
                ConfigError::InvalidSchema {
                    detail: "bad".to_owned(),
                    source: Box::new(io::Error::other("schema compile failure")),
                },
                ConfigErrorCode::InvalidSchema,
                "CONFIG_INVALID_SCHEMA",
            ),
        ];

        for (error, expected, code) in cases {
            assert_eq!(error.code(), expected);
            assert_eq!(error.code().as_str(), code);
            assert_eq!(error.error_code().as_str(), code);
        }
    }

    #[test]
    fn env_mapping_display_includes_code_and_message() {
        let error = ConfigError::EnvMapping {
            variable: "APP_PORT".to_owned(),
            code: EnvErrorCode::new(EnvErrorKind::InvalidInteger),
        };

        let display = error.to_string();
        assert!(display.contains("APP_PORT"));
        assert!(display.contains("CONFIG_ENV_INVALID_INTEGER"));
        assert!(display.contains("integer"));
        assert_eq!(error.code(), ConfigErrorCode::EnvMapping);
    }
}
