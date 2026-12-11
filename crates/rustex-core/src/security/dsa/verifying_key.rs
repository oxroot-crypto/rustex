//! ML-DSA 验证密钥（公钥）与验签。

use std::fmt;

use ml_dsa::{EncodedVerifyingKey, MlDsa44, MlDsa65, MlDsa87, VerifyingKey};

use crate::security::{
    algorithm::SignatureAlgorithm, dsa_signature::MlDsaSignature, error::SecurityError,
};

use super::MAX_CONTEXT_BYTES;
use super::ops::verify_with;

/// 验证密钥内部表示。
#[derive(Clone, PartialEq)]
pub(super) enum VerifyingKeyInner {
    MlDsa44(VerifyingKey<MlDsa44>),
    MlDsa65(VerifyingKey<MlDsa65>),
    MlDsa87(VerifyingKey<MlDsa87>),
}

/// ML-DSA 验证密钥（公钥）。
///
/// 验证密钥是公开数据，可安全克隆与比较。
///
/// # Examples
///
/// ```
/// use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let signing_key = MlDsaSigningKey::generate(SignatureAlgorithm::MlDsa65)?;
/// let verifying_key = signing_key.verifying_key();
/// let signature = signing_key.sign(b"hello")?;
/// assert!(verifying_key.verify(b"hello", &signature));
/// # Ok(())
/// # }
/// ```
#[derive(Clone, PartialEq)]
pub struct MlDsaVerifyingKey {
    algorithm: SignatureAlgorithm,
    inner: VerifyingKeyInner,
}

impl MlDsaVerifyingKey {
    /// 从内部表示构造验证密钥。
    pub(super) const fn from_inner(
        algorithm: SignatureAlgorithm,
        inner: VerifyingKeyInner,
    ) -> Self {
        Self { algorithm, inner }
    }

    /// 从固定长度字节恢复验证密钥。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    /// * `bytes` - 必须恰好为 `algorithm.verifying_key_bytes()` 字节。
    ///
    /// # Returns
    /// 通过 FIPS 204 编码校验的验证密钥。
    ///
    /// # Errors
    /// 长度不符或编码非法时返回 [`SecurityError::InvalidKey`]。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::security::{MlDsaSigningKey, MlDsaVerifyingKey, SignatureAlgorithm};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let key = MlDsaSigningKey::generate(SignatureAlgorithm::MlDsa65)?;
    /// let bytes = key.verifying_key().to_bytes();
    /// let restored = MlDsaVerifyingKey::from_bytes(SignatureAlgorithm::MlDsa65, &bytes)?;
    /// assert_eq!(restored, key.verifying_key());
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_bytes(algorithm: SignatureAlgorithm, bytes: &[u8]) -> Result<Self, SecurityError> {
        if bytes.len() != algorithm.verifying_key_bytes() {
            return Err(SecurityError::invalid_key(
                algorithm.as_str(),
                algorithm.verifying_key_bytes(),
                bytes.len(),
            ));
        }
        let inner = match algorithm {
            SignatureAlgorithm::MlDsa44 => {
                let encoded = EncodedVerifyingKey::<MlDsa44>::try_from(bytes).map_err(|_| {
                    SecurityError::invalid_key(
                        algorithm.as_str(),
                        algorithm.verifying_key_bytes(),
                        bytes.len(),
                    )
                })?;
                VerifyingKeyInner::MlDsa44(VerifyingKey::<MlDsa44>::decode(&encoded))
            }
            SignatureAlgorithm::MlDsa65 => {
                let encoded = EncodedVerifyingKey::<MlDsa65>::try_from(bytes).map_err(|_| {
                    SecurityError::invalid_key(
                        algorithm.as_str(),
                        algorithm.verifying_key_bytes(),
                        bytes.len(),
                    )
                })?;
                VerifyingKeyInner::MlDsa65(VerifyingKey::<MlDsa65>::decode(&encoded))
            }
            SignatureAlgorithm::MlDsa87 => {
                let encoded = EncodedVerifyingKey::<MlDsa87>::try_from(bytes).map_err(|_| {
                    SecurityError::invalid_key(
                        algorithm.as_str(),
                        algorithm.verifying_key_bytes(),
                        bytes.len(),
                    )
                })?;
                VerifyingKeyInner::MlDsa87(VerifyingKey::<MlDsa87>::decode(&encoded))
            }
        };
        Ok(Self { algorithm, inner })
    }

    /// 返回参数集。
    ///
    /// # Returns
    /// 创建该验证密钥时使用的 [`SignatureAlgorithm`]。
    pub const fn algorithm(&self) -> SignatureAlgorithm {
        self.algorithm
    }

