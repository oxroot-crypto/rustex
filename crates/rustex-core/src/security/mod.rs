//! 后量子密码学安全模块。
//!
//! 基于 RustCrypto 的 FIPS 203 / FIPS 204 实现，提供：
//!
//! - **ML-KEM**：ML-KEM-512 / 768 / 1024 密钥封装与固定长度编解码；
//! - **ML-DSA**：ML-DSA-44 / 65 / 87 确定性签名、验签与上下文串；
//! - **混合 KEM**：X25519 + ML-KEM-768 的 HKDF-SHA256 组合，用于后量子迁移期
//!   的纵深防御；
//! - **密钥保护**：私钥/共享秘密零化、脱敏 `Debug`、显式 `expose_secret()`；
//! - **稳定错误码**：所有可预期失败均映射到 [`SecurityErrorCode`]。
//!
//! # 安全声明
//!
//! 底层 `ml-kem` / `ml-dsa` crate 尚未经过独立安全审计。本模块只是对标准实现的
//! 安全封装，不自行实现密码学算法；生产使用前必须完成组织内的密码学评审、
//! 供应链审计与侧信道评估。
//!
//! # 示例：ML-KEM 封装/解封装
//!
//! ```
//! use rustex_core::security::{KemAlgorithm, MlKemKeyPair};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let keypair = MlKemKeyPair::generate(KemAlgorithm::MlKem768)?;
//! let (ciphertext, sender_secret) = keypair.encapsulation_key().encapsulate()?;
//! let receiver_secret = keypair.decapsulation_key().decapsulate(&ciphertext)?;
//!
//! assert_eq!(
//!     sender_secret.expose_secret(),
//!     receiver_secret.expose_secret()
//! );
//! # Ok(())
//! # }
//! ```
//!
//! # 示例：ML-DSA 签名/验签
//!
//! ```
//! use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let signing_key = MlDsaSigningKey::generate(SignatureAlgorithm::MlDsa65)?;
//! let verifying_key = signing_key.verifying_key();
//! let signature = signing_key.sign(b"hello")?;
//!
//! assert!(verifying_key.verify(b"hello", &signature));
//! assert!(!verifying_key.verify(b"tampered", &signature));
//! # Ok(())
//! # }
//! ```
//!
//! # 不负责
//!
//! 对称加密/AEAD、证书与 PKI、密钥托管与轮换、持久化存储、HSM/KMS 集成，以及
//! 对底层实现的独立安全审计均不在本模块范围内。

mod algorithm;
mod dsa;
mod dsa_signature;
mod error;
mod hybrid;
mod kem;
mod kem_ciphertext;
mod secret;

#[cfg(test)]
mod tests;

pub use algorithm::{KemAlgorithm, SignatureAlgorithm};
pub use dsa::{MlDsaSigningKey, MlDsaVerifyingKey};
pub use dsa_signature::MlDsaSignature;
pub use error::{ParseAlgorithmError, SecurityError, SecurityErrorCode};
pub use hybrid::{
    HYBRID_ALGORITHM, HYBRID_CIPHERTEXT_BYTES, HYBRID_ENCAPSULATION_KEY_BYTES,
    HYBRID_SECRET_KEY_BYTES, HybridCiphertext, HybridEncapsulationKey, HybridKeyPair,
    HybridSecretKey,
};
pub use kem::{MlKemDecapsulationKey, MlKemEncapsulationKey, MlKemKeyPair};
pub use kem_ciphertext::MlKemCiphertext;
pub use secret::{SecretBytes, SharedSecret};
