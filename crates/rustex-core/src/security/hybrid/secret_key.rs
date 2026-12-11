//! X25519 + ML-KEM-768 混合私钥。

use std::fmt;

use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::{Zeroize, Zeroizing};

use crate::security::{
    algorithm::KemAlgorithm,
    error::SecurityError,
    kem::MlKemDecapsulationKey,
    secret::{SecretBytes, SharedSecret},
};

use super::ciphertext::HybridCiphertext;
use super::encapsulation_key::HybridEncapsulationKey;
use super::helpers::{derive_shared_secret, random_x25519_secret};
use super::{HYBRID_ALGORITHM, HYBRID_SECRET_KEY_BYTES, ML_KEM_768_SEED_BYTES, X25519_KEY_BYTES};

/// 混合私钥。
///
/// 内部保存 ML-KEM-768 解封装密钥与 X25519 静态私钥；类型不实现 `Clone`，
/// 依赖子密钥类型的 `Drop` 完成零化。
pub struct HybridSecretKey {
    mlkem: MlKemDecapsulationKey,
    x25519: StaticSecret,
}

impl HybridSecretKey {
    /// 使用操作系统 CSPRNG 生成混合私钥。
    ///
    /// # Returns
    /// 新生成的 [`HybridSecretKey`]。
    ///
    /// # Errors
    /// 随机源失败时返回 [`SecurityError::Randomness`]。
    pub fn generate() -> Result<Self, SecurityError> {
        let mlkem = MlKemDecapsulationKey::generate(KemAlgorithm::MlKem768)?;
        let x25519 = random_x25519_secret()?;
        Ok(Self { mlkem, x25519 })
    }

    /// 从 96 字节种子恢复混合私钥。
    ///
    /// # Arguments
    /// * `seed` - ML-KEM-768 种子（64）‖ X25519 私钥（32）。
    ///
    /// # Returns
    /// 与种子对应的 [`HybridSecretKey`]。
    ///
    /// # Errors
    /// 长度或 ML-KEM 种子非法时返回 [`SecurityError::InvalidKey`]。
    ///
    /// # Examples
    ///
    /// ```
    /// use rustex_core::security::{HybridSecretKey, HYBRID_SECRET_KEY_BYTES};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let seed = vec![0x42; HYBRID_SECRET_KEY_BYTES];
    /// let key = HybridSecretKey::from_seed(&seed)?;
    /// assert!(!key.to_seed().expose_secret().is_empty());
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_seed(seed: &[u8]) -> Result<Self, SecurityError> {
        if seed.len() != HYBRID_SECRET_KEY_BYTES {
            return Err(SecurityError::invalid_key(
                HYBRID_ALGORITHM,
                HYBRID_SECRET_KEY_BYTES,
                seed.len(),
            ));
        }
        let mut fixed = Zeroizing::new([0u8; HYBRID_SECRET_KEY_BYTES]);
        fixed.copy_from_slice(seed);
        let mlkem = MlKemDecapsulationKey::from_seed(
            KemAlgorithm::MlKem768,
            &fixed[..ML_KEM_768_SEED_BYTES],
        )?;
        let mut x25519_bytes = [0u8; X25519_KEY_BYTES];
        x25519_bytes.copy_from_slice(&fixed[ML_KEM_768_SEED_BYTES..]);
        let x25519 = StaticSecret::from(x25519_bytes);
        x25519_bytes.zeroize();
        Ok(Self { mlkem, x25519 })
    }

    /// 导出 96 字节种子。
    ///
    /// # Returns
    /// 零化包装的秘密字节；顺序与 [`HybridSecretKey::from_seed`] 一致。
    pub fn to_seed(&self) -> SecretBytes {
        let mlkem_seed = self.mlkem.to_seed();
        let mut bytes = Vec::with_capacity(HYBRID_SECRET_KEY_BYTES);
        bytes.extend_from_slice(mlkem_seed.expose_secret());
        bytes.extend_from_slice(self.x25519.as_bytes());
        SecretBytes::new(bytes)
    }

    /// 返回对应混合封装密钥。
    ///
    /// # Returns
    /// 与当前私钥匹配的 [`HybridEncapsulationKey`]。
    pub fn encapsulation_key(&self) -> HybridEncapsulationKey {
        HybridEncapsulationKey::from_parts(
            self.mlkem.encapsulation_key(),
            PublicKey::from(&self.x25519),
        )
    }

    /// 解封装混合共享秘密。
    ///
    /// # Arguments
    /// * `ciphertext` - 1120 字节混合密文。
    ///
    /// # Returns
    /// 32 字节共享秘密。
    ///
    /// # Errors
    /// 密文长度或编码非法时返回 [`SecurityError::InvalidCiphertext`]；X25519
    /// 临时公钥非贡献性时返回 [`SecurityError::InvalidPublicKey`]。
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
    pub fn decapsulate(
        &self,
        ciphertext: &HybridCiphertext,
    ) -> Result<SharedSecret, SecurityError> {
        let mlkem_secret = self.mlkem.decapsulate(&ciphertext.mlkem)?;
        let x25519_secret = self.x25519.diffie_hellman(&ciphertext.x25519);
        if !x25519_secret.was_contributory() {
            return Err(SecurityError::InvalidPublicKey {
                component: "hybrid ciphertext",
            });
        }
        derive_shared_secret(
            &mlkem_secret,
            &x25519_secret,
            &ciphertext.mlkem,
            &ciphertext.x25519,
        )
    }
}

impl fmt::Debug for HybridSecretKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HybridSecretKey")
            .field("algorithm", &HYBRID_ALGORITHM)
            .finish_non_exhaustive()
    }
}
