//! ML-DSA（FIPS 204）数字签名。
//!
//! 提供三种 NIST 参数集的确定性签名与验签。签名密钥以 FIPS 204 的 32 字节
//! 种子 `xi` 保存并在销毁时零化；验证密钥与签名是不敏感的公开数据。
//!
//! 本模块始终使用 ML-DSA 的确定性签名变体，并支持 FIPS 204 的上下文串
//! （`0..=255` 字节）。上下文串不是消息前缀，而是参与 `mu` 计算的独立域分隔输入，
//! 因此签名与验签必须使用完全相同的上下文。

mod ops;
mod signing_key;
mod verifying_key;

pub use signing_key::MlDsaSigningKey;
pub use verifying_key::MlDsaVerifyingKey;

/// ML-DSA 上下文串最大长度（FIPS 204）。
pub(super) const MAX_CONTEXT_BYTES: usize = 255;
/// ML-DSA 签名种子 `xi` 的固定字节数（FIPS 204）。
pub(super) const SIGNING_SEED_BYTES: usize = 32;
