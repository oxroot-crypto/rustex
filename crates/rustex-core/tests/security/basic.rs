//! 安全模块公共 API 全链路测试。

use rustex_core::security::{
    HYBRID_CIPHERTEXT_BYTES, HYBRID_ENCAPSULATION_KEY_BYTES, HYBRID_SECRET_KEY_BYTES,
    HybridCiphertext, HybridEncapsulationKey, HybridKeyPair, KemAlgorithm, MlDsaSignature,
    MlDsaSigningKey, MlDsaVerifyingKey, MlKemCiphertext, MlKemEncapsulationKey, MlKemKeyPair,
    SecurityErrorCode, SignatureAlgorithm,
};

use crate::support::{assert_error_code, dsa_seed, hybrid_seed, kem_seed};

#[test]
fn algorithm_parsing_drives_key_generation() {
    let kem_cases = [
        ("ml-kem-512", KemAlgorithm::MlKem512),
        ("ML-KEM-768", KemAlgorithm::MlKem768),
        ("  ml-kem-1024\t", KemAlgorithm::MlKem1024),
    ];
    for (name, expected) in kem_cases {
        let algorithm = name.parse::<KemAlgorithm>().expect("合法名称必须解析");
        assert_eq!(algorithm, expected);
        let keypair =
            MlKemKeyPair::from_seed(algorithm, &kem_seed(0x21)).expect("固定种子必须构造成功");
        assert_eq!(keypair.algorithm(), expected);
    }

    let dsa_cases = [
        ("ml-dsa-44", SignatureAlgorithm::MlDsa44),
        ("ML-DSA-65", SignatureAlgorithm::MlDsa65),
        ("  ml-dsa-87\t", SignatureAlgorithm::MlDsa87),
    ];
    for (name, expected) in dsa_cases {
        let algorithm = name
            .parse::<SignatureAlgorithm>()
            .expect("合法名称必须解析");
        assert_eq!(algorithm, expected);
        let signing_key =
            MlDsaSigningKey::from_seed(algorithm, &dsa_seed(0x22)).expect("固定种子必须构造成功");
        assert_eq!(signing_key.algorithm(), expected);
    }
}

#[test]
fn ml_kem_end_to_end_for_all_parameter_sets() {
    for algorithm in KemAlgorithm::ALL {
        let keypair =
            MlKemKeyPair::from_seed(algorithm, &kem_seed(0x31)).expect("固定种子必须构造成功");
        let (ciphertext, sender_secret) = keypair
            .encapsulation_key()
            .encapsulate()
            .expect("随机源应可用");
        let receiver_secret = keypair
            .decapsulation_key()
            .decapsulate(&ciphertext)
            .expect("同算法密文必须可解封装");

        assert_eq!(
            sender_secret.expose_secret(),
            receiver_secret.expose_secret()
        );
        assert_eq!(
            keypair.encapsulation_key().to_bytes().len(),
            algorithm.encapsulation_key_bytes()
        );
        assert_eq!(ciphertext.to_bytes().len(), algorithm.ciphertext_bytes());
    }
}

#[test]
fn ml_kem_serialization_round_trip_for_all_parameter_sets() {
    for algorithm in KemAlgorithm::ALL {
        let keypair =
            MlKemKeyPair::from_seed(algorithm, &kem_seed(0x32)).expect("固定种子必须构造成功");
        let seed = keypair.decapsulation_key().to_seed();
        let restored =
            MlKemKeyPair::from_seed(algorithm, seed.expose_secret()).expect("种子应可恢复");
        assert_eq!(
            restored.encapsulation_key().to_bytes(),
            keypair.encapsulation_key().to_bytes()
        );

        let encapsulation_key_bytes = keypair.encapsulation_key().to_bytes();
        let encapsulation_key =
            MlKemEncapsulationKey::from_bytes(algorithm, &encapsulation_key_bytes)
                .expect("封装密钥应可恢复");
        let (ciphertext, sender_secret) = encapsulation_key.encapsulate().expect("随机源应可用");
        let ciphertext_bytes = ciphertext.to_bytes();
        let ciphertext =
            MlKemCiphertext::from_bytes(algorithm, &ciphertext_bytes).expect("密文应可恢复");
        let receiver_secret = restored
            .decapsulation_key()
            .decapsulate(&ciphertext)
            .expect("恢复后的密钥应可解封装");
        assert_eq!(
            sender_secret.expose_secret(),
            receiver_secret.expose_secret()
        );
    }
}

#[test]
fn ml_dsa_end_to_end_for_all_parameter_sets() {
    for algorithm in SignatureAlgorithm::ALL {
        let signing_key =
            MlDsaSigningKey::from_seed(algorithm, &dsa_seed(0x41)).expect("固定种子必须构造成功");
        let verifying_key = signing_key.verifying_key();
        let signature = signing_key.sign(b"end to end").expect("签名应成功");

        assert!(verifying_key.verify(b"end to end", &signature));
        assert!(!verifying_key.verify(b"other", &signature));
        assert_eq!(signature.to_bytes().len(), algorithm.signature_bytes());
    }
}

