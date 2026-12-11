//! 不可变日志记录。

use super::LogLevel;

/// 一条待输出的日志记录。
///
/// 记录只借用目标与消息字符串，不复制内容；Sink 必须在本调用内完成输出，
/// 不得把借用数据带出 [`LogSink::emit`](super::LogSink::emit) 的调用边界。
///
/// # Examples
///
/// ```
/// use rustex_core::log::{LogLevel, LogRecord};
///
/// let record = LogRecord::new(0, LogLevel::Info, "demo", "hello");
/// assert_eq!(record.timestamp_ms(), 0);
/// assert_eq!(record.level(), LogLevel::Info);
/// assert_eq!(record.target(), "demo");
/// assert_eq!(record.message(), "hello");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogRecord<'a> {
    timestamp_ms: u64,
    level: LogLevel,
    target: &'a str,
    message: &'a str,
}

impl<'a> LogRecord<'a> {
    /// 构造日志记录。
    ///
    /// # Arguments
    /// * `timestamp_ms` - Unix 毫秒时间戳（UTC）。
    /// * `level` - 记录级别。
    /// * `target` - 日志来源标识，惯例为模块路径或组件名；允许空字符串。
    /// * `message` - 日志消息；允许任意 UTF-8 文本与空字符串。
    ///
    /// # Returns
    /// 借用 `target` 与 `message` 的不可变记录。
    pub const fn new(
        timestamp_ms: u64,
        level: LogLevel,
        target: &'a str,
        message: &'a str,
    ) -> Self {
        Self {
            timestamp_ms,
            level,
            target,
            message,
        }
    }

    /// 返回 Unix 毫秒时间戳。
    ///
    /// # Returns
    /// 构造时传入的时间戳，不做时区转换。
    pub const fn timestamp_ms(&self) -> u64 {
        self.timestamp_ms
    }

    /// 返回记录级别。
    ///
    /// # Returns
    /// 构造时传入的 [`LogLevel`]。
    pub const fn level(&self) -> LogLevel {
        self.level
    }

    /// 返回日志来源标识。
    ///
    /// # Returns
    /// 构造时传入的目标字符串。
    pub const fn target(&self) -> &'a str {
        self.target
    }

    /// 返回日志消息。
    ///
    /// # Returns
    /// 构造时传入的消息字符串。
    pub const fn message(&self) -> &'a str {
        self.message
    }
}
