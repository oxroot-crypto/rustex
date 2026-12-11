//! ML-KEM 密文值类型。
//!
//! 密文是公开数据；解封装算法匹配与隐式拒绝语义由
//! [`MlKemDecapsulationKey`](super::MlKemDecapsulationKey) 负责。

use std::fmt;

use super::{algorithm::KemAlgorithm, error::SecurityError};

/// ML-KEM 密文。
///
/// 密文是公开数据，可安全克隆与比较；有效性由解封装密钥在解密时校验。
#[derive(Clone, PartialEq, Eq)]
pub struct MlKemCiphertext {
    algorithm: KemAlgorithm,
    bytes: Vec<u8>,
}

impl MlKemCiphertext {
    /// 从固定长度字节恢复密文。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    /// * `bytes` - 必须恰好为 `algorithm.ciphertext_bytes()` 字节。
    ///
    /// # Returns
    /// 与参数集对应的密文对象。
    ///
    /// # Errors
    /// 长度不符时返回 [`SecurityError::InvalidCiphertext`]。
    pub fn from_bytes(algorithm: KemAlgorithm, bytes: &[u8]) -> Result<Self, SecurityError> {
        if bytes.len() != algorithm.ciphertext_bytes() {
            return Err(SecurityError::invalid_ciphertext(
                algorithm.as_str(),
                algorithm.ciphertext_bytes(),
                bytes.len(),
            ));
        }
        Ok(Self::new(algorithm, bytes.to_vec()))
    }

    pub(crate) fn new(algorithm: KemAlgorithm, bytes: Vec<u8>) -> Self {
        Self { algorithm, bytes }
    }

    /// 返回参数集。
    ///
    /// # Returns
    /// 创建该密文时使用的算法。
    pub const fn algorithm(&self) -> KemAlgorithm {
        self.algorithm
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// 序列化为固定长度字节。
    ///
    /// # Returns
    /// 长度为 `algorithm.ciphertext_bytes()` 的新分配字节串。
    pub fn to_bytes(&self) -> Vec<u8> {
        self.bytes.clone()
    }
}

impl fmt::Debug for MlKemCiphertext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlKemCiphertext")
            .field("algorithm", &self.algorithm)
            .field("len", &self.bytes.len())
            .finish()
    }
}
