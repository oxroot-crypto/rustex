//! Rustex 命令行入口。
//!
//! 目前只输出版本信息；业务命令与参数解析待契约定义后再实现。

use std::io::{self, Write as _};

/// 程序入口：向标准输出写入一行名称与版本。
///
/// # Errors
/// 标准输出写入失败时返回对应的 [`io::Error`]。
fn main() -> Result<(), io::Error> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    writeln!(handle, "rustex {}", rustex_core::VERSION)
}
