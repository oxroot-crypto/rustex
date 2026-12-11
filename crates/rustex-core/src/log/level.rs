//! 日志级别与级别过滤器。
//!
//! 稳定名称固定为小写 `trace` / `debug` / `info` / `warn` / `error`，过滤器额外支持
//! `off`。这些名称同时用于 `Display`、serde 与配置 schema，避免不同入口出现漂移。

use std::{fmt, str::FromStr};

use crate::error::{ErrorCode, ErrorCodeProvider};

use super::error::LogErrorCode;

/// 单条日志记录的级别。
///
/// 枚举顺序即严重级别顺序：`Trace < Debug < Info < Warn < Error`。
/// serde 表示与 [`LogLevel::as_str`] 一致，均为小写稳定名称。
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// 最细粒度诊断信息。
    Trace,
    /// 调试信息。
    Debug,
    /// 常规运行信息。
    Info,
    /// 可恢复的异常或潜在问题。
    Warn,
    /// 错误信息。
    Error,
}

impl LogLevel {
    /// 全部级别，按严重级别升序排列。
    pub const ALL: [Self; 5] = [
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Warn,
        Self::Error,
    ];

    /// 返回稳定的机器可读名称。
    ///
    /// # Returns
    /// `trace` / `debug` / `info` / `warn` / `error` 之一。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    /// 返回严重级别数值；数值越大越严重。
    ///
    /// # Returns
    /// `Trace = 0`、`Debug = 1`、`Info = 2`、`Warn = 3`、`Error = 4`。
    pub const fn severity(self) -> u8 {
        match self {
            Self::Trace => 0,
            Self::Debug => 1,
            Self::Info => 2,
            Self::Warn => 3,
            Self::Error => 4,
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for LogLevel {
    type Err = ParseLogLevelError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        parse_level_name(input.trim())
            .ok_or_else(|| ParseLogLevelError::new(input, "trace, debug, info, warn, error"))
    }
}

/// 日志级别过滤器。
///
/// `Off` 关闭全部记录；其余变体表示最低可见级别。serde 表示与
/// [`LogLevelFilter::as_str`] 一致，均为小写稳定名称。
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
pub enum LogLevelFilter {
    /// 关闭全部日志。
    Off,
    /// 允许 `trace` 及以上级别。
    Trace,
    /// 允许 `debug` 及以上级别。
    Debug,
    /// 允许 `info` 及以上级别（默认值）。
    #[default]
    Info,
    /// 允许 `warn` 及以上级别。
    Warn,
    /// 仅允许 `error`。
    Error,
}

impl LogLevelFilter {
    /// 全部过滤器，按 `off`、`trace` … `error` 排列。
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Warn,
        Self::Error,
    ];

    /// 返回稳定的机器可读名称。
    ///
    /// # Returns
    /// `off` / `trace` / `debug` / `info` / `warn` / `error` 之一。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    /// 由可记录级别构造过滤器，保留该级别及更严重级别。
    ///
    /// # Arguments
    /// * `level` - 最低可见级别。
    ///
    /// # Returns
    /// 对应过滤器；不会返回 [`LogLevelFilter::Off`]。
    pub const fn from_level(level: LogLevel) -> Self {
        match level {
            LogLevel::Trace => Self::Trace,
            LogLevel::Debug => Self::Debug,
            LogLevel::Info => Self::Info,
            LogLevel::Warn => Self::Warn,
            LogLevel::Error => Self::Error,
        }
    }

    /// 返回过滤器对应的最低级别。
    ///
    /// # Returns
    /// `Off` 返回 `None`；其余返回对应的 [`LogLevel`]。
    pub const fn level(self) -> Option<LogLevel> {
        match self {
            Self::Off => None,
            Self::Trace => Some(LogLevel::Trace),
            Self::Debug => Some(LogLevel::Debug),
            Self::Info => Some(LogLevel::Info),
            Self::Warn => Some(LogLevel::Warn),
            Self::Error => Some(LogLevel::Error),
        }
    }

    /// 判断该过滤器是否允许某个级别。
    ///
    /// # Arguments
    /// * `level` - 待判断的记录级别。
    ///
    /// # Returns
    /// `Off` 恒为 `false`；其余过滤器当且仅当 `level` 的严重级别不低于过滤器
    /// 对应级别时返回 `true`。
    pub const fn allows(self, level: LogLevel) -> bool {
        match self.level() {
            None => false,
            Some(minimum) => level.severity() >= minimum.severity(),
        }
    }
}

impl fmt::Display for LogLevelFilter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<LogLevel> for LogLevelFilter {
    fn from(level: LogLevel) -> Self {
        Self::from_level(level)
    }
}

impl FromStr for LogLevelFilter {
    type Err = ParseLogLevelError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let normalized = input.trim();
        if normalized.eq_ignore_ascii_case("off") {
            return Ok(Self::Off);
        }

        parse_level_name(normalized)
            .map(Self::from_level)
            .ok_or_else(|| ParseLogLevelError::new(input, "off, trace, debug, info, warn, error"))
    }
}

/// 日志级别解析错误。
///
/// 保留被拒绝的原始输入与期望值列表，便于调用方记录稳定错误码与定位问题。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("无效日志级别 `{input}`；期望以下之一：{expected}")]
pub struct ParseLogLevelError {
    input: String,
    expected: &'static str,
}

impl ParseLogLevelError {
    fn new(input: impl Into<String>, expected: &'static str) -> Self {
        Self {
            input: input.into(),
            expected,
        }
    }

    /// 返回被拒绝的原始输入。
    ///
    /// # Returns
    /// 调用方传入的原始字符串，未做 trim 或大小写转换。
    pub fn input(&self) -> &str {
        &self.input
    }

    /// 返回期望值列表。
    ///
    /// # Returns
    /// 形如 `trace, debug, info, warn, error` 的静态文本。
    pub const fn expected(&self) -> &'static str {
        self.expected
    }

    /// 返回稳定错误码。
    ///
    /// # Returns
    /// 固定为 [`LogErrorCode::ParseLevel`]。
    pub const fn code(&self) -> LogErrorCode {
        LogErrorCode::ParseLevel
    }
}

impl ErrorCodeProvider for ParseLogLevelError {
    fn error_code(&self) -> ErrorCode {
        ErrorCode::new(self.code().as_str())
    }
}

/// 按稳定名称解析级别；调用方负责先 trim。
fn parse_level_name(value: &str) -> Option<LogLevel> {
    if value.eq_ignore_ascii_case("trace") {
        Some(LogLevel::Trace)
    } else if value.eq_ignore_ascii_case("debug") {
        Some(LogLevel::Debug)
    } else if value.eq_ignore_ascii_case("info") {
        Some(LogLevel::Info)
    } else if value.eq_ignore_ascii_case("warn") {
        Some(LogLevel::Warn)
    } else if value.eq_ignore_ascii_case("error") {
        Some(LogLevel::Error)
    } else {
        None
    }
}
