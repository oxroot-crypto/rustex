# 后量子密码学安全模块（security）形式化契约

> 状态：已生效
> 模块路径：`crates/rustex-core/src/security/`
> 依赖模块：`crate::error`（稳定错误码基础设施）
> 最后更新：2026-12-11
> 风险等级：安全关键（判定依据：模块直接承载私钥、共享密钥与数字签名验证，任何长度校验缺失、密钥泄漏、算法混淆或验证绕过都会造成机密性/完整性失效。因此 PBT、边界值、非法输入、并发安全与变异测试均按强制项执行；密码学原语本身委托给 RustCrypto 的 FIPS 203/204 实现，不自行实现算法）

## 1. 范围与职责

负责：

- ML-KEM（FIPS 203）密钥封装：ML-KEM-512 / ML-KEM-768 / ML-KEM-1024 的
  密钥生成、封装、解封装与密钥/密文编解码。
- ML-DSA（FIPS 204）数字签名：ML-DSA-44 / ML-DSA-65 / ML-DSA-87 的密钥生成、
  确定性签名、验签、上下文串（context）与密钥/签名编解码。
- 混合密钥封装：X25519（RFC 7748）+ ML-KEM-768，使用 HKDF-SHA256
  （RFC 5869）组合双方共享秘密，用于后量子迁移期的纵深防御。
- 密钥材料保护：私钥与共享秘密的零化（zeroize）、调试输出脱敏、显式
  `expose_secret()` 访问、禁止隐式克隆秘密类型。
- 稳定算法名称、参数元数据与结构化错误码。

不负责：

- 对称加密、AEAD、文件/消息信封格式；调用方应使用 KEM 得到的共享秘密自行
  派生并调用成熟 AEAD 实现。
- 证书、PKI、信任链、密钥托管、密钥轮换、持久化存储、HSM/KMS 集成。
- 随机数生成器实现；仅通过 `getrandom` 获取操作系统 CSPRNG，失败必须显式返回
  错误，不得回退到弱随机源。
- 对底层 RustCrypto 实现进行独立安全审计。上游 crate 明确声明尚未经过独立
  审计；生产使用前必须完成组织内的密码学评审与供应链审计。
- 跨版本线格式兼容性承诺之外的迁移工具。

### 1.1 线格式（稳定）

所有整数均为无符号、固定宽度；所有拼接均为字节串直接连接，无长度前缀。

| 对象 | 线格式 |
| :--- | :--- |
| ML-KEM 解封装种子 | FIPS 203 的 `d || z`，固定 64 字节 |
| ML-KEM-512 封装密钥 / 密文 | 800 / 768 字节 |
| ML-KEM-768 封装密钥 / 密文 | 1184 / 1088 字节 |
| ML-KEM-1024 封装密钥 / 密文 | 1568 / 1568 字节 |
| ML-DSA 签名种子 | FIPS 204 的 32 字节 `xi` |
| ML-DSA-44 验证密钥 / 签名 | 1312 / 2420 字节 |
| ML-DSA-65 验证密钥 / 签名 | 1952 / 3309 字节 |
| ML-DSA-87 验证密钥 / 签名 | 2592 / 4627 字节 |
| 混合密钥种子 | ML-KEM-768 种子（64）‖ X25519 静态私钥（32），共 96 字节 |
| 混合封装密钥 | ML-KEM-768 封装密钥（1184）‖ X25519 公钥（32），共 1216 字节 |
| 混合密文 | ML-KEM-768 密文（1088）‖ X25519 临时公钥（32），共 1120 字节 |

混合 KEM 的共享秘密派生固定为：

```text
salt = UTF-8("rustex-core/security/hybrid-x25519-ml-kem-768/v1")
ikm  = ml_kem_shared_secret || x25519_shared_secret        // 32 + 32 字节
info = salt || ml_kem_ciphertext || x25519_ephemeral_pk
okm  = HKDF-SHA256(salt, ikm, info, 32)
```

