//! 结构化日志基础设施。
//!
//! 提供日志级别、级别过滤、不可变记录、可插拔输出目标与文本 / JSON Lines 两种
//! 内置格式。时间来源由独立的 [`crate::clock`] 模块注入；日志配置
//! [`LogConfig`] 可直接通过既有的 [`crate::config`] 模块从 JSON/TOML 文件或
//! 环境变量加载。
//!
//! # 设计要点
//!
//! - **同步输出**：`LogSink::emit` 返回前完成写入与 flush，错误不会被吞掉。
//! - **线程安全**：内置 Sink 使用互斥锁保证单条记录原子输出。
//! - **可复现**：`Logger::log_at` 使用调用方时间戳；测试可注入
//!   [`crate::clock::FixedClock`]。
//! - **稳定错误码**：所有错误通过 [`LogErrorCode`] / [`crate::error::ErrorCode`]
//!   暴露机器可读代码。
//!
//! # 示例
//!
//! ```
//! use rustex_core::log::{LogLevel, LogLevelFilter, Logger, TextSink};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut buffer = Vec::new();
//! {
//!     let logger = Logger::new(LogLevelFilter::Info, TextSink::new(&mut buffer));
//!     logger.log_at(0, LogLevel::Info, "demo", "hello")?;
//!     logger.log_at(0, LogLevel::Trace, "demo", "filtered")?;
//! }
//! assert_eq!(
//!     String::from_utf8(buffer)?,
//!     "1970-01-01T00:00:00.000Z info demo: hello\n"
//! );
//! # Ok(())
//! # }
//! ```
//!
//! 通过配置模块加载：
//!
//! ```
//! use rustex_core::config::{ConfigLoader, ConfigSchema};
//! use rustex_core::log::{LogConfig, LogLevelFilter};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let schema = ConfigSchema::for_type::<LogConfig>()?;
//! let config: LogConfig = ConfigLoader::new(schema)
//!     .env("APP_", [("APP_LEVEL", "debug")])
//!     .load()?;
//! assert_eq!(config.level, LogLevelFilter::Debug);
//! # Ok(())
//! # }
//! ```
//!
//! # 不负责
//!
//! 全局单例与宏、日志轮转、异步队列、结构化字段、采样限流、日志脱敏与
//! `tracing` 集成均不在本模块范围内。

mod config;
mod error;
mod format;
mod json_sink;
mod level;
mod logger;
mod record;
mod sink;
mod text_sink;

#[cfg(test)]
mod tests;

pub use config::{LogConfig, LogFormat};
pub use error::{LogError, LogErrorCode};
pub use json_sink::JsonSink;
pub use level::{LogLevel, LogLevelFilter, ParseLogLevelError};
pub use logger::Logger;
pub use record::LogRecord;
pub use sink::{FormatSink, LogSink};
pub use text_sink::TextSink;
