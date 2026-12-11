//! 日志模块的结构化错误与稳定错误码。
//!
//! 所有可预期写入、flush 与序列化失败都以 [`LogError`] 返回，并通过
//! [`LogErrorCode`] 暴露稳定机器可读代码；业务路径禁止抛出裸字符串。

use std::{fmt, io};

use crate::error::{ErrorCode, ErrorCodeProvider};

/// 日志错误的稳定机器可读代码。
///
/// 代码与 [`LogError`] 及级别解析错误一一对应；人类可读消息请使用错误的
/// `Display` 输出。发布后不得随意变更。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LogErrorCode {
    /// Sink 写入或 flush 失败。
    Write,
    /// JSON Sink 序列化失败。
    Serialize,
    /// 日志级别或过滤器解析失败。
    ParseLevel,
}

impl LogErrorCode {
    /// 返回稳定的字符串代码。
    ///
    /// # Returns
    /// `LOG_WRITE` / `LOG_SERIALIZE` / `LOG_PARSE_LEVEL` 之一。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Write => "LOG_WRITE",
            Self::Serialize => "LOG_SERIALIZE",
            Self::ParseLevel => "LOG_PARSE_LEVEL",
        }
    }
}

impl fmt::Display for LogErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<LogErrorCode> for ErrorCode {
    fn from(code: LogErrorCode) -> Self {
        Self::new(code.as_str())
    }
}

impl ErrorCodeProvider for LogErrorCode {
    fn error_code(&self) -> ErrorCode {
        ErrorCode::new(self.as_str())
    }
}

/// 日志写入或序列化错误。
///
/// 错误包含产生失败的 Sink 名称与底层根因；调用方可通过
/// [`LogError::code`] 或 [`ErrorCodeProvider::error_code`] 获取稳定错误码。
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LogError {
    /// Sink 写入或 flush 失败。
    #[error("写入日志失败（sink={sink}）：{source}")]
    Write {
        /// 产生错误的 Sink 名称，例如 `text` 或 `json`。
        sink: &'static str,
        /// 底层 I/O 错误。
        #[source]
        source: io::Error,
    },

    /// JSON Sink 序列化失败。
    #[error("序列化日志失败（sink={sink}）：{source}")]
    Serialize {
        /// 产生错误的 Sink 名称。
        sink: &'static str,
        /// 底层 serde_json 错误。
        #[source]
        source: serde_json::Error,
    },
}

impl LogError {
    /// 构造写错误。
    pub(crate) fn write(sink: &'static str, source: io::Error) -> Self {
        Self::Write { sink, source }
    }

    /// 构造序列化错误。
    pub(crate) fn serialize(sink: &'static str, source: serde_json::Error) -> Self {
        Self::Serialize { sink, source }
    }

    /// 返回稳定错误码。
    ///
    /// # Returns
    /// 写错误返回 [`LogErrorCode::Write`]，序列化错误返回
    /// [`LogErrorCode::Serialize`]。
    pub const fn code(&self) -> LogErrorCode {
        match self {
            Self::Write { .. } => LogErrorCode::Write,
            Self::Serialize { .. } => LogErrorCode::Serialize,
        }
    }

    /// 返回产生错误的 Sink 名称。
    ///
    /// # Returns
    /// 内置 Sink 为 `text` 或 `json`；自定义 Sink 使用其构造错误时提供的名称。
    pub const fn sink(&self) -> &'static str {
        match self {
            Self::Write { sink, .. } | Self::Serialize { sink, .. } => sink,
        }
    }
}

impl ErrorCodeProvider for LogError {
    fn error_code(&self) -> ErrorCode {
        ErrorCode::new(self.code().as_str())
    }
}
