//! 配置端到端测试的共享设施：临时文件、临时目录与典型配置类型。
//!
//! 每个集成测试文件都是独立 crate，本模块会被分别编译；因此允许部分测试只使用其中
//! 一部分设施，避免为未使用的共享代码产生告警。

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use schemars::JsonSchema;
use serde::Deserialize;

use rustex_core::config::ConfigError;

/// 临时路径序号，保证同一测试进程内文件名唯一。
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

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
    pub(crate) beta: bool,
}

/// 断言错误是环境变量映射错误，并检查变量名与原因片段。
pub(crate) fn assert_env_mapping_error(
    error: ConfigError,
    expected_variable: &str,
    reason_fragment: &str,
) {
    match error {
        ConfigError::EnvMapping { variable, reason } => {
            assert_eq!(variable, expected_variable);
            assert!(
                reason.contains(reason_fragment),
                "原因未包含 {reason_fragment:?}：{reason}"
            );
        }
        other => panic!("期望 EnvMapping 错误，实际为 {other:?}"),
    }
}
