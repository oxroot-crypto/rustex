//! ML-DSA 签名值类型。
//!
//! 签名对象只携带算法标识与固定长度签名字节；密码学有效性由
//! [`MlDsaVerifyingKey`](super::MlDsaVerifyingKey) 的验签方法判定。

use std::fmt;

use super::{algorithm::SignatureAlgorithm, error::SecurityError};

/// ML-DSA 签名。
///
/// 签名对象只携带算法标识与固定长度签名字节；密码学有效性由
/// [`MlDsaVerifyingKey`](super::MlDsaVerifyingKey) 的验签方法判定。
#[derive(Clone, PartialEq, Eq)]
pub struct MlDsaSignature {
    algorithm: SignatureAlgorithm,
    bytes: Vec<u8>,
}

impl MlDsaSignature {
    /// 从固定长度字节恢复签名对象。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    /// * `bytes` - 必须恰好为 `algorithm.signature_bytes()` 字节。
    ///
    /// # Returns
    /// 签名对象；内容是否为有效签名需由验签方法判定。
    ///
    /// # Errors
    /// 长度不符时返回 [`SecurityError::InvalidSignature`]。
    pub fn from_bytes(algorithm: SignatureAlgorithm, bytes: &[u8]) -> Result<Self, SecurityError> {
        if bytes.len() != algorithm.signature_bytes() {
            return Err(SecurityError::invalid_signature(
                algorithm.as_str(),
                algorithm.signature_bytes(),
                bytes.len(),
            ));
        }
        Ok(Self::new(algorithm, bytes.to_vec()))
    }

    pub(crate) fn new(algorithm: SignatureAlgorithm, bytes: Vec<u8>) -> Self {
        Self { algorithm, bytes }
    }

    /// 返回参数集。
    ///
    /// # Returns
    /// 创建该签名时使用的算法。
    pub const fn algorithm(&self) -> SignatureAlgorithm {
        self.algorithm
    }

    /// 以字节切片访问签名。
    ///
    /// # Returns
    /// 固定长度签名字节。
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// 序列化为固定长度字节。
    ///
    /// # Returns
    /// 与 [`MlDsaSignature::as_bytes`] 内容相同的新分配字节串。
    pub fn to_bytes(&self) -> Vec<u8> {
        self.bytes.clone()
    }
}

impl fmt::Debug for MlDsaSignature {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlDsaSignature")
            .field("algorithm", &self.algorithm)
            .field("len", &self.bytes.len())
            .finish()
    }
}
