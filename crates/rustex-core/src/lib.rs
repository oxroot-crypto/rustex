//! Rustex 核心库。
//!
//! 当前提供基于 JSON Schema 的配置基础设施，作为后续领域模块的挂载点。
//! 统一错误码与异常处理基础设施位于 [`error`] 模块；按 FSVDD 规范，业务逻辑的
//! 形式化契约位于 `docs/spec/`。

pub mod config;
pub mod error;
mod version;

pub use config::{
    ConfigError, ConfigErrorCode, ConfigFormat, ConfigLoader, ConfigSchema, ConfigViolation,
    EnvErrorCode,
};
pub use error::{CodedError, ErrorCode, ErrorCodeProvider, InvalidErrorCode};
pub use version::VERSION;
