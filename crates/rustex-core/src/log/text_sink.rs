//! 文本日志输出。

use std::{
    fmt,
    io::{self, Write},
    sync::{Mutex, PoisonError},
};

use super::{
    LogError, LogRecord, LogSink,
    format::{write_escaped, write_timestamp},
    sink::{lock_writer, write_error},
};

/// 按固定单行格式输出日志的 Sink。
///
/// 格式为 `YYYY-MM-DDTHH:MM:SS.mmmZ LEVEL target: message\n`，固定 UTC、毫秒精度。
/// 写入器由内部互斥锁保护，多线程共享时不会产生记录穿插。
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
pub struct TextSink<W> {
    writer: Mutex<W>,
}

impl<W> TextSink<W> {
    /// 创建文本 Sink。
    ///
    /// # Arguments
    /// * `writer` - 底层写入器；Sink 取得所有权并在每次输出时 flush。
    ///
    /// # Returns
    /// 包装后的文本 Sink。
    pub const fn new(writer: W) -> Self {
        Self {
            writer: Mutex::new(writer),
        }
    }

    /// 取回底层写入器。
    ///
    /// # Returns
    /// 构造时传入的写入器；若互斥锁曾被 poison，则恢复其内部值。
    pub fn into_inner(self) -> W {
        self.writer
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl<W> fmt::Debug for TextSink<W> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TextSink { .. }")
    }
}

impl<W: Write + Send> LogSink for TextSink<W> {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError> {
        let mut writer = lock_writer(&self.writer);
        write_text(&mut *writer, record)
            .and_then(|()| writer.flush())
            .map_err(write_error("text"))
    }
}

/// 写出单条文本记录（不含 flush）。
fn write_text<W: Write>(writer: &mut W, record: &LogRecord<'_>) -> io::Result<()> {
    write_timestamp(writer, record.timestamp_ms())?;
    writer.write_all(b" ")?;
    writer.write_all(record.level().as_str().as_bytes())?;
    writer.write_all(b" ")?;
    write_escaped(writer, record.target())?;
    writer.write_all(b": ")?;
    write_escaped(writer, record.message())?;
    writer.write_all(b"\n")
}
