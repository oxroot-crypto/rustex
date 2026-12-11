//! 分层配置加载器。

#[cfg(test)]
#[path = "tests/loader_tests.rs"]
mod tests;

use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::config::{ConfigError, ConfigSchema, env, file, merge};

/// 按顺序叠加配置层并执行 schema 校验的加载器。
///
/// 层顺序即优先级：后追加的层覆盖先追加的层。对象递归合并，数组与标量整体替换。
/// 所有层合并完成后再统一校验并反序列化，因此必填字段可以分散在不同层中。
///
/// # Examples
/// ```
/// use rustex_core::config::{ConfigLoader, ConfigSchema};
/// use serde::Deserialize;
/// use serde_json::json;
///
/// #[derive(Debug, Deserialize, schemars::JsonSchema)]
/// struct AppConfig {
///     name: String,
///     port: u16,
/// }
///
/// # fn main() -> Result<(), rustex_core::config::ConfigError> {
/// let schema = ConfigSchema::for_type::<AppConfig>()?;
/// let config: AppConfig = ConfigLoader::new(schema)
///     .layer(json!({ "name": "rustex" }))
///     .layer(json!({ "port": 8080 }))
///     .load()?;
///
/// assert_eq!(config.name, "rustex");
/// assert_eq!(config.port, 8080);
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct ConfigLoader {
    schema: ConfigSchema,
    sources: Vec<Source>,
}

#[derive(Debug)]
enum Source {
    Layer(Value),
    File(PathBuf),
    Env {
        prefix: String,
        vars: Vec<(String, String)>,
    },
}

