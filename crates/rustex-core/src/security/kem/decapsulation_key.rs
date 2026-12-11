//! ML-KEM 解封装密钥（私钥）与解封装操作。

use std::fmt;

use ml_kem::{Ciphertext, DecapsulationKey, MlKem512, MlKem768, MlKem1024, Seed, kem::Decapsulate};
use zeroize::Zeroize;

use crate::security::{
    algorithm::KemAlgorithm,
    error::SecurityError,
    kem_ciphertext::MlKemCiphertext,
    secret::{SecretBytes, SharedSecret},
};

use super::encapsulation_key::{EncapsulationKeyInner, MlKemEncapsulationKey};
use super::ops::shared_from_kem;

/// ML-KEM 解封装种子 `d || z` 的固定字节数（FIPS 203）。
const DECAPSULATION_SEED_BYTES: usize = 64;

/// 解封装密钥内部表示。
enum DecapsulationKeyInner {
    MlKem512(DecapsulationKey<MlKem512>),
    MlKem768(DecapsulationKey<MlKem768>),
    MlKem1024(DecapsulationKey<MlKem1024>),
}

/// ML-KEM 解封装密钥（私钥）。
///
/// 内部只保存 FIPS 203 的 64 字节种子与展开后的解封装密钥；`Drop` 时零化种子。
/// 类型不实现 `Clone`，避免隐式复制秘密材料。
///
/// # Examples
///
/// ```
/// use rustex_core::security::{KemAlgorithm, MlKemKeyPair};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let keypair = MlKemKeyPair::generate(KemAlgorithm::MlKem768)?;
/// let seed = keypair.decapsulation_key().to_seed();
/// let restored = rustex_core::security::MlKemDecapsulationKey::from_seed(
///     KemAlgorithm::MlKem768,
///     seed.expose_secret(),
/// )?;
/// assert_eq!(
///     restored.encapsulation_key().to_bytes(),
///     keypair.encapsulation_key().to_bytes()
/// );
/// # Ok(())
/// # }
/// ```
pub struct MlKemDecapsulationKey {
    algorithm: KemAlgorithm,
    seed: [u8; DECAPSULATION_SEED_BYTES],
    inner: DecapsulationKeyInner,
}

impl MlKemDecapsulationKey {
    /// 使用操作系统 CSPRNG 生成解封装密钥。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    ///
    /// # Returns
    /// 与参数集对应的解封装密钥。
    ///
    /// # Errors
    /// 随机源失败时返回 [`SecurityError::Randomness`]。
    pub fn generate(algorithm: KemAlgorithm) -> Result<Self, SecurityError> {
        let mut seed = [0u8; DECAPSULATION_SEED_BYTES];
        getrandom::fill(&mut seed).map_err(|source| SecurityError::Randomness { source })?;
        let key = Self::from_seed_array(algorithm, seed);
        seed.zeroize();
        Ok(key)
    }

    /// 从 64 字节 FIPS 203 种子（`d || z`）恢复解封装密钥。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    /// * `seed` - 必须恰好 64 字节。
    ///
    /// # Returns
    /// 与种子和参数集对应的解封装密钥。
    ///
    /// # Errors
    /// 长度不符时返回 [`SecurityError::InvalidKey`]。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::security::{KemAlgorithm, MlKemDecapsulationKey};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let key = MlKemDecapsulationKey::from_seed(KemAlgorithm::MlKem768, &[0x42; 64])?;
    /// assert_eq!(key.algorithm(), KemAlgorithm::MlKem768);
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_seed(algorithm: KemAlgorithm, seed: &[u8]) -> Result<Self, SecurityError> {
        if seed.len() != algorithm.decapsulation_seed_bytes() {
            return Err(SecurityError::invalid_key(
                algorithm.as_str(),
                algorithm.decapsulation_seed_bytes(),
                seed.len(),
            ));
        }
        let mut fixed = [0u8; DECAPSULATION_SEED_BYTES];
        fixed.copy_from_slice(seed);
        let key = Self::from_seed_array(algorithm, fixed);
        fixed.zeroize();
        Ok(key)
    }

