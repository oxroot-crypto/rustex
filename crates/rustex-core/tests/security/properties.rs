//! 安全模块基于属性的测试。

use proptest::prelude::*;
use rustex_core::security::{
    HybridCiphertext, HybridEncapsulationKey, HybridKeyPair, KemAlgorithm, MlDsaSignature,
    MlDsaSigningKey, MlDsaVerifyingKey, MlKemCiphertext, MlKemEncapsulationKey, MlKemKeyPair,
    SignatureAlgorithm,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn deterministic_seeds_and_arbitrary_messages_round_trip(
        kem_seed in proptest::collection::vec(any::<u8>(), 64..=64),
        dsa_seed in proptest::collection::vec(any::<u8>(), 32..=32),
        hybrid_seed in proptest::collection::vec(any::<u8>(), 96..=96),
        message in proptest::collection::vec(any::<u8>(), 0..1024),
        context in proptest::collection::vec(any::<u8>(), 0..=255),
    ) {
        let kem = MlKemKeyPair::from_seed(KemAlgorithm::MlKem768, &kem_seed).unwrap();
        let (ciphertext, sender_secret) = kem.encapsulation_key().encapsulate().unwrap();
        let receiver_secret = kem.decapsulation_key().decapsulate(&ciphertext).unwrap();
        prop_assert_eq!(sender_secret.expose_secret(), receiver_secret.expose_secret());

        let signing = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa65, &dsa_seed).unwrap();
        let signature = signing.sign_with_context(&message, &context).unwrap();
        prop_assert!(signing.verifying_key().verify_with_context(&message, &context, &signature).unwrap());
        let other_context = if context.is_empty() { vec![0u8] } else { vec![context[0] ^ 0xFF] };
        prop_assert!(!signing.verifying_key().verify_with_context(&message, &other_context, &signature).unwrap());

        let hybrid = HybridKeyPair::from_seed(&hybrid_seed).unwrap();
        let (ciphertext, sender_secret) = hybrid.encapsulation_key().encapsulate().unwrap();
        let receiver_secret = hybrid.secret_key().decapsulate(&ciphertext).unwrap();
        prop_assert_eq!(sender_secret.expose_secret(), receiver_secret.expose_secret());
    }

    #[test]
    fn arbitrary_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..4096)) {
        for algorithm in KemAlgorithm::ALL {
            if let Ok(key) = MlKemEncapsulationKey::from_bytes(algorithm, &bytes) {
                prop_assert_eq!(key.to_bytes(), bytes.clone());
            }
            if let Ok(ciphertext) = MlKemCiphertext::from_bytes(algorithm, &bytes) {
                prop_assert_eq!(ciphertext.to_bytes(), bytes.clone());
            }
        }

        for algorithm in SignatureAlgorithm::ALL {
            if let Ok(key) = MlDsaVerifyingKey::from_bytes(algorithm, &bytes) {
                prop_assert_eq!(key.to_bytes(), bytes.clone());
            }
            if let Ok(signature) = MlDsaSignature::from_bytes(algorithm, &bytes) {
                prop_assert_eq!(signature.to_bytes(), bytes.clone());
            }
        }

        if let Ok(key) = HybridEncapsulationKey::from_bytes(&bytes) {
            prop_assert_eq!(key.to_bytes(), bytes.clone());
        }
        if let Ok(ciphertext) = HybridCiphertext::from_bytes(&bytes) {
            prop_assert_eq!(ciphertext.to_bytes(), bytes.clone());
        }
    }

    #[test]
    fn arbitrary_message_and_context_do_not_panic(
        message in proptest::collection::vec(any::<u8>(), 0..2048),
        context in proptest::collection::vec(any::<u8>(), 0..300),
        signature in proptest::collection::vec(any::<u8>(), 0..5000),
    ) {
        let signing = MlDsaSigningKey::from_seed(SignatureAlgorithm::MlDsa44, &[0x42; 32]).unwrap();
        let verifying = signing.verifying_key();
        let _ = verifying.verify_bytes(&message, &signature);
        let _ = verifying.verify_bytes_with_context(&message, &context, &signature);
    }

    #[test]
    fn algorithm_names_round_trip(index in 0usize..3) {
        let kem = KemAlgorithm::ALL[index];
        prop_assert_eq!(kem.as_str().parse::<KemAlgorithm>().unwrap(), kem);
        let dsa = SignatureAlgorithm::ALL[index];
        prop_assert_eq!(dsa.as_str().parse::<SignatureAlgorithm>().unwrap(), dsa);
    }
}
