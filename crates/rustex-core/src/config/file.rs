//! 配置文件读取与解析。
//!
//! 只负责把磁盘文件转换为 JSON 兼容值，不做 schema 校验。

use std::{fmt, fs, path::Path};

use serde_json::{Map, Value};

use crate::config::{ConfigError, ConfigFormat};

/// 读取并解析配置值文件，格式由扩展名决定。
pub(crate) fn load_file(path: &Path) -> Result<Value, ConfigError> {
    let format = ConfigFormat::from_path(path).ok_or_else(|| ConfigError::UnsupportedFormat {
        path: path.to_path_buf(),
    })?;
    let text = fs::read_to_string(path).map_err(|source| ConfigError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    parse_str(&text, format, path)
}

/// 读取并解析 JSON schema 文件。
pub(crate) fn read_json_file(path: &Path) -> Result<Value, ConfigError> {
    let text = fs::read_to_string(path).map_err(|source| ConfigError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    parse_str(&text, ConfigFormat::Json, path)
}

/// 按指定格式解析文本。
pub(crate) fn parse_str(
    text: &str,
    format: ConfigFormat,
    path: &Path,
) -> Result<Value, ConfigError> {
    match format {
        ConfigFormat::Json => parse_json(text, path),
        ConfigFormat::Toml => parse_toml(text, path),
    }
}

fn parse_json(text: &str, path: &Path) -> Result<Value, ConfigError> {
    serde_json::from_str(text).map_err(|source| ConfigError::ParseFile {
        path: path.to_path_buf(),
        format: ConfigFormat::Json,
        source: Box::new(source),
    })
}

fn parse_toml(text: &str, path: &Path) -> Result<Value, ConfigError> {
    let toml_value =
        toml::from_str::<toml::Value>(text).map_err(|source| ConfigError::ParseFile {
            path: path.to_path_buf(),
            format: ConfigFormat::Toml,
            source: Box::new(source),
        })?;
    toml_to_json(toml_value).map_err(|source| ConfigError::ParseFile {
        path: path.to_path_buf(),
        format: ConfigFormat::Toml,
        source: Box::new(source),
    })
}

/// 把 TOML 值递归转换为 JSON 值，日期时间转换为 RFC 3339 字符串。
fn toml_to_json(value: toml::Value) -> Result<Value, TomlConversionError> {
    match value {
        toml::Value::String(text) => Ok(Value::String(text)),
        toml::Value::Integer(number) => Ok(Value::Number(number.into())),
        toml::Value::Float(number) => serde_json::Number::from_f64(number)
            .map(Value::Number)
            .ok_or_else(|| TomlConversionError("TOML 浮点数不能为 NaN 或无穷大".to_owned())),
        toml::Value::Boolean(flag) => Ok(Value::Bool(flag)),
        toml::Value::Datetime(datetime) => Ok(Value::String(datetime.to_string())),
        toml::Value::Array(values) => values
            .into_iter()
            .map(toml_to_json)
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        toml::Value::Table(table) => {
            let mut object = Map::with_capacity(table.len());
            for (key, item) in table {
                object.insert(key, toml_to_json(item)?);
            }
            Ok(Value::Object(object))
        }
    }
}

/// TOML 值无法无损表示为 JSON 时的错误。
#[derive(Debug)]
struct TomlConversionError(String);

impl fmt::Display for TomlConversionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for TomlConversionError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use serde_json::json;

    use super::*;

    const MEMORY_PATH: &str = "memory.json";

    #[test]
    fn parses_valid_json() {
        let value = parse_str(
            r#"{"name":"rustex"}"#,
            ConfigFormat::Json,
            Path::new(MEMORY_PATH),
        )
        .expect("valid JSON");

        assert_eq!(value, json!({ "name": "rustex" }));
    }

    #[test]
    fn parses_valid_toml() {
        let value = parse_str(
            "name = \"rustex\"\nport = 8080\n",
            ConfigFormat::Toml,
            Path::new("memory.toml"),
        )
        .expect("valid TOML");

        assert_eq!(value, json!({ "name": "rustex", "port": 8080 }));
    }

    #[test]
    fn converts_toml_datetime_to_json_string() {
        let value = parse_str(
            "when = 2026-12-10T12:00:00Z\n",
            ConfigFormat::Toml,
            Path::new("memory.toml"),
        )
        .expect("valid TOML datetime");

        assert_eq!(value["when"], "2026-12-10T12:00:00Z");
    }

    #[test]
    fn rejects_toml_nan_float() {
        let error = parse_str(
            "ratio = nan\n",
            ConfigFormat::Toml,
            Path::new("memory.toml"),
        )
        .expect_err("NaN is not representable in JSON");

        match error {
            ConfigError::ParseFile { format, .. } => assert_eq!(format, ConfigFormat::Toml),
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn reports_json_parse_error_with_path_and_format() {
        let error =
            parse_str("{", ConfigFormat::Json, Path::new(MEMORY_PATH)).expect_err("invalid JSON");

        match error {
            ConfigError::ParseFile {
                path,
                format,
                source,
            } => {
                assert_eq!(path, Path::new(MEMORY_PATH));
                assert_eq!(format, ConfigFormat::Json);
                assert!(!source.to_string().is_empty());
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn reports_toml_parse_error_with_path_and_format() {
        let error = parse_str("name = ", ConfigFormat::Toml, Path::new("memory.toml"))
            .expect_err("invalid TOML");

        match error {
            ConfigError::ParseFile {
                path,
                format,
                source,
            } => {
                assert_eq!(path, Path::new("memory.toml"));
                assert_eq!(format, ConfigFormat::Toml);
                assert!(!source.to_string().is_empty());
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn unsupported_extension_is_rejected_before_reading() {
        let error = load_file(Path::new("does-not-exist.yaml")).expect_err("unsupported format");

        assert!(matches!(error, ConfigError::UnsupportedFormat { .. }));
    }
}
