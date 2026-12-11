//! 秘密类型：显式暴露、脱敏调试输出、Drop 时零化。
//!
//! 这些类型故意不实现 `Clone`、`Deref`、`AsRef`、`Display` 或隐式的 `Serialize`，
//! 让调用方必须显式调用 [`SharedSecret::expose_secret`] /
//! [`SecretBytes::expose_secret`]，从而在代码审查中留下可见的敏感数据访问点。

use std::fmt;

use zeroize::Zeroize;

/// 共享秘密的固定字节数。
const SHARED_SECRET_BYTES: usize = 32;

/// 32 字节共享秘密。
///
/// 由 ML-KEM 或混合 KEM 产生。对象销毁时自动零化内部缓冲区；不得通过日志、
/// 错误消息或 `Debug` 输出泄漏内容。
pub struct SharedSecret {
    bytes: [u8; SHARED_SECRET_BYTES],
}

impl SharedSecret {
    /// 共享秘密的固定字节长度。
    pub const LEN: usize = SHARED_SECRET_BYTES;

    pub(crate) fn from_array(bytes: [u8; SHARED_SECRET_BYTES]) -> Self {
        Self { bytes }
    }

    /// 显式访问共享秘密字节。
    ///
    /// # Returns
    /// 恰好 [`SharedSecret::LEN`] 字节的引用；调用方负责避免复制到不受控的缓冲区。
    pub fn expose_secret(&self) -> &[u8; SHARED_SECRET_BYTES] {
        &self.bytes
    }
}

impl fmt::Debug for SharedSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SharedSecret")
            .field("bytes", &"[REDACTED]")
            .finish()
    }
}

impl Drop for SharedSecret {
    fn drop(&mut self) {
        self.bytes.zeroize();
    }
}

/// 可序列化的秘密字节（种子、私钥导出等）。
///
/// 用于把私钥/种子交给调用方持久化；对象销毁时自动零化内部缓冲区。调用方必须
/// 显式调用 [`SecretBytes::expose_secret`] 才能读取内容。
pub struct SecretBytes {
    bytes: Vec<u8>,
}

impl SecretBytes {
    pub(crate) fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// 显式访问秘密字节。
    ///
    /// # Returns
    /// 内部字节切片；调用方负责使用后及时清理副本。
    pub fn expose_secret(&self) -> &[u8] {
        &self.bytes
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SecretBytes")
            .field("len", &self.bytes.len())
            .field("bytes", &"[REDACTED]")
            .finish()
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        self.bytes.zeroize();
    }
}
