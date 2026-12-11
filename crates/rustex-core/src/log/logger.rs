//! 日志门面：级别过滤、时间注入与 Sink 调度。

use std::{fmt, sync::Arc};

use crate::clock::{Clock, SystemClock};

use super::{LogError, LogLevel, LogLevelFilter, LogRecord, LogSink};

/// 日志门面。
///
/// `Logger` 持有一个 [`LogSink`]、一个级别过滤器与一个 [`Clock`]。过滤器在构造时
/// 固定；记录被过滤时不会读取时钟，也不会触碰 Sink。`Logger` 在 `S` 为
/// `Send + Sync` 时自动满足 `Send + Sync`，可通过 `Arc` 在多线程间共享。
///
/// # Examples
///
/// ```
/// use rustex_core::log::{LogLevel, LogLevelFilter, Logger, TextSink};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut buffer = Vec::new();
/// {
///     let logger = Logger::new(LogLevelFilter::Info, TextSink::new(&mut buffer));
///     logger.log_at(0, LogLevel::Info, "demo", "hello")?;
/// }
/// assert_eq!(
///     String::from_utf8(buffer)?,
///     "1970-01-01T00:00:00.000Z info demo: hello\n"
/// );
/// # Ok(())
/// # }
/// ```
pub struct Logger<S: LogSink> {
    min_level: LogLevelFilter,
    sink: S,
    clock: Arc<dyn Clock>,
}

impl<S: LogSink> Logger<S> {
    /// 使用系统时钟创建 Logger。
    ///
    /// # Arguments
    /// * `min_level` - 最低可见级别；`Off` 关闭全部输出。
    /// * `sink` - 日志输出目标。
    ///
    /// # Returns
    /// 使用 [`SystemClock`] 的 Logger。
    pub fn new(min_level: LogLevelFilter, sink: S) -> Self {
        Self::with_clock(min_level, sink, Arc::new(SystemClock))
    }

    /// 使用注入时钟创建 Logger。
    ///
    /// # Arguments
    /// * `min_level` - 最低可见级别。
    /// * `sink` - 日志输出目标。
    /// * `clock` - 时间源；可在多个 Logger 之间共享。
    ///
    /// # Returns
    /// 使用指定时钟的 Logger。
    pub fn with_clock(min_level: LogLevelFilter, sink: S, clock: Arc<dyn Clock>) -> Self {
        Self {
            min_level,
            sink,
            clock,
        }
    }

    /// 返回当前最低可见级别。
    ///
    /// # Returns
    /// 构造时传入的 [`LogLevelFilter`]。
    pub const fn min_level(&self) -> LogLevelFilter {
        self.min_level
    }

    /// 判断某个级别是否会被输出。
    ///
    /// # Arguments
    /// * `level` - 待判断的记录级别。
    ///
    /// # Returns
    /// 过滤器允许该级别时返回 `true`。
    pub const fn is_enabled(&self, level: LogLevel) -> bool {
        self.min_level.allows(level)
    }

    /// 使用注入时钟记录一条日志。
    ///
    /// 记录被过滤时直接返回 `Ok(())`，不读取时钟；否则读取时钟一次并委托给
    /// [`Logger::log_at`]。
    ///
    /// # Arguments
    /// * `level` - 记录级别。
    /// * `target` - 日志来源标识，惯例为模块路径或组件名。
    /// * `message` - 日志消息。
    ///
    /// # Returns
    /// Sink 写入并 flush 成功时返回 `Ok(())`；被过滤时同样返回 `Ok(())`。
    ///
    /// # Errors
    /// 返回 Sink 产生的 [`LogError`]。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::log::{LogLevel, LogLevelFilter, Logger, TextSink};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let mut buffer = Vec::new();
    /// let logger = Logger::new(LogLevelFilter::Info, TextSink::new(&mut buffer));
    /// logger.log(LogLevel::Info, "demo", "hello")?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn log(&self, level: LogLevel, target: &str, message: &str) -> Result<(), LogError> {
        if !self.is_enabled(level) {
            return Ok(());
        }

