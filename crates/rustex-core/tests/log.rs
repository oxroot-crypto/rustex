//! 日志端到端测试入口。
//!
//! 套件仅通过 `rustex_core` 的公共 API 驱动；子模块按主题拆分，避免测试文件按
//! 技术类型堆叠。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "log/support.rs"]
mod support;

#[path = "log/basic.rs"]
mod basic;

#[path = "log/config_e2e.rs"]
mod config_e2e;

#[path = "log/lifecycle.rs"]
mod lifecycle;

#[path = "log/errors_e2e.rs"]
mod errors_e2e;

#[path = "log/boundaries.rs"]
mod boundaries;

#[path = "log/sinks.rs"]
mod sinks;

#[path = "log/concurrency.rs"]
mod concurrency;

#[path = "log/properties.rs"]
mod properties;
