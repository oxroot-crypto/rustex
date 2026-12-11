//! ML-DSA 签名与验签的泛型辅助函数。

use ml_dsa::{MlDsaParams, Signature, SigningKey, VerifyingKey};

use crate::security::{
    algorithm::SignatureAlgorithm, dsa_signature::MlDsaSignature, error::SecurityError,
};

/// 使用具体参数集生成确定性签名。
pub(super) fn sign_with<P>(
    key: &SigningKey<P>,
    message: &[u8],
    context: &[u8],
    algorithm: SignatureAlgorithm,
) -> Result<MlDsaSignature, SecurityError>
where
    P: MlDsaParams,
{
    let signature = key
        .expanded_key()
        .sign_deterministic(message, context)
        .map_err(|source| SecurityError::Signing {
            algorithm: algorithm.as_str(),
            source,
        })?;
    Ok(MlDsaSignature::new(
        algorithm,
        signature.encode().as_slice().to_vec(),
    ))
}

/// 使用具体参数集验签；编码非法时按验证失败处理。
pub(super) fn verify_with<P>(
    key: &VerifyingKey<P>,
    message: &[u8],
    context: &[u8],
    signature: &[u8],
) -> bool
where
    P: MlDsaParams,
{
    let Ok(signature) = Signature::<P>::try_from(signature) else {
        return false;
    };
    key.verify_with_context(message, context, &signature)
}
