//! ML-DSA 签名密钥（私钥）。

use std::fmt;

use ml_dsa::{MlDsa44, MlDsa65, MlDsa87, SigningKey};
use zeroize::Zeroize;

use crate::security::{
    algorithm::SignatureAlgorithm, dsa_signature::MlDsaSignature, error::SecurityError,
    secret::SecretBytes,
};

use super::ops::sign_with;
use super::verifying_key::{MlDsaVerifyingKey, VerifyingKeyInner};
use super::{MAX_CONTEXT_BYTES, SIGNING_SEED_BYTES};

/// 签名密钥内部表示。
enum SigningKeyInner {
    MlDsa44(SigningKey<MlDsa44>),
    MlDsa65(SigningKey<MlDsa65>),
    MlDsa87(SigningKey<MlDsa87>),
}

/// ML-DSA 签名密钥（私钥）。
///
/// 内部只保存 FIPS 204 的 32 字节种子与展开后的签名密钥；`Drop` 时零化种子。
/// 类型不实现 `Clone`，避免隐式复制秘密材料。
///
/// # Examples
///
/// ```
/// use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let key = MlDsaSigningKey::generate(SignatureAlgorithm::MlDsa65)?;
/// assert_eq!(key.algorithm(), SignatureAlgorithm::MlDsa65);
/// # Ok(())
/// # }
/// ```
pub struct MlDsaSigningKey {
    algorithm: SignatureAlgorithm,
    seed: [u8; SIGNING_SEED_BYTES],
    inner: SigningKeyInner,
}

impl MlDsaSigningKey {
    /// 使用操作系统 CSPRNG 生成签名密钥。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    ///
    /// # Returns
    /// 与参数集对应的签名密钥。
    ///
    /// # Errors
    /// 随机源失败时返回 [`SecurityError::Randomness`]。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let key = MlDsaSigningKey::generate(SignatureAlgorithm::MlDsa44)?;
    /// assert_eq!(key.algorithm(), SignatureAlgorithm::MlDsa44);
    /// # Ok(())
    /// # }
    /// ```
    pub fn generate(algorithm: SignatureAlgorithm) -> Result<Self, SecurityError> {
        let mut seed = [0u8; SIGNING_SEED_BYTES];
        getrandom::fill(&mut seed).map_err(|source| SecurityError::Randomness { source })?;
        let key = Self::from_seed_array(algorithm, seed);
        seed.zeroize();
        Ok(key)
    }

    /// 从 32 字节 FIPS 204 种子 `xi` 恢复签名密钥。
    ///
    /// # Arguments
    /// * `algorithm` - 参数集。
    /// * `seed` - 必须恰好 32 字节。
    ///
    /// # Returns
    /// 与种子和参数集对应的签名密钥。
    ///
    /// # Errors
    /// 长度不符时返回 [`SecurityError::InvalidKey`]。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &[0x42; 32])?;
    /// assert_eq!(key.algorithm(), SignatureAlgorithm::MlDsa65);
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_seed(algorithm: SignatureAlgorithm, seed: &[u8]) -> Result<Self, SecurityError> {
        if seed.len() != algorithm.signing_seed_bytes() {
            return Err(SecurityError::invalid_key(
                algorithm.as_str(),
                algorithm.signing_seed_bytes(),
                seed.len(),
            ));
        }
        let mut fixed = [0u8; SIGNING_SEED_BYTES];
        fixed.copy_from_slice(seed);
        let key = Self::from_seed_array(algorithm, fixed);
        fixed.zeroize();
        Ok(key)
    }

