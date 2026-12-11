//! X25519 + ML-KEM-768 混合封装密钥与封装操作。

use std::fmt;

use x25519_dalek::PublicKey;

use crate::security::{
    algorithm::KemAlgorithm, error::SecurityError, kem::MlKemEncapsulationKey, secret::SharedSecret,
};

use super::ciphertext::HybridCiphertext;
use super::helpers::{
    derive_shared_secret, ml_kem_encapsulation_key_bytes, random_x25519_secret, x25519_public_key,
};
use super::{HYBRID_ALGORITHM, HYBRID_ENCAPSULATION_KEY_BYTES};

/// 混合封装密钥（公钥）。
///
/// 由 ML-KEM-768 封装密钥与 X25519 公钥拼接而成；公开数据，可安全克隆与比较。
#[derive(Clone, PartialEq)]
pub struct HybridEncapsulationKey {
    mlkem: MlKemEncapsulationKey,
    x25519: PublicKey,
}

impl HybridEncapsulationKey {
    /// 从内部组件构造混合封装密钥。
    pub(super) const fn from_parts(mlkem: MlKemEncapsulationKey, x25519: PublicKey) -> Self {
        Self { mlkem, x25519 }
    }

    /// 从 1216 字节恢复混合封装密钥。
    ///
    /// # Arguments
    /// * `bytes` - 必须恰好 1216 字节：ML-KEM-768 封装密钥 ‖ X25519 公钥。
    ///
    /// # Returns
    /// 通过长度与 ML-KEM 编码校验的混合封装密钥。
    ///
    /// # Errors
    /// 长度或 ML-KEM 编码非法时返回 [`SecurityError::InvalidKey`]。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SecurityError> {
        if bytes.len() != HYBRID_ENCAPSULATION_KEY_BYTES {
            return Err(SecurityError::invalid_key(
                HYBRID_ALGORITHM,
                HYBRID_ENCAPSULATION_KEY_BYTES,
                bytes.len(),
            ));
        }
        let mlkem_bytes = ml_kem_encapsulation_key_bytes(bytes)?;
        let mlkem = MlKemEncapsulationKey::from_bytes(KemAlgorithm::MlKem768, mlkem_bytes)?;
        let x25519 = x25519_public_key(&bytes[mlkem_bytes.len()..])?;
        Ok(Self { mlkem, x25519 })
    }

    /// 序列化为 1216 字节。
    ///
    /// # Returns
    /// ML-KEM-768 封装密钥 ‖ X25519 公钥。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HYBRID_ENCAPSULATION_KEY_BYTES);
        bytes.extend_from_slice(&self.mlkem.to_bytes());
        bytes.extend_from_slice(self.x25519.as_bytes());
        bytes
    }

    /// 封装共享秘密。
    ///
    /// # Returns
    /// 1120 字节混合密文与 32 字节共享秘密。
    ///
    /// # Errors
    /// 随机源失败返回 [`SecurityError::Randomness`]；接收方 X25519 公钥
    /// 非贡献性返回 [`SecurityError::InvalidPublicKey`]。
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
    pub fn encapsulate(&self) -> Result<(HybridCiphertext, SharedSecret), SecurityError> {
        let (mlkem_ciphertext, mlkem_secret) = self.mlkem.encapsulate()?;
        let ephemeral = random_x25519_secret()?;
        let ephemeral_public = PublicKey::from(&ephemeral);
        let x25519_secret = ephemeral.diffie_hellman(&self.x25519);
        if !x25519_secret.was_contributory() {
            return Err(SecurityError::InvalidPublicKey {
                component: "hybrid encapsulation key",
            });
        }
        let shared = derive_shared_secret(
            &mlkem_secret,
            &x25519_secret,
            &mlkem_ciphertext,
            &ephemeral_public,
        )?;
        Ok((
            HybridCiphertext::from_parts(mlkem_ciphertext, ephemeral_public),
            shared,
        ))
    }
}

impl fmt::Debug for HybridEncapsulationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HybridEncapsulationKey")
            .field("algorithm", &HYBRID_ALGORITHM)
            .field("len", &HYBRID_ENCAPSULATION_KEY_BYTES)
            .finish()
    }
}
