//! 混合 X25519 + ML-KEM-768 测试。

use crate::security::{
    HYBRID_CIPHERTEXT_BYTES, HYBRID_ENCAPSULATION_KEY_BYTES, HYBRID_SECRET_KEY_BYTES,
    HybridCiphertext, HybridEncapsulationKey, HybridKeyPair, HybridSecretKey, SecurityErrorCode,
};

fn seed(byte: u8) -> [u8; 96] {
    [byte; 96]
}

#[test]
fn hybrid_round_trip() {
    let keypair = HybridKeyPair::from_seed(&seed(0x42)).expect("固定种子必须构造成功");
    let (ciphertext, sender_secret) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let receiver_secret = keypair
        .secret_key()
        .decapsulate(&ciphertext)
        .expect("同密钥密文必须可解封装");

    assert_eq!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
}

#[test]
fn hybrid_keypair_is_deterministic_from_seed() {
    let first = HybridKeyPair::from_seed(&seed(1)).expect("固定种子必须构造成功");
    let second = HybridKeyPair::from_seed(&seed(1)).expect("固定种子必须构造成功");
    let different = HybridKeyPair::from_seed(&seed(2)).expect("固定种子必须构造成功");

    assert_eq!(
        first.encapsulation_key().to_bytes(),
        second.encapsulation_key().to_bytes()
    );
    assert_ne!(
        first.encapsulation_key().to_bytes(),
        different.encapsulation_key().to_bytes()
    );
    assert_eq!(
        first.secret_key().to_seed().expose_secret(),
        second.secret_key().to_seed().expose_secret()
    );
}

#[test]
fn hybrid_key_and_ciphertext_serialization_round_trip() {
    let keypair = HybridKeyPair::from_seed(&seed(3)).expect("固定种子必须构造成功");
    let seed_bytes = keypair.secret_key().to_seed();
    let restored =
        HybridKeyPair::from_seed(seed_bytes.expose_secret()).expect("种子长度正确时必须恢复");
    assert_eq!(
        restored.encapsulation_key().to_bytes(),
        keypair.encapsulation_key().to_bytes()
    );

    let encoded_key = keypair.encapsulation_key().to_bytes();
    let restored_key = HybridEncapsulationKey::from_bytes(&encoded_key).expect("封装密钥应可恢复");
    assert_eq!(restored_key.to_bytes(), encoded_key);

    let (ciphertext, sender_secret) = restored_key.encapsulate().expect("随机源应可用");
    let encoded_ciphertext = ciphertext.to_bytes();
    let restored_ciphertext =
        HybridCiphertext::from_bytes(&encoded_ciphertext).expect("密文应可恢复");
    assert_eq!(restored_ciphertext.to_bytes(), encoded_ciphertext);

    let receiver_secret = keypair
        .secret_key()
        .decapsulate(&restored_ciphertext)
        .expect("恢复的密文应可解封装");
    assert_eq!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
}

#[test]
fn hybrid_rejects_wrong_seed_length() {
    for actual in [0, HYBRID_SECRET_KEY_BYTES - 1, HYBRID_SECRET_KEY_BYTES + 1] {
        let error =
            HybridSecretKey::from_seed(&vec![0u8; actual]).expect_err("错误种子长度必须被拒绝");
        assert_eq!(error.code(), SecurityErrorCode::InvalidKey);
        assert!(error.to_string().contains(&actual.to_string()));
    }
}

#[test]
fn hybrid_rejects_wrong_public_key_length() {
    for actual in [
        0,
        HYBRID_ENCAPSULATION_KEY_BYTES - 1,
        HYBRID_ENCAPSULATION_KEY_BYTES + 1,
    ] {
        let error = HybridEncapsulationKey::from_bytes(&vec![0u8; actual])
            .expect_err("错误封装密钥长度必须被拒绝");
        assert_eq!(error.code(), SecurityErrorCode::InvalidKey);
    }
}

#[test]
fn hybrid_rejects_wrong_ciphertext_length() {
    for actual in [0, HYBRID_CIPHERTEXT_BYTES - 1, HYBRID_CIPHERTEXT_BYTES + 1] {
        let error =
            HybridCiphertext::from_bytes(&vec![0u8; actual]).expect_err("错误密文长度必须被拒绝");
        assert_eq!(error.code(), SecurityErrorCode::InvalidCiphertext);
    }
}

