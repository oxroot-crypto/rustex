//! ML-DSA 功能、上下文与序列化测试。

use crate::security::{
    MlDsaSignature, MlDsaSigningKey, MlDsaVerifyingKey, SecurityErrorCode, SignatureAlgorithm,
};

fn seed(byte: u8) -> [u8; 32] {
    [byte; 32]
}

#[test]
fn dsa_sign_verify_round_trip_for_every_parameter_set() {
    for algorithm in SignatureAlgorithm::ALL {
        let signing_key =
            MlDsaSigningKey::from_seed(algorithm, &seed(0x42)).expect("固定种子必须构造成功");
        let verifying_key = signing_key.verifying_key();
        let signature = signing_key
            .sign(b"hello post-quantum world")
            .expect("签名应成功");

        assert_eq!(signing_key.algorithm(), algorithm);
        assert_eq!(verifying_key.algorithm(), algorithm);
        assert_eq!(signature.algorithm(), algorithm);
        assert_eq!(signature.to_bytes().len(), algorithm.signature_bytes());
        assert!(verifying_key.verify(b"hello post-quantum world", &signature));
    }
}

#[test]
fn dsa_deterministic_signature_is_stable() {
    for algorithm in SignatureAlgorithm::ALL {
        let signing_key =
            MlDsaSigningKey::from_seed(algorithm, &seed(1)).expect("固定种子必须构造成功");
        let first = signing_key.sign(b"same message").expect("签名应成功");
        let second = signing_key.sign(b"same message").expect("签名应成功");

        assert_eq!(first.to_bytes(), second.to_bytes());
    }
}

#[test]
fn dsa_rejects_wrong_message_and_key() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(2))
        .expect("固定种子必须构造成功");
    let other_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(3))
        .expect("固定种子必须构造成功");
    let signature = signing_key.sign(b"original").expect("签名应成功");

    assert!(!signing_key.verifying_key().verify(b"tampered", &signature));
    assert!(!other_key.verifying_key().verify(b"original", &signature));
}

#[test]
fn dsa_rejects_tampered_signature() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa44, &seed(4))
        .expect("固定种子必须构造成功");
    let signature = signing_key.sign(b"message").expect("签名应成功");
    let mut bytes = signature.to_bytes();
    let last = bytes.len() - 1;
    bytes[last] ^= 0x01;
    let tampered =
        MlDsaSignature::from_bytes(SignatureAlgorithm::MlDsa44, &bytes).expect("长度仍合法");

    assert!(!signing_key.verifying_key().verify(b"message", &tampered));
}

#[test]
fn dsa_context_is_bound() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(5))
        .expect("固定种子必须构造成功");
    let signature = signing_key
        .sign_with_context(b"message", b"rustex/v1")
        .expect("合法上下文应可签名");

    assert!(
        signing_key
            .verifying_key()
            .verify_with_context(b"message", b"rustex/v1", &signature)
            .expect("合法上下文应可验签")
    );
    assert!(
        !signing_key
            .verifying_key()
            .verify_with_context(b"message", b"rustex/v2", &signature)
            .expect("合法上下文应可验签")
    );
    assert!(!signing_key.verifying_key().verify(b"message", &signature));
}

#[test]
fn dsa_context_length_boundary() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa44, &seed(6))
        .expect("固定种子必须构造成功");
    let context = vec![0xA5u8; 255];
    let signature = signing_key
        .sign_with_context(b"message", &context)
        .expect("255 字节上下文合法");
    let verifying_key = signing_key.verifying_key();

    assert!(
        verifying_key
            .verify_with_context(b"message", &context, &signature)
            .expect("255 字节上下文合法")
    );

    let too_long = vec![0xA5u8; 256];
    let sign_error = signing_key
        .sign_with_context(b"message", &too_long)
        .expect_err("256 字节上下文必须被拒绝");
    assert_eq!(sign_error.code(), SecurityErrorCode::InvalidContextLength);
    assert!(sign_error.to_string().contains("256"));

    let verify_error = verifying_key
        .verify_with_context(b"message", &too_long, &signature)
        .expect_err("256 字节上下文必须被拒绝");
    assert_eq!(verify_error.code(), SecurityErrorCode::InvalidContextLength);
}

#[test]
fn dsa_seed_and_key_serialization_round_trip() {
    for algorithm in SignatureAlgorithm::ALL {
        let signing_key =
            MlDsaSigningKey::from_seed(algorithm, &seed(7)).expect("固定种子必须构造成功");
        let signature = signing_key.sign(b"serialized").expect("签名应成功");

        let seed_bytes = signing_key.to_seed();
        let restored_signing = MlDsaSigningKey::from_seed(algorithm, seed_bytes.expose_secret())
            .expect("种子长度正确时必须恢复");
        assert_eq!(
            restored_signing.verifying_key().to_bytes(),
            signing_key.verifying_key().to_bytes()
        );

        let verifying_bytes = signing_key.verifying_key().to_bytes();
        let restored_verifying =
            MlDsaVerifyingKey::from_bytes(algorithm, &verifying_bytes).expect("验证密钥应可恢复");
        assert_eq!(restored_verifying.to_bytes(), verifying_bytes);
        assert!(restored_verifying.verify(b"serialized", &signature));

        let signature_bytes = signature.to_bytes();
        let restored_signature =
            MlDsaSignature::from_bytes(algorithm, &signature_bytes).expect("签名应可恢复");
        assert_eq!(restored_signature.to_bytes(), signature_bytes);
        assert!(restored_verifying.verify(b"serialized", &restored_signature));
    }
}

