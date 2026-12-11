//! ML-KEM 功能、序列化与边界测试。

use crate::security::{
    KemAlgorithm, MlKemCiphertext, MlKemEncapsulationKey, MlKemKeyPair, SecurityError,
    SecurityErrorCode,
};

fn seed(byte: u8) -> [u8; 64] {
    [byte; 64]
}

#[test]
fn kem_round_trip_for_every_parameter_set() {
    for algorithm in KemAlgorithm::ALL {
        let keypair =
            MlKemKeyPair::from_seed(algorithm, &seed(0x42)).expect("固定种子必须构造成功");
        assert_eq!(keypair.algorithm(), algorithm);
        assert_eq!(
            keypair.encapsulation_key().to_bytes().len(),
            algorithm.encapsulation_key_bytes()
        );

        let (ciphertext, sender_secret) = keypair
            .encapsulation_key()
            .encapsulate()
            .expect("操作系统随机源应可用");
        assert_eq!(ciphertext.algorithm(), algorithm);
        assert_eq!(ciphertext.to_bytes().len(), algorithm.ciphertext_bytes());

        let receiver_secret = keypair
            .decapsulation_key()
            .decapsulate(&ciphertext)
            .expect("同算法密文必须可解封装");
        assert_eq!(
            sender_secret.expose_secret(),
            receiver_secret.expose_secret()
        );
    }
}

#[test]
fn kem_keypair_is_deterministic_from_seed() {
    for algorithm in KemAlgorithm::ALL {
        let first = MlKemKeyPair::from_seed(algorithm, &seed(1)).expect("固定种子必须构造成功");
        let second = MlKemKeyPair::from_seed(algorithm, &seed(1)).expect("固定种子必须构造成功");
        let different = MlKemKeyPair::from_seed(algorithm, &seed(2)).expect("固定种子必须构造成功");

        assert_eq!(
            first.encapsulation_key().to_bytes(),
            second.encapsulation_key().to_bytes()
        );
        assert_ne!(
            first.encapsulation_key().to_bytes(),
            different.encapsulation_key().to_bytes()
        );
        assert_eq!(
            first.decapsulation_key().to_seed().expose_secret(),
            second.decapsulation_key().to_seed().expose_secret()
        );
    }
}

#[test]
fn kem_seed_and_key_serialization_round_trip() {
    for algorithm in KemAlgorithm::ALL {
        let keypair = MlKemKeyPair::from_seed(algorithm, &seed(7)).expect("固定种子必须构造成功");
        let seed_bytes = keypair.decapsulation_key().to_seed();
        let restored = MlKemKeyPair::from_seed(algorithm, seed_bytes.expose_secret())
            .expect("种子长度正确时必须恢复");

        assert_eq!(
            restored.encapsulation_key().to_bytes(),
            keypair.encapsulation_key().to_bytes()
        );

        let encoded = keypair.encapsulation_key().to_bytes();
        let restored_key =
            MlKemEncapsulationKey::from_bytes(algorithm, &encoded).expect("封装密钥应可恢复");
        assert_eq!(restored_key.to_bytes(), encoded);

        let (ciphertext, sender_secret) = restored_key.encapsulate().expect("随机源应可用");
        let receiver_secret = keypair
            .decapsulation_key()
            .decapsulate(&ciphertext)
            .expect("恢复的密钥应可解封装");
        assert_eq!(
            sender_secret.expose_secret(),
            receiver_secret.expose_secret()
        );
    }
}

#[test]
fn kem_ciphertext_serialization_round_trip() {
    let keypair =
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &seed(9)).expect("固定种子必须构造成功");
    let (ciphertext, sender_secret) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let encoded = ciphertext.to_bytes();
    let restored =
        MlKemCiphertext::from_bytes(KemAlgorithm::MlKem768, &encoded).expect("密文应可恢复");

    assert_eq!(restored.to_bytes(), encoded);
    let receiver_secret = keypair
        .decapsulation_key()
        .decapsulate(&restored)
        .expect("恢复的密文应可解封装");
    assert_eq!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
}

#[test]
fn kem_rejects_wrong_seed_lengths() {
    for algorithm in KemAlgorithm::ALL {
        let expected = algorithm.decapsulation_seed_bytes();
        for actual in [0, expected - 1, expected + 1] {
            let error = MlKemKeyPair::from_seed(algorithm, &vec![0u8; actual])
                .expect_err("错误种子长度必须被拒绝");
            assert_eq!(error.code(), SecurityErrorCode::InvalidKey);
            assert_eq!(
                error.to_string(),
                format!(
                    "密钥长度非法（algorithm={}, expected_bytes={expected}, actual_bytes={actual}）",
                    algorithm.as_str()
                )
            );
        }
    }
}

