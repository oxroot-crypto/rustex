//! JSON Schema 的构造、编译与校验。
//!
//! schema 编译固定使用离线模式：远程引用或未内联的外部引用会在编译阶段失败，
//! 从根本上避免校验期间访问网络。

use std::path::Path;

use jsonschema::error::ValidationErrorKind;
use schemars::{JsonSchema, SchemaGenerator};
use serde_json::Value;

use crate::config::{ConfigError, ConfigViolation, file};

/// 已编译的 JSON Schema。
///
/// 构造时完成 schema 编译，后续校验复用编译结果。克隆会共享内部不可变结构，
/// 适合在多个加载器之间传递。
#[derive(Debug, Clone)]
pub struct ConfigSchema {
    document: Value,
    validator: jsonschema::Validator,
}

impl ConfigSchema {
    /// 从 JSON Schema 文档构造并编译。
    ///
    /// # Arguments
    /// * `document` - JSON Schema 文档，草稿版本由 `$schema` 自动识别。
    ///
    /// # Returns
    /// 编译成功的 [`ConfigSchema`]。
    ///
    /// # Errors
    /// 当文档不是有效 JSON Schema，或包含离线模式下无法解析的引用时，
    /// 返回 [`ConfigError::InvalidSchema`]。
    ///
    /// # Examples
    /// ```
    /// use rustex_core::config::ConfigSchema;
    /// use serde_json::json;
    ///
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({
    ///     "type": "object",
    ///     "required": ["name"],
    ///     "properties": { "name": { "type": "string" } }
    /// }))?;
    /// assert!(schema.validate(&json!({ "name": "rustex" })).is_ok());
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_json_schema(document: Value) -> Result<Self, ConfigError> {
        let validator = jsonschema::options()
            .offline()
            .build(&document)
            .map_err(|source| ConfigError::InvalidSchema {
                detail: source.to_string(),
            })?;
        Ok(Self {
            document,
            validator,
        })
    }

    /// 从 Rust 类型生成 JSON Schema 并编译。
    ///
    /// 使用 `schemars` 默认设置生成 Draft 2020-12 schema，序列化配置使用
    /// `serde` 默认字段名；若类型使用了 `#[serde(rename = "...")]`，
    /// `schemars` 会同步生成对应属性名。若希望配置文件中的未知字段也校验失败，
    /// 请在类型上添加 `#[serde(deny_unknown_fields)]`，生成结果会包含
    /// `"additionalProperties": false`。
    ///
    /// # Arguments
    /// * `T` - 同时实现 [`schemars::JsonSchema`] 的配置类型。
    ///
    /// # Returns
    /// 由类型生成并编译成功的 [`ConfigSchema`]。
    ///
    /// # Errors
    /// 生成的文档无法编译时返回 [`ConfigError::InvalidSchema`]。
    ///
    /// # Examples
    /// ```
    /// use rustex_core::config::ConfigSchema;
    /// use schemars::JsonSchema;
    ///
    /// #[derive(JsonSchema)]
    /// struct AppConfig {
    ///     name: String,
    /// }
    ///
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::for_type::<AppConfig>()?;
    /// assert!(schema.document().get("properties").is_some());
    /// # Ok(())
    /// # }
    /// ```
    pub fn for_type<T: JsonSchema>() -> Result<Self, ConfigError> {
        let document = SchemaGenerator::default()
            .into_root_schema_for::<T>()
            .to_value();
        Self::from_json_schema(document)
    }

    /// 从 JSON 文件读取 schema 并编译。
    ///
    /// # Arguments
    /// * `path` - JSON schema 文件路径。
    ///
    /// # Returns
    /// 读取并编译成功的 [`ConfigSchema`]。
    ///
    /// # Errors
    /// 文件读取失败时返回 [`ConfigError::ReadFile`]；解析失败时返回
    /// [`ConfigError::ParseFile`]；schema 无效时返回 [`ConfigError::InvalidSchema`]。
    ///
    /// # Examples
    /// ```no_run
    /// use rustex_core::config::ConfigSchema;
    ///
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::from_json_file("config.schema.json")?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_json_file(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let document = file::read_json_file(path.as_ref())?;
        Self::from_json_schema(document)
    }

    /// 返回原始 schema 文档。
    ///
    /// 可用于导出 schema 供编辑器补全、文档生成或外部工具复用。
    pub fn document(&self) -> &Value {
        &self.document
    }

    /// 校验一个 JSON 值。
    ///
    /// # Arguments
    /// * `value` - 待校验的 JSON 值。
    ///
    /// # Returns
    /// 校验通过时返回 `Ok(())`。
    ///
    /// # Errors
    /// 校验失败时返回全部违规项；调用方可遍历 [`ConfigViolation`] 获取实例路径、
    /// schema 路径与消息。
    ///
    /// # Examples
    /// ```
    /// use rustex_core::config::ConfigSchema;
    /// use serde_json::json;
    ///
    /// # fn main() -> Result<(), rustex_core::config::ConfigError> {
    /// let schema = ConfigSchema::from_json_schema(json!({
    ///     "type": "object",
    ///     "properties": { "port": { "type": "integer", "maximum": 65535 } }
    /// }))?;
    ///
    /// let violations = schema
    ///     .validate(&json!({ "port": 70000 }))
    ///     .expect_err("port 超出范围");
    /// assert_eq!(violations[0].instance_path(), "/port");
    /// # Ok(())
    /// # }
    /// ```
    pub fn validate(&self, value: &Value) -> Result<(), Vec<ConfigViolation>> {
        let violations = self
            .validator
            .iter_errors(value)
            .flat_map(violations_for_error)
            .collect::<Vec<_>>();

        if violations.is_empty() {
            Ok(())
        } else {
            Err(violations)
        }
    }
}

/// 把校验器错误转换为对外违规项。
///
/// `additionalProperties` 是对象级关键字，校验器给出的实例路径是对象本身；
/// 契约要求实例路径指向具体额外字段，因此这里按字段展开为多条违规。
fn violations_for_error(error: jsonschema::ValidationError<'_>) -> Vec<ConfigViolation> {
    let schema_path = error.schema_path().as_str();
    let message = error.to_string();
    match error.kind() {
        ValidationErrorKind::AdditionalProperties { unexpected } => unexpected
            .iter()
            .map(|property| {
                ConfigViolation::new(
                    append_pointer_segment(error.instance_path().as_str(), property),
                    schema_path,
                    message.clone(),
                )
            })
            .collect(),
        _ => vec![ConfigViolation::new(
            error.instance_path().as_str(),
            schema_path,
            message,
        )],
    }
}

/// 按 RFC 6901 追加一个 JSON Pointer 路径段。
fn append_pointer_segment(base: &str, segment: &str) -> String {
    let mut pointer = String::with_capacity(base.len() + segment.len() + 1);
    pointer.push_str(base);
    pointer.push('/');
    for character in segment.chars() {
        match character {
            '~' => pointer.push_str("~0"),
            '/' => pointer.push_str("~1"),
            other => pointer.push(other),
        }
    }
    pointer
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use schemars::JsonSchema;
    use serde::Deserialize;
    use serde_json::json;

    use super::*;

    const SCHEMA_FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/config_schema.json"
    );

    #[derive(Debug, Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct DerivedConfig {
        name: String,
        port: u16,
    }

