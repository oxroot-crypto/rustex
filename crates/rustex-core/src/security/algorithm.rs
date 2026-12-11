//! 后量子算法标识与参数元数据。
//!
//! 算法名称是稳定的机器可读标识：解析时允许首尾空白与 ASCII 大小写差异，
//! 但拒绝 `kyber` / `dilithium` 等历史别名，避免协议升级时出现隐式混淆。

use std::{fmt, str::FromStr};

use super::error::ParseAlgorithmError;

/// ML-KEM 解封装种子 `d || z` 的字节数（FIPS 203）。
const ML_KEM_DECAPSULATION_SEED_BYTES: usize = 64;
/// ML-KEM-512 封装密钥字节数（FIPS 203）。
const ML_KEM_512_ENCAPSULATION_KEY_BYTES: usize = 800;
/// ML-KEM-768 封装密钥字节数（FIPS 203）。
const ML_KEM_768_ENCAPSULATION_KEY_BYTES: usize = 1_184;
/// ML-KEM-1024 封装密钥字节数（FIPS 203）。
const ML_KEM_1024_ENCAPSULATION_KEY_BYTES: usize = 1_568;
/// ML-KEM-512 密文字节数（FIPS 203）。
const ML_KEM_512_CIPHERTEXT_BYTES: usize = 768;
/// ML-KEM-768 密文字节数（FIPS 203）。
const ML_KEM_768_CIPHERTEXT_BYTES: usize = 1_088;
/// ML-KEM-1024 密文字节数（FIPS 203）。
const ML_KEM_1024_CIPHERTEXT_BYTES: usize = 1_568;
/// ML-DSA 签名种子 `xi` 的字节数（FIPS 204）。
const ML_DSA_SIGNING_SEED_BYTES: usize = 32;
/// ML-DSA-44 验证密钥字节数（FIPS 204）。
const ML_DSA_44_VERIFYING_KEY_BYTES: usize = 1_312;
/// ML-DSA-65 验证密钥字节数（FIPS 204）。
const ML_DSA_65_VERIFYING_KEY_BYTES: usize = 1_952;
/// ML-DSA-87 验证密钥字节数（FIPS 204）。
const ML_DSA_87_VERIFYING_KEY_BYTES: usize = 2_592;
/// ML-DSA-44 签名字节数（FIPS 204）。
const ML_DSA_44_SIGNATURE_BYTES: usize = 2_420;
/// ML-DSA-65 签名字节数（FIPS 204）。
const ML_DSA_65_SIGNATURE_BYTES: usize = 3_309;
/// ML-DSA-87 签名字节数（FIPS 204）。
const ML_DSA_87_SIGNATURE_BYTES: usize = 4_627;

/// ML-KEM（FIPS 203）参数集。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KemAlgorithm {
    /// NIST 安全类别 1，对应约 128 位经典安全强度。
    MlKem512,
    /// NIST 安全类别 3，对应约 192 位经典安全强度。
    MlKem768,
    /// NIST 安全类别 5，对应约 256 位经典安全强度。
    MlKem1024,
}

impl KemAlgorithm {
    /// 全部参数集，按安全类别升序排列。
    pub const ALL: [Self; 3] = [Self::MlKem512, Self::MlKem768, Self::MlKem1024];

    /// 返回稳定的机器可读名称。
    ///
    /// # Returns
    /// `ml-kem-512` / `ml-kem-768` / `ml-kem-1024`。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MlKem512 => "ml-kem-512",
            Self::MlKem768 => "ml-kem-768",
            Self::MlKem1024 => "ml-kem-1024",
        }
    }

    /// 返回 NIST 安全类别。
    ///
    /// # Returns
    /// `1`、`3` 或 `5`。
    pub const fn security_level(self) -> u8 {
        match self {
            Self::MlKem512 => 1,
            Self::MlKem768 => 3,
            Self::MlKem1024 => 5,
        }
    }

    /// 返回解封装种子（`d || z`）的字节长度。
    ///
    /// # Returns
    /// 三种参数集均为 64。
    pub const fn decapsulation_seed_bytes(self) -> usize {
        ML_KEM_DECAPSULATION_SEED_BYTES
    }

    /// 返回封装密钥的字节长度。
    ///
    /// # Returns
    /// ML-KEM-512 / 768 / 1024 分别为 800 / 1184 / 1568。
    pub const fn encapsulation_key_bytes(self) -> usize {
        match self {
            Self::MlKem512 => ML_KEM_512_ENCAPSULATION_KEY_BYTES,
            Self::MlKem768 => ML_KEM_768_ENCAPSULATION_KEY_BYTES,
            Self::MlKem1024 => ML_KEM_1024_ENCAPSULATION_KEY_BYTES,
        }
    }

    /// 返回密文的字节长度。
    ///
    /// # Returns
    /// ML-KEM-512 / 768 / 1024 分别为 768 / 1088 / 1568。
    pub const fn ciphertext_bytes(self) -> usize {
        match self {
            Self::MlKem512 => ML_KEM_512_CIPHERTEXT_BYTES,
            Self::MlKem768 => ML_KEM_768_CIPHERTEXT_BYTES,
            Self::MlKem1024 => ML_KEM_1024_CIPHERTEXT_BYTES,
        }
    }
}