X25519 结果必须通过贡献性检查（`was_contributory()`）；低阶公钥导致的零共享
秘密必须被拒绝，不得进入 HKDF。

## 2. 形式化约束矩阵（FC-Matrix）

| 编号 | 类型 | 形式化描述 | 错误语义 / 边界 |
| :--- | :--- | :--- | :--- |
| `FC-PRE-001` | 前置约束 | `KemAlgorithm` 的合法集合为 `{MlKem512, MlKem768, MlKem1024}`，稳定名称分别为 `ml-kem-512` / `ml-kem-768` / `ml-kem-1024`；`SignatureAlgorithm` 的合法集合为 `{MlDsa44, MlDsa65, MlDsa87}`，稳定名称分别为 `ml-dsa-44` / `ml-dsa-65` / `ml-dsa-87`。解析时去除首尾空白并做 ASCII 大小写不敏感匹配；不得接受 `kyber`、`dilithium` 等别名 | 解析失败返回 `ParseAlgorithmError`（`SEC_PARSE_ALGORITHM`），保留被拒绝的原文；不得 panic、不得回退默认算法 |
| `FC-PRE-002` | 前置约束 | 种子、封装密钥、密文、验证密钥、签名必须与算法声明的字节长度精确相等；`seed.len()` 必须等于 64（ML-KEM）、32（ML-DSA）或 96（混合）；不得接受 `0`、`expected-1`、`expected+1` | 返回 `SecurityError::{InvalidKey, InvalidCiphertext, InvalidSignature}`（`SEC_INVALID_KEY` / `SEC_INVALID_CIPHERTEXT` / `SEC_INVALID_SIGNATURE`），携带算法名、`expected_bytes` 与 `actual_bytes`；不得 panic |
| `FC-PRE-003` | 前置约束 | ML-DSA 上下文串长度 `0 <= ctx.len() <= 255`；签名与验签使用同一上限 | 超限返回 `SecurityError::InvalidContextLength`（`SEC_INVALID_CONTEXT_LENGTH`），携带实际长度；空上下文合法 |
| `FC-PRE-004` | 前置约束 | KEM 解封装时密文算法必须与解封装密钥算法一致；混合密文只能由混合密钥解封装 | `SecurityError::AlgorithmMismatch`（`SEC_ALGORITHM_MISMATCH`），携带期望与实际稳定算法名；不得尝试跨算法解析 |
| `FC-PRE-005` | 前置约束 | 混合 KEM 的 X25519 公钥与临时公钥必须产生贡献性共享秘密（非低阶点、非全零结果） | 返回 `SecurityError::InvalidPublicKey`（`SEC_INVALID_PUBLIC_KEY`）；不得将全零共享秘密送入 HKDF |
| `FC-PRE-006` | 前置约束 | 所有随机密钥/临时秘密必须来自操作系统 CSPRNG（`getrandom`）；随机源失败必须返回错误 | 返回 `SecurityError::Randomness`（`SEC_RANDOMNESS`）；禁止回退到确定性种子、时间或弱随机源 |
| `FC-POST-001` | 后置约束 | `KemAlgorithm` / `SignatureAlgorithm` 的 `as_str`、`Display` 与 serde 无关的稳定名称逐字节一致；`FromStr` 与 `as_str` 在合法输入上互为逆运算；`security_level()` 对 ML-KEM 返回 1/3/5，对 ML-DSA 返回 2/3/5；字节长度访问器与 1.1 节表格一致 | 精确字符串与数值断言；变异测试可证伪 |
| `FC-POST-002` | 后置约束 | `MlKemKeyPair::from_seed(alg, seed)` 产生确定性的解封装密钥；同一算法与种子必须得到逐字节相同的封装密钥；`encapsulation_key()` 与解封装密钥对应的封装密钥一致 | 相同种子重复生成；不同种子必须不同；密钥对算法等于入参 |
| `FC-POST-003` | 后置约束 | 对每个 ML-KEM 参数集：`shared_r = dk.decapsulate(ek.encapsulate())` 与封装方共享秘密逐字节相等；密文长度等于 `algorithm.ciphertext_bytes()`；封装密钥长度等于 `algorithm.encapsulation_key_bytes()` | 成功路径精确相等；不接受隐式截断或补零 |
| `FC-POST-004` | 后置约束 | ML-KEM 解封装种子 `to_seed()` 长度为 64，`from_seed` 可恢复同一解封装能力；封装密钥与密文的 `to_bytes`/`from_bytes` 往返后逐字节相等，且恢复后的密钥仍可完成封装/解封装 | 往返字节相等 + 功能等价 |
| `FC-POST-005` | 后置约束 | 对每个 ML-DSA 参数集：`verify(msg, sign(msg)) == true`；相同种子、消息与上下文下的确定性签名逐字节相同；错误消息、错误上下文、错误验证密钥、篡改签名均返回 `false`；签名长度等于 `algorithm.signature_bytes()` | 精确布尔与字节断言；验证失败不得返回 `true` 或 panic |
| `FC-POST-006` | 后置约束 | `MlDsaSigningKey::to_seed()` 固定 32 字节；`MlDsaVerifyingKey::to_bytes()`/`from_bytes` 与签名 `to_bytes`/`from_bytes` 往返后逐字节相等；恢复后的验证密钥可验证原签名 | 往返字节相等 + 功能等价 |
| `FC-POST-007` | 后置约束 | 混合 KEM：`dk.decapsulate(ek.encapsulate())` 等于封装方共享秘密；种子 96 字节、封装密钥 1216 字节、密文 1120 字节；HKDF 严格按 1.1 节 salt/ikm/info 派生；同一密钥与密文的双方结果逐字节相等 | 精确长度、精确共享秘密相等；KDF 参数不得省略或替换 |
| `FC-POST-008` | 后置约束 | `SharedSecret::expose_secret()` 返回恰好 32 字节；`SecretBytes::expose_secret()` 返回 `to_seed()` 的完整字节；访问秘密必须显式调用 `expose_secret`，不得通过 `Deref`、`AsRef`、`Display` 或 `Debug` 隐式泄漏 | 精确字节断言；公开 trait 不暴露秘密 |
| `FC-POST-009` | 后置约束 | 所有失败路径不得改变输入对象状态，不得产生部分写入或部分密钥；错误值只包含算法名、长度、稳定错误码与底层错误类别等非敏感上下文 | 错误对象检查；重复调用结果一致 |
| `FC-INV-001` | 系统不变量 | 私钥、种子、共享秘密、X25519 私钥不得出现在 `Debug` / `Display` / 错误消息 / panic 消息中；秘密类型的 `Debug` 必须输出固定脱敏文本 | 对已知秘密字节做格式化检查；错误 Display 不包含秘密 |
| `FC-INV-002` | 系统不变量 | 私钥与共享秘密类型在 `Drop` 时零化：本模块自有缓冲区显式 `zeroize`；ML-KEM/ML-DSA/X25519 依赖启用 `zeroize` 特性；秘密类型不实现 `Clone`，避免隐式复制 | 代码审计 + 依赖特性检查；`SharedSecret` / `SecretBytes` 自定义 `Drop`；禁止 `unsafe` |
| `FC-INV-003` | 系统不变量 | 所有公开密钥、私钥、共享秘密、密文、签名与错误类型均可安全跨线程共享：`Send + Sync`；模块不维护全局可变状态、不缓存秘密 | 编译期 `Send + Sync` 断言；并发封装/验签压力测试 |
| `FC-INV-004` | 系统不变量 | 模块不读写文件、不访问网络与环境变量、不使用全局可变状态；仅 `generate` / `encapsulate` 调用操作系统 CSPRNG，确定性构造器不得读取随机源 | 代码审计；确定性构造测试 |
| `FC-INV-005` | 系统不变量 | 相同种子、消息、上下文与算法在任意平台产生相同密钥与签名；混合 KEM 的 KDF 结果仅依赖输入字节，不依赖线程调度或本地状态 | 重复调用相等断言；跨参数集测试 |
| `FC-INV-006` | 系统不变量 | 所有外部输入（密钥、密文、签名、算法名、上下文）均视为不可信；任意字节序列都不得触发 panic、死循环或越界 | PBT 随机字节测试；BVA；`unsafe_code = deny` |
| `FC-ERR-001` | 异常与边界 | 所有可预期错误必须提供稳定机器可读错误码，`SecurityError` 与 `ParseAlgorithmError` 实现 `crate::error::ErrorCodeProvider`；码值见 2.1 节，发布后不得随意变更 | 错误码字符串精确断言 |
| `FC-ERR-002` | 异常与边界 | 长度错误必须携带 `algorithm`、`expected_bytes`、`actual_bytes`；算法不匹配必须携带 `expected`、`actual`（算法名）；上下文错误必须携带 `actual_bytes`；错误消息不得包含密钥/共享秘密原文 | 错误字段与 Display 测试 |
| `FC-ERR-003` | 异常与边界 | 非法输入矩阵：空串、纯空白、超长算法名、0 长度密钥/密文/签名、声明长度-1、声明长度、声明长度+1、全零密钥、随机字节、篡改密文/签名；必须分别返回结构化错误或明确的 `false`，不得 panic | BVA + 随机字节 PBT |
| `FC-ERR-004` | 异常与边界 | 随机源失败、HKDF 派生失败、签名内部失败必须显式返回错误；不得吞掉错误或返回全零/默认共享秘密 | 错误映射测试；代码审计 |
| `FC-ERR-005` | 异常与边界 | 验签失败是正常安全结果，返回 `false`；在验签入口（`verify_bytes` / `verify_bytes_with_context`）签名格式非法（长度错误或无法解码）也返回 `false`；不得以 `Ok(())` 静默成功，也不得把验签失败包装成系统错误 | 篡改签名、错误长度、随机正确长度签名的 `false` 断言 |
| `FC-STA-001` | 状态机 | 不适用：密钥、密文、签名与共享秘密均为不可变值对象，不维护生命周期状态；密钥生成/序列化/恢复是纯函数，不存在合法/非法状态迁移 | — |

