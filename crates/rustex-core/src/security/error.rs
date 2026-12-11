//! 安全模块的结构化错误与稳定错误码。
//!
//! 所有可预期的随机源、长度校验、算法匹配、编码解码与 KDF 失败都以
//! [`SecurityError`] 返回，并通过 [`SecurityErrorCode`] 暴露稳定机器可读代码。
//! 错误消息只包含算法名、长度等非敏感上下文，不得包含密钥或共享秘密原文。

use std::fmt;

use crate::error::{ErrorCode, ErrorCodeProvider};

/// 安全模块错误的稳定机器可读代码。
///
/// 代码与 [`SecurityError`] 及 [`ParseAlgorithmError`] 的错误类别一一对应；人类
/// 可读消息请使用错误的 `Display` 输出。发布后不得随意变更。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SecurityErrorCode {
    /// 操作系统 CSPRNG 获取失败。
    Randomness,
    /// 种子、封装密钥或验证密钥长度/编码非法。
    InvalidKey,
    /// 密文长度或编码非法。
    InvalidCiphertext,
    /// 签名长度非法。
    InvalidSignature,
    /// 密文算法与密钥算法不一致。
    AlgorithmMismatch,
    /// ML-DSA 上下文串超过 255 字节。
    InvalidContextLength,
    /// X25519 共享秘密非贡献性。
    InvalidPublicKey,
    /// 签名生成内部失败。
    Signing,
    /// HKDF 派生失败。
    Kdf,
    /// 算法名称解析失败。
    ParseAlgorithm,
}

impl SecurityErrorCode {
    /// 返回稳定的字符串代码。
    ///
    /// # Returns
    /// 形如 `SEC_RANDOMNESS` 的大写下划线代码；发布后不得随意变更。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Randomness => "SEC_RANDOMNESS",
            Self::InvalidKey => "SEC_INVALID_KEY",
            Self::InvalidCiphertext => "SEC_INVALID_CIPHERTEXT",
            Self::InvalidSignature => "SEC_INVALID_SIGNATURE",
            Self::AlgorithmMismatch => "SEC_ALGORITHM_MISMATCH",
            Self::InvalidContextLength => "SEC_INVALID_CONTEXT_LENGTH",
            Self::InvalidPublicKey => "SEC_INVALID_PUBLIC_KEY",
            Self::Signing => "SEC_SIGNING",
            Self::Kdf => "SEC_KDF",
            Self::ParseAlgorithm => "SEC_PARSE_ALGORITHM",
        }
    }
}

impl fmt::Display for SecurityErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<SecurityErrorCode> for ErrorCode {
    fn from(code: SecurityErrorCode) -> Self {
        Self::new(code.as_str())
    }
}

impl ErrorCodeProvider for SecurityErrorCode {
    fn error_code(&self) -> ErrorCode {
        ErrorCode::new(self.as_str())
    }
}

/// 安全模块的可预期错误。
///
/// 错误只携带算法名、长度与底层错误类别；不得把密钥、种子、共享秘密或密文原文
/// 写入 `Display` / `Debug` 输出。
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SecurityError {
    /// 操作系统 CSPRNG 获取失败。
    #[error("获取操作系统安全随机数失败：{source}")]
    Randomness {
        /// 底层 `getrandom` 错误。
        #[source]
        source: getrandom::Error,
    },

    /// 密钥长度非法。
    #[error(
        "密钥长度非法（algorithm={algorithm}, expected_bytes={expected_bytes}, actual_bytes={actual_bytes}）"
    )]
    InvalidKey {
        /// 算法稳定名称。
        algorithm: &'static str,
        /// 期望字节长度。
        expected_bytes: usize,
        /// 实际字节长度。
        actual_bytes: usize,
    },

    /// 密钥编码无法解码。
    #[error("密钥编码非法（algorithm={algorithm}）")]
    InvalidKeyEncoding {
        /// 算法稳定名称。
        algorithm: &'static str,
    },

    /// 密文长度非法。
    #[error(
        "密文长度非法（algorithm={algorithm}, expected_bytes={expected_bytes}, actual_bytes={actual_bytes}）"
    )]
    InvalidCiphertext {
        /// 算法稳定名称。
        algorithm: &'static str,
        /// 期望字节长度。
        expected_bytes: usize,
        /// 实际字节长度。
        actual_bytes: usize,
    },

    /// 密文编码无法解码。
    #[error("密文编码非法（algorithm={algorithm}）")]
    InvalidCiphertextEncoding {
        /// 算法稳定名称。
        algorithm: &'static str,
    },

    /// 签名长度非法。
    #[error(
        "签名长度非法（algorithm={algorithm}, expected_bytes={expected_bytes}, actual_bytes={actual_bytes}）"
    )]
    InvalidSignature {
        /// 算法稳定名称。
        algorithm: &'static str,
        /// 期望字节长度。
        expected_bytes: usize,
        /// 实际字节长度。
        actual_bytes: usize,
    },

    /// 密文算法与密钥算法不一致。
    #[error("算法不匹配（expected={expected}, actual={actual}）")]
    AlgorithmMismatch {
        /// 期望算法稳定名称。
        expected: &'static str,
        /// 实际算法稳定名称。
        actual: &'static str,
    },

    /// ML-DSA 上下文串超过 255 字节。
    #[error("ML-DSA 上下文长度非法（max_bytes=255, actual_bytes={actual_bytes}）")]
    InvalidContextLength {
        /// 实际字节长度。
        actual_bytes: usize,
    },

    /// X25519 共享秘密非贡献性。
    #[error("X25519 公钥无效：共享秘密非贡献性（component={component}）")]
    InvalidPublicKey {
        /// 产生问题的组件名。
        component: &'static str,
    },

    /// 签名生成内部失败。
    #[error("签名生成失败（algorithm={algorithm}）")]
    Signing {
        /// 算法稳定名称。
        algorithm: &'static str,
        /// 底层签名错误。
        #[source]
        source: ml_dsa::Error,
    },

    /// HKDF 派生失败。
    #[error("共享秘密派生失败：{source}")]
    Kdf {
        /// 底层 HKDF 错误。
        #[source]
        source: hkdf::InvalidLength,
    },
}

