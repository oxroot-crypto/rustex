//! 混合 KEM 的编解码、随机源与 HKDF 辅助函数。

use hkdf::Hkdf;
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use crate::security::{
    algorithm::KemAlgorithm, error::SecurityError, kem_ciphertext::MlKemCiphertext,
    secret::SharedSecret,
};

use super::{
    HYBRID_ALGORITHM, HYBRID_CIPHERTEXT_BYTES, HYBRID_ENCAPSULATION_KEY_BYTES, KDF_LABEL,
    X25519_KEY_BYTES,
};

/// 从混合封装密钥中截取 ML-KEM-768 组件。
pub(super) fn ml_kem_encapsulation_key_bytes(bytes: &[u8]) -> Result<&[u8], SecurityError> {
    bytes
        .get(..KemAlgorithm::MlKem768.encapsulation_key_bytes())
        .ok_or(SecurityError::invalid_key(
            HYBRID_ALGORITHM,
            HYBRID_ENCAPSULATION_KEY_BYTES,
            bytes.len(),
        ))
}

/// 从混合密文中截取 ML-KEM-768 组件。
pub(super) fn ml_kem_ciphertext_bytes(bytes: &[u8]) -> Result<&[u8], SecurityError> {
    bytes
        .get(..KemAlgorithm::MlKem768.ciphertext_bytes())
        .ok_or(SecurityError::invalid_ciphertext(
            HYBRID_ALGORITHM,
            HYBRID_CIPHERTEXT_BYTES,
            bytes.len(),
        ))
}

/// 把 32 字节切片转换为 X25519 公钥。
pub(super) fn x25519_public_key(bytes: &[u8]) -> Result<PublicKey, SecurityError> {
    let bytes: [u8; X25519_KEY_BYTES] = bytes.try_into().map_err(|_| {
        SecurityError::invalid_key(
            HYBRID_ALGORITHM,
            HYBRID_ENCAPSULATION_KEY_BYTES,
            bytes.len(),
        )
    })?;
    Ok(PublicKey::from(bytes))
}

/// 从操作系统 CSPRNG 生成 X25519 临时私钥。
pub(super) fn random_x25519_secret() -> Result<StaticSecret, SecurityError> {
    let mut bytes = Zeroizing::new([0u8; X25519_KEY_BYTES]);
    getrandom::fill(&mut *bytes).map_err(|source| SecurityError::Randomness { source })?;
    Ok(StaticSecret::from(*bytes))
}

/// 按契约 1.1 节的 salt / ikm / info 派生 32 字节共享秘密。
pub(super) fn derive_shared_secret(
    mlkem_secret: &SharedSecret,
    x25519_secret: &x25519_dalek::SharedSecret,
    mlkem_ciphertext: &MlKemCiphertext,
    ephemeral_public: &PublicKey,
) -> Result<SharedSecret, SecurityError> {
    let mut ikm = Zeroizing::new(Vec::with_capacity(SharedSecret::LEN + X25519_KEY_BYTES));
    ikm.extend_from_slice(mlkem_secret.expose_secret());
    ikm.extend_from_slice(x25519_secret.as_bytes());

    let mut info =
        Vec::with_capacity(KDF_LABEL.len() + SharedSecret::LEN + HYBRID_CIPHERTEXT_BYTES);
    info.extend_from_slice(KDF_LABEL);
    info.extend_from_slice(&mlkem_ciphertext.to_bytes());
    info.extend_from_slice(ephemeral_public.as_bytes());

    let hkdf = Hkdf::<Sha256>::new(Some(KDF_LABEL), ikm.as_slice());
    let mut okm = Zeroizing::new([0u8; SharedSecret::LEN]);
    hkdf.expand(&info, &mut *okm)
        .map_err(|source| SecurityError::Kdf { source })?;
    Ok(SharedSecret::from_array(*okm))
}