#[test]
fn dsa_signing_key_verifying_key_matches_serialized() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa87, &seed(8))
        .expect("固定种子必须构造成功");
    let verifying_key = signing_key.verifying_key();
    let restored =
        MlDsaVerifyingKey::from_bytes(SignatureAlgorithm::MlDsa87, &verifying_key.to_bytes())
            .expect("验证密钥应可恢复");

    assert_eq!(restored, verifying_key);
    let signature = signing_key.sign(b"equality").expect("签名应成功");
    assert!(restored.verify(b"equality", &signature));
}

#[test]
fn dsa_rejects_wrong_seed_lengths() {
    for algorithm in SignatureAlgorithm::ALL {
        let expected = algorithm.signing_seed_bytes();
        for actual in [0, expected - 1, expected + 1] {
            let error = MlDsaSigningKey::from_seed(algorithm, &vec![0u8; actual])
                .expect_err("错误种子长度必须被拒绝");
            assert_eq!(error.code(), SecurityErrorCode::InvalidKey);
            assert!(error.to_string().contains(&actual.to_string()));
        }
    }
}

#[test]
fn dsa_rejects_wrong_verifying_key_lengths() {
    for algorithm in SignatureAlgorithm::ALL {
        let expected = algorithm.verifying_key_bytes();
        for actual in [0, expected - 1, expected + 1] {
            let error = MlDsaVerifyingKey::from_bytes(algorithm, &vec![0u8; actual])
                .expect_err("错误验证密钥长度必须被拒绝");
            assert_eq!(error.code(), SecurityErrorCode::InvalidKey);
        }
    }
}

#[test]
fn dsa_verification_returns_false_for_malformed_signature() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(9))
        .expect("固定种子必须构造成功");
    let verifying_key = signing_key.verifying_key();
    let expected = SignatureAlgorithm::MlDsa65.signature_bytes();

    for actual in [0, expected - 1, expected + 1] {
        let bytes = vec![0u8; actual];
        assert!(!verifying_key.verify_bytes(b"message", &bytes));
        assert!(
            !verifying_key
                .verify_bytes_with_context(b"message", b"", &bytes)
                .expect("空上下文合法")
        );
    }
    assert!(!verifying_key.verify_bytes(b"message", &vec![0u8; expected]));
    assert!(!verifying_key.verify_bytes(b"message", &vec![0xFFu8; expected]));
}

#[test]
fn dsa_signature_lengths_match_fips() {
    for algorithm in SignatureAlgorithm::ALL {
        let signing_key =
            MlDsaSigningKey::from_seed(algorithm, &seed(0x0A)).expect("固定种子必须构造成功");
        let signature = signing_key.sign(b"length").expect("签名应成功");
        assert_eq!(signature.to_bytes().len(), algorithm.signature_bytes());
        assert_eq!(
            signing_key.verifying_key().to_bytes().len(),
            algorithm.verifying_key_bytes()
        );
    }
}

#[test]
fn dsa_rejects_signature_from_other_algorithm() {
    let key44 = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa44, &seed(0x0B))
        .expect("固定种子必须构造成功");
    let key65 = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(0x0C))
        .expect("固定种子必须构造成功");
    let signature = key65.sign(b"message").expect("签名应成功");

    assert!(!key44.verifying_key().verify(b"message", &signature));
}

#[test]
fn dsa_signature_debug_is_stable() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(0x0D))
        .expect("固定种子必须构造成功");
    let signature = signing_key.sign(b"debug").expect("签名应成功");

    let rendered = format!("{signature:?}");
    assert!(rendered.contains("MlDsaSignature"), "{rendered}");
    assert!(rendered.contains("algorithm"), "{rendered}");
    assert!(rendered.contains("len"), "{rendered}");
}

#[test]
fn dsa_verify_bytes_accepts_valid_signature() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(0x0E))
        .expect("固定种子必须构造成功");
    let signature = signing_key.sign(b"verify-bytes").expect("签名应成功");
    let bytes = signature.to_bytes();
    let verifying_key = signing_key.verifying_key();

    assert!(verifying_key.verify_bytes(b"verify-bytes", &bytes));
    assert!(!verifying_key.verify_bytes(b"tampered", &bytes));
}

#[test]
fn dsa_verify_bytes_with_context_accepts_boundary_context() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(0x0F))
        .expect("固定种子必须构造成功");
    let context = [0x42u8; 255];
    let signature = signing_key
        .sign_with_context(b"context", &context)
        .expect("签名应成功");
    let bytes = signature.to_bytes();
    let verifying_key = signing_key.verifying_key();

    assert!(
        verifying_key
            .verify_bytes_with_context(b"context", &context, &bytes)
            .expect("255 字节上下文合法")
    );

    let too_long = [0x42u8; 256];
    let error = verifying_key
        .verify_bytes_with_context(b"context", &too_long, &bytes)
        .expect_err("256 字节上下文必须被拒绝");
    assert_eq!(error.code(), SecurityErrorCode::InvalidContextLength);
}

#[test]
fn dsa_verifying_key_debug_is_stable() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &seed(0x10))
        .expect("固定种子必须构造成功");
    let rendered = format!("{:?}", signing_key.verifying_key());

    assert!(rendered.contains("MlDsaVerifyingKey"), "{rendered}");
    assert!(rendered.contains("algorithm"), "{rendered}");
    assert!(rendered.contains("len"), "{rendered}");
}

#[test]
fn public_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<MlDsaSigningKey>();
    assert_send_sync::<MlDsaVerifyingKey>();
    assert_send_sync::<MlDsaSignature>();
}