#[test]
fn ml_dsa_serialization_round_trip_for_all_parameter_sets() {
    for algorithm in SignatureAlgorithm::ALL {
        let signing_key =
            MlDsaSigningKey::from_seed(algorithm, &dsa_seed(0x42)).expect("固定种子必须构造成功");
        let signature = signing_key.sign(b"serialized").expect("签名应成功");

        let seed = signing_key.to_seed();
        let restored_signing =
            MlDsaSigningKey::from_seed(algorithm, seed.expose_secret()).expect("种子应可恢复");
        let verifying_bytes = signing_key.verifying_key().to_bytes();
        let restored_verifying =
            MlDsaVerifyingKey::from_bytes(algorithm, &verifying_bytes).expect("验证密钥应可恢复");
        let signature_bytes = signature.to_bytes();
        let restored_signature =
            MlDsaSignature::from_bytes(algorithm, &signature_bytes).expect("签名应可恢复");

        assert_eq!(restored_signing.verifying_key().to_bytes(), verifying_bytes);
        assert!(restored_verifying.verify(b"serialized", &restored_signature));
    }
}

#[test]
fn hybrid_end_to_end_and_serialization_round_trip() {
    let keypair = HybridKeyPair::from_seed(&hybrid_seed(0x51)).expect("固定种子必须构造成功");
    let secret_seed = keypair.secret_key().to_seed();
    assert_eq!(secret_seed.expose_secret().len(), HYBRID_SECRET_KEY_BYTES);

    let restored = HybridKeyPair::from_seed(secret_seed.expose_secret()).expect("种子应可恢复");
    let encapsulation_key_bytes = keypair.encapsulation_key().to_bytes();
    assert_eq!(
        encapsulation_key_bytes.len(),
        HYBRID_ENCAPSULATION_KEY_BYTES
    );
    let encapsulation_key =
        HybridEncapsulationKey::from_bytes(&encapsulation_key_bytes).expect("封装密钥应可恢复");

    let (ciphertext, sender_secret) = encapsulation_key.encapsulate().expect("随机源应可用");
    let ciphertext_bytes = ciphertext.to_bytes();
    assert_eq!(ciphertext_bytes.len(), HYBRID_CIPHERTEXT_BYTES);
    let ciphertext = HybridCiphertext::from_bytes(&ciphertext_bytes).expect("密文应可恢复");
    let receiver_secret = restored
        .secret_key()
        .decapsulate(&ciphertext)
        .expect("恢复后的私钥应可解封装");
    assert_eq!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
}

#[test]
fn context_boundary_255_is_accepted_and_256_is_rejected() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &dsa_seed(0x61))
        .expect("固定种子必须构造成功");
    let context = vec![0x5Au8; 255];
    let signature = signing_key
        .sign_with_context(b"message", &context)
        .expect("255 字节上下文合法");
    assert!(
        signing_key
            .verifying_key()
            .verify_with_context(b"message", &context, &signature)
            .expect("255 字节上下文合法")
    );

    let too_long = vec![0x5Au8; 256];
    let error = signing_key
        .sign_with_context(b"message", &too_long)
        .expect_err("256 字节上下文必须被拒绝");
    assert_error_code(&error, SecurityErrorCode::InvalidContextLength);
    let error = signing_key
        .verifying_key()
        .verify_with_context(b"message", &too_long, &signature)
        .expect_err("256 字节上下文必须被拒绝");
    assert_error_code(&error, SecurityErrorCode::InvalidContextLength);
}

#[test]
fn signatures_are_bound_to_context() {
    let signing_key = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa87, &dsa_seed(0x62))
        .expect("固定种子必须构造成功");
    let signature = signing_key
        .sign_with_context(b"message", b"context-a")
        .expect("签名应成功");
    let verifying_key = signing_key.verifying_key();

    assert!(
        verifying_key
            .verify_with_context(b"message", b"context-a", &signature)
            .expect("合法上下文")
    );
    assert!(
        !verifying_key
            .verify_with_context(b"message", b"context-b", &signature)
            .expect("合法上下文")
    );
    assert!(!verifying_key.verify(b"message", &signature));
}

#[test]
fn algorithm_mismatch_is_rejected() {
    let keypair = MlKemKeyPair::from_seed(KemAlgorithm::MlKem512, &kem_seed(0x71))
        .expect("固定种子必须构造成功");
    let other = MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &kem_seed(0x72))
        .expect("固定种子必须构造成功");
    let (ciphertext, _) = other
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");

    let error = keypair
        .decapsulation_key()
        .decapsulate(&ciphertext)
        .expect_err("跨算法密文必须被拒绝");
    assert_error_code(&error, SecurityErrorCode::AlgorithmMismatch);
}

#[test]
fn non_contributory_x25519_inputs_are_rejected() {
    let keypair = HybridKeyPair::from_seed(&hybrid_seed(0x81)).expect("固定种子必须构造成功");

    let mut encoded_key = keypair.encapsulation_key().to_bytes();
    encoded_key[HYBRID_ENCAPSULATION_KEY_BYTES - 32..].fill(0);
    let key = HybridEncapsulationKey::from_bytes(&encoded_key).expect("长度合法");
    let error = key.encapsulate().expect_err("全零公钥必须被拒绝");
    assert_error_code(&error, SecurityErrorCode::InvalidPublicKey);

    let (ciphertext, _) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let mut encoded_ciphertext = ciphertext.to_bytes();
    encoded_ciphertext[HYBRID_CIPHERTEXT_BYTES - 32..].fill(0);
    let ciphertext = HybridCiphertext::from_bytes(&encoded_ciphertext).expect("长度合法");
    let error = keypair
        .secret_key()
        .decapsulate(&ciphertext)
        .expect_err("全零临时公钥必须被拒绝");
    assert_error_code(&error, SecurityErrorCode::InvalidPublicKey);
}
