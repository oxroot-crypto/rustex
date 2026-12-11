//! Rustex 核心库。
//!
//! 当前提供基于 JSON Schema 的配置基础设施、可注入时钟、结构化日志基础设施与
//! 后量子密码学安全模块，作为后续领域模块的挂载点。统一错误码与异常处理基础
//! 设施位于 [`error`] 模块；按 FSVDD 规范，业务逻辑的形式化契约位于 `docs/spec/`。

pub mod clock;
pub mod config;
pub mod error;
pub mod log;
pub mod security;
mod version;

pub use clock::{Clock, FixedClock, SystemClock};
pub use config::{
    ConfigError, ConfigErrorCode, ConfigFormat, ConfigLoader, ConfigSchema, ConfigViolation,
    EnvErrorCode,
};
pub use error::{CodedError, ErrorCode, ErrorCodeProvider, InvalidErrorCode};
pub use log::{
    FormatSink, JsonSink, LogConfig, LogError, LogErrorCode, LogFormat, LogLevel, LogLevelFilter,
    LogRecord, LogSink, Logger, ParseLogLevelError, TextSink,
};
pub use security::{
    HybridCiphertext, HybridEncapsulationKey, HybridKeyPair, HybridSecretKey, KemAlgorithm,
    MlDsaSignature, MlDsaSigningKey, MlDsaVerifyingKey, MlKemCiphertext, MlKemDecapsulationKey,
    MlKemEncapsulationKey, MlKemKeyPair, ParseAlgorithmError, SecretBytes, SecurityError,
    SecurityErrorCode, SharedSecret, SignatureAlgorithm,
};
pub use version::VERSION;