### 2.1 稳定错误码（FC-ERR-001）

| 错误码 | 触发条件 | 错误上下文 |
| :--- | :--- | :--- |
| `SEC_RANDOMNESS` | 操作系统 CSPRNG 获取失败 | 底层 `getrandom::Error` |
| `SEC_INVALID_KEY` | 种子/封装密钥/验证密钥长度错误或编码无法解码 | 算法名、`expected_bytes`、`actual_bytes` |
| `SEC_INVALID_CIPHERTEXT` | 密文长度错误或编码无法解码 | 算法名、`expected_bytes`、`actual_bytes` |
| `SEC_INVALID_SIGNATURE` | 签名长度错误 | 算法名、`expected_bytes`、`actual_bytes` |
| `SEC_ALGORITHM_MISMATCH` | 密文算法与密钥算法不一致 | 期望算法、实际算法 |
| `SEC_INVALID_CONTEXT_LENGTH` | ML-DSA 上下文串超过 255 字节 | `actual_bytes` |
| `SEC_INVALID_PUBLIC_KEY` | X25519 共享秘密非贡献性 | 算法/组件名 |
| `SEC_SIGNING` | 签名生成内部失败 | 算法名 |
| `SEC_KDF` | HKDF-Expand 失败（输出长度超限） | 底层 `hkdf::InvalidLength` |
| `SEC_PARSE_ALGORITHM` | 算法名称解析失败 | 被拒绝的原文、算法类别 |

