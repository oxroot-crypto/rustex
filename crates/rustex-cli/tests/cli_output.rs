//! 验证 `rustex` 可执行文件的启动输出契约。

// 测试代码允许 expect/panic：失败时应直接指出具体步骤。
#![allow(clippy::expect_used, clippy::panic)]

use std::process::Command;

#[test]
fn prints_name_and_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_rustex"))
        .output()
        .expect("应能启动 rustex 二进制");
    assert!(output.status.success(), "退出码应为 0: {output:?}");

    let stdout = std::str::from_utf8(&output.stdout).expect("stdout 应为合法 UTF-8");
    assert_eq!(stdout, format!("rustex {}\n", rustex_core::VERSION));
    assert!(output.stderr.is_empty(), "不应输出到 stderr: {output:?}");
}
