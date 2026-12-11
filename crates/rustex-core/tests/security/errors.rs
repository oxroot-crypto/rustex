//! 安全模块错误路径与边界测试。

use rustex_core::security::{
    HYBRID_CIPHERTEXT_BYTES, HYBRID_ENCAPSULATION_KEY_BYTES, HybridCiphertext,
    HybridEncapsulationKey, HybridKeyPair, KemAlgorithm, MlDsaSignature, MlDsaSigningKey,
    MlDsaVerifyingKey, MlKemCiphertext, MlKemEncapsulationKey, MlKemKeyPair, SecurityErrorCode,
    SignatureAlgorithm,
};

use crate::support::{assert_error_code, dsa_seed, hybrid_seed, kem_seed};

#[test]
fn length_boundaries_are_rejected_with_context() {
    for algorithm in KemAlgorithm::ALL {
        let seed_expected = algorithm.decapsulation_seed_bytes();
        for actual in [0, seed_expected - 1, seed_expected + 1] {
            let error = MlKemKeyPair::from_seed(algorithm, &vec![0u8; actual])
                .expect_err("错误种子长度必须被拒绝");
            assert_error_code(&error, SecurityErrorCode::InvalidKey);
            let text = error.to_string();
            assert!(text.contains(algorithm.as_str()));
            assert!(text.contains(&actual.to_string()));
        }

        let key_expected = algorithm.encapsulation_key_bytes();
        for actual in [0, key_expected - 1, key_expected + 1] {
            let error = MlKemEncapsulationKey::from_bytes(algorithm, &vec![0u8; actual])
                .expect_err("错误封装密钥长度必须被拒绝");
            assert_error_code(&error, SecurityErrorCode::InvalidKey);
        }

        let ciphertext_expected = algorithm.ciphertext_bytes();
        for actual in [0, ciphertext_expected - 1, ciphertext_expected + 1] {
            let error = MlKemCiphertext::from_bytes(algorithm, &vec![0u8; actual])
                .expect_err("错误密文长度必须被拒绝");
            assert_error_code(&error, SecurityErrorCode::InvalidCiphertext);
        }
    }

    for algorithm in SignatureAlgorithm::ALL {
        let seed_expected = algorithm.signing_seed_bytes();
        for actual in [0, seed_expected - 1, seed_expected + 1] {
            let error = MlDsaSigningKey::from_seed(algorithm, &vec![0u8; actual])
                .expect_err("错误种子长度必须被拒绝");
            assert_error_code(&error, SecurityErrorCode::InvalidKey);
        }

        let key_expected = algorithm.verifying_key_bytes();
        for actual in [0, key_expected - 1, key_expected + 1] {
            let error = MlDsaVerifyingKey::from_bytes(algorithm, &vec![0u8; actual])
                .expect_err("错误验证密钥长度必须被拒绝");
            assert_error_code(&error, SecurityErrorCode::InvalidKey);
        }

        let signature_expected = algorithm.signature_bytes();
        for actual in [0, signature_expected - 1, signature_expected + 1] {
            let error = MlDsaSignature::from_bytes(algorithm, &vec![0u8; actual])
                .expect_err("错误签名长度必须被拒绝");
            assert_error_code(&error, SecurityErrorCode::InvalidSignature);
        }
    }

    for actual in [
        0,
        HYBRID_ENCAPSULATION_KEY_BYTES - 1,
        HYBRID_ENCAPSULATION_KEY_BYTES + 1,
    ] {
        let error = HybridEncapsulationKey::from_bytes(&vec![0u8; actual])
            .expect_err("错误混合封装密钥长度必须被拒绝");
        assert_error_code(&error, SecurityErrorCode::InvalidKey);
    }
    for actual in [0, HYBRID_CIPHERTEXT_BYTES - 1, HYBRID_CIPHERTEXT_BYTES + 1] {
        let error = HybridCiphertext::from_bytes(&vec![0u8; actual])
            .expect_err("错误混合密文长度必须被拒绝");
        assert_error_code(&error, SecurityErrorCode::InvalidCiphertext);
    }
}

#[test]
fn tampered_signatures_and_ciphertexts_never_panic() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &dsa_seed(0xA1))
        .expect("固定种子必须构造成功");
    let signature = signing_key.sign(b"message").expect("签名应成功");
    let mut signature_bytes = signature.to_bytes();
    let last = signature_bytes.len() - 1;
    signature_bytes[last] ^= 0x80;
    let tampered = MlDsaSignature::from_bytes(SignatureAlgorithm::MlDsa65, &signature_bytes)
        .expect("长度合法");
    assert!(!signing_key.verifying_key().verify(b"message", &tampered));
    assert!(
        !signing_key
            .verifying_key()
            .verify_bytes(b"message", &[0u8; 1])
    );
    assert!(
        !signing_key
            .verifying_key()
            .verify_bytes(b"message", &vec![0xFFu8; signature_bytes.len()])
    );

    let keypair = MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &kem_seed(0xA2))
        .expect("固定种子必须构造成功");
    let (ciphertext, sender_secret) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let mut ciphertext_bytes = ciphertext.to_bytes();
    ciphertext_bytes[0] ^= 0x01;
    let tampered =
        MlKemCiphertext::from_bytes(KemAlgorithm::MlKem768, &ciphertext_bytes).expect("长度合法");
    let receiver_secret = keypair
        .decapsulation_key()
        .decapsulate(&tampered)
        .expect("ML-KEM 隐式拒绝不 panic");
    assert_ne!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
}

#[test]
fn debug_and_errors_never_reveal_secrets() {
    let keypair = MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &kem_seed(0xAB))
        .expect("固定种子必须构造成功");
    let debug = format!("{:?}", keypair.decapsulation_key());
    assert_eq!(debug, "MlKemDecapsulationKey { algorithm: MlKem768, .. }");

    let seed = keypair.decapsulation_key().to_seed();
    assert_eq!(
        format!("{seed:?}"),
        "SecretBytes { len: 64, bytes: \"[REDACTED]\" }"
    );

    let dsa = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa44, &dsa_seed(0xCD))
        .expect("固定种子必须构造成功");
    let debug = format!("{dsa:?}");
    assert!(debug.contains("MlDsaSigningKey"));
    assert!(!debug.contains("205"));

    let hybrid = HybridKeyPair::from_seed(&hybrid_seed(0xEF)).expect("固定种子必须构造成功");
    let debug = format!("{:?}", hybrid.secret_key());
    assert!(debug.contains("HybridSecretKey"));
    assert!(!debug.contains("239"));

    let error = MlKemCiphertext::from_bytes(KemAlgorithm::MlKem768, &[0u8; 1])
        .expect_err("短密文必须被拒绝");
    let rendered = format!("{error} {error:?}");
    assert!(!rendered.to_ascii_lowercase().contains("secret"));
}

#[test]
fn signature_verification_failures_are_explicit_false() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa44, &dsa_seed(0xB1))
        .expect("固定种子必须构造成功");
    let verifying_key = signing_key.verifying_key();
    let signature = signing_key.sign(b"ok").expect("签名应成功");

    assert!(verifying_key.verify(b"ok", &signature));
    assert!(!verifying_key.verify(b"not ok", &signature));
    assert!(!verifying_key.verify_bytes(b"ok", &[]));
    assert!(!verifying_key.verify_bytes(b"ok", &[0u8; 1]));
}
