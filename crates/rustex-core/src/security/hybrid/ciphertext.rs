//! X25519 + ML-KEM-768 混合密文。

use std::fmt;

use x25519_dalek::PublicKey;

use crate::security::{MlKemCiphertext, algorithm::KemAlgorithm, error::SecurityError};

use super::helpers::{ml_kem_ciphertext_bytes, x25519_public_key};
use super::{HYBRID_ALGORITHM, HYBRID_CIPHERTEXT_BYTES};

/// 混合密文。
///
/// 由 ML-KEM-768 密文与 X25519 临时公钥拼接而成；公开数据，可安全克隆与比较。
#[derive(Clone, PartialEq)]
pub struct HybridCiphertext {
    pub(super) mlkem: MlKemCiphertext,
    pub(super) x25519: PublicKey,
}

impl HybridCiphertext {
    /// 从内部组件构造混合密文。
    pub(super) const fn from_parts(mlkem: MlKemCiphertext, x25519: PublicKey) -> Self {
        Self { mlkem, x25519 }
    }

    /// 从 1120 字节恢复混合密文。
    ///
    /// # Arguments
    /// * `bytes` - 必须恰好 1120 字节：ML-KEM-768 密文 ‖ X25519 临时公钥。
    ///
    /// # Returns
    /// 通过长度与 ML-KEM 密文编码校验的混合密文。
    ///
    /// # Errors
    /// 长度或 ML-KEM 密文编码非法时返回 [`SecurityError::InvalidCiphertext`]。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SecurityError> {
        if bytes.len() != HYBRID_CIPHERTEXT_BYTES {
            return Err(SecurityError::invalid_ciphertext(
                HYBRID_ALGORITHM,
                HYBRID_CIPHERTEXT_BYTES,
                bytes.len(),
            ));
        }
        let mlkem_bytes = ml_kem_ciphertext_bytes(bytes)?;
        let mlkem = MlKemCiphertext::from_bytes(KemAlgorithm::MlKem768, mlkem_bytes)?;
        let x25519 = x25519_public_key(&bytes[mlkem_bytes.len()..])?;
        Ok(Self { mlkem, x25519 })
    }

    /// 序列化为 1120 字节。
    ///
    /// # Returns
    /// ML-KEM-768 密文 ‖ X25519 临时公钥。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HYBRID_CIPHERTEXT_BYTES);
        bytes.extend_from_slice(&self.mlkem.to_bytes());
        bytes.extend_from_slice(self.x25519.as_bytes());
        bytes
    }
}

impl fmt::Debug for HybridCiphertext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HybridCiphertext")
            .field("algorithm", &HYBRID_ALGORITHM)
            .field("len", &HYBRID_CIPHERTEXT_BYTES)
            .finish()
    }
}