    fn from_seed_array(algorithm: SignatureAlgorithm, seed: [u8; SIGNING_SEED_BYTES]) -> Self {
        let inner = match algorithm {
            SignatureAlgorithm::MlDsa44 => {
                SigningKeyInner::MlDsa44(SigningKey::<MlDsa44>::from_seed(&seed.into()))
            }
            SignatureAlgorithm::MlDsa65 => {
                SigningKeyInner::MlDsa65(SigningKey::<MlDsa65>::from_seed(&seed.into()))
            }
            SignatureAlgorithm::MlDsa87 => {
                SigningKeyInner::MlDsa87(SigningKey::<MlDsa87>::from_seed(&seed.into()))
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
    /// 构造该密钥时使用的 [`SignatureAlgorithm`]。
    pub const fn algorithm(&self) -> SignatureAlgorithm {
        self.algorithm
    }

    /// 导出 32 字节签名种子。
    ///
    /// # Returns
    /// 零化包装的秘密字节；调用方必须显式访问并安全存储。
    pub fn to_seed(&self) -> SecretBytes {
        SecretBytes::new(self.seed.to_vec())
    }

    /// 返回对应验证密钥。
    ///
    /// # Returns
    /// 与当前签名密钥匹配的 [`MlDsaVerifyingKey`]。
    pub fn verifying_key(&self) -> MlDsaVerifyingKey {
        let inner = match &self.inner {
            SigningKeyInner::MlDsa44(key) => {
                let verifying: &ml_dsa::VerifyingKey<MlDsa44> = key.as_ref();
                VerifyingKeyInner::MlDsa44(verifying.clone())
            }
            SigningKeyInner::MlDsa65(key) => {
                let verifying: &ml_dsa::VerifyingKey<MlDsa65> = key.as_ref();
                VerifyingKeyInner::MlDsa65(verifying.clone())
            }
            SigningKeyInner::MlDsa87(key) => {
                let verifying: &ml_dsa::VerifyingKey<MlDsa87> = key.as_ref();
                VerifyingKeyInner::MlDsa87(verifying.clone())
            }
        };
        MlDsaVerifyingKey::from_inner(self.algorithm, inner)
    }

    /// 使用空上下文串对消息签名。
    ///
    /// # Arguments
    /// * `message` - 任意字节串。
    ///
    /// # Returns
    /// 长度等于 `algorithm.signature_bytes()` 的签名对象。
    ///
    /// # Errors
    /// 底层拒绝采样或内部签名流程失败时返回 [`SecurityError::Signing`]。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let key = MlDsaSigningKey::generate(SignatureAlgorithm::MlDsa65)?;
    /// let verifying_key = key.verifying_key();
    /// let signature = key.sign(b"hello")?;
    /// assert!(verifying_key.verify(b"hello", &signature));
    /// # Ok(())
    /// # }
    /// ```
    pub fn sign(&self, message: &[u8]) -> Result<MlDsaSignature, SecurityError> {
        self.sign_with_context(message, &[])
    }

    /// 使用指定上下文串对消息签名。
    ///
    /// # Arguments
    /// * `message` - 任意字节串。
    /// * `context` - FIPS 204 上下文串，长度必须 `<= 255`。
    ///
    /// # Returns
    /// 长度等于 `algorithm.signature_bytes()` 的签名对象。
    ///
    /// # Errors
    /// 上下文超过 255 字节时返回 [`SecurityError::InvalidContextLength`]；
    /// 底层签名失败时返回 [`SecurityError::Signing`]。
    pub fn sign_with_context(
        &self,
        message: &[u8],
        context: &[u8],
    ) -> Result<MlDsaSignature, SecurityError> {
        if context.len() > MAX_CONTEXT_BYTES {
            return Err(SecurityError::InvalidContextLength {
                actual_bytes: context.len(),
            });
        }
        let signature = match &self.inner {
            SigningKeyInner::MlDsa44(key) => {
                sign_with::<MlDsa44>(key, message, context, self.algorithm)?
            }
            SigningKeyInner::MlDsa65(key) => {
                sign_with::<MlDsa65>(key, message, context, self.algorithm)?
            }
            SigningKeyInner::MlDsa87(key) => {
                sign_with::<MlDsa87>(key, message, context, self.algorithm)?
            }
        };
        Ok(signature)
    }
}

impl fmt::Debug for MlDsaSigningKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MlDsaSigningKey")
            .field("algorithm", &self.algorithm)
            .finish_non_exhaustive()
    }
}

impl Drop for MlDsaSigningKey {
    fn drop(&mut self) {
        self.seed.zeroize();
    }
}
