//! 配置文件读取与解析的单元测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::config::{ConfigError, ConfigFormat, ConfigLoader};

use super::{AppConfig, ServerConfig, app_schema};

struct TempFile {
    path: PathBuf,
}

impl TempFile {
    fn new(extension: &str, contents: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);

        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "rustex-config-test-{}-{id}.{extension}",
            std::process::id()
        ));
        std::fs::write(&path, contents).expect("write temporary config");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        // 清理失败不应影响测试结论；临时目录由操作系统负责最终回收。
        std::fs::remove_file(&self.path).ok();
    }
}

#[test]
fn json_file_is_loaded() {
    let file = TempFile::new("json", r#"{"name":"rustex","port":7000}"#);

    let config = ConfigLoader::new(app_schema())
        .file(file.path())
        .load::<AppConfig>()
        .unwrap();

    assert_eq!(
        config,
        AppConfig {
            name: "rustex".to_owned(),
            port: 7000,
            tags: Vec::new(),
            server: ServerConfig::default(),
        }
    );
}

#[test]
fn toml_file_is_loaded() {
    let file = TempFile::new(
        "TOML",
        "name = \"rustex\"\nport = 7000\ntags = [\"core\"]\n",
    );

    let config = ConfigLoader::new(app_schema())
        .file(file.path())
        .load::<AppConfig>()
        .unwrap();

    assert_eq!(config.name, "rustex");
    assert_eq!(config.port, 7000);
    assert_eq!(config.tags, vec!["core".to_owned()]);
}

#[test]
fn malformed_json_file_reports_parse_error() {
    let file = TempFile::new("json", "{");

    let error = ConfigLoader::new(app_schema())
        .file(file.path())
        .load_value()
        .expect_err("malformed JSON");

    match error {
        ConfigError::ParseFile {
            path,
            format,
            source,
        } => {
            assert_eq!(path, file.path());
            assert_eq!(format, ConfigFormat::Json);
            assert!(!source.to_string().is_empty());
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn malformed_toml_file_reports_parse_error() {
    let file = TempFile::new("toml", "name = ");

    let error = ConfigLoader::new(app_schema())
        .file(file.path())
        .load_value()
        .expect_err("malformed TOML");

    match error {
        ConfigError::ParseFile {
            path,
            format,
            source,
        } => {
            assert_eq!(path, file.path());
            assert_eq!(format, ConfigFormat::Toml);
            assert!(!source.to_string().is_empty());
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn unsupported_file_extension_is_rejected() {
    let path = std::env::temp_dir().join("rustex-config-test-unsupported.yaml");

    let error = ConfigLoader::new(app_schema())
        .file(&path)
        .load_value()
        .expect_err("unsupported extension");

    match error {
        ConfigError::UnsupportedFormat { path: reported } => assert_eq!(reported, path),
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn missing_file_reports_read_error() {
    let file = TempFile::new("json", "");
    let path = file.path().to_path_buf();
    drop(file);

    let error = ConfigLoader::new(app_schema())
        .file(&path)
        .load_value()
        .expect_err("missing file");

    match error {
        ConfigError::ReadFile {
            path: reported,
            source,
        } => {
            assert_eq!(reported, path);
            assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
        }
        other => panic!("unexpected error: {other}"),
    }
}
