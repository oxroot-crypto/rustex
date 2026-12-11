//! 环境变量错误码的单元测试。

use crate::config::error::{EnvErrorCode, EnvErrorKind};
use crate::error::ErrorCodeProvider;

/// `EnvErrorKind` 的变体数量；新增变体时必须同步更新本表。
const ENV_ERROR_KIND_COUNT: usize = 30;

fn key_cases() -> Vec<(EnvErrorKind, &'static str)> {
    vec![
        (EnvErrorKind::EmptyKey, "CONFIG_ENV_EMPTY_KEY"),
        (EnvErrorKind::EmptySegment, "CONFIG_ENV_EMPTY_SEGMENT"),
        (
            EnvErrorKind::PathTooDeep {
                segments: 65,
                max: 64,
            },
            "CONFIG_ENV_PATH_TOO_DEEP",
        ),
        (
            EnvErrorKind::UnknownKey {
                key: "extra".to_owned(),
                known: vec!["known".to_owned()],
            },
            "CONFIG_ENV_UNKNOWN_KEY",
        ),
        (
            EnvErrorKind::UnknownKeyAdditionalPropertiesFalse {
                key: "extra".to_owned(),
            },
            "CONFIG_ENV_UNKNOWN_KEY_ADDITIONAL_PROPERTIES_FALSE",
        ),
    ]
}

fn schema_cases() -> Vec<(EnvErrorKind, &'static str)> {
    vec![
        (
            EnvErrorKind::PropertiesNotObject,
            "CONFIG_ENV_PROPERTIES_NOT_OBJECT",
        ),
        (
            EnvErrorKind::CompositionNoBranch,
            "CONFIG_ENV_COMPOSITION_NO_BRANCH",
        ),
        (
            EnvErrorKind::CompositionMultipleBranches,
            "CONFIG_ENV_COMPOSITION_MULTIPLE_BRANCHES",
        ),
        (
            EnvErrorKind::NullableDepthExceeded { max: 32 },
            "CONFIG_ENV_NULLABLE_DEPTH_EXCEEDED",
        ),
        (
            EnvErrorKind::AmbiguousKey {
                key: "db_url".to_owned(),
                candidates: vec!["db_url".to_owned(), "dburl".to_owned()],
            },
            "CONFIG_ENV_AMBIGUOUS_KEY",
        ),
        (
            EnvErrorKind::AdditionalPropertiesInvalid,
            "CONFIG_ENV_ADDITIONAL_PROPERTIES_INVALID",
        ),
        (
            EnvErrorKind::CompositionUnsupported,
            "CONFIG_ENV_COMPOSITION_UNSUPPORTED",
        ),
        (
            EnvErrorKind::NotObject {
                types: "string".to_owned(),
            },
            "CONFIG_ENV_NOT_OBJECT",
        ),
        (
            EnvErrorKind::TypeArrayNotString,
            "CONFIG_ENV_TYPE_ARRAY_NOT_STRING",
        ),
        (EnvErrorKind::TypeInvalid, "CONFIG_ENV_TYPE_INVALID"),
    ]
}

fn ref_cases() -> Vec<(EnvErrorKind, &'static str)> {
    vec![
        (
            EnvErrorKind::RefNotLocal {
                reference: "https://example.com/schema".to_owned(),
            },
            "CONFIG_ENV_REF_NOT_LOCAL",
        ),
        (
            EnvErrorKind::RefUnresolved {
                reference: "#/$defs/Missing".to_owned(),
            },
            "CONFIG_ENV_REF_UNRESOLVED",
        ),
        (
            EnvErrorKind::RefDepthExceeded { max: 32 },
            "CONFIG_ENV_REF_DEPTH_EXCEEDED",
        ),
    ]
}

