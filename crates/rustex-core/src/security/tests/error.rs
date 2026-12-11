//! 错误码、错误上下文与错误映射测试。

use crate::{
    error::{ErrorCode, ErrorCodeProvider},
    security::{SecurityError, SecurityErrorCode},
};

#[test]
fn error_codes_are_stable() {
    let cases = [
        (SecurityErrorCode::Randomness, "SEC_RANDOMNESS"),
        (SecurityErrorCode::InvalidKey, "SEC_INVALID_KEY"),
        (
            SecurityErrorCode::InvalidCiphertext,
            "SEC_INVALID_CIPHERTEXT",
        ),
        (SecurityErrorCode::InvalidSignature, "SEC_INVALID_SIGNATURE"),
        (
            SecurityErrorCode::AlgorithmMismatch,
            "SEC_ALGORITHM_MISMATCH",
        ),
        (
            SecurityErrorCode::InvalidContextLength,
            "SEC_INVALID_CONTEXT_LENGTH",
        ),
        (
            SecurityErrorCode::InvalidPublicKey,
            "SEC_INVALID_PUBLIC_KEY",
        ),
        (SecurityErrorCode::Signing, "SEC_SIGNING"),
        (SecurityErrorCode::Kdf, "SEC_KDF"),
        (SecurityErrorCode::ParseAlgorithm, "SEC_PARSE_ALGORITHM"),
    ];

    for (code, expected) in cases {
        assert_eq!(code.as_str(), expected);
        assert_eq!(code.to_string(), expected);
        assert_eq!(ErrorCode::from(code), ErrorCode::new(expected));
    }
}

#[test]
fn error_provider_matches_code() {
    for code in [
        SecurityErrorCode::Randomness,
        SecurityErrorCode::InvalidKey,
        SecurityErrorCode::InvalidCiphertext,
        SecurityErrorCode::InvalidSignature,
        SecurityErrorCode::AlgorithmMismatch,
        SecurityErrorCode::InvalidContextLength,
        SecurityErrorCode::InvalidPublicKey,
        SecurityErrorCode::Signing,
        SecurityErrorCode::Kdf,
        SecurityErrorCode::ParseAlgorithm,
    ] {
        assert_eq!(code.error_code(), ErrorCode::from(code));
    }
}

#[test]
fn errors_carry_length_context_without_secrets() {
    let error = SecurityError::InvalidKey {
        algorithm: "ml-kem-768",
        expected_bytes: 1184,
        actual_bytes: 10,
    };
    let text = error.to_string();

    assert_eq!(error.code(), SecurityErrorCode::InvalidKey);
    assert_eq!(error.error_code().as_str(), "SEC_INVALID_KEY");
    assert!(text.contains("ml-kem-768"));
    assert!(text.contains("1184"));
    assert!(text.contains("10"));

    let error = SecurityError::InvalidSignature {
        algorithm: "ml-dsa-65",
        expected_bytes: 3309,
        actual_bytes: 1,
    };
    assert_eq!(error.code(), SecurityErrorCode::InvalidSignature);
    assert!(error.to_string().contains("ml-dsa-65"));
    assert!(error.to_string().contains("3309"));
}

#[test]
fn algorithm_mismatch_reports_both_names() {
    let error = SecurityError::AlgorithmMismatch {
        expected: "ml-kem-512",
        actual: "ml-kem-1024",
    };

    assert_eq!(error.code(), SecurityErrorCode::AlgorithmMismatch);
    let text = error.to_string();
    assert!(text.contains("ml-kem-512"));
    assert!(text.contains("ml-kem-1024"));
}

#[test]
fn randomness_failure_is_structured() {
    let error = SecurityError::Randomness {
        source: getrandom::Error::new_custom(1),
    };

    assert_eq!(error.code(), SecurityErrorCode::Randomness);
    assert_eq!(error.error_code().as_str(), "SEC_RANDOMNESS");
    assert!(error.to_string().contains("随机数"));
}

#[test]
fn kdf_failure_is_structured() {
    let error = SecurityError::Kdf {
        source: hkdf::InvalidLength,
    };

    assert_eq!(error.code(), SecurityErrorCode::Kdf);
    assert_eq!(error.error_code().as_str(), "SEC_KDF");
    assert!(error.to_string().contains("派生"));
}

#[test]
fn errors_do_not_include_secret_material() {
    let secret_pattern = "5a5a5a5a5a5a5a5a";
    let error = SecurityError::InvalidKey {
        algorithm: "ml-kem-768",
        expected_bytes: 1184,
        actual_bytes: 32,
    };
    let rendered = format!("{error} {error:?}");

    assert!(!rendered.contains(secret_pattern));
    assert!(!rendered.to_ascii_lowercase().contains("secret="));
}

#[test]
fn invalid_inputs_do_not_partially_succeed() {
    let error = SecurityError::InvalidCiphertext {
        algorithm: "ml-kem-768",
        expected_bytes: 1088,
        actual_bytes: 0,
    };

    assert_eq!(error.code(), SecurityErrorCode::InvalidCiphertext);
    assert_eq!(
        error.to_string(),
        "密文长度非法（algorithm=ml-kem-768, expected_bytes=1088, actual_bytes=0）"
    );
}
