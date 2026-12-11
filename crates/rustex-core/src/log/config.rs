//! 日志配置与既有 `config` 模块的集成。
//!
//! [`LogConfig`] 实现 `serde::Deserialize` 与 `schemars::JsonSchema`，可直接通过
//! [`ConfigSchema::for_type`](crate::config::ConfigSchema::for_type) 生成 schema，
//! 再由 [`ConfigLoader`](crate::config::ConfigLoader) 从内联值、JSON/TOML 文件或
//! 环境变量加载。

use std::{fmt, io::Write, sync::Arc};

use crate::clock::Clock;

use super::{FormatSink, LogLevelFilter, Logger};

/// 日志输出格式。
///
/// serde 表示与 [`LogFormat::as_str`] 一致，均为小写稳定名称。
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    /// 单行文本格式。
    #[default]
    Text,
    /// JSON Lines 格式。
    Json,
}

impl LogFormat {
    /// 返回稳定的机器可读名称。
    ///
    /// # Returns
    /// `text` 或 `json`。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Json => "json",
        }
    }
}

impl fmt::Display for LogFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// 日志模块配置。
///
/// 两个字段均可省略：`level` 默认 [`LogLevelFilter::Info`]，`format` 默认
/// [`LogFormat::Text`]。未知字段在 serde 与生成的 schema 中都会被拒绝，避免配置
/// 拼写错误被静默忽略。
///
/// # Examples
///
/// ```
/// use rustex_core::config::{ConfigLoader, ConfigSchema};
/// use rustex_core::log::{LogConfig, LogLevelFilter};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let schema = ConfigSchema::for_type::<LogConfig>()?;
/// let config: LogConfig = ConfigLoader::new(schema)
///     .env("APP_", [("APP_LEVEL", "debug")])
///     .load()?;
///
/// assert_eq!(config.level, LogLevelFilter::Debug);
/// # Ok(())
/// # }
/// ```
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(default, deny_unknown_fields)]
pub struct LogConfig {
    /// 最低可见级别；默认 `info`。
    pub level: LogLevelFilter,
    /// 输出格式；默认 `text`。
    pub format: LogFormat,
}

impl LogConfig {
    /// 创建日志配置。
    ///
    /// # Arguments
    /// * `level` - 最低可见级别。
    /// * `format` - 输出格式。
    ///
    /// # Returns
    /// 指定字段的配置。
    pub const fn new(level: LogLevelFilter, format: LogFormat) -> Self {
        Self { level, format }
    }

    /// 根据配置构建使用系统时钟的 Logger。
    ///
    /// # Arguments
    /// * `writer` - 日志输出目标；由内置 Sink 独占并加锁。
    ///
    /// # Returns
    /// 过滤器与输出格式均来自本配置的 `Logger<FormatSink<W>>`。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::log::{LogConfig, LogFormat, LogLevel, LogLevelFilter};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let mut buffer = Vec::new();
    /// {
    ///     let config = LogConfig::new(LogLevelFilter::Info, LogFormat::Text);
    ///     let logger = config.build_logger(&mut buffer);
    ///     logger.log_at(0, LogLevel::Info, "demo", "hello")?;
    /// }
    /// assert_eq!(
    ///     String::from_utf8(buffer)?,
    ///     "1970-01-01T00:00:00.000Z info demo: hello\n"
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn build_logger<W: Write + Send>(&self, writer: W) -> Logger<FormatSink<W>> {
        Logger::new(self.level, FormatSink::new(self.format, writer))
    }

    /// 根据配置构建使用注入时钟的 Logger。
    ///
    /// # Arguments
    /// * `writer` - 日志输出目标。
    /// * `clock` - 时间源；不得回退到系统时钟。
    ///
    /// # Returns
    /// 过滤器、输出格式与时间源均按参数构建的 Logger。
    pub fn build_logger_with_clock<W: Write + Send>(
        &self,
        writer: W,
        clock: Arc<dyn Clock>,
    ) -> Logger<FormatSink<W>> {
        Logger::with_clock(self.level, FormatSink::new(self.format, writer), clock)
    }
}
