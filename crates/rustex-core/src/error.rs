//! 统一错误码与异常处理基础设施。
//!
//! 所有业务模块都应定义自己的错误码枚举（例如 [`crate::config::ConfigErrorCode`]），
//! 并让错误类型实现 [`ErrorCodeProvider`]。错误消息由错误类型的 `Display`
//! 统一生成，业务路径禁止直接抛出裸字符串。
//!
//! 稳定错误码使用 `CONFIG_*` 这类大写下划线格式；发布后不得随意变更，以便日志、
//! 监控与跨语言调用方按代码分支处理。

use std::fmt;

/// 稳定错误码。
///
/// 使用 newtype 而非裸 `&'static str`，避免不同模块的错误码在类型层面混淆。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ErrorCode(&'static str);

impl ErrorCode {
    /// 构造错误码。
    ///
    /// # Arguments
    /// * `code` - `MODULE_REASON` 形式的大写下划线稳定代码，发布后不得随意变更。
    ///
    /// # Returns
    /// 包装后的错误码。
    ///
    /// # Panics
    /// 若 `code` 不符合 `MODULE_REASON` 格式则 panic。该构造器用于静态、受审计
    /// 的错误码常量；需要对运行时输入做可恢复校验时使用 [`ErrorCode::try_new`]。
    pub const fn new(code: &'static str) -> Self {
        // 仅用于静态、受审计的错误码常量；非法码应在开发期暴露，运行时请用 try_new。
        assert!(
            is_valid_error_code(code),
            "错误码必须为 MODULE_REASON 形式的大写下划线字符串"
        );
        Self(code)
    }

    /// 校验并构造错误码。
    ///
    /// # Arguments
    /// * `code` - 待校验的稳定代码。
    ///
    /// # Returns
    /// 格式合法时返回包装后的错误码。
    ///
    /// # Errors
    /// 当 `code` 为空、首字符不是大写字母、包含非法字符、缺少 `_` 分隔符或以
    /// `_` 结尾时，返回 [`InvalidErrorCode`]。
    pub const fn try_new(code: &'static str) -> Result<Self, InvalidErrorCode> {
        if is_valid_error_code(code) {
            Ok(Self(code))
        } else {
            Err(InvalidErrorCode(code))
        }
    }

    /// 返回底层字符串代码。
    ///
    /// # Returns
    /// 稳定的机器可读代码。
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// 错误码不符合 `MODULE_REASON` 格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("错误码 `{0}` 必须为 MODULE_REASON 形式的大写下划线字符串")]
pub struct InvalidErrorCode(&'static str);

impl InvalidErrorCode {
    /// 返回被拒绝的错误码原文。
    ///
    /// # Returns
    /// 导致校验失败的 `&'static str` 错误码。
    pub const fn code(&self) -> &'static str {
        self.0
    }
}

/// 判断错误码是否符合 `MODULE_REASON` 形式的大写下划线格式。
///
/// 约束：非空；首字符为大写 ASCII 字母；至少包含一个 `_`；只允许大写 ASCII
/// 字母、数字与 `_`；不得以 `_` 结尾。
const fn is_valid_error_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    if bytes.is_empty() {
        return false;
    }

    let mut index = 0;
    let mut has_separator = false;
    while index < bytes.len() {
        let byte = bytes[index];
        let is_upper = byte >= b'A' && byte <= b'Z';
        let is_digit = byte >= b'0' && byte <= b'9';
        if index == 0 {
            if !is_upper {
                return false;
            }
        } else if byte == b'_' {
            if bytes[index - 1] == b'_' {
                return false;
            }
            has_separator = true;
        } else if !is_upper && !is_digit {
            return false;
        }
        index += 1;
    }

    has_separator && bytes[bytes.len() - 1] != b'_'
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

/// 错误码提供者。
///
/// 所有业务错误类型都应实现本 trait，使调用方无需匹配具体错误变体即可记录
/// 稳定错误码。
pub trait ErrorCodeProvider {
    /// 返回稳定错误码。
    ///
    /// # Returns
    /// 与错误类别对应的 [`ErrorCode`]。
    fn error_code(&self) -> ErrorCode;
}

/// 同时实现 [`std::error::Error`] 与 [`ErrorCodeProvider`] 的错误类型。
pub trait CodedError: std::error::Error + ErrorCodeProvider {}

impl<T> CodedError for T where T: std::error::Error + ErrorCodeProvider {}

#[cfg(test)]
mod tests {
    use super::{CodedError, ErrorCode, ErrorCodeProvider, InvalidErrorCode};

    #[test]
    fn code_wraps_static_string_and_displays_it() {
        let code = ErrorCode::new("CONFIG_EXAMPLE");

        assert_eq!(code.as_str(), "CONFIG_EXAMPLE");
        assert_eq!(code.to_string(), "CONFIG_EXAMPLE");
    }

    #[test]
    fn codes_compare_by_value() {
        assert_eq!(ErrorCode::new("MODULE_A"), ErrorCode::new("MODULE_A"));
        assert_ne!(ErrorCode::new("MODULE_A"), ErrorCode::new("MODULE_B"));
    }

    #[test]
    fn try_new_accepts_valid_upper_snake_case_codes() {
        for code in ["CONFIG_EXAMPLE", "MODULE_A", "MODULE_A2", "A_B2"] {
            assert_eq!(ErrorCode::try_new(code).map(ErrorCode::as_str), Ok(code));
        }
    }

    #[test]
    fn try_new_rejects_invalid_codes() {
        for code in ["", "lower", "A", "A_", "A__B", "A-B", "1_A", "A B"] {
            assert_eq!(ErrorCode::try_new(code), Err(InvalidErrorCode(code)));
        }
    }

    #[test]
    fn error_code_validation_rejects_non_digit_punctuation_at_boundaries() {
        for code in [
            "A_/", "A_0", "A_9", "A_:", "A_@", "A_[", "A_`", "A_{", "A_é", "A_1a", "A_1_",
        ] {
            let valid = matches!(code, "A_0" | "A_9");
            assert_eq!(ErrorCode::try_new(code).is_ok(), valid, "{code}");
        }
    }

    #[test]
    fn invalid_error_code_display_is_stable() {
        assert_eq!(
            InvalidErrorCode("bad").to_string(),
            "错误码 `bad` 必须为 MODULE_REASON 形式的大写下划线字符串"
        );
        assert_eq!(InvalidErrorCode("bad").code(), "bad");
    }

    #[test]
    #[should_panic(expected = "错误码必须")]
    fn new_rejects_invalid_code() {
        let _ = ErrorCode::new("bad");
    }

    #[derive(Debug, thiserror::Error)]
    #[error("测试错误")]
    struct DummyError;

    impl ErrorCodeProvider for DummyError {
        fn error_code(&self) -> ErrorCode {
            ErrorCode::new("MODULE_DUMMY")
        }
    }

    #[test]
    fn coded_error_blanket_impl_accepts_error_code_provider() {
        fn assert_coded<T: CodedError>() {}

        assert_coded::<DummyError>();
    }
}