impl fmt::Display for KemAlgorithm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for KemAlgorithm {
    type Err = ParseAlgorithmError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let normalized = input.trim();
        for algorithm in Self::ALL {
            if normalized.eq_ignore_ascii_case(algorithm.as_str()) {
                return Ok(algorithm);
            }
        }
        Err(ParseAlgorithmError::new("kem", input))
    }
}

/// ML-DSA（FIPS 204）参数集。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignatureAlgorithm {
    /// NIST 安全类别 2，对应约 128 位经典安全强度。
    MlDsa44,
    /// NIST 安全类别 3，对应约 192 位经典安全强度。
    MlDsa65,
    /// NIST 安全类别 5，对应约 256 位经典安全强度。
    MlDsa87,
}

impl SignatureAlgorithm {
    /// 全部参数集，按安全类别升序排列。
    pub const ALL: [Self; 3] = [Self::MlDsa44, Self::MlDsa65, Self::MlDsa87];

    /// 返回稳定的机器可读名称。
    ///
    /// # Returns
    /// `ml-dsa-44` / `ml-dsa-65` / `ml-dsa-87`。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MlDsa44 => "ml-dsa-44",
            Self::MlDsa65 => "ml-dsa-65",
            Self::MlDsa87 => "ml-dsa-87",
        }
    }

    /// 返回 NIST 安全类别。
    ///
    /// # Returns
    /// `2`、`3` 或 `5`。
    pub const fn security_level(self) -> u8 {
        match self {
            Self::MlDsa44 => 2,
            Self::MlDsa65 => 3,
            Self::MlDsa87 => 5,
        }
    }

    /// 返回签名种子（FIPS 204 `xi`）的字节长度。
    ///
    /// # Returns
    /// 三种参数集均为 32。
    pub const fn signing_seed_bytes(self) -> usize {
        ML_DSA_SIGNING_SEED_BYTES
    }

    /// 返回验证密钥的字节长度。
    ///
    /// # Returns
    /// ML-DSA-44 / 65 / 87 分别为 1312 / 1952 / 2592。
    pub const fn verifying_key_bytes(self) -> usize {
        match self {
            Self::MlDsa44 => ML_DSA_44_VERIFYING_KEY_BYTES,
            Self::MlDsa65 => ML_DSA_65_VERIFYING_KEY_BYTES,
            Self::MlDsa87 => ML_DSA_87_VERIFYING_KEY_BYTES,
        }
    }

    /// 返回签名的字节长度。
    ///
    /// # Returns
    /// ML-DSA-44 / 65 / 87 分别为 2420 / 3309 / 4627。
    pub const fn signature_bytes(self) -> usize {
        match self {
            Self::MlDsa44 => ML_DSA_44_SIGNATURE_BYTES,
            Self::MlDsa65 => ML_DSA_65_SIGNATURE_BYTES,
            Self::MlDsa87 => ML_DSA_87_SIGNATURE_BYTES,
        }
    }
}

impl fmt::Display for SignatureAlgorithm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for SignatureAlgorithm {
    type Err = ParseAlgorithmError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let normalized = input.trim();
        for algorithm in Self::ALL {
            if normalized.eq_ignore_ascii_case(algorithm.as_str()) {
                return Ok(algorithm);
            }
        }
        Err(ParseAlgorithmError::new("signature", input))
    }
}
