//! 配置文件读取与解析。
//!
//! 只负责把磁盘文件转换为 JSON 兼容值，不做 schema 校验；读取前检查 8 MiB
//! 大小上限，避免误读超大文件导致内存耗尽。

use std::{fmt, fs, io::Read as _, path::Path};

use serde_json::{Map, Value};

use crate::config::{ConfigError, ConfigFormat};

/// 单个配置文件的最大字节数：8 MiB。
///
/// 该上限用于避免误读超大文件导致内存耗尽；正常配置远小于该值。
const MAX_CONFIG_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// 读取并解析配置值文件，格式由扩展名决定。
pub(crate) fn load_file(path: &Path) -> Result<Value, ConfigError> {
    let format = ConfigFormat::from_path(path).ok_or_else(|| ConfigError::UnsupportedFormat {
        path: path.to_path_buf(),
    })?;
    let text = read_text_file(path)?;
    parse_str(&text, format, path)
}

/// 读取并解析 JSON schema 文件。
pub(crate) fn read_json_file(path: &Path) -> Result<Value, ConfigError> {
    let text = read_text_file(path)?;
    parse_str(&text, ConfigFormat::Json, path)
}

/// 读取文本文件，并在读取前检查大小上限。
fn read_text_file(path: &Path) -> Result<String, ConfigError> {
    let file = fs::File::open(path).map_err(|source| ConfigError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    let metadata = file.metadata().map_err(|source| ConfigError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    if metadata.len() > MAX_CONFIG_FILE_BYTES {
        return Err(ConfigError::FileTooLarge {
            path: path.to_path_buf(),
            max_bytes: MAX_CONFIG_FILE_BYTES,
            actual_bytes: metadata.len(),
        });
    }

    // 使用限长读取器，防止文件在 metadata 检查后增长导致无界内存分配。
    let mut text = String::new();
    let read = file
        .take(MAX_CONFIG_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|source| ConfigError::ReadFile {
            path: path.to_path_buf(),
            source,
        })?;
    if read as u64 > MAX_CONFIG_FILE_BYTES {
        return Err(ConfigError::FileTooLarge {
            path: path.to_path_buf(),
            max_bytes: MAX_CONFIG_FILE_BYTES,
            actual_bytes: read as u64,
        });
    }
    Ok(text)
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
// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::json;

    use super::*;

    const MEMORY_PATH: &str = "memory.json";

    static NEXT_OVERSIZED_ID: AtomicU64 = AtomicU64::new(0);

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

    #[test]
    fn size_limit_is_exactly_eight_mebibytes() {
        assert_eq!(MAX_CONFIG_FILE_BYTES, 8 * 1024 * 1024);
    }

    #[test]
    fn accepts_file_exactly_at_limit() {
        let id = NEXT_OVERSIZED_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("rustex-at-limit-{}-{id}.json", std::process::id()));
        let file = std::fs::File::create(&path).expect("create at-limit file");
        file.set_len(MAX_CONFIG_FILE_BYTES)
            .expect("set at-limit length");
        drop(file);

        let text = read_text_file(&path).expect("exactly-at-limit file must be accepted");
        // 清理失败不影响测试结论；临时目录由操作系统最终回收。
        std::fs::remove_file(&path).ok();

        assert_eq!(u64::try_from(text.len()).unwrap(), MAX_CONFIG_FILE_BYTES);
    }

    #[test]
    fn rejects_file_larger_than_limit() {
        let id = NEXT_OVERSIZED_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("rustex-oversized-{}-{id}.json", std::process::id()));
        let file = std::fs::File::create(&path).expect("create oversized file");
        file.set_len(MAX_CONFIG_FILE_BYTES + 1)
            .expect("set oversized length");
        drop(file);

        let error = load_file(&path).expect_err("oversized file must be rejected");
        // 清理失败不影响测试结论；临时目录由操作系统最终回收。
        std::fs::remove_file(&path).ok();

        match error {
            ConfigError::FileTooLarge {
                max_bytes,
                actual_bytes,
                ..
            } => {
                assert_eq!(max_bytes, MAX_CONFIG_FILE_BYTES);
                assert_eq!(actual_bytes, MAX_CONFIG_FILE_BYTES + 1);
            }
            other => panic!("unexpected error: {other}"),
        }
    }
}