    fn from_seed_array(algorithm: KemAlgorithm, seed: [u8; DECAPSULATION_SEED_BYTES]) -> Self {
        let mlkem_seed: Seed = seed.into();
        let inner = match algorithm {
            KemAlgorithm::MlKem512 => {
                DecapsulationKeyInner::MlKem512(DecapsulationKey::<MlKem512>::from_seed(mlkem_seed))
            }
            KemAlgorithm::MlKem768 => {
                DecapsulationKeyInner::MlKem768(DecapsulationKey::<MlKem768>::from_seed(mlkem_seed))
            }
            KemAlgorithm::MlKem1024 => {
                DecapsulationKeyInner::MlKem1024(DecapsulationKey::<MlKem1024>::from_seed(
                    mlkem_seed,
                ))
            }
        };
        Self {
            algorithm,
            seed,
            inner,
        }
    }

    /// 返回参数集。
    ///
    /// # Returns
    /// 构造该解封装密钥时使用的 [`KemAlgorithm`]。
    pub const fn algorithm(&self) -> KemAlgorithm {
        self.algorithm
    }

    /// 导出 64 字节种子。
    ///
    /// # Returns
    /// 零化包装的秘密字节；调用方必须显式访问并安全存储。
    pub fn to_seed(&self) -> SecretBytes {
        SecretBytes::new(self.seed.to_vec())
    }

    /// 从解封装密钥恢复对应封装密钥。
    ///
    /// # Returns
    /// 与当前解封装密钥匹配的 [`MlKemEncapsulationKey`]。
    pub fn encapsulation_key(&self) -> MlKemEncapsulationKey {
        let inner = match &self.inner {
            DecapsulationKeyInner::MlKem512(key) => {
                EncapsulationKeyInner::MlKem512(key.encapsulation_key().clone())
            }
            DecapsulationKeyInner::MlKem768(key) => {
                EncapsulationKeyInner::MlKem768(key.encapsulation_key().clone())
            }
            DecapsulationKeyInner::MlKem1024(key) => {
                EncapsulationKeyInner::MlKem1024(key.encapsulation_key().clone())
            }
        };
        MlKemEncapsulationKey::from_inner(self.algorithm, inner)
    }

    /// 解封装共享秘密。
    ///
    /// # Arguments
    /// * `ciphertext` - 必须与当前密钥使用同一参数集。
    ///
    /// # Returns
    /// 32 字节共享秘密；ML-KEM 的隐式拒绝语义意味着任意正确长度密文都会得到
    /// 一个伪随机共享秘密，只有对应密文才会得到封装方持有的真实秘密。
    ///
    /// # Errors
    /// 算法不匹配时返回 [`SecurityError::AlgorithmMismatch`]；密文长度或编码
    /// 异常时返回 [`SecurityError::InvalidCiphertext`]。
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
    pub fn decapsulate(&self, ciphertext: &MlKemCiphertext) -> Result<SharedSecret, SecurityError> {
        if ciphertext.algorithm() != self.algorithm {
            return Err(SecurityError::AlgorithmMismatch {
                expected: self.algorithm.as_str(),
                actual: ciphertext.algorithm().as_str(),
            });
        }
        let shared = match &self.inner {
            DecapsulationKeyInner::MlKem512(key) => {
                let ciphertext =
                    Ciphertext::<MlKem512>::try_from(ciphertext.bytes()).map_err(|_| {
                        SecurityError::invalid_ciphertext_encoding(self.algorithm.as_str())
                    })?;
                key.decapsulate(&ciphertext)
            }
            DecapsulationKeyInner::MlKem768(key) => {
                let ciphertext =
                    Ciphertext::<MlKem768>::try_from(ciphertext.bytes()).map_err(|_| {
                        SecurityError::invalid_ciphertext_encoding(self.algorithm.as_str())
                    })?;
                key.decapsulate(&ciphertext)
            }
            DecapsulationKeyInner::MlKem1024(key) => {
                let ciphertext =
                    Ciphertext::<MlKem1024>::try_from(ciphertext.bytes()).map_err(|_| {
                        SecurityError::invalid_ciphertext_encoding(self.algorithm.as_str())
                    })?;
                key.decapsulate(&ciphertext)
            }
        };
        Ok(shared_from_kem(shared))
    }
}

impl fmt::Debug for MlKemDecapsulationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlKemDecapsulationKey")
            .field("algorithm", &self.algorithm)
            .finish_non_exhaustive()
    }
}

impl Drop for MlKemDecapsulationKey {
    fn drop(&mut self) {
        self.seed.zeroize();
    }
}
