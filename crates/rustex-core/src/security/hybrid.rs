//! X25519 + ML-KEM-768 混合密钥封装。
//!
//! 混合构造同时组合经典 X25519 ECDH 与 FIPS 203 ML-KEM-768 的共享秘密，使用
//! HKDF-SHA256 派生 32 字节会话密钥。即使其中一种算法在未来被攻破，另一种仍
//! 提供保密性，适合后量子迁移期的纵深防御。
//!
//! 线格式与 KDF 参数见 `docs/spec/rustex-core/security.md` 1.1 节；这些字节
//! 序列是稳定协议资产，变更需要显式版本化。

use crate::security::algorithm::KemAlgorithm;

mod ciphertext;
mod encapsulation_key;
mod helpers;
mod key_pair;
mod secret_key;

pub use ciphertext::HybridCiphertext;
pub use encapsulation_key::HybridEncapsulationKey;
pub use key_pair::HybridKeyPair;
pub use secret_key::HybridSecretKey;

/// 混合算法稳定标识。
pub const HYBRID_ALGORITHM: &str = "x25519-ml-kem-768";

/// ML-KEM-768 解封装种子的字节数（FIPS 203）。
pub(super) const ML_KEM_768_SEED_BYTES: usize = 64;
/// X25519 公钥/私钥/共享秘密的字节数（RFC 7748）。
pub(super) const X25519_KEY_BYTES: usize = 32;

/// 混合密钥种子字节长度：ML-KEM-768 种子（64）+ X25519 私钥（32）。
pub const HYBRID_SECRET_KEY_BYTES: usize = ML_KEM_768_SEED_BYTES + X25519_KEY_BYTES;

/// 混合封装密钥字节长度：ML-KEM-768 封装密钥（1184）+ X25519 公钥（32）。
pub const HYBRID_ENCAPSULATION_KEY_BYTES: usize =
    KemAlgorithm::MlKem768.encapsulation_key_bytes() + X25519_KEY_BYTES;

/// 混合密文字节长度：ML-KEM-768 密文（1088）+ X25519 临时公钥（32）。
pub const HYBRID_CIPHERTEXT_BYTES: usize =
    KemAlgorithm::MlKem768.ciphertext_bytes() + X25519_KEY_BYTES;

/// HKDF-SHA256 salt 与 info 域分隔标签。
pub(super) const KDF_LABEL: &[u8] = b"rustex-core/security/hybrid-x25519-ml-kem-768/v1";