## 3. 状态机（如适用）

不适用。

- `MlKemKeyPair`、`MlDsaSigningKey`、`MlDsaVerifyingKey`、`HybridKeyPair` 均为不可变
  值对象；不提供运行时算法切换、密钥轮换或状态迁移 API。
- 序列化/恢复只产生新的等价密钥对象，不改变原对象；失败时不产生部分对象。

## 4. 追溯矩阵

### 4.1 单元测试（`crates/rustex-core/src/security/tests/`）

| 约束编号 | 对应测试 | 验证状态 |
| :--- | :--- | :--- |
| `FC-PRE-001` | `kem_algorithm_names_are_stable_and_round_trip`、`signature_algorithm_names_are_stable_and_round_trip`、`from_str_trims_and_is_ascii_case_insensitive`、`from_str_rejects_aliases_and_empty` | Passed |
| `FC-PRE-002` | `kem_rejects_wrong_seed_lengths`、`kem_rejects_wrong_encapsulation_key_lengths`、`kem_rejects_wrong_ciphertext_lengths`、`dsa_rejects_wrong_seed_lengths`、`dsa_rejects_wrong_verifying_key_lengths`、`hybrid_rejects_wrong_seed_length`、`hybrid_rejects_wrong_public_key_length`、`hybrid_rejects_wrong_ciphertext_length` | Passed |
| `FC-PRE-003` | `dsa_context_length_boundary`、`dsa_context_is_bound`、`dsa_verify_bytes_with_context_accepts_boundary_context` | Passed |
| `FC-PRE-004` | `kem_rejects_algorithm_mismatch` | Passed |
| `FC-PRE-005` | `hybrid_rejects_non_contributory_public_key`、`hybrid_rejects_non_contributory_ciphertext` | Passed |
| `FC-PRE-006` | `randomness_failure_is_structured`（错误映射单元测试） | Passed |
| `FC-POST-001` | `algorithm_metadata_matches_fips_203_204`、`kem_algorithm_names_are_stable_and_round_trip`、`signature_algorithm_names_are_stable_and_round_trip`、`algorithm_names_round_trip`（PBT） | Passed |
| `FC-POST-002` | `kem_keypair_is_deterministic_from_seed`、`kem_encapsulation_keys_differ_for_different_seeds` | Passed |
| `FC-POST-003` | `kem_round_trip_for_every_parameter_set`、`kem_seed_and_key_serialization_round_trip`、`kem_tampered_ciphertext_does_not_recover_shared_secret` | Passed |
| `FC-POST-004` | `kem_seed_and_key_serialization_round_trip`、`kem_ciphertext_serialization_round_trip` | Passed |
| `FC-POST-005` | `dsa_sign_verify_round_trip_for_every_parameter_set`、`dsa_deterministic_signature_is_stable`、`dsa_rejects_wrong_message_and_key`、`dsa_rejects_tampered_signature`、`dsa_signature_lengths_match_fips`、`dsa_rejects_signature_from_other_algorithm`、`dsa_verify_bytes_accepts_valid_signature` | Passed |
| `FC-POST-006` | `dsa_seed_and_key_serialization_round_trip`、`dsa_signing_key_verifying_key_matches_serialized` | Passed |
| `FC-POST-007` | `hybrid_round_trip`、`hybrid_key_and_ciphertext_serialization_round_trip`、`hybrid_constant_lengths_match_constants`、`hybrid_tampered_mlkem_component_changes_secret` | Passed |
| `FC-POST-008` | `shared_secret_exposes_exact_bytes`、`secret_bytes_expose_exact_bytes` | Passed |
| `FC-POST-009` | `invalid_inputs_do_not_mutate_or_partially_succeed`、`invalid_inputs_do_not_partially_succeed`、`error_codes_are_stable` | Passed |
| `FC-INV-001` | `shared_secret_debug_is_redacted`、`secret_bytes_debug_is_redacted`、`hybrid_secret_debug_is_redacted`、`dsa_signature_debug_is_stable`、`kem_ciphertext_debug_is_stable`、`dsa_verifying_key_debug_is_stable`、`kem_encapsulation_key_debug_is_stable`、`kem_key_pair_debug_is_stable`、`hybrid_encapsulation_key_debug_is_stable`、`hybrid_ciphertext_debug_is_stable`、`hybrid_key_pair_debug_is_stable`、`errors_do_not_include_secret_material` | Passed |
| `FC-INV-002` | 代码审计；依赖 `zeroize` 特性；`SharedSecret` / `SecretBytes` 自定义 `Drop`；秘密类型均未实现 `Clone`（无该 trait impl，由代码审查保证） | Passed |
| `FC-INV-003` | `secret_types_are_send_and_sync`、`public_types_are_send_and_sync`、`hybrid_types_are_send_and_sync` | Passed |
| `FC-INV-004` | 代码审计；`kem_keypair_is_deterministic_from_seed`、`hybrid_keypair_is_deterministic_from_seed` | Passed |
| `FC-INV-005` | `kem_keypair_is_deterministic_from_seed`、`dsa_deterministic_signature_is_stable`、`hybrid_keypair_is_deterministic_from_seed` | Passed |
| `FC-INV-006` | `arbitrary_bytes_never_panic`（PBT）、`arbitrary_message_and_context_do_not_panic`（PBT）、`invalid_inputs_do_not_mutate_or_partially_succeed` | Passed |
| `FC-ERR-001` | `error_codes_are_stable`、`error_provider_matches_code`、`parse_error_exposes_code_and_preserves_input` | Passed |
| `FC-ERR-002` | `errors_carry_length_context_without_secrets`、`algorithm_mismatch_reports_both_names` | Passed |
| `FC-ERR-003` | `kem_rejects_wrong_seed_lengths`、`dsa_context_length_boundary`、`dsa_verification_returns_false_for_malformed_signature`、`hybrid_rejects_wrong_public_key_length` | Passed |
| `FC-ERR-004` | `randomness_failure_is_structured`、`kdf_failure_is_structured`（内部错误映射测试） | Passed |
| `FC-ERR-005` | `dsa_rejects_tampered_signature`、`dsa_verification_returns_false_for_malformed_signature`、`signature_verification_failures_are_explicit_false` | Passed |
| `FC-STA-001` | 不适用（无可变状态机） | N/A |

