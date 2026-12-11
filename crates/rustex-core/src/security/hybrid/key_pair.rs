//! X25519 + ML-KEM-768 混合密钥对。

use std::fmt;

use crate::security::error::SecurityError;

use super::HYBRID_ALGORITHM;
use super::encapsulation_key::HybridEncapsulationKey;
use super::secret_key::HybridSecretKey;

/// 混合密钥对。
///
/// # Examples
///
/// ```
/// use rustex_core::security::HybridKeyPair;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let keypair = HybridKeyPair::generate()?;
/// let (ciphertext, sender_secret) = keypair.encapsulation_key().encapsulate()?;
/// let receiver_secret = keypair.secret_key().decapsulate(&ciphertext)?;
/// assert_eq!(sender_secret.expose_secret(), receiver_secret.expose_secret());
/// # Ok(())
/// # }
/// ```
pub struct HybridKeyPair {
    secret_key: HybridSecretKey,
    encapsulation_key: HybridEncapsulationKey,
}

impl HybridKeyPair {
    /// 使用操作系统 CSPRNG 生成混合密钥对。
    ///
    /// # Returns
    /// 新生成的 [`HybridKeyPair`]。
    ///
    /// # Errors
    /// 随机源失败时返回 [`SecurityError::Randomness`]。
    pub fn generate() -> Result<Self, SecurityError> {
        let secret_key = HybridSecretKey::generate()?;
        Ok(Self::from_secret_key(secret_key))
    }

    /// 从 96 字节种子确定性地构造混合密钥对。
    ///
    /// # Arguments
    /// * `seed` - ML-KEM-768 种子（64）‖ X25519 私钥（32）。
    ///
    /// # Returns
    /// 与种子对应的 [`HybridKeyPair`]。
    ///
    /// # Errors
    /// 长度或 ML-KEM 种子非法时返回 [`SecurityError::InvalidKey`]。
    pub fn from_seed(seed: &[u8]) -> Result<Self, SecurityError> {
        let secret_key = HybridSecretKey::from_seed(seed)?;
        Ok(Self::from_secret_key(secret_key))
    }

    fn from_secret_key(secret_key: HybridSecretKey) -> Self {
        let encapsulation_key = secret_key.encapsulation_key();
        Self {
            secret_key,
            encapsulation_key,
        }
    }

    /// 返回私钥引用。
    ///
    /// # Returns
    /// 密钥对中的 [`HybridSecretKey`]。
    pub const fn secret_key(&self) -> &HybridSecretKey {
        &self.secret_key
    }

    /// 返回封装密钥引用。
    ///
    /// # Returns
    /// 密钥对中的 [`HybridEncapsulationKey`]。
    pub const fn encapsulation_key(&self) -> &HybridEncapsulationKey {
        &self.encapsulation_key
    }

    /// 拆分为私钥与封装密钥。
    ///
    /// # Returns
    /// `(私钥, 封装密钥)` 二元组。
    pub fn into_parts(self) -> (HybridSecretKey, HybridEncapsulationKey) {
        (self.secret_key, self.encapsulation_key)
    }
}

impl fmt::Debug for HybridKeyPair {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HybridKeyPair")
            .field("algorithm", &HYBRID_ALGORITHM)
            .finish_non_exhaustive()
    }
}
