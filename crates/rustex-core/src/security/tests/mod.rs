//! `security` 模块单元测试。
//!
//! 测试代码允许 `unwrap` / `expect` / `panic`：失败时应直接暴露断言位置与上下文。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod algorithm;
mod dsa;
mod error;
mod hybrid;
mod kem;
mod secret;
