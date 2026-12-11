//! 日志模块单元测试。
//!
//! 测试文件与生产模块同名，便于按模块定位；生产代码不包含测试专用分支，
//! 本目录只通过模块内可见的私有接口验证格式化、错误路径与并发不变量。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod config;
mod error;
mod format;
mod json_sink;
mod level;
mod logger;
mod record;
mod support;
mod text_sink;
