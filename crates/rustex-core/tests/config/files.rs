//! 配置文件层的端到端测试：格式识别、JSON/TOML 解析、边界与文件系统错误。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use rustex_core::config::{ConfigError, ConfigFormat, ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::support::{TempDir, TempFile};

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct NameConfig {
    name: String,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct Dates {
    offset: String,
    local_datetime: String,
    local_date: String,
    local_time: String,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct Inventory {
    items: Vec<Item>,
    server: InventoryServer,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct Item {
    name: String,
    weight: u32,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct InventoryServer {
    host: String,
    tls: Tls,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct Tls {
    #[serde(rename = "enabled")]
    is_enabled: bool,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct IntBounds {
    min: i64,
    max: i64,
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct Numbers {
    big: u64,
    negative: i64,
    ratio: f64,
}

fn name_schema() -> ConfigSchema {
    ConfigSchema::for_type::<NameConfig>().unwrap()
}

fn open_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({})).unwrap()
}

fn object_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({ "type": "object" })).unwrap()
}

#[test]
fn loads_json_with_uppercase_extension() {
    let file = TempFile::new("JSON", r#"{"name":"rustex"}"#);

    let config: NameConfig = ConfigLoader::new(name_schema())
        .file(file.path())
        .load()
        .unwrap();

    assert_eq!(config.name, "rustex");
}

#[test]
fn loads_toml_with_mixed_case_extension() {
    let file = TempFile::new("ToMl", "name = \"rustex\"\n");

    let config: NameConfig = ConfigLoader::new(name_schema())
        .file(file.path())
        .load()
        .unwrap();

    assert_eq!(config.name, "rustex");
}

#[test]
fn toml_datetime_variants_become_strings() {
    let file = TempFile::new(
        "toml",
        concat!(
            "offset = 1979-05-27T07:32:00Z\n",
            "local_datetime = 1979-05-27T07:32:00\n",
            "local_date = 1979-05-27\n",
            "local_time = 07:32:00\n"
        ),
    );
    let schema = ConfigSchema::for_type::<Dates>().unwrap();

    let dates: Dates = ConfigLoader::new(schema).file(file.path()).load().unwrap();

    assert_eq!(dates.offset, "1979-05-27T07:32:00Z");
    assert_eq!(dates.local_datetime, "1979-05-27T07:32:00");
    assert_eq!(dates.local_date, "1979-05-27");
    assert_eq!(dates.local_time, "07:32:00");
}

#[test]
fn toml_array_of_tables_and_nested_tables_convert() {
    let file = TempFile::new(
        "toml",
        concat!(
            "[[items]]\nname = \"a\"\nweight = 1\n",
            "[[items]]\nname = \"b\"\nweight = 2\n",
            "[server]\nhost = \"localhost\"\n",
            "[server.tls]\nenabled = true\n"
        ),
    );
    let schema = ConfigSchema::for_type::<Inventory>().unwrap();

    let inventory: Inventory = ConfigLoader::new(schema).file(file.path()).load().unwrap();

    assert_eq!(
        inventory,
        Inventory {
            items: vec![
                Item {
                    name: "a".to_owned(),
                    weight: 1
                },
                Item {
                    name: "b".to_owned(),
                    weight: 2
                },
            ],
            server: InventoryServer {
                host: "localhost".to_owned(),
                tls: Tls { is_enabled: true },
            },
        }
    );
}

#[test]
fn rejects_toml_nan_and_infinities() {
    for literal in ["nan", "inf", "-inf"] {
        let file = TempFile::new("toml", format!("ratio = {literal}\n"));

        let error = ConfigLoader::new(open_schema())
            .file(file.path())
            .load_value()
            .unwrap_err();

        match error {
            ConfigError::ParseFile { format, source, .. } => {
                assert_eq!(format, ConfigFormat::Toml);
                assert!(!source.to_string().is_empty());
            }
            other => panic!("`{literal}` 应被拒绝，实际为 {other:?}"),
        }
    }
}

#[test]
fn toml_integer_boundaries_are_preserved() {
    let file = TempFile::new(
        "toml",
        "min = -9223372036854775808\nmax = 9223372036854775807\n",
    );
    let schema = ConfigSchema::for_type::<IntBounds>().unwrap();

    let bounds: IntBounds = ConfigLoader::new(schema).file(file.path()).load().unwrap();

    assert_eq!(bounds.min, i64::MIN);
    assert_eq!(bounds.max, i64::MAX);
}

#[test]
fn toml_float_is_converted_to_json_number() {
    #[derive(Debug, Deserialize, JsonSchema, PartialEq)]
    struct RatioConfig {
        ratio: f64,
    }

    let file = TempFile::new("toml", "ratio = 0.25\n");
    let schema = ConfigSchema::for_type::<RatioConfig>().unwrap();

    let config: RatioConfig = ConfigLoader::new(schema).file(file.path()).load().unwrap();

    assert_eq!(config.ratio, 0.25);
}

#[test]
fn json_number_boundaries_are_preserved() {
    let file = TempFile::new(
        "json",
        r#"{"big":18446744073709551615,"negative":-9223372036854775808,"ratio":-0.5}"#,
    );
    let schema = ConfigSchema::for_type::<Numbers>().unwrap();

    let numbers: Numbers = ConfigLoader::new(schema).file(file.path()).load().unwrap();

    assert_eq!(numbers.big, u64::MAX);
    assert_eq!(numbers.negative, i64::MIN);
    assert_eq!(numbers.ratio, -0.5);
}

#[test]
fn invalid_utf8_file_reports_read_error() {
    let file = TempFile::new("json", [0xFF_u8, 0xFE, 0x00]);

    let error = ConfigLoader::new(open_schema())
        .file(file.path())
        .load_value()
        .unwrap_err();

    match error {
        ConfigError::ReadFile { source, .. } => {
            assert_eq!(source.kind(), std::io::ErrorKind::InvalidData);
        }
        other => panic!("期望 ReadFile 错误，实际为 {other:?}"),
    }
}

#[test]
fn missing_file_reports_read_error() {
    let file = TempFile::new("json", "");
    let path = file.path().to_path_buf();
    drop(file);

    let error = ConfigLoader::new(open_schema())
        .file(&path)
        .load_value()
        .unwrap_err();

    match error {
        ConfigError::ReadFile {
            path: reported,
            source,
        } => {
            assert_eq!(reported, path);
            assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
        }
        other => panic!("期望 ReadFile 错误，实际为 {other:?}"),
    }
}

#[test]
fn directory_path_reports_read_error() {
    let directory = TempDir::new("config.json");

    let error = ConfigLoader::new(open_schema())
        .file(directory.path())
        .load_value()
        .unwrap_err();

    assert!(matches!(error, ConfigError::ReadFile { .. }));
}

#[test]
fn empty_json_file_reports_parse_error() {
    let file = TempFile::new("json", "");

    let error = ConfigLoader::new(open_schema())
        .file(file.path())
        .load_value()
        .unwrap_err();

    match error {
        ConfigError::ParseFile { format, .. } => assert_eq!(format, ConfigFormat::Json),
        other => panic!("期望 ParseFile 错误，实际为 {other:?}"),
    }
}

#[test]
fn empty_toml_file_is_empty_object() {
    let file = TempFile::new("toml", "");

    let value = ConfigLoader::new(open_schema())
        .file(file.path())
        .load_value()
        .unwrap();

    assert_eq!(value, json!({}));
}

#[test]
fn json_root_array_is_rejected_by_object_schema() {
    let file = TempFile::new("json", "[1,2,3]");

    let error = ConfigLoader::new(object_schema())
        .file(file.path())
        .load_value()
        .unwrap_err();
    let violations = error.violations().expect("应为校验错误");

    assert!(
        violations
            .iter()
            .any(|item| item.instance_path().is_empty())
    );
}

#[test]
fn toml_duplicate_key_reports_parse_error() {
    let file = TempFile::new("toml", "name = \"a\"\nname = \"b\"\n");

    let error = ConfigLoader::new(open_schema())
        .file(file.path())
        .load_value()
        .unwrap_err();

    match error {
        ConfigError::ParseFile { format, .. } => assert_eq!(format, ConfigFormat::Toml),
        other => panic!("期望 ParseFile 错误，实际为 {other:?}"),
    }
}

#[test]
fn unsupported_or_missing_extension_is_rejected_before_reading() {
    for path in ["does-not-exist.yaml", "does-not-exist"] {
        let error = ConfigLoader::new(open_schema())
            .file(path)
            .load_value()
            .unwrap_err();

        match error {
            ConfigError::UnsupportedFormat { path: reported } => {
                assert_eq!(reported, Path::new(path));
            }
            other => panic!("期望 UnsupportedFormat 错误，实际为 {other:?}"),
        }
    }
}

#[test]
fn unicode_file_name_and_contents_are_preserved() {
    let file = TempFile::with_name("配置-🚀.json", r#"{"name":"Rustex 🚀 配置"}"#);

    let config: NameConfig = ConfigLoader::new(name_schema())
        .file(file.path())
        .load()
        .unwrap();

    assert_eq!(config.name, "Rustex 🚀 配置");
}

#[test]
fn config_format_extension_matrix() {
    let cases = [
        ("a.json", Some(ConfigFormat::Json)),
        ("a.JSON", Some(ConfigFormat::Json)),
        ("a.toml", Some(ConfigFormat::Toml)),
        ("a.Toml", Some(ConfigFormat::Toml)),
        ("a.tar.json", Some(ConfigFormat::Json)),
        ("a.yaml", None),
        ("a", None),
        ("", None),
        (".json", None),
        ("a.json ", None),
    ];

    for (path, expected) in cases {
        assert_eq!(ConfigFormat::from_path(path), expected, "path = {path}");
    }
}