    #[test]
    fn invalid_schema_is_rejected() {
        let error = ConfigSchema::from_json_schema(json!({ "type": 42 }))
            .expect_err("schema type must be a string or array");

        assert!(matches!(error, ConfigError::InvalidSchema { .. }));
    }

    #[test]
    fn invalid_schema_error_contains_detail() {
        let error =
            ConfigSchema::from_json_schema(json!({ "type": 42 })).expect_err("invalid schema");

        match error {
            ConfigError::InvalidSchema { detail } => assert!(!detail.is_empty()),
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn for_type_generates_valid_schema() {
        let schema = ConfigSchema::for_type::<DerivedConfig>().expect("generated schema");

        assert!(
            schema
                .validate(&json!({ "name": "rustex", "port": 8080 }))
                .is_ok()
        );
        assert!(
            schema
                .validate(&json!({ "name": "rustex", "port": "bad" }))
                .is_err()
        );
    }

    #[test]
    fn for_type_generates_draft_2020_12_schema() {
        let schema = ConfigSchema::for_type::<DerivedConfig>().expect("generated schema");

        let draft = schema
            .document()
            .get("$schema")
            .and_then(Value::as_str)
            .expect("draft marker");
        assert!(draft.contains("2020-12"), "unexpected draft: {draft}");
    }

    #[test]
    fn remote_ref_schema_is_rejected_offline() {
        let error = ConfigSchema::from_json_schema(json!({
            "$ref": "https://example.com/remote-schema.json"
        }))
        .expect_err("remote references must not be resolved");

        assert!(matches!(error, ConfigError::InvalidSchema { .. }));
    }

    #[test]
    fn validation_violation_contains_json_pointers() {
        let schema = ConfigSchema::from_json_schema(json!({
            "type": "object",
            "properties": {
                "port": { "type": "integer", "maximum": 65535 }
            }
        }))
        .expect("valid schema");

        let violations = schema
            .validate(&json!({ "port": 70000 }))
            .expect_err("port exceeds maximum");

        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].instance_path(), "/port");
        assert!(violations[0].schema_path().contains("/maximum"));
        assert!(!violations[0].message().is_empty());
    }