#[test]
fn hybrid_rejects_non_contributory_public_key() {
    let keypair = HybridKeyPair::from_seed(&seed(4)).expect("固定种子必须构造成功");
    let mut encoded = keypair.encapsulation_key().to_bytes();
    encoded[HYBRID_ENCAPSULATION_KEY_BYTES - 32..].fill(0);
    let key = HybridEncapsulationKey::from_bytes(&encoded).expect("长度合法");

    let error = key.encapsulate().expect_err("全零 X25519 公钥必须被拒绝");
    assert_eq!(error.code(), SecurityErrorCode::InvalidPublicKey);
}

#[test]
fn hybrid_rejects_non_contributory_ciphertext() {
    let keypair = HybridKeyPair::from_seed(&seed(5)).expect("固定种子必须构造成功");
    let (ciphertext, _) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let mut encoded = ciphertext.to_bytes();
    encoded[HYBRID_CIPHERTEXT_BYTES - 32..].fill(0);
    let ciphertext = HybridCiphertext::from_bytes(&encoded).expect("长度合法");

    let error = keypair
        .secret_key()
        .decapsulate(&ciphertext)
        .expect_err("全零临时公钥必须被拒绝");
    assert_eq!(error.code(), SecurityErrorCode::InvalidPublicKey);
}

#[test]
fn hybrid_tampered_mlkem_component_changes_secret() {
    let keypair = HybridKeyPair::from_seed(&seed(6)).expect("固定种子必须构造成功");
    let (ciphertext, sender_secret) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let mut encoded = ciphertext.to_bytes();
    encoded[0] ^= 0x01;
    let tampered = HybridCiphertext::from_bytes(&encoded).expect("长度合法");

    let receiver_secret = keypair
        .secret_key()
        .decapsulate(&tampered)
        .expect("X25519 组件仍有效，ML-KEM 隐式拒绝应返回秘密");
    assert_ne!(
        sender_secret.expose_secret(),
        receiver_secret.expose_secret()
    );
}

#[test]
fn hybrid_constant_lengths_match_constants() {
    let keypair = HybridKeyPair::from_seed(&seed(7)).expect("固定种子必须构造成功");
    let (ciphertext, _) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");

    assert_eq!(
        keypair.secret_key().to_seed().expose_secret().len(),
        HYBRID_SECRET_KEY_BYTES
    );
    assert_eq!(
        keypair.encapsulation_key().to_bytes().len(),
        HYBRID_ENCAPSULATION_KEY_BYTES
    );
    assert_eq!(ciphertext.to_bytes().len(), HYBRID_CIPHERTEXT_BYTES);
}

#[test]
fn hybrid_secret_debug_is_redacted() {
    let keypair = HybridKeyPair::from_seed(&seed(0xAB)).expect("固定种子必须构造成功");
    let rendered = format!("{:?}", keypair.secret_key());

    assert!(rendered.contains("HybridSecretKey"));
    assert!(rendered.contains("x25519-ml-kem-768"));
    assert!(!rendered.contains("171"));
    assert!(!rendered.contains("ab"));
}

#[test]
fn hybrid_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<HybridEncapsulationKey>();
    assert_send_sync::<HybridSecretKey>();
    assert_send_sync::<HybridCiphertext>();
    assert_send_sync::<HybridKeyPair>();
}

#[test]
fn hybrid_encapsulation_key_debug_is_stable() {
    let keypair = HybridKeyPair::from_seed(&seed(0xAC)).expect("固定种子必须构造成功");
    let rendered = format!("{:?}", keypair.encapsulation_key());

    assert!(rendered.contains("HybridEncapsulationKey"), "{rendered}");
    assert!(rendered.contains("algorithm"), "{rendered}");
    assert!(rendered.contains("len"), "{rendered}");
}

#[test]
fn hybrid_ciphertext_debug_is_stable() {
    let keypair = HybridKeyPair::from_seed(&seed(0xAD)).expect("固定种子必须构造成功");
    let (ciphertext, _) = keypair
        .encapsulation_key()
        .encapsulate()
        .expect("随机源应可用");
    let rendered = format!("{ciphertext:?}");

    assert!(rendered.contains("HybridCiphertext"), "{rendered}");
    assert!(rendered.contains("algorithm"), "{rendered}");
    assert!(rendered.contains("len"), "{rendered}");
}

#[test]
fn hybrid_key_pair_debug_is_stable() {
    let keypair = HybridKeyPair::from_seed(&seed(0xAE)).expect("固定种子必须构造成功");
    let rendered = format!("{keypair:?}");

    assert!(rendered.contains("HybridKeyPair"), "{rendered}");
    assert!(rendered.contains("algorithm"), "{rendered}");
}
