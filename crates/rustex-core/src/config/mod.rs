//! 基于 JSON Schema 的配置基础设施。
//!
//! 设计以 schema 为唯一事实来源：
//!
//! - [`ConfigSchema`] 负责 schema 的构造、编译与校验；既支持外部 JSON Schema 文档，
//!   也支持通过 `schemars` 从 Rust 类型生成 Draft 2020-12 schema。
//! - [`ConfigLoader`] 按调用顺序叠加内联值、JSON/TOML 文件与环境变量层，对象深度合并，
//!   数组与标量整体替换；所有层合并完成后统一执行 schema 校验，再反序列化为强类型配置。
//! - 环境变量按 schema 声明解析键路径与类型，未知键、歧义键、冲突路径、路径深度超限
//!   与类型转换失败均返回结构化错误，不做静默回退。
//!
//! schema 编译与校验全程离线，不访问网络，也不支持跨文档引用。
//!
//! # 示例
//!
//! ```
//! use rustex_core::config::{ConfigLoader, ConfigSchema};
//! use serde::Deserialize;
//! use serde_json::json;
//!
//! #[derive(Debug, Deserialize, schemars::JsonSchema)]
//! struct AppConfig {
//!     name: String,
//!     port: u16,
//! }
//!
//! # fn main() -> Result<(), rustex_core::config::ConfigError> {
//! let schema = ConfigSchema::for_type::<AppConfig>()?;
//! let config: AppConfig = ConfigLoader::new(schema)
//!     .layer(json!({ "name": "rustex", "port": 8080 }))
//!     .load()?;
//!
//! assert_eq!(config.port, 8080);
//! # Ok(())
//! # }
//! ```
//!
//! 环境变量层使用 `__` 表示层级，属性名匹配忽略 ASCII 大小写与 `_`/`-`：
//!
//! ```
//! # use rustex_core::config::{ConfigLoader, ConfigSchema};
//! # use serde::Deserialize;
//! # use serde_json::json;
//! #[derive(Debug, Deserialize, schemars::JsonSchema)]
//! struct Server {
//!     port: u16,
//! }
//!
//! #[derive(Debug, Deserialize, schemars::JsonSchema)]
//! struct App {
//!     server: Server,
//! }
//!
//! # fn main() -> Result<(), rustex_core::config::ConfigError> {
//! let schema = ConfigSchema::for_type::<App>()?;
//! let app: App = ConfigLoader::new(schema)
//!     .layer(json!({ "server": { "port": 1 } }))
//!     .env("RUSTEX_", [("RUSTEX_SERVER__PORT", "8080")])
//!     .load()?;
//!
//! assert_eq!(app.server.port, 8080);
//! # Ok(())
//! # }
//! ```

mod env;
mod error;
mod file;
mod format;
mod loader;
mod merge;
mod schema;

pub use error::{ConfigError, ConfigErrorCode, ConfigViolation, EnvErrorCode};
pub use format::ConfigFormat;
pub use loader::ConfigLoader;
pub use schema::ConfigSchema;