    #[test]
    fn all_validation_violations_are_collected() {
        let schema = ConfigSchema::from_json_schema(json!({
            "type": "object",
            "required": ["name", "port"],
            "properties": {
                "name": { "type": "string" },
                "port": { "type": "integer" }
            }
        }))
        .expect("valid schema");

        let violations = schema
            .validate(&json!({ "name": 1, "port": "bad" }))
            .expect_err("both fields are invalid");

        assert!(violations.len() >= 2);
        assert!(
            violations
                .iter()
                .any(|item| item.instance_path() == "/name")
        );
        assert!(
            violations
                .iter()
                .any(|item| item.instance_path() == "/port")
        );
    }

    #[test]
    fn schema_from_json_file_is_loaded() {
        let schema = ConfigSchema::from_json_file(SCHEMA_FIXTURE).expect("schema fixture");

        assert!(schema.validate(&json!({ "name": "rustex" })).is_ok());
        assert!(schema.validate(&json!({})).is_err());
    }

    #[test]
    fn schema_from_missing_file_reports_read_error() {
        let missing = format!("{SCHEMA_FIXTURE}.missing");
        let error = ConfigSchema::from_json_file(missing).expect_err("missing schema file");

        assert!(matches!(error, ConfigError::ReadFile { .. }));
    }

    #[test]
    fn additional_properties_violations_point_to_each_extra_field() {
        let schema = ConfigSchema::from_json_schema(json!({
            "type": "object",
            "additionalProperties": false,
            "properties": { "known": { "type": "integer" } }
        }))
        .expect("valid schema");

        let violations = schema
            .validate(&json!({ "known": 1, "a/b": 2, "a~b": 3 }))
            .expect_err("extra properties");

        let paths = violations
            .iter()
            .map(|item| item.instance_path())
            .collect::<Vec<_>>();
        assert!(paths.contains(&"/a~1b"), "unexpected paths: {paths:?}");
        assert!(paths.contains(&"/a~0b"), "unexpected paths: {paths:?}");
    }

    #[test]
    fn schema_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}

        assert_send_sync::<ConfigSchema>();
    }
}
