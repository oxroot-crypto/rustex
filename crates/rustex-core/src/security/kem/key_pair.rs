//! ML-KEM 密钥对。

use std::fmt;

use crate::security::{algorithm::KemAlgorithm, error::SecurityError};

use super::decapsulation_key::MlKemDecapsulationKey;
use super::encapsulation_key::MlKemEncapsulationKey;

/// ML-KEM 密钥对。
///
/// # Examples
///
/// ```
/// use rustex_core::security::{KemAlgorithm, MlKemKeyPair};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let keypair = MlKemKeyPair::generate(KemAlgorithm::MlKem768)?;
/// let (ciphertext, sender_secret) = keypair.encapsulation_key().encapsulate()?;
/// let receiver_secret = keypair.decapsulation_key().decapsulate(&ciphertext)?;
/// assert_eq!(sender_secret.expose_secret(), receiver_secret.expose_secret());
/// # Ok(())
/// # }
/// ```
pub struct MlKemKeyPair {
    decapsulation_key: MlKemDecapsulationKey,
    encapsulation_key: MlKemEncapsulationKey,
}

impl MlKemKeyPair {
    /// 使用操作系统 CSPRNG 生成密钥对。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    ///
    /// # Returns
    /// 与参数集对应的密钥对。
    ///
    /// # Errors
    /// 随机源失败时返回 [`SecurityError::Randomness`]。
    pub fn generate(algorithm: KemAlgorithm) -> Result<Self, SecurityError> {
        let decapsulation_key = MlKemDecapsulationKey::generate(algorithm)?;
        Ok(Self::from_decapsulation_key(decapsulation_key))
    }

    /// 从 64 字节种子确定性地构造密钥对。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    /// * `seed` - 必须恰好 64 字节。
    ///
    /// # Returns
    /// 与种子和参数集对应的密钥对。
    ///
    /// # Errors
    /// 长度不符时返回 [`SecurityError::InvalidKey`]。
    pub fn from_seed(algorithm: KemAlgorithm, seed: &[u8]) -> Result<Self, SecurityError> {
        let decapsulation_key = MlKemDecapsulationKey::from_seed(algorithm, seed)?;
        Ok(Self::from_decapsulation_key(decapsulation_key))
    }

    fn from_decapsulation_key(decapsulation_key: MlKemDecapsulationKey) -> Self {
        let encapsulation_key = decapsulation_key.encapsulation_key();
        Self {
            decapsulation_key,
            encapsulation_key,
        }
    }

    /// 返回参数集。
    ///
    /// # Returns
    /// 密钥对使用的 [`KemAlgorithm`]。
    pub const fn algorithm(&self) -> KemAlgorithm {
        self.decapsulation_key.algorithm()
    }

    /// 返回解封装密钥引用。
    ///
    /// # Returns
    /// 密钥对中的 [`MlKemDecapsulationKey`]。
    pub const fn decapsulation_key(&self) -> &MlKemDecapsulationKey {
        &self.decapsulation_key
    }

    /// 返回封装密钥引用。
    ///
    /// # Returns
    /// 密钥对中的 [`MlKemEncapsulationKey`]。
    pub const fn encapsulation_key(&self) -> &MlKemEncapsulationKey {
        &self.encapsulation_key
    }

    /// 拆分为解封装密钥与封装密钥。
    ///
    /// # Returns
    /// `(解封装密钥, 封装密钥)` 二元组。
    pub fn into_parts(self) -> (MlKemDecapsulationKey, MlKemEncapsulationKey) {
        (self.decapsulation_key, self.encapsulation_key)
    }
}

impl fmt::Debug for MlKemKeyPair {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlKemKeyPair")
            .field("algorithm", &self.algorithm())
            .finish_non_exhaustive()
    }
}
