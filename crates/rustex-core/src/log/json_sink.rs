//! JSON Lines 日志输出。

use std::{
    fmt,
    io::Write,
    sync::{Mutex, PoisonError},
};

use super::{
    LogError, LogRecord, LogSink,
    sink::{lock_writer, write_error},
};

/// 以紧凑 JSON Lines 输出日志的 Sink。
///
/// 每条记录一行，键顺序固定为 `timestamp_ms`、`level`、`target`、`message`；
/// 行尾追加 `\n`。字符串转义由 `serde_json` 保证，Unicode 不会被破坏。
///
/// # Examples
///
/// ```
/// use rustex_core::log::{JsonSink, LogLevel, LogLevelFilter, Logger};
/// use serde_json::Value;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut buffer = Vec::new();
/// {
///     let logger = Logger::new(LogLevelFilter::Info, JsonSink::new(&mut buffer));
///     logger.log_at(0, LogLevel::Info, "demo", "hello")?;
/// }
/// let output = String::from_utf8(buffer)?;
/// let value: Value = serde_json::from_str(output.trim_end())?;
/// assert_eq!(value["level"], "info");
/// assert_eq!(value["target"], "demo");
/// # Ok(())
/// # }
/// ```
pub struct JsonSink<W> {
    writer: Mutex<W>,
}

impl<W> JsonSink<W> {
    /// 创建 JSON Lines Sink。
    ///
    /// # Arguments
    /// * `writer` - 底层写入器；Sink 取得所有权并在每次输出时 flush。
    ///
    /// # Returns
    /// 包装后的 JSON Sink。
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

impl<W> fmt::Debug for JsonSink<W> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JsonSink { .. }")
    }
}

impl<W: Write + Send> LogSink for JsonSink<W> {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError> {
        let line = serde_json::to_string(&JsonRecord {
            timestamp_ms: record.timestamp_ms(),
            level: record.level().as_str(),
            target: record.target(),
            message: record.message(),
        })
        .map_err(|source| LogError::serialize("json", source))?;

        let mut writer = lock_writer(&self.writer);
        writer
            .write_all(line.as_bytes())
            .and_then(|()| writer.write_all(b"\n"))
            .and_then(|()| writer.flush())
            .map_err(write_error("json"))
    }
}

/// JSON 输出的稳定字段顺序。
#[derive(serde::Serialize)]
struct JsonRecord<'a> {
    timestamp_ms: u64,
    level: &'a str,
    target: &'a str,
    message: &'a str,
}
