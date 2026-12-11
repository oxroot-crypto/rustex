//! ML-KEM 封装密钥（公钥）与封装操作。

use std::fmt;

use ml_kem::{B32, EncapsulationKey, Key, MlKem512, MlKem768, MlKem1024, kem::KeyExport};
use zeroize::{Zeroize, Zeroizing};

use crate::security::{
    algorithm::KemAlgorithm, error::SecurityError, kem_ciphertext::MlKemCiphertext,
    secret::SharedSecret,
};

use super::ops::shared_from_kem;

/// ML-KEM 封装随机量 `m` 的固定字节数（FIPS 203）。
const ENCAPSULATION_RANDOM_BYTES: usize = 32;

/// 封装密钥内部表示。
#[derive(Clone, PartialEq, Eq)]
pub(super) enum EncapsulationKeyInner {
    MlKem512(EncapsulationKey<MlKem512>),
    MlKem768(EncapsulationKey<MlKem768>),
    MlKem1024(EncapsulationKey<MlKem1024>),
}

/// ML-KEM 封装密钥（公钥）。
///
/// 封装密钥是公开数据，可安全克隆与比较。
///
/// # Examples
///
/// ```
/// use rustex_core::security::{KemAlgorithm, MlKemKeyPair};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let keypair = MlKemKeyPair::generate(KemAlgorithm::MlKem768)?;
/// let bytes = keypair.encapsulation_key().to_bytes();
/// assert_eq!(bytes.len(), KemAlgorithm::MlKem768.encapsulation_key_bytes());
/// # Ok(())
/// # }
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct MlKemEncapsulationKey {
    algorithm: KemAlgorithm,
    inner: EncapsulationKeyInner,
}

impl MlKemEncapsulationKey {
    /// 从内部表示构造封装密钥。
    pub(super) const fn from_inner(algorithm: KemAlgorithm, inner: EncapsulationKeyInner) -> Self {
        Self { algorithm, inner }
    }

    /// 从固定长度字节恢复封装密钥。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    /// * `bytes` - 必须恰好为 `algorithm.encapsulation_key_bytes()` 字节。
    ///
    /// # Returns
    /// 通过 FIPS 203 编码校验的封装密钥。
    ///
    /// # Errors
    /// 长度不符或编码不合法时返回 [`SecurityError::InvalidKey`]。
    pub fn from_bytes(algorithm: KemAlgorithm, bytes: &[u8]) -> Result<Self, SecurityError> {
        if bytes.len() != algorithm.encapsulation_key_bytes() {
            return Err(SecurityError::invalid_key(
                algorithm.as_str(),
                algorithm.encapsulation_key_bytes(),
                bytes.len(),
            ));
        }
        let inner = match algorithm {
            KemAlgorithm::MlKem512 => {
                let key = Key::<EncapsulationKey<MlKem512>>::try_from(bytes).map_err(|_| {
                    SecurityError::invalid_key(
                        algorithm.as_str(),
                        algorithm.encapsulation_key_bytes(),
                        bytes.len(),
                    )
                })?;
                let key = EncapsulationKey::<MlKem512>::new(&key)
                    .map_err(|_| SecurityError::invalid_key_encoding(algorithm.as_str()))?;
                EncapsulationKeyInner::MlKem512(key)
            }
            KemAlgorithm::MlKem768 => {
                let key = Key::<EncapsulationKey<MlKem768>>::try_from(bytes).map_err(|_| {
                    SecurityError::invalid_key(
                        algorithm.as_str(),
                        algorithm.encapsulation_key_bytes(),
                        bytes.len(),
                    )
                })?;
                let key = EncapsulationKey::<MlKem768>::new(&key)
                    .map_err(|_| SecurityError::invalid_key_encoding(algorithm.as_str()))?;
                EncapsulationKeyInner::MlKem768(key)
            }
            KemAlgorithm::MlKem1024 => {
                let key = Key::<EncapsulationKey<MlKem1024>>::try_from(bytes).map_err(|_| {
                    SecurityError::invalid_key(
                        algorithm.as_str(),
                        algorithm.encapsulation_key_bytes(),
                        bytes.len(),
                    )
                })?;
                let key = EncapsulationKey::<MlKem1024>::new(&key)
                    .map_err(|_| SecurityError::invalid_key_encoding(algorithm.as_str()))?;
                EncapsulationKeyInner::MlKem1024(key)
            }
        };
        Ok(Self { algorithm, inner })
    }

    /// 返回参数集。
    ///
    /// # Returns
    /// 构造该封装密钥时使用的 [`KemAlgorithm`]。
    pub const fn algorithm(&self) -> KemAlgorithm {
        self.algorithm
    }

    /// 序列化为固定长度字节。
    ///
    /// # Returns
    /// 长度为 `algorithm.encapsulation_key_bytes()` 的编码。
    pub fn to_bytes(&self) -> Vec<u8> {
        match &self.inner {
            EncapsulationKeyInner::MlKem512(key) => key.to_bytes().as_slice().to_vec(),
            EncapsulationKeyInner::MlKem768(key) => key.to_bytes().as_slice().to_vec(),
            EncapsulationKeyInner::MlKem1024(key) => key.to_bytes().as_slice().to_vec(),
        }
    }

    /// 生成一次性共享秘密并封装为密文。
    ///
    /// # Returns
    /// 密文与 32 字节共享秘密；调用方必须通过安全信道把密文发送给解封装方。
    ///
    /// # Errors
    /// 操作系统 CSPRNG 失败时返回 [`SecurityError::Randomness`]。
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
    pub fn encapsulate(&self) -> Result<(MlKemCiphertext, SharedSecret), SecurityError> {
        // 使用 FIPS 203 的确定性封装接口，并把操作系统 CSPRNG 提供的 32 字节 `m`
        // 作为唯一随机输入；这样随机源失败可以显式返回错误，避免底层 RNG 适配层 panic。
        let mut random = Zeroizing::new([0u8; ENCAPSULATION_RANDOM_BYTES]);
        getrandom::fill(&mut *random).map_err(|source| SecurityError::Randomness { source })?;
        let mut random: B32 = (*random).into();

        let (bytes, shared) = match &self.inner {
            EncapsulationKeyInner::MlKem512(key) => {
                let (ciphertext, shared) = key.encapsulate_deterministic(&random);
                (ciphertext.as_slice().to_vec(), shared)
            }
            EncapsulationKeyInner::MlKem768(key) => {
                let (ciphertext, shared) = key.encapsulate_deterministic(&random);
                (ciphertext.as_slice().to_vec(), shared)
            }
            EncapsulationKeyInner::MlKem1024(key) => {
                let (ciphertext, shared) = key.encapsulate_deterministic(&random);
                (ciphertext.as_slice().to_vec(), shared)
            }
        };
        // 封装随机量 m 只在本次调用内有效，使用后立即清除栈上副本。
        random.as_mut_slice().zeroize();
        Ok((
            MlKemCiphertext::new(self.algorithm, bytes),
            shared_from_kem(shared),
        ))
    }
}

impl fmt::Debug for MlKemEncapsulationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlKemEncapsulationKey")
            .field("algorithm", &self.algorithm)
            .field("len", &self.algorithm.encapsulation_key_bytes())
            .finish()
    }
}
