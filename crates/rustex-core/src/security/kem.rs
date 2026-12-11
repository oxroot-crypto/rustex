//! ML-KEM（FIPS 203）密钥封装。
//!
//! 提供三种 NIST 参数集的密钥生成、封装、解封装与固定长度编解码。秘密密钥以
//! FIPS 203 的 64 字节种子（`d || z`）保存，并在销毁时零化；封装密钥与密文是
//! 不敏感的公开数据。
//!
//! 随机数只来自操作系统 CSPRNG：`generate` 生成 64 字节种子，`encapsulate`
//! 生成 32 字节 FIPS 203 封装随机量 `m`，两者失败均返回
//! [`crate::security::SecurityError::Randomness`]。

mod decapsulation_key;
mod encapsulation_key;
mod key_pair;
mod ops;

pub use decapsulation_key::MlKemDecapsulationKey;
pub use encapsulation_key::MlKemEncapsulationKey;
pub use key_pair::MlKemKeyPair;
