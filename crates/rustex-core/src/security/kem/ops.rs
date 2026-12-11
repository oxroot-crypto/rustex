//! ML-KEM 共享秘密转换辅助函数。

use ml_kem::SharedKey;
use zeroize::Zeroize;

use crate::security::secret::SharedSecret;

/// 把 `ml-kem` 的共享秘密复制到零化包装类型，并清除上游栈上副本。
pub(super) fn shared_from_kem(mut shared: SharedKey) -> SharedSecret {
    let mut bytes = [0u8; SharedSecret::LEN];
    bytes.copy_from_slice(shared.as_slice());
    // `ml-kem` 的 SharedKey 是公开类型的数组，不保证 Drop 零化；显式清除栈上副本。
    shared.as_mut_slice().zeroize();
    SharedSecret::from_array(bytes)
}
