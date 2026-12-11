# 后量子密码学安全模块（`rustex_core::security`）

> 状态：已生效
> 模块路径：`crates/rustex-core/src/security/`
> 对应契约：[`docs/spec/rustex-core/security.md`](../../spec/rustex-core/security.md)
> 最后更新：2026-12-11

`rustex_core::security` 提供基于 NIST FIPS 203（ML-KEM）与 FIPS 204（ML-DSA）的
后量子密码学基础设施，并额外提供 X25519 + ML-KEM-768 的混合 KEM，用于后量子
迁移期的纵深防御。

> **安全声明**
>
> 底层 `ml-kem` / `ml-dsa` crate 尚未经过独立安全审计。本模块只做安全封装，
> 不自行实现密码学算法。生产使用前必须完成组织内的密码学评审、供应链审计、
> 侧信道评估与合规确认。

## 目录

- [1. 能力与边界](#1-能力与边界)
- [2. 快速开始](#2-快速开始)
- [3. 算法与线格式](#3-算法与线格式)
- [4. ML-KEM](#4-ml-kem)
- [5. ML-DSA](#5-ml-dsa)
- [6. 混合 KEM](#6-混合-kem)
- [7. 秘密处理](#7-秘密处理)
- [8. 错误码](#8-错误码)
- [9. 安全边界与限制](#9-安全边界与限制)
- [10. 测试覆盖](#10-测试覆盖)

## 1. 能力与边界

### 1.1 提供

| 能力 | 类型 | 标准 |
| :--- | :--- | :--- |
| ML-KEM 密钥封装 | `MlKemKeyPair` / `MlKemEncapsulationKey` / `MlKemDecapsulationKey` | FIPS 203 |
| ML-KEM 密文 | `MlKemCiphertext` | FIPS 203 |
| ML-DSA 签名 | `MlDsaSigningKey` / `MlDsaVerifyingKey` / `MlDsaSignature` | FIPS 204 |
| 混合 KEM | `HybridKeyPair` / `HybridSecretKey` / `HybridEncapsulationKey` / `HybridCiphertext` | RFC 7748 + FIPS 203 + RFC 5869 |
| 共享秘密 | `SharedSecret` | 32 字节，Drop 零化 |
| 秘密导出 | `SecretBytes` | 种子/私钥导出，Drop 零化 |
| 稳定错误码 | `SecurityError` / `SecurityErrorCode` | 本模块契约 |

### 1.2 不提供

- 对称加密、AEAD、消息信封格式。KEM 只负责建立共享秘密；请使用成熟 AEAD
  （如 AES-GCM / ChaCha20-Poly1305）完成数据加密。
- 证书、PKI、信任链、密钥轮换、持久化、HSM/KMS 集成。
- 全局日志、指标、审计事件；调用方负责记录非敏感元数据。
- 对底层实现的独立安全审计与侧信道认证。

## 2. 快速开始

### 2.1 ML-KEM 封装/解封装

```rust
use rustex_core::security::{KemAlgorithm, MlKemKeyPair};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let keypair = MlKemKeyPair::generate(KemAlgorithm::MlKem768)?;
    let (ciphertext, sender_secret) = keypair.encapsulation_key().encapsulate()?;
    let receiver_secret = keypair.decapsulation_key().decapsulate(&ciphertext)?;

    assert_eq!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
    Ok(())
}
```

### 2.2 ML-DSA 签名/验签

```rust
use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let signing_key = MlDsaSigningKey::generate(SignatureAlgorithm::MlDsa65)?;
    let verifying_key = signing_key.verifying_key();
    let signature = signing_key.sign(b"hello")?;

    assert!(verifying_key.verify(b"hello", &signature));
    assert!(!verifying_key.verify(b"tampered", &signature));
    Ok(())
}
```

### 2.3 混合 KEM

```rust
use rustex_core::security::HybridKeyPair;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let keypair = HybridKeyPair::generate()?;
    let (ciphertext, sender_secret) = keypair.encapsulation_key().encapsulate()?;
    let receiver_secret = keypair.secret_key().decapsulate(&ciphertext)?;

    assert_eq!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
    Ok(())
}
```

### 2.4 从固定种子恢复（测试/备份）

```rust
use rustex_core::security::{KemAlgorithm, MlKemKeyPair};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seed = [0x42u8; 64];
    let keypair = MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &seed)?;
    let exported = keypair.decapsulation_key().to_seed();
    let restored = MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, exported.expose_secret())?;

    assert_eq!(
        keypair.encapsulation_key().to_bytes(),
        restored.encapsulation_key().to_bytes()
    );
    Ok(())
}
```

## 3. 算法与线格式

### 3.1 算法标识

`KemAlgorithm`：

| 枚举值 | 稳定名称 | NIST 类别 | `Display` |
| :--- | :--- | :--- | :--- |
| `MlKem512` | `ml-kem-512` | 1 | `ml-kem-512` |
| `MlKem768` | `ml-kem-768` | 3 | `ml-kem-768` |
| `MlKem1024` | `ml-kem-1024` | 5 | `ml-kem-1024` |

`SignatureAlgorithm`：

| 枚举值 | 稳定名称 | NIST 类别 | `Display` |
| :--- | :--- | :--- | :--- |
| `MlDsa44` | `ml-dsa-44` | 2 | `ml-dsa-44` |
| `MlDsa65` | `ml-dsa-65` | 3 | `ml-dsa-65` |
| `MlDsa87` | `ml-dsa-87` | 5 | `ml-dsa-87` |

`FromStr` 去除首尾空白并做 ASCII 大小写不敏感匹配；`kyber`、
`dilithium` 等历史别名会被拒绝，避免协议升级时静默混淆。

### 3.2 固定长度

| 对象 | 长度（字节） |
| :--- | :--- |
| ML-KEM 解封装种子 | 64 |
| ML-KEM-512 封装密钥 / 密文 | 800 / 768 |
| ML-KEM-768 封装密钥 / 密文 | 1184 / 1088 |
| ML-KEM-1024 封装密钥 / 密文 | 1568 / 1568 |
| ML-DSA 签名种子 | 32 |
| ML-DSA-44 验证密钥 / 签名 | 1312 / 2420 |
| ML-DSA-65 验证密钥 / 签名 | 1952 / 3309 |
| ML-DSA-87 验证密钥 / 签名 | 2592 / 4627 |
| 混合私钥种子 | 96 = ML-KEM-768 种子（64）‖ X25519 私钥（32） |
| 混合封装密钥 | 1216 = ML-KEM-768 封装密钥（1184）‖ X25519 公钥（32） |
| 混合密文 | 1120 = ML-KEM-768 密文（1088）‖ X25519 临时公钥（32） |

所有解析函数对长度做精确校验；错误携带算法名、期望长度与实际长度。

## 4. ML-KEM

### 4.1 类型

```rust
pub struct MlKemKeyPair { /* 私钥 + 公钥 */ }
pub struct MlKemEncapsulationKey { /* 公钥 */ }
pub struct MlKemDecapsulationKey { /* 私钥，Drop 零化 */ }
pub struct MlKemCiphertext { /* 算法 + 密文 */ }
pub struct SharedSecret { /* 32 字节，Drop 零化 */ }
```

### 4.2 生成密钥

```rust
use rustex_core::security::{KemAlgorithm, MlKemKeyPair};

fn main() -> Result<(), Box<dyn std::error::Error>> {
// 操作系统 CSPRNG
let keypair = MlKemKeyPair::generate(KemAlgorithm::MlKem768)?;

// 确定性恢复（测试/备份）
let keypair = MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &[0x42; 64])?;
Ok(())
}
```

`generate` 只使用 `getrandom` 提供的操作系统 CSPRNG；随机源失败返回
`SecurityError::Randomness`，不会回退到时间或弱随机源。

### 4.3 封装与解封装

```rust
use rustex_core::security::{KemAlgorithm, MlKemKeyPair};

fn main() -> Result<(), Box<dyn std::error::Error>> {
let keypair = MlKemKeyPair::generate(KemAlgorithm::MlKem768)?;
let (ciphertext, sender_secret) = keypair.encapsulation_key().encapsulate()?;
let receiver_secret = keypair.decapsulation_key().decapsulate(&ciphertext)?;
assert_eq!(sender_secret.expose_secret(), receiver_secret.expose_secret());
Ok(())
}
```

约束：

- 密文算法必须与解封装密钥算法一致，否则返回
  `SecurityError::AlgorithmMismatch`。
- ML-KEM 解封装采用 FIPS 203 隐式拒绝：正确长度但非法的密文不会报错，而是
  返回伪随机共享秘密；调用方必须结合 AEAD 认证或协议确认来识别篡改。
- 密文/密钥错误长度返回 `SecurityError::InvalidCiphertext` /
  `SecurityError::InvalidKey`。

### 4.4 序列化

```rust
use rustex_core::security::{KemAlgorithm, MlKemCiphertext, MlKemEncapsulationKey, MlKemKeyPair};

fn main() -> Result<(), Box<dyn std::error::Error>> {
let keypair = MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &[7; 64])?;

let seed = keypair.decapsulation_key().to_seed(); // SecretBytes
let key_bytes = keypair.encapsulation_key().to_bytes(); // Vec<u8>
let restored_key = MlKemEncapsulationKey::from_bytes(KemAlgorithm::MlKem768, &key_bytes)?;

let (ciphertext, _) = restored_key.encapsulate()?;
let ciphertext_bytes = ciphertext.to_bytes();
let restored_ciphertext = MlKemCiphertext::from_bytes(KemAlgorithm::MlKem768, &ciphertext_bytes)?;
let _ = (seed, restored_ciphertext);
Ok(())
}
```

`SecretBytes` 的 `Debug` 只输出长度与 `[REDACTED]`；必须调用
`expose_secret()` 才能读取种子。

## 5. ML-DSA

### 5.1 类型

```rust
pub struct MlDsaSigningKey { /* 私钥，Drop 零化 */ }
pub struct MlDsaVerifyingKey { /* 公钥 */ }
pub struct MlDsaSignature { /* 算法 + 固定长度签名 */ }
```

### 5.2 签名与验签

```rust
use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};

fn main() -> Result<(), Box<dyn std::error::Error>> {
let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &[0x42; 32])?;
let verifying_key = signing_key.verifying_key();
let signature = signing_key.sign(b"message")?;

assert!(verifying_key.verify(b"message", &signature));
assert!(!verifying_key.verify(b"tampered", &signature));
Ok(())
}
```

### 5.3 上下文串

```rust
use rustex_core::security::{MlDsaSigningKey, SignatureAlgorithm};

fn main() -> Result<(), Box<dyn std::error::Error>> {
let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &[1; 32])?;
let verifying_key = signing_key.verifying_key();
let signature = signing_key.sign_with_context(b"message", b"rustex/v1")?;

assert!(verifying_key.verify_with_context(b"message", b"rustex/v1", &signature)?);
assert!(!verifying_key.verify_with_context(b"message", b"rustex/v2", &signature)?);
Ok(())
}
```

约束：

- 上下文长度 `0..=255` 字节；超限返回
  `SecurityError::InvalidContextLength`。
- 上下文不是消息前缀，而是参与 FIPS 204 `mu` 计算的域分隔输入；签名与验签
  必须逐字节一致。
- 签名使用确定性 ML-DSA 变体；相同种子、消息与上下文产生相同签名。

### 5.4 验签失败语义

- `verify` / `verify_with_context` 对密码学无效签名返回 `false` /
  `Ok(false)`，不返回系统错误。
- `verify_bytes` / `verify_bytes_with_context` 直接接收字节；长度或编码非法时
  返回 `false` / `Ok(false)`。
- 构造 `MlDsaSignature` 时长度错误返回
  `SecurityError::InvalidSignature`。

### 5.5 序列化

```rust
use rustex_core::security::{MlDsaSignature, MlDsaSigningKey, MlDsaVerifyingKey, SignatureAlgorithm};

fn main() -> Result<(), Box<dyn std::error::Error>> {
let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &[2; 32])?;
let signature = signing_key.sign(b"message")?;

let seed = signing_key.to_seed();
let restored_signing = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, seed.expose_secret())?;

let verifying_bytes = signing_key.verifying_key().to_bytes();
let restored_verifying = MlDsaVerifyingKey::from_bytes(SignatureAlgorithm::MlDsa65, &verifying_bytes)?;

let signature_bytes = signature.to_bytes();
let restored_signature = MlDsaSignature::from_bytes(SignatureAlgorithm::MlDsa65, &signature_bytes)?;
assert!(restored_verifying.verify(b"message", &restored_signature));
let _ = restored_signing;
Ok(())
}
```

## 6. 混合 KEM

混合 KEM 固定使用 **X25519 + ML-KEM-768**，用于后量子迁移期的纵深防御：
即使 ML-KEM 或 X25519 其中之一在未来被攻破，另一种算法仍提供保密性。

### 6.1 构造

```text
salt = UTF-8("rustex-core/security/hybrid-x25519-ml-kem-768/v1")
ikm  = ml_kem_shared_secret || x25519_shared_secret        // 32 + 32 字节
info = salt || ml_kem_ciphertext || x25519_ephemeral_pk
okm  = HKDF-SHA256(salt, ikm, info, 32)
```

- X25519 结果必须通过 `was_contributory()` 检查；低阶公钥导致的零共享秘密
  返回 `SecurityError::InvalidPublicKey`，不得进入 HKDF。
- 混合密文中的 ML-KEM 组件被篡改时，FIPS 203 隐式拒绝会产生不同的共享秘密；
  X25519 临时公钥被替换为低阶点时直接返回错误。

### 6.2 使用

```rust
use rustex_core::security::{HybridCiphertext, HybridEncapsulationKey, HybridKeyPair};

fn main() -> Result<(), Box<dyn std::error::Error>> {
let keypair = HybridKeyPair::generate()?;

let public_bytes = keypair.encapsulation_key().to_bytes();
let public = HybridEncapsulationKey::from_bytes(&public_bytes)?;
let (ciphertext, sender_secret) = public.encapsulate()?;

let ciphertext_bytes = ciphertext.to_bytes();
let ciphertext = HybridCiphertext::from_bytes(&ciphertext_bytes)?;
let receiver_secret = keypair.secret_key().decapsulate(&ciphertext)?;
assert_eq!(sender_secret.expose_secret(), receiver_secret.expose_secret());
Ok(())
}
```

### 6.3 常量

| 常量 | 值 |
| :--- | :--- |
| `HYBRID_ALGORITHM` | `"x25519-ml-kem-768"` |
| `HYBRID_SECRET_KEY_BYTES` | 96 |
| `HYBRID_ENCAPSULATION_KEY_BYTES` | 1216 |
| `HYBRID_CIPHERTEXT_BYTES` | 1120 |

## 7. 秘密处理

### 7.1 `SharedSecret`

```rust
pub struct SharedSecret { /* 32 字节 */ }

impl SharedSecret {
    pub const LEN: usize = 32;
    pub fn expose_secret(&self) -> &[u8; 32];
}
```

- 不实现 `Clone`、`Deref`、`AsRef`、`Display`、`Serialize`。
- `Debug` 固定输出 `SharedSecret { bytes: "[REDACTED]" }`。
- `Drop` 调用 `zeroize` 擦除内部缓冲区。

### 7.2 `SecretBytes`

用于导出 32/64/96 字节种子或私钥：

```rust
pub struct SecretBytes { /* Vec<u8> */ }

impl SecretBytes {
    pub fn expose_secret(&self) -> &[u8];
}
```

- `Debug` 输出长度与 `[REDACTED]`。
- `Drop` 调用 `zeroize` 擦除内部缓冲区。
- 调用方必须显式访问并安全存储；不得写入日志、错误消息或不受控的序列化格式。

### 7.3 零化与特性

本 crate 启用了以下依赖特性，确保底层密钥在 `Drop` 时擦除：

- `ml-kem`：`zeroize`
- `ml-dsa`：`zeroize`
- `x25519-dalek`：`zeroize`

本模块自有私钥种子与共享秘密使用 `zeroize` 显式擦除。禁止通过 `mem::forget`、
`Box::leak` 或 `ManuallyDrop` 绕过释放。

## 8. 错误码

`SecurityError` 与 `ParseAlgorithmError` 均实现
`rustex_core::error::ErrorCodeProvider`，可通过 `error_code().as_str()` 获取
稳定代码。

| 错误码 | 触发条件 |
| :--- | :--- |
| `SEC_RANDOMNESS` | 操作系统 CSPRNG 获取失败 |
| `SEC_INVALID_KEY` | 种子/封装密钥/验证密钥长度或编码非法 |
| `SEC_INVALID_CIPHERTEXT` | 密文长度或编码非法 |
| `SEC_INVALID_SIGNATURE` | 签名长度非法 |
| `SEC_ALGORITHM_MISMATCH` | 密文算法与密钥算法不一致 |
| `SEC_INVALID_CONTEXT_LENGTH` | ML-DSA 上下文超过 255 字节 |
| `SEC_INVALID_PUBLIC_KEY` | X25519 共享秘密非贡献性 |
| `SEC_SIGNING` | 签名生成内部失败 |
| `SEC_KDF` | HKDF 派生失败 |
| `SEC_PARSE_ALGORITHM` | 算法名称解析失败 |

错误消息只包含算法名、长度等非敏感上下文，不包含密钥/共享秘密原文。

## 9. 安全边界与限制

1. **上游未审计**：`ml-kem` / `ml-dsa` 明确声明尚未经过独立安全审计；生产
   使用前必须完成组织内的密码学评审与供应链审计。
2. **无侧信道认证**：本模块不提供常量时间认证或侧信道测试报告；底层实现
   的侧信道属性需单独评估。
3. **隐式拒绝**：ML-KEM 密文篡改不会产生错误，而是产生不同的共享秘密；
   协议必须通过 AEAD 认证标签或显式确认消息识别篡改。
4. **密钥生命周期**：本模块只负责内存中的密钥对象；持久化、备份、轮换、
   吊销与访问控制由调用方负责。
5. **线格式稳定性**：1.1 节定义的字节序列是稳定协议资产；任何变更必须显式
   版本化并更新契约。
6. **随机源**：`generate` / `encapsulate` 依赖操作系统 CSPRNG；在受限环境中
   必须确保 `getrandom` 后端可用。

## 10. 测试覆盖

- 单元测试：`crates/rustex-core/src/security/tests/`
- 端到端、错误边界、PBT 与并发：`crates/rustex-core/tests/security/`
- 形式化追溯矩阵：`docs/spec/rustex-core/security.md` 第 4 节

测试覆盖三种 ML-KEM / ML-DSA 参数集、混合 KEM、所有长度边界、算法不匹配、
非贡献性 X25519 公钥、上下文 255/256 边界、篡改密文/签名、秘密 Debug 脱敏、
并发封装/签名，以及任意字节序列不 panic 的属性测试。