### 4.2 端到端与属性测试（`crates/rustex-core/tests/security/`）

入口为 `crates/rustex-core/tests/security.rs`，只通过 `rustex_core::security` 公共 API
驱动。

| 套件 | 覆盖角度 |
| :--- | :--- |
| `security/basic.rs` | 三种 ML-KEM 参数集与三种 ML-DSA 参数集的完整密钥生成 → 序列化 → 恢复 → 封装/签名 → 解封装/验签链路；混合 KEM 全链路；算法名称解析 |
| `security/errors.rs` | 所有长度边界（0、expected-1、expected、expected+1）、算法不匹配、非贡献性 X25519 公钥、上下文 255/256、篡改密文/签名、稳定错误码与错误上下文 |
| `security/properties.rs` | PBT：任意 64 字节 KEM 种子往返、任意 32 字节 DSA 种子签名/验签、任意消息与上下文验签、任意字节序列不 panic、算法名称往返 |
| `security/concurrency.rs` | 多线程共享封装密钥、验证密钥与解封装密钥；并发封装/解封装与签名/验签结果一致；注入同一密钥的并发操作无数据竞争 |

| 约束编号 | 端到端测试 |
| :--- | :--- |
| `FC-PRE-001` / `FC-POST-001` | `algorithm_parsing_drives_key_generation` |
| `FC-PRE-002` / `FC-ERR-002` | `length_boundaries_are_rejected_with_context`、`tampered_signatures_and_ciphertexts_never_panic` |
| `FC-PRE-003` / `FC-POST-005` | `context_boundary_255_is_accepted_and_256_is_rejected`、`signatures_are_bound_to_context` |
| `FC-PRE-004` | `algorithm_mismatch_is_rejected` |
| `FC-PRE-005` | `non_contributory_x25519_inputs_are_rejected` |
| `FC-POST-002` / `FC-POST-003` / `FC-POST-004` | `ml_kem_end_to_end_for_all_parameter_sets`、`ml_kem_serialization_round_trip_for_all_parameter_sets` |
| `FC-POST-005` / `FC-POST-006` | `ml_dsa_end_to_end_for_all_parameter_sets`、`ml_dsa_serialization_round_trip_for_all_parameter_sets` |
| `FC-POST-007` | `hybrid_end_to_end_and_serialization_round_trip` |
| `FC-INV-001` / `FC-INV-002` | `debug_and_errors_never_reveal_secrets` |
| `FC-INV-003` | `ml_kem_keys_support_concurrent_encapsulation`、`ml_dsa_keys_support_concurrent_signing_and_verification`、`hybrid_keys_support_concurrent_encapsulation` |
| `FC-INV-005` / `FC-INV-006` | `deterministic_seeds_and_arbitrary_messages_round_trip`（PBT） |
| `FC-ERR-005` | `tampered_signatures_and_ciphertexts_never_panic` |

