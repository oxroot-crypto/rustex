//! 安全模块并发测试：共享公开/私有密钥对象进行并发操作。

use std::{sync::Arc, thread};

use rustex_core::security::{
    HybridKeyPair, KemAlgorithm, MlDsaSigningKey, MlKemKeyPair, SignatureAlgorithm,
};

use crate::support::{dsa_seed, hybrid_seed, kem_seed};

#[test]
fn ml_kem_keys_support_concurrent_encapsulation() {
    let keypair = Arc::new(
        MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &kem_seed(0xC1))
            .expect("固定种子必须构造成功"),
    );
    let mut handles = Vec::new();

    for _ in 0..8 {
        let keypair = Arc::clone(&keypair);
        handles.push(thread::spawn(move || {
            for _ in 0..4 {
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
            }
        }));
    }

    for handle in handles {
        handle.join().expect("线程不得 panic");
    }
}

#[test]
fn ml_dsa_keys_support_concurrent_signing_and_verification() {
    let signing_key = Arc::new(
        MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &dsa_seed(0xC2))
            .expect("固定种子必须构造成功"),
    );
    let verifying_key = Arc::new(signing_key.verifying_key());
    let signature = Arc::new(signing_key.sign(b"concurrent").expect("签名应成功"));
    let mut handles = Vec::new();

    for _ in 0..8 {
        let signing_key = Arc::clone(&signing_key);
        let verifying_key = Arc::clone(&verifying_key);
        let signature = Arc::clone(&signature);
        handles.push(thread::spawn(move || {
            for _ in 0..4 {
                assert!(verifying_key.verify(b"concurrent", &signature));
                let fresh = signing_key.sign(b"concurrent").expect("签名应成功");
                assert_eq!(fresh.to_bytes(), signature.to_bytes());
            }
        }));
    }

    for handle in handles {
        handle.join().expect("线程不得 panic");
    }
}

#[test]
fn hybrid_keys_support_concurrent_encapsulation() {
    let keypair =
        Arc::new(HybridKeyPair::from_seed(&hybrid_seed(0xC3)).expect("固定种子必须构造成功"));
    let mut handles = Vec::new();

    for _ in 0..8 {
        let keypair = Arc::clone(&keypair);
        handles.push(thread::spawn(move || {
            for _ in 0..4 {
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
        }));
    }

    for handle in handles {
        handle.join().expect("线程不得 panic");
    }
}
