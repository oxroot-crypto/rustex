//! Rustex 核心库。
//!
//! 当前提供基于 JSON Schema 的配置基础设施，作为后续领域模块的挂载点。
//! 按 FSVDD 规范，业务逻辑的形式化契约位于 `docs/spec/`。

pub mod config;

pub use config::{ConfigError, ConfigFormat, ConfigLoader, ConfigSchema, ConfigViolation};

/// 核心库的 crate 版本（来自 `Cargo.toml`）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_matches_package_manifest() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    }
}