### 4.3 验证记录（FC-Verification Report）

| 日期 | 验证项 | 结果 |
| :--- | :--- | :--- |
| 2026-12-11 | `cargo test --workspace --all-features` | 通过：273 个 lib 测试、9 个 clock（7 passed / 2 ignored）、166 个 config（164 passed / 2 ignored）、50 个 log、21 个 security、48 个 doctest、1 个 CLI 测试 |
| 2026-12-11 | `cargo clippy -p rustex-core --all-targets --all-features -- -D warnings` | 零告警 |
| 2026-12-11 | `cargo fmt --all -- --check` | 通过 |
| 2026-12-11 | `cargo doc -p rustex-core --no-deps` | 通过 |
| 2026-12-11 | 契约漂移审计 | 无孤儿实现、无失效契约、无孤立测试；此前未映射的安全测试已补入追溯矩阵；常量/线格式与测试断言一致 |

### 4.4 变异测试（cargo-mutants）

```text
cargo mutants --file "crates/rustex-core/src/security/**" --in-place \
  --timeout 120 --build-timeout 300
```

2026-12-11 在独立 worktree 中完成全量基线（191 个变异体）：

| 指标 | 数值 |
| :--- | ---: |
| 变异体总数 | 191 |
| 被杀死 | 119（基线 109 + 新增测试杀死 10） |
| unviable | 68 |
| 显式排除的等价变异 | 4（`Drop` 零化，安全 Rust 下不可观测） |
| 存活（missed） | 0 |
| timeout | 0 |

