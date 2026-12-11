//! 安全模块端到端测试共享夹具。

use rustex_core::security::SecurityErrorCode;

pub fn kem_seed(byte: u8) -> [u8; 64] {
    [byte; 64]
}

pub fn dsa_seed(byte: u8) -> [u8; 32] {
    [byte; 32]
}

pub fn hybrid_seed(byte: u8) -> [u8; 96] {
    [byte; 96]
}

pub fn assert_error_code(error: &rustex_core::security::SecurityError, code: SecurityErrorCode) {
    assert_eq!(error.code(), code, "error: {error}");
}
