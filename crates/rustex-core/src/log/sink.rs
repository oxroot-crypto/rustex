//! 日志输出目标（Sink）抽象与按格式分派的输出。
//!
//! Sink 必须线程安全，并保证单条记录的输出原子性；内置 Sink 通过互斥锁覆盖
//! “格式化 + 写入 + flush”全过程。

use std::{
    io::{self, Write},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use super::{JsonSink, LogError, LogFormat, LogRecord, TextSink};

/// 日志输出目标。
///
/// 实现必须满足 `Send + Sync`，并且 [`LogSink::emit`] 不得把借用记录带出调用
/// 边界。内置 Sink 会在返回前 flush；自定义 Sink 应遵循同样语义，避免日志滞留
/// 在用户态缓冲区。
pub trait LogSink: Send + Sync {
    /// 输出一条日志记录。
    ///
    /// # Arguments
    /// * `record` - 待输出的不可变记录；仅在本次调用内有效。
    ///
    /// # Returns
    /// 写入并 flush 成功时返回 `Ok(())`。
    ///
    /// # Errors
    /// 写入或 flush 失败时返回 [`LogError`]；实现不得吞掉错误。
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError>;
}

impl<T: LogSink + ?Sized> LogSink for Arc<T> {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError> {
        (**self).emit(record)
    }
}

impl<T: LogSink + ?Sized> LogSink for Box<T> {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError> {
        (**self).emit(record)
    }
}

/// 按 [`LogFormat`] 分派的输出目标。
///
/// 用于把配置中的 `format` 字段映射为具体 Sink，使 [`Logger`](super::Logger)
/// 无需在类型参数中区分文本与 JSON。
#[derive(Debug)]
pub enum FormatSink<W> {
    /// 文本输出。
    Text(TextSink<W>),
    /// JSON Lines 输出。
    Json(JsonSink<W>),
}

impl<W> FormatSink<W> {
    /// 按格式创建输出目标。
    ///
    /// # Arguments
    /// * `format` - 文本或 JSON Lines。
    /// * `writer` - 底层写入器；由 Sink 独占并在内部加锁。
    ///
    /// # Returns
    /// 对应格式的 [`FormatSink`]。
    pub fn new(format: LogFormat, writer: W) -> Self {
        match format {
            LogFormat::Text => Self::Text(TextSink::new(writer)),
            LogFormat::Json => Self::Json(JsonSink::new(writer)),
        }
    }

    /// 返回该 Sink 的输出格式。
    ///
    /// # Returns
    /// [`LogFormat::Text`] 或 [`LogFormat::Json`]。
    pub const fn format(&self) -> LogFormat {
        match self {
            Self::Text(_) => LogFormat::Text,
            Self::Json(_) => LogFormat::Json,
        }
    }

    /// 取回底层写入器。
    ///
    /// # Returns
    /// 构造时传入的写入器；若互斥锁曾被 poison，则恢复其内部值。
    pub fn into_inner(self) -> W {
        match self {
            Self::Text(sink) => sink.into_inner(),
            Self::Json(sink) => sink.into_inner(),
        }
    }
}

impl<W: Write + Send> LogSink for FormatSink<W> {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError> {
        match self {
            Self::Text(sink) => sink.emit(record),
            Self::Json(sink) => sink.emit(record),
        }
    }
}

/// 获取写入器锁；中毒时恢复内部值，避免日志线程因前一次 panic 永久失效。
pub(crate) fn lock_writer<W>(writer: &Mutex<W>) -> MutexGuard<'_, W> {
    writer.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 把 `io::Result` 映射为内置 Sink 的写错误。
pub(crate) fn write_error(sink: &'static str) -> impl FnOnce(io::Error) -> LogError {
    move |source| LogError::write(sink, source)
}