基线首轮发现 14 个 missed：其中 10 个为测试缺口，已通过新增
`dsa_verify_bytes_accepts_valid_signature`、
`dsa_verify_bytes_with_context_accepts_boundary_context`、
`dsa_verifying_key_debug_is_stable`、`kem_encapsulation_key_debug_is_stable`、
`kem_key_pair_debug_is_stable`、`hybrid_encapsulation_key_debug_is_stable`、
`hybrid_ciphertext_debug_is_stable`、`hybrid_key_pair_debug_is_stable` 杀死；
其余 4 个为 `Drop` 零化等价变异，已在 `.cargo/mutants.toml` 显式排除并注明理由。
定向复核（119 个非排除变异体）结果为 68 caught、51 unviable、0 missed。

## 5. 变更记录

| 日期 | 变更内容 | 兼容性 |
| :--- | :--- | :--- |
| 2026-12-11 | 初稿：定义 ML-KEM、ML-DSA、X25519+ML-KEM-768 混合 KEM、密钥保护与错误契约 | — |
| 2026-12-11 | `SecurityError` 长度字段 `expected` / `actual` 重命名为 `expected_bytes` / `actual_bytes`；拆分 dsa/kem/hybrid 子模块；补齐 rustdoc、示例与测试追溯映射；新增 10 个测试并在独立 worktree 中完成 191 个变异体的安全模块基线（0 missed，4 个 Drop 等价变异显式排除） | **破坏性**：错误字段重命名；行为不变 |