impl ConfigLoader {
    /// 使用给定 schema 创建空加载器。
    ///
    /// # Arguments
    /// * `schema` - 已编译的配置 schema。
    ///
    /// # Returns
    /// 不含任何配置层的加载器；直接加载时会对空对象执行校验。
    ///
    /// # Examples
    /// ```
    /// # use rustex_core::config::{ConfigLoader, ConfigSchema};
    /// # use serde_json::json;
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({ "type": "object" }))?;
    /// let loader = ConfigLoader::new(schema);
    /// assert!(format!("{loader:?}").contains("ConfigLoader"));
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn new(schema: ConfigSchema) -> Self {
        Self {
            schema,
            sources: Vec::new(),
        }
    }

    /// 追加一个内联 JSON 值层。
    ///
    /// # Arguments
    /// * `value` - 该层的 JSON 值；通常为对象。
    ///
    /// # Returns
    /// 追加该层后的加载器。值由加载器按所有权保存，加载时直接使用，不再克隆。
    ///
    /// # Examples
    /// ```
    /// # use rustex_core::config::{ConfigLoader, ConfigSchema};
    /// # use serde_json::json;
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({ "type": "object" }))?;
    /// let value = ConfigLoader::new(schema)
    ///     .layer(json!({ "name": "rustex" }))
    ///     .load_value()?;
    /// assert_eq!(value["name"], "rustex");
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn layer(mut self, value: Value) -> Self {
        self.sources.push(Source::Layer(value));
        self
    }

    /// 追加一个 JSON 或 TOML 配置文件层。
    ///
    /// 文件在 [`load`](Self::load) / [`load_value`](Self::load_value) 时才读取，
    /// 因而构造加载器本身不会产生 I/O 错误。
    ///
    /// # Arguments
    /// * `path` - 配置文件路径，扩展名必须是 `.json` 或 `.toml`。
    ///
    /// # Returns
    /// 追加该层后的加载器。
    ///
    /// # Examples
    /// ```no_run
    /// # use rustex_core::config::{ConfigLoader, ConfigSchema};
    /// # use serde_json::json;
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({ "type": "object" }))?;
    /// let value = ConfigLoader::new(schema)
    ///     .file("config.toml")
    ///     .load_value()?;
    /// # let _ = value;
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn file(mut self, path: impl Into<PathBuf>) -> Self {
        self.sources.push(Source::File(path.into()));
        self
    }

    /// 追加一个环境变量层。
    ///
    /// 仅处理名称以 `prefix` 开头的变量，其余变量忽略。变量名去掉前缀后按 `__`
    /// 分割为路径段，再按 schema 解析属性名与值类型。输入在调用本方法时冻结。
    ///
    /// 路径展开支持 `properties`、`additionalProperties`、同文档本地 `$ref`，以及仅含
    /// 一个非 `null` 分支的 `anyOf`/`oneOf`（典型为 `Option<Struct>` 可空包装）。
    /// `allOf` 与包含多个非 null 分支的 `anyOf`/`oneOf` 无法按路径展开，此时可改为对
    /// 上层属性直接传入 JSON 文本（例如用 `SERVER='{"port":8080}'` 整体提供对象，
    /// 仍按对象深度合并）。
    ///
    /// # Arguments
    /// * `prefix` - 环境变量前缀，必须非空；建议包含结尾下划线（如 `RUSTEX_`）。
    /// * `vars` - 变量名与值的迭代器；可来自 [`std::env::vars_os`] 的过滤结果。
    ///
    /// # Returns
    /// 追加环境层后的加载器。
    ///
    /// 空前缀不会在本方法报错，而是在 [`load`](Self::load) /
    /// [`load_value`](Self::load_value) 时返回 [`ConfigError::EmptyEnvPrefix`]。
    ///
    /// # Examples
    /// ```
    /// # use rustex_core::config::{ConfigLoader, ConfigSchema};
    /// # use serde::Deserialize;
    /// # use serde_json::json;
    /// #[derive(Debug, Deserialize, schemars::JsonSchema)]
    /// struct Server {
    ///     port: u16,
    /// }
    ///
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::for_type::<Server>()?;
    /// let server: Server = ConfigLoader::new(schema)
    ///     .env("RUSTEX_", [("RUSTEX_PORT", "8080")])
    ///     .load()?;
    /// assert_eq!(server.port, 8080);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn env<I, K, V>(mut self, prefix: impl Into<String>, vars: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let vars = vars
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        self.sources.push(Source::Env {
            prefix: prefix.into(),
            vars,
        });
        self
    }

    /// 追加当前进程的环境变量层。
    ///
    /// 名称或值不是有效 Unicode 的变量无法无损映射为 JSON 字符串，会被跳过；
    /// 其余变量在调用本方法时做快照。
    ///
    /// # Arguments
    /// * `prefix` - 环境变量前缀，必须非空。
    ///
    /// # Returns
    /// 追加进程环境层后的加载器。
    ///
    /// # Examples
    /// ```
    /// # use rustex_core::config::{ConfigLoader, ConfigSchema};
    /// # use serde_json::json;
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({ "type": "object" }))?;
    /// let value = ConfigLoader::new(schema)
    ///     .env_from_process("RUSTEX_")
    ///     .load_value()?;
    /// # let _ = value;
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn env_from_process(self, prefix: impl Into<String>) -> Self {
        let vars = std::env::vars_os().filter_map(|(name, value)| {
            let name = name.into_string().ok()?;
            let value = value.into_string().ok()?;
            Some((name, value))
        });
        self.env(prefix, vars)
    }

    /// 加载、合并并校验全部配置层，返回原始 JSON 值。
    ///
    /// # Returns
    /// 通过 schema 校验的合并结果。
    ///
    /// # Errors
    /// - 文件读取/解析失败：见 [`ConfigError::ReadFile`]、[`ConfigError::FileTooLarge`]、
    ///   [`ConfigError::ParseFile`]、[`ConfigError::UnsupportedFormat`]。
    /// - 配置层嵌套过深：见 [`ConfigError::MergeDepthExceeded`]。
    /// - 环境变量映射失败：见 [`ConfigError::EnvMapping`]、[`ConfigError::EmptyEnvPrefix`]。
    /// - 合并结果未通过校验：见 [`ConfigError::Validation`]。
    ///
    /// # Examples
    /// ```
    /// # use rustex_core::config::{ConfigLoader, ConfigSchema};
    /// # use serde_json::json;
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({
    ///     "type": "object",
    ///     "required": ["name"],
    ///     "properties": { "name": { "type": "string" } }
    /// }))?;
    /// let value = ConfigLoader::new(schema)
    ///     .layer(json!({ "name": "rustex" }))
    ///     .load_value()?;
    /// assert_eq!(value, json!({ "name": "rustex" }));
    /// # Ok(())
    /// # }
    /// ```
    pub fn load_value(self) -> Result<Value, ConfigError> {
        let Self { schema, sources } = self;
        let mut merged = Value::Object(Map::new());
        for source in sources {
            let layer = source.into_layer(&schema)?;
            merge::merge_into(&mut merged, layer)?;
        }
        schema
            .validate(&merged)
            .map_err(|violations| ConfigError::Validation { violations })?;
        Ok(merged)
    }

    /// 加载、合并、校验并反序列化为强类型配置。
    ///
    /// # Arguments
    /// * `T` - 目标配置类型，必须实现 [`serde::de::DeserializeOwned`]。
    ///
    /// # Returns
    /// 反序列化成功的配置对象。
    ///
    /// # Errors
    /// 包含 [`load_value`](Self::load_value) 的全部错误；另外，若已通过 schema 校验
    /// 的值仍无法反序列化为 `T`，返回 [`ConfigError::Deserialize`]。
    ///
    /// # Examples
    /// ```
    /// # use rustex_core::config::{ConfigLoader, ConfigSchema};
    /// # use serde::Deserialize;
    /// # use serde_json::json;
    /// #[derive(Debug, Deserialize, schemars::JsonSchema)]
    /// struct AppConfig {
    ///     name: String,
    /// }
    ///
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::for_type::<AppConfig>()?;
    /// let config: AppConfig = ConfigLoader::new(schema)
    ///     .layer(json!({ "name": "rustex" }))
    ///     .load()?;
    /// assert_eq!(config.name, "rustex");
    /// # Ok(())
    /// # }
    /// ```
    pub fn load<T: DeserializeOwned>(self) -> Result<T, ConfigError> {
        let value = self.load_value()?;
        serde_json::from_value(value).map_err(|source| ConfigError::Deserialize { source })
    }
}

impl Source {
    fn into_layer(self, schema: &ConfigSchema) -> Result<Value, ConfigError> {
        match self {
            Self::Layer(value) => Ok(value),
            Self::File(path) => file::load_file(&path),
            Self::Env { prefix, vars } => env::build_layer(schema.document(), &prefix, &vars),
        }
    }
}