fn path_cases() -> Vec<(EnvErrorKind, &'static str)> {
    vec![
        (
            EnvErrorKind::PathConflict {
                left_variable: "APP_A".to_owned(),
                right_variable: "APP_A__B".to_owned(),
                left_path: "a".to_owned(),
                right_path: "a.b".to_owned(),
            },
            "CONFIG_ENV_PATH_CONFLICT",
        ),
        (EnvErrorKind::EmptyPath, "CONFIG_ENV_EMPTY_PATH"),
        (
            EnvErrorKind::ParentNotObject {
                segment: "a".to_owned(),
            },
            "CONFIG_ENV_PARENT_NOT_OBJECT",
        ),
        (
            EnvErrorKind::NonObjectConflict {
                segment: "a".to_owned(),
            },
            "CONFIG_ENV_NON_OBJECT_CONFLICT",
        ),
        (EnvErrorKind::RootNotObject, "CONFIG_ENV_ROOT_NOT_OBJECT"),
    ]
}

fn value_cases() -> Vec<(EnvErrorKind, &'static str)> {
    vec![
        (EnvErrorKind::ExpectedNull, "CONFIG_ENV_EXPECTED_NULL"),
        (
            EnvErrorKind::UnionMismatch {
                expected: "integer/boolean".to_owned(),
            },
            "CONFIG_ENV_UNION_MISMATCH",
        ),
        (
            EnvErrorKind::UnsupportedSchemaType {
                kind: "date".to_owned(),
            },
            "CONFIG_ENV_UNSUPPORTED_SCHEMA_TYPE",
        ),
        (EnvErrorKind::InvalidBoolean, "CONFIG_ENV_INVALID_BOOLEAN"),
        (EnvErrorKind::InvalidInteger, "CONFIG_ENV_INVALID_INTEGER"),
        (EnvErrorKind::InvalidNumber, "CONFIG_ENV_INVALID_NUMBER"),
        (
            EnvErrorKind::InvalidContainer {
                kind: "array".to_owned(),
            },
            "CONFIG_ENV_INVALID_CONTAINER",
        ),
    ]
}

#[test]
fn all_env_error_codes_are_stable_and_non_empty() {
    let cases = key_cases()
        .into_iter()
        .chain(schema_cases())
        .chain(ref_cases())
        .chain(path_cases())
        .chain(value_cases())
        .collect::<Vec<_>>();

    assert_eq!(cases.len(), ENV_ERROR_KIND_COUNT);
    for (kind, expected) in cases {
        let code = EnvErrorCode::new(kind);
        assert_eq!(code.as_str(), expected);
        assert!(!code.message().is_empty());
        assert_eq!(code.error_code().as_str(), expected);
        assert!(code.to_string().contains(expected));
    }
}

#[test]
fn code_and_message_are_stable() {
    let code = EnvErrorCode::new(EnvErrorKind::InvalidInteger);

    assert_eq!(code.as_str(), "CONFIG_ENV_INVALID_INTEGER");
    assert_eq!(
        code.to_string(),
        "[CONFIG_ENV_INVALID_INTEGER] 期望 integer，实际值不是合法十进制整数"
    );
}

#[test]
fn code_exposes_shared_error_code() {
    use crate::error::ErrorCodeProvider;

    let code = EnvErrorCode::new(EnvErrorKind::PathTooDeep {
        segments: 65,
        max: 64,
    });

    assert_eq!(code.error_code().as_str(), "CONFIG_ENV_PATH_TOO_DEEP");
}

#[test]
fn unknown_key_lists_known_properties() {
    let code = EnvErrorCode::new(EnvErrorKind::UnknownKey {
        key: "ports".to_owned(),
        known: vec!["port".to_owned(), "host".to_owned()],
    });

    assert!(code.message().contains("ports"));
    assert!(code.message().contains("port"));
    assert!(code.message().contains("host"));
}

#[test]
fn path_conflict_includes_both_variables_and_paths() {
    let code = EnvErrorCode::new(EnvErrorKind::PathConflict {
        left_variable: "APP_SERVER".to_owned(),
        right_variable: "APP_SERVER__PORT".to_owned(),
        left_path: "server".to_owned(),
        right_path: "server.port".to_owned(),
    });

    let message = code.message();
    assert!(message.contains("APP_SERVER"));
    assert!(message.contains("APP_SERVER__PORT"));
    assert!(message.contains("重叠路径"));
}

#[test]
fn message_does_not_contain_raw_value() {
    let code = EnvErrorCode::new(EnvErrorKind::InvalidBoolean);

    assert!(!code.to_string().contains("super-secret-value"));
}