        let timestamp_ms = self.clock.now_ms();
        self.log_at(timestamp_ms, level, target, message)
    }

    /// 使用调用方提供的时间戳记录一条日志。
    ///
    /// 不读取时钟；适用于可复现输出与已经持有时间戳的调用方。
    ///
    /// # Arguments
    /// * `timestamp_ms` - Unix 毫秒时间戳（UTC）。
    /// * `level` - 记录级别。
    /// * `target` - 日志来源标识。
    /// * `message` - 日志消息。
    ///
    /// # Returns
    /// Sink 写入并 flush 成功时返回 `Ok(())`；被过滤时同样返回 `Ok(())`。
    ///
    /// # Errors
    /// 返回 Sink 产生的 [`LogError`]。
    pub fn log_at(
        &self,
        timestamp_ms: u64,
        level: LogLevel,
        target: &str,
        message: &str,
    ) -> Result<(), LogError> {
        self.log_record(&LogRecord::new(timestamp_ms, level, target, message))
    }

    /// 输出一条已构造的记录。
    ///
    /// # Arguments
    /// * `record` - 待输出记录；时间戳、级别、目标与消息均原样传递。
    ///
    /// # Returns
    /// Sink 写入并 flush 成功时返回 `Ok(())`；被过滤时同样返回 `Ok(())`。
    ///
    /// # Errors
    /// 返回 Sink 产生的 [`LogError`]。
    pub fn log_record(&self, record: &LogRecord<'_>) -> Result<(), LogError> {
        if !self.is_enabled(record.level()) {
            return Ok(());
        }

        self.sink.emit(record)
    }

    /// 记录 `trace` 级别日志。
    ///
    /// # Arguments
    /// * `target` - 日志来源标识。
    /// * `message` - 日志消息。
    ///
    /// # Returns
    /// Sink 写入并 flush 成功时返回 `Ok(())`；被过滤时同样返回 `Ok(())`。
    ///
    /// # Errors
    /// 返回 Sink 产生的 [`LogError`]。
    pub fn trace(&self, target: &str, message: &str) -> Result<(), LogError> {
        self.log(LogLevel::Trace, target, message)
    }

    /// 记录 `debug` 级别日志。
    ///
    /// # Arguments
    /// * `target` - 日志来源标识。
    /// * `message` - 日志消息。
    ///
    /// # Returns
    /// Sink 写入并 flush 成功时返回 `Ok(())`；被过滤时同样返回 `Ok(())`。
    ///
    /// # Errors
    /// 返回 Sink 产生的 [`LogError`]。
    pub fn debug(&self, target: &str, message: &str) -> Result<(), LogError> {
        self.log(LogLevel::Debug, target, message)
    }

    /// 记录 `info` 级别日志。
    ///
    /// # Arguments
    /// * `target` - 日志来源标识。
    /// * `message` - 日志消息。
    ///
    /// # Returns
    /// Sink 写入并 flush 成功时返回 `Ok(())`；被过滤时同样返回 `Ok(())`。
    ///
    /// # Errors
    /// 返回 Sink 产生的 [`LogError`]。
    pub fn info(&self, target: &str, message: &str) -> Result<(), LogError> {
        self.log(LogLevel::Info, target, message)
    }

    /// 记录 `warn` 级别日志。
    ///
    /// # Arguments
    /// * `target` - 日志来源标识。
    /// * `message` - 日志消息。
    ///
    /// # Returns
    /// Sink 写入并 flush 成功时返回 `Ok(())`；被过滤时同样返回 `Ok(())`。
    ///
    /// # Errors
    /// 返回 Sink 产生的 [`LogError`]。
    pub fn warn(&self, target: &str, message: &str) -> Result<(), LogError> {
        self.log(LogLevel::Warn, target, message)
    }

    /// 记录 `error` 级别日志。
    ///
    /// # Arguments
    /// * `target` - 日志来源标识。
    /// * `message` - 日志消息。
    ///
    /// # Returns
    /// Sink 写入并 flush 成功时返回 `Ok(())`；被过滤时同样返回 `Ok(())`。
    ///
    /// # Errors
    /// 返回 Sink 产生的 [`LogError`]。
    pub fn error(&self, target: &str, message: &str) -> Result<(), LogError> {
        self.log(LogLevel::Error, target, message)
    }
}

impl<S: LogSink> fmt::Debug for Logger<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Logger")
            .field("min_level", &self.min_level)
            .finish_non_exhaustive()
    }
}