    /// 序列化为固定长度字节。
    ///
    /// # Returns
    /// 长度为 `algorithm.verifying_key_bytes()` 的新分配字节串。
    pub fn to_bytes(&self) -> Vec<u8> {
        match &self.inner {
            VerifyingKeyInner::MlDsa44(key) => key.encode().as_slice().to_vec(),
            VerifyingKeyInner::MlDsa65(key) => key.encode().as_slice().to_vec(),
            VerifyingKeyInner::MlDsa87(key) => key.encode().as_slice().to_vec(),
        }
    }

    /// 使用空上下文串验签。
    ///
    /// # Arguments
    /// * `message` - 被验证的消息。
    /// * `signature` - 签名对象；算法不匹配时视为验证失败。
    ///
    /// # Returns
    /// 签名有效返回 `true`，否则返回 `false`。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let key = MlDsaSigningKey::generate(SignatureAlgorithm::MlDsa65)?;
    /// let signature = key.sign(b"hello")?;
    /// assert!(key.verifying_key().verify(b"hello", &signature));
    /// # Ok(())
    /// # }
    /// ```
    pub fn verify(&self, message: &[u8], signature: &MlDsaSignature) -> bool {
        self.verify_typed_unchecked(message, &[], signature)
    }

    /// 使用空上下文串和原始签名字节验签。
    ///
    /// # Arguments
    /// * `message` - 被验证的消息。
    /// * `signature` - 签名字节；长度或编码非法时视为验证失败。
    ///
    /// # Returns
    /// 签名有效返回 `true`，否则返回 `false`。
    pub fn verify_bytes(&self, message: &[u8], signature: &[u8]) -> bool {
        self.verify_unchecked(message, &[], signature)
    }

    /// 使用指定上下文串验签。
    ///
    /// # Arguments
    /// * `message` - 被验证的消息。
    /// * `context` - 必须与签名时使用的上下文完全一致。
    /// * `signature` - 签名对象；算法不匹配时视为验证失败。
    ///
    /// # Returns
    /// 签名有效返回 `Ok(true)`，否则返回 `Ok(false)`。
    ///
    /// # Errors
    /// 上下文超过 255 字节时返回 [`SecurityError::InvalidContextLength`]。
    pub fn verify_with_context(
        &self,
        message: &[u8],
        context: &[u8],
        signature: &MlDsaSignature,
    ) -> Result<bool, SecurityError> {
        if context.len() > MAX_CONTEXT_BYTES {
            return Err(SecurityError::InvalidContextLength {
                actual_bytes: context.len(),
            });
        }
        Ok(self.verify_typed_unchecked(message, context, signature))
    }

    /// 使用指定上下文串和原始签名字节验签。
    ///
    /// # Arguments
    /// * `message` - 被验证的消息。
    /// * `context` - 必须与签名时使用的上下文完全一致。
    /// * `signature` - 签名字节；长度或编码非法时视为验证失败。
    ///
    /// # Returns
    /// 签名有效返回 `Ok(true)`，否则返回 `Ok(false)`。
    ///
    /// # Errors
    /// 上下文超过 255 字节时返回 [`SecurityError::InvalidContextLength`]。
    pub fn verify_bytes_with_context(
        &self,
        message: &[u8],
        context: &[u8],
        signature: &[u8],
    ) -> Result<bool, SecurityError> {
        if context.len() > MAX_CONTEXT_BYTES {
            return Err(SecurityError::InvalidContextLength {
                actual_bytes: context.len(),
            });
        }
        Ok(self.verify_unchecked(message, context, signature))
    }

    fn verify_typed_unchecked(
        &self,
        message: &[u8],
        context: &[u8],
        signature: &MlDsaSignature,
    ) -> bool {
        if signature.algorithm() != self.algorithm {
            return false;
        }
        self.verify_unchecked(message, context, signature.as_bytes())
    }

    fn verify_unchecked(&self, message: &[u8], context: &[u8], signature: &[u8]) -> bool {
        match &self.inner {
            VerifyingKeyInner::MlDsa44(key) => {
                verify_with::<MlDsa44>(key, message, context, signature)
            }
            VerifyingKeyInner::MlDsa65(key) => {
                verify_with::<MlDsa65>(key, message, context, signature)
            }
            VerifyingKeyInner::MlDsa87(key) => {
                verify_with::<MlDsa87>(key, message, context, signature)
            }
        }
    }
}

impl fmt::Debug for MlDsaVerifyingKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlDsaVerifyingKey")
            .field("algorithm", &self.algorithm)
            .field("len", &self.algorithm.verifying_key_bytes())
            .finish()
    }
}