#[test]
fn kem_rejects_wrong_encapsulation_key_lengths() {
    for algorithm in KemAlgorithm::ALL {
        let expected = algorithm.encapsulation_key_bytes();
        for actual in [0, expected - 1, expected + 1] {
            let error = MlKemEncapsulationKey::from_bytes(algorithm, &vec![0u8; actual])
                .expect_err("错误封装密钥长度必须被拒绝");
            assert_eq!(error.code(), SecurityErrorCode::InvalidKey);
            assert!(error.to_string().contains(&actual.to_string()));
        }
    }
}

#[test]
fn kem_rejects_wrong_ciphertext_lengths() {
    for algorithm in KemAlgorithm::ALL {
        let expected = algorithm.ciphertext_bytes();
        for actual in [0, expected - 1, expected + 1] {
            let error = MlKemCiphertext::from_bytes(algorithm, &vec![0u8; actual])
                .expect_err("错误密文长度必须被拒绝");
            assert_eq!(error.code(), SecurityErrorCode::InvalidCiphertext);
            assert!(error.to_string().contains(&actual.to_string()));
        }
    }
}

#[test]
fn kem_rejects_algorithm_mismatch() {
    let keypair =
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem512, &seed(3)).expect("固定种子必须构造成功");
    let other =
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &seed(4)).expect("固定种子必须构造成功");
    let (ciphertext, _) = other
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");

    let error = keypair
        .decapsulation_key()
        .decapsulate(&ciphertext)
        .expect_err("跨算法密文必须被拒绝");
    assert_eq!(error.code(), SecurityErrorCode::AlgorithmMismatch);
    let text = error.to_string();
    assert!(text.contains("ml-kem-512"));
    assert!(text.contains("ml-kem-768"));
}

#[test]
fn kem_tampered_ciphertext_does_not_recover_shared_secret() {
    let keypair =
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &seed(5)).expect("固定种子必须构造成功");
    let (ciphertext, sender_secret) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let mut encoded = ciphertext.to_bytes();
    let last = encoded.len() - 1;
    encoded[last] ^= 0x01;
    let tampered =
        MlKemCiphertext::from_bytes(KemAlgorithm::MlKem768, &encoded).expect("长度仍合法");

    let receiver_secret = keypair
        .decapsulation_key()
        .decapsulate(&tampered)
        .expect("ML-KEM 隐式拒绝应返回伪随机秘密");
    assert_ne!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
}

#[test]
fn kem_ciphertext_debug_is_stable() {
    let keypair =
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &seed(6)).expect("固定种子必须构造成功");
    let (ciphertext, _) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");

    let rendered = format!("{ciphertext:?}");
    assert!(rendered.contains("MlKemCiphertext"), "{rendered}");
    assert!(rendered.contains("algorithm"), "{rendered}");
    assert!(rendered.contains("len"), "{rendered}");
}

#[test]
fn kem_encapsulation_key_debug_is_stable() {
    let keypair =
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &seed(7)).expect("固定种子必须构造成功");
    let rendered = format!("{:?}", keypair.encapsulation_key());

    assert!(rendered.contains("MlKemEncapsulationKey"), "{rendered}");
    assert!(rendered.contains("algorithm"), "{rendered}");
    assert!(rendered.contains("len"), "{rendered}");
}

#[test]
fn kem_key_pair_debug_is_stable() {
    let keypair =
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &seed(8)).expect("固定种子必须构造成功");
    let rendered = format!("{keypair:?}");

    assert!(rendered.contains("MlKemKeyPair"), "{rendered}");
    assert!(rendered.contains("algorithm"), "{rendered}");
}

#[test]
fn kem_encapsulation_keys_differ_for_different_seeds() {
    let first = MlKemKeyPair::from_seed(KemAlgorithm::MlKem1024, &seed(0x10))
        .expect("固定种子必须构造成功");
    let second = MlKemKeyPair::from_seed(KemAlgorithm::MlKem1024, &seed(0x11))
        .expect("固定种子必须构造成功");

    assert_ne!(
        first.encapsulation_key().to_bytes(),
        second.encapsulation_key().to_bytes()
    );
}

#[test]
fn invalid_inputs_do_not_mutate_or_partially_succeed() {
    let keypair =
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &seed(0x20)).expect("固定种子必须构造成功");
    let original = keypair.encapsulation_key().to_bytes();

    let error = MlKemCiphertext::from_bytes(KemAlgorithm::MlKem768, &[0u8; 1])
        .expect_err("短密文必须被拒绝");
    assert_eq!(error.code(), SecurityErrorCode::InvalidCiphertext);
    assert_eq!(keypair.encapsulation_key().to_bytes(), original);

    let (ciphertext, sender_secret) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let receiver_secret = keypair
        .decapsulation_key()
        .decapsulate(&ciphertext)
        .expect("失败后原密钥仍应可用");
    assert_eq!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
}

#[test]
fn public_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<MlKemEncapsulationKey>();
    assert_send_sync::<MlKemCiphertext>();
    assert_send_sync::<MlKemKeyPair>();
    assert_send_sync::<crate::security::MlKemDecapsulationKey>();
    assert_send_sync::<SecurityError>();
}
