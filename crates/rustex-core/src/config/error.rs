//! 配置基础设施的错误与校验违规类型。

use std::{error::Error, fmt, io, path::PathBuf};

use crate::config::ConfigFormat;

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
    pub fn instance_path(&self) -> &str {
        &self.instance_path
    }

    /// 返回触发违规的 schema JSON Pointer。
    pub fn schema_path(&self) -> &str {
        &self.schema_path
    }

    /// 返回校验器给出的错误消息。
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
    #[error("JSON Schema 无效：{detail}")]
    InvalidSchema {
        /// 底层校验器给出的原因摘要。
        detail: String,
    },

    /// 配置文件读取失败。
    #[error("读取配置文件 `{}` 失败", .path.display())]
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

    /// 配置文件解析失败。
    #[error("解析配置文件 `{}` 失败（{}）", .path.display(), format)]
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
    /// 错误消息只包含变量名与原因，绝不包含变量原始值，避免密钥泄漏。
    #[error("环境变量 `{variable}` 无法映射到配置：{reason}")]
    EnvMapping {
        /// 环境变量名。
        variable: String,
        /// 具体原因。
        reason: String,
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
    pub fn violations(&self) -> Option<&[ConfigViolation]> {
        match self {
            Self::Validation { violations } => Some(violations),
            _ => None,
        }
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

    #[test]
    fn violation_display_marks_root() {
        let violation = ConfigViolation::new("", "", "缺少必填字段");

        assert_eq!(
            violation.to_string(),
            "<root>: 缺少必填字段 (schema: <root>)"
        );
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
}
