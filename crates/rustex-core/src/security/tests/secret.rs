//! 秘密类型测试：显式访问、脱敏输出与线程安全。

use crate::security::{SecretBytes, SharedSecret};

#[test]
fn shared_secret_exposes_exact_bytes() {
    let bytes = [0x11u8; 32];
    let secret = SharedSecret::from_array(bytes);

    assert_eq!(secret.expose_secret(), &bytes);
    assert_eq!(secret.expose_secret().len(), SharedSecret::LEN);
}

#[test]
fn secret_bytes_expose_exact_bytes() {
    let bytes = vec![0x22u8; 96];
    let secret = SecretBytes::new(bytes.clone());

    assert_eq!(secret.expose_secret(), bytes.as_slice());
}

#[test]
fn shared_secret_debug_is_redacted() {
    let secret = SharedSecret::from_array([0xABu8; 32]);
    let rendered = format!("{secret:?}");

    assert_eq!(rendered, "SharedSecret { bytes: \"[REDACTED]\" }");
    assert!(!rendered.contains("171"));
    assert!(!rendered.contains("ab"));
}

#[test]
fn secret_bytes_debug_is_redacted() {
    let secret = SecretBytes::new(vec![0xCDu8; 32]);
    let rendered = format!("{secret:?}");

    assert_eq!(rendered, "SecretBytes { len: 32, bytes: \"[REDACTED]\" }");
    assert!(!rendered.contains("205"));
    assert!(!rendered.contains("cd"));
}

#[test]
fn secret_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<SharedSecret>();
    assert_send_sync::<SecretBytes>();
}
