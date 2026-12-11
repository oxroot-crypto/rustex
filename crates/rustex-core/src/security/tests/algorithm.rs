//! 算法名称与参数元数据测试。

use std::str::FromStr;

use crate::{
    error::ErrorCodeProvider,
    security::{KemAlgorithm, SecurityErrorCode, SignatureAlgorithm},
};

#[test]
fn kem_algorithm_names_are_stable_and_round_trip() {
    let expected = [
        (KemAlgorithm::MlKem512, "ml-kem-512"),
        (KemAlgorithm::MlKem768, "ml-kem-768"),
        (KemAlgorithm::MlKem1024, "ml-kem-1024"),
    ];

    assert_eq!(KemAlgorithm::ALL.len(), expected.len());
    for (algorithm, name) in expected {
        assert_eq!(algorithm.as_str(), name);
        assert_eq!(algorithm.to_string(), name);
        assert_eq!(KemAlgorithm::from_str(name), Ok(algorithm));
    }
}

#[test]
fn signature_algorithm_names_are_stable_and_round_trip() {
    let expected = [
        (SignatureAlgorithm::MlDsa44, "ml-dsa-44"),
        (SignatureAlgorithm::MlDsa65, "ml-dsa-65"),
        (SignatureAlgorithm::MlDsa87, "ml-dsa-87"),
    ];

    assert_eq!(SignatureAlgorithm::ALL.len(), expected.len());
    for (algorithm, name) in expected {
        assert_eq!(algorithm.as_str(), name);
        assert_eq!(algorithm.to_string(), name);
        assert_eq!(SignatureAlgorithm::from_str(name), Ok(algorithm));
    }
}

#[test]
fn from_str_trims_and_is_ascii_case_insensitive() {
    assert_eq!(
        KemAlgorithm::from_str("  Ml-KeM-768\t"),
        Ok(KemAlgorithm::MlKem768)
    );
    assert_eq!(
        SignatureAlgorithm::from_str("\nML-DSA-87 "),
        Ok(SignatureAlgorithm::MlDsa87)
    );
}

#[test]
fn from_str_rejects_aliases_and_empty() {
    for input in ["", "   ", "kyber", "dilithium", "ml-kem", "ml-kem-512x"] {
        let error = KemAlgorithm::from_str(input).expect_err("非法 KEM 名称必须被拒绝");
        assert_eq!(error.code(), SecurityErrorCode::ParseAlgorithm);
        assert_eq!(error.kind(), "kem");
        assert_eq!(error.input(), input);
    }

    for input in ["", " ", "dilithium", "ml-dsa-65x"] {
        let error = SignatureAlgorithm::from_str(input).expect_err("非法签名名称必须被拒绝");
        assert_eq!(error.code(), SecurityErrorCode::ParseAlgorithm);
        assert_eq!(error.kind(), "signature");
        assert_eq!(error.input(), input);
    }
}

#[test]
fn algorithm_metadata_matches_fips_203_204() {
    let kem = [
        (KemAlgorithm::MlKem512, 1, 800, 768),
        (KemAlgorithm::MlKem768, 3, 1184, 1088),
        (KemAlgorithm::MlKem1024, 5, 1568, 1568),
    ];
    for (algorithm, level, encapsulation_key, ciphertext) in kem {
        assert_eq!(algorithm.security_level(), level);
        assert_eq!(algorithm.encapsulation_key_bytes(), encapsulation_key);
        assert_eq!(algorithm.ciphertext_bytes(), ciphertext);
        assert_eq!(algorithm.decapsulation_seed_bytes(), 64);
    }

    let dsa = [
        (SignatureAlgorithm::MlDsa44, 2, 1312, 2420),
        (SignatureAlgorithm::MlDsa65, 3, 1952, 3309),
        (SignatureAlgorithm::MlDsa87, 5, 2592, 4627),
    ];
    for (algorithm, level, verifying_key, signature) in dsa {
        assert_eq!(algorithm.security_level(), level);
        assert_eq!(algorithm.verifying_key_bytes(), verifying_key);
        assert_eq!(algorithm.signature_bytes(), signature);
        assert_eq!(algorithm.signing_seed_bytes(), 32);
    }
}

#[test]
fn parse_error_exposes_code_and_preserves_input() {
    let error = "kyber".parse::<KemAlgorithm>().expect_err("别名必须被拒绝");

    assert_eq!(error.code(), SecurityErrorCode::ParseAlgorithm);
    assert_eq!(error.error_code().as_str(), "SEC_PARSE_ALGORITHM");
    assert_eq!(error.input(), "kyber");
    assert_eq!(error.kind(), "kem");
    assert_eq!(error.to_string(), "未知 kem 算法 `kyber`");
}
