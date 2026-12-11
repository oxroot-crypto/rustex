//! 安全模块端到端测试入口。
//!
//! 套件仅通过 `rustex_core::security` 公共 API 驱动，覆盖 ML-KEM、ML-DSA、
//! 混合 KEM、错误边界、属性测试与并发场景。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "security/basic.rs"]
mod basic;

#[path = "security/concurrency.rs"]
mod concurrency;

#[path = "security/errors.rs"]
mod errors;

#[path = "security/properties.rs"]
mod properties;

#[path = "security/support.rs"]
mod support;