impl SecurityError {
    /// 返回稳定错误码。
    ///
    /// # Returns
    /// 与错误类别对应的 [`SecurityErrorCode`]。
    pub const fn code(&self) -> SecurityErrorCode {
        match self {
            Self::Randomness { .. } => SecurityErrorCode::Randomness,
            Self::InvalidKey { .. } | Self::InvalidKeyEncoding { .. } => {
                SecurityErrorCode::InvalidKey
            }
            Self::InvalidCiphertext { .. } | Self::InvalidCiphertextEncoding { .. } => {
                SecurityErrorCode::InvalidCiphertext
            }
            Self::InvalidSignature { .. } => SecurityErrorCode::InvalidSignature,
            Self::AlgorithmMismatch { .. } => SecurityErrorCode::AlgorithmMismatch,
            Self::InvalidContextLength { .. } => SecurityErrorCode::InvalidContextLength,
            Self::InvalidPublicKey { .. } => SecurityErrorCode::InvalidPublicKey,
            Self::Signing { .. } => SecurityErrorCode::Signing,
            Self::Kdf { .. } => SecurityErrorCode::Kdf,
        }
    }

    pub(crate) fn invalid_key(
        algorithm: &'static str,
        expected_bytes: usize,
        actual_bytes: usize,
    ) -> Self {
        Self::InvalidKey {
            algorithm,
            expected_bytes,
            actual_bytes,
        }
    }

    pub(crate) fn invalid_key_encoding(algorithm: &'static str) -> Self {
        Self::InvalidKeyEncoding { algorithm }
    }

    pub(crate) fn invalid_ciphertext(
        algorithm: &'static str,
        expected_bytes: usize,
        actual_bytes: usize,
    ) -> Self {
        Self::InvalidCiphertext {
            algorithm,
            expected_bytes,
            actual_bytes,
        }
    }

    pub(crate) fn invalid_ciphertext_encoding(algorithm: &'static str) -> Self {
        Self::InvalidCiphertextEncoding { algorithm }
    }

    pub(crate) fn invalid_signature(
        algorithm: &'static str,
        expected_bytes: usize,
        actual_bytes: usize,
    ) -> Self {
        Self::InvalidSignature {
            algorithm,
            expected_bytes,
            actual_bytes,
        }
    }
}

impl ErrorCodeProvider for SecurityError {
    fn error_code(&self) -> ErrorCode {
        ErrorCode::new(self.code().as_str())
    }
}

/// 算法名称解析错误。
///
/// 错误保留被拒绝的原文（仅用于诊断，不得包含密钥材料），并统一返回
/// `SEC_PARSE_ALGORITHM` 错误码。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知 {kind} 算法 `{input}`")]
pub struct ParseAlgorithmError {
    kind: &'static str,
    input: String,
}

impl ParseAlgorithmError {
    pub(crate) fn new(kind: &'static str, input: &str) -> Self {
        Self {
            kind,
            input: input.to_owned(),
        }
    }

    /// 返回被拒绝的算法名原文。
    ///
    /// # Returns
    /// 调用方传入的原始字符串。
    pub fn input(&self) -> &str {
        &self.input
    }

    /// 返回算法类别。
    ///
    /// # Returns
    /// `kem` 或 `signature`。
    pub const fn kind(&self) -> &'static str {
        self.kind
    }

    /// 返回稳定错误码。
    ///
    /// # Returns
    /// 恒为 [`SecurityErrorCode::ParseAlgorithm`]。
    pub const fn code(&self) -> SecurityErrorCode {
        SecurityErrorCode::ParseAlgorithm
    }
}

impl ErrorCodeProvider for ParseAlgorithmError {
    fn error_code(&self) -> ErrorCode {
        ErrorCode::new(self.code().as_str())
    }
}
