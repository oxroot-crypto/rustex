//! 端到端测试的共享设施：临时文件、临时目录、典型配置类型与可复用测试模型。
//!
//! 每个集成测试文件都是独立 crate，本模块会被分别编译；因此允许部分测试只使用其中
//! 一部分设施，避免为未使用的共享代码产生告警。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use rustex_core::config::{ConfigError, ConfigSchema};

pub(crate) mod nested;
pub(crate) mod nested_deep;
pub(crate) mod random;

/// 临时路径序号，保证同一测试进程内文件名唯一。
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// 构造一个声明 `properties` 的 object schema。
pub(crate) fn properties_schema(properties: Value) -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "additionalProperties": false,
        "properties": properties
    }))
    .expect("应能编译 properties schema")
}

/// 构造一个允许任意属性的开放 object schema。
pub(crate) fn open_schema() -> ConfigSchema {
    ConfigSchema::from_json_schema(json!({})).expect("应能编译开放 schema")
}

fn unique_path(file_name: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "rustex-config-e2e-{}-{id}-{file_name}",
        std::process::id()
    ))
}

/// 测试结束自动清理的临时文件。
pub(crate) struct TempFile {
    path: PathBuf,
}

impl TempFile {
    /// 以指定扩展名创建临时文件；空扩展名表示不带扩展名。
    pub(crate) fn new(extension: &str, contents: impl AsRef<[u8]>) -> Self {
        let file_name = if extension.is_empty() {
            "config".to_owned()
        } else {
            format!("config.{extension}")
        };
        Self::with_name(&file_name, contents)
    }

    /// 以完整文件名创建临时文件，支持 Unicode 文件名。
    pub(crate) fn with_name(file_name: &str, contents: impl AsRef<[u8]>) -> Self {
        let path = unique_path(file_name);
        fs::write(&path, contents.as_ref()).expect("应能写入临时文件");
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        // 清理失败不影响测试结论；临时目录由操作系统最终回收。
        fs::remove_file(&self.path).ok();
    }
}

/// 测试结束自动清理的临时目录。
pub(crate) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub(crate) fn new(name: &str) -> Self {
        let path = unique_path(name);
        fs::create_dir_all(&path).expect("应能创建临时目录");
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // 清理失败不影响测试结论；临时目录由操作系统最终回收。
        fs::remove_dir_all(&self.path).ok();
    }
}

/// 完整流水线使用的典型配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct E2eConfig {
    pub(crate) name: String,
    pub(crate) port: u16,
    pub(crate) tags: Vec<String>,
    pub(crate) server: E2eServer,
    #[serde(default)]
    pub(crate) description: Option<String>,
    #[serde(default)]
    pub(crate) features: E2eFeatures,
}

/// 完整流水线中的嵌套服务配置。
#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct E2eServer {
    pub(crate) host: String,
    pub(crate) port: u16,
}

/// 完整流水线中的可选特性开关。
#[derive(Debug, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct E2eFeatures {
    #[serde(rename = "beta")]
    pub(crate) beta_enabled: bool,
}

/// 断言错误是环境变量映射错误，并检查变量名、错误码形态与原因片段。
pub(crate) fn assert_env_mapping_error(
    error: ConfigError,
    expected_variable: &str,
    message_fragment: &str,
) {
    match error {
        ConfigError::EnvMapping { variable, code } => {
            assert_eq!(variable, expected_variable);
            assert!(
                code.as_str().starts_with("CONFIG_ENV_"),
                "unexpected code: {}",
                code.as_str()
            );
            let message = code.to_string();
            assert!(
                message.contains(message_fragment),
                "消息未包含 {message_fragment:?}：{message}"
            );
        }
        other => panic!("期望 EnvMapping 错误，实际为 {other:?}"),
    }
}

/// 断言环境变量映射错误使用精确的稳定错误码。
pub(crate) fn assert_env_mapping_code(
    error: ConfigError,
    expected_variable: &str,
    expected_code: &str,
) {
    match error {
        ConfigError::EnvMapping { variable, code } => {
            assert_eq!(variable, expected_variable);
            assert_eq!(code.as_str(), expected_code);
        }
        other => panic!("期望 EnvMapping 错误，实际为 {other:?}"),
    }
}
