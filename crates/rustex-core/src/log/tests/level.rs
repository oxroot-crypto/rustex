//! 级别、过滤器与解析错误测试。

use std::str::FromStr;

use crate::{
    error::ErrorCodeProvider,
    log::{LogErrorCode, LogLevel, LogLevelFilter, ParseLogLevelError},
};

#[test]
fn level_as_str_is_stable_and_lowercase() {
    let cases = [
        (LogLevel::Trace, "trace"),
        (LogLevel::Debug, "debug"),
        (LogLevel::Info, "info"),
        (LogLevel::Warn, "warn"),
        (LogLevel::Error, "error"),
    ];

    for (level, expected) in cases {
        assert_eq!(level.as_str(), expected);
        assert_eq!(level.to_string(), expected);
    }
}

#[test]
fn level_display_matches_as_str() {
    for level in LogLevel::ALL {
        assert_eq!(level.to_string(), level.as_str());
    }
}

#[test]
fn level_ordering_matches_severity() {
    assert!(LogLevel::Trace < LogLevel::Debug);
    assert!(LogLevel::Debug < LogLevel::Info);
    assert!(LogLevel::Info < LogLevel::Warn);
    assert!(LogLevel::Warn < LogLevel::Error);

    for (index, level) in LogLevel::ALL.into_iter().enumerate() {
        assert_eq!(usize::from(level.severity()), index);
    }
}

#[test]
fn level_all_is_in_severity_order() {
    assert_eq!(
        LogLevel::ALL,
        [
            LogLevel::Trace,
            LogLevel::Debug,
            LogLevel::Info,
            LogLevel::Warn,
            LogLevel::Error,
        ]
    );
}

#[test]
fn from_str_accepts_known_levels_case_insensitively_and_trims() {
    let cases = [
        ("trace", LogLevel::Trace),
        ("TrAcE", LogLevel::Trace),
        (" debug ", LogLevel::Debug),
        ("\tINFO\n", LogLevel::Info),
        ("Warn", LogLevel::Warn),
        ("ERROR", LogLevel::Error),
    ];

    for (input, expected) in cases {
        assert_eq!(LogLevel::from_str(input), Ok(expected));
    }
}

#[test]
fn from_str_rejects_invalid_levels_and_preserves_input() {
    let invalid = [
        "",
        " ",
        "\t\n",
        "verbose",
        "warning",
        "err",
        "in fo",
        "info!",
        "0",
        "debug,info",
    ];

    for input in invalid {
        let error = LogLevel::from_str(input).unwrap_err();
        assert_eq!(error.input(), input);
        assert_eq!(error.expected(), "trace, debug, info, warn, error");
        assert_eq!(error.code(), LogErrorCode::ParseLevel);
        assert_eq!(error.error_code().as_str(), "LOG_PARSE_LEVEL");
    }
}

#[test]
fn level_round_trips_through_from_str() {
    for level in LogLevel::ALL {
        assert_eq!(LogLevel::from_str(level.as_str()), Ok(level));
        assert_eq!(
            LogLevel::from_str(&format!("  {}  ", level.as_str().to_uppercase())),
            Ok(level)
        );
    }
}

#[test]
fn filter_as_str_covers_off_and_levels() {
    let cases = [
        (LogLevelFilter::Off, "off"),
        (LogLevelFilter::Trace, "trace"),
        (LogLevelFilter::Debug, "debug"),
        (LogLevelFilter::Info, "info"),
        (LogLevelFilter::Warn, "warn"),
        (LogLevelFilter::Error, "error"),
    ];

    for (filter, expected) in cases {
        assert_eq!(filter.as_str(), expected);
        assert_eq!(filter.to_string(), expected);
    }
}

#[test]
fn filter_parse_covers_off_and_levels() {
    let cases = [
        ("off", LogLevelFilter::Off),
        (" OFF ", LogLevelFilter::Off),
        ("trace", LogLevelFilter::Trace),
        ("Debug", LogLevelFilter::Debug),
        (" info ", LogLevelFilter::Info),
        ("WARN", LogLevelFilter::Warn),
        ("error", LogLevelFilter::Error),
    ];

    for (input, expected) in cases {
        assert_eq!(LogLevelFilter::from_str(input), Ok(expected));
    }
}

#[test]
fn filter_parse_rejects_invalid_input() {
    let invalid = ["", " ", "verbose", "none", "info off", "warn!", "0"];

    for input in invalid {
        let error = LogLevelFilter::from_str(input).unwrap_err();
        assert_eq!(error.input(), input);
        assert_eq!(error.expected(), "off, trace, debug, info, warn, error");
        assert_eq!(error.code(), LogErrorCode::ParseLevel);
    }
}

#[test]
fn filter_allows_matrix_is_exact() {
    let expected_counts = [
        (LogLevelFilter::Off, 0),
        (LogLevelFilter::Trace, 5),
        (LogLevelFilter::Debug, 4),
        (LogLevelFilter::Info, 3),
        (LogLevelFilter::Warn, 2),
        (LogLevelFilter::Error, 1),
    ];

    for (filter, expected_count) in expected_counts {
        let mut allowed = Vec::new();
        for level in LogLevel::ALL {
            let expected = match filter {
                LogLevelFilter::Off => false,
                LogLevelFilter::Trace => true,
                LogLevelFilter::Debug => level >= LogLevel::Debug,
                LogLevelFilter::Info => level >= LogLevel::Info,
                LogLevelFilter::Warn => level >= LogLevel::Warn,
                LogLevelFilter::Error => level >= LogLevel::Error,
            };
            assert_eq!(
                filter.allows(level),
                expected,
                "filter={filter}, level={level}"
            );
            if filter.allows(level) {
                allowed.push(level);
            }
        }
        assert_eq!(allowed.len(), expected_count);
    }
}

#[test]
fn filter_from_level_round_trips() {
    for level in LogLevel::ALL {
        let filter = LogLevelFilter::from_level(level);
        assert_eq!(filter.level(), Some(level));
        assert_eq!(LogLevelFilter::from(level), filter);
        assert!(filter.allows(level));
    }

    assert_eq!(LogLevelFilter::Off.level(), None);
    assert!(!LogLevelFilter::Off.allows(LogLevel::Error));
    assert_eq!(LogLevelFilter::default(), LogLevelFilter::Info);
    assert_eq!(
        LogLevelFilter::ALL,
        [
            LogLevelFilter::Off,
            LogLevelFilter::Trace,
            LogLevelFilter::Debug,
            LogLevelFilter::Info,
            LogLevelFilter::Warn,
            LogLevelFilter::Error,
        ]
    );
}

#[test]
fn parse_error_display_and_accessors() {
    let error = LogLevel::from_str(" verbose ").unwrap_err();

    assert_eq!(error.input(), " verbose ");
    assert_eq!(error.expected(), "trace, debug, info, warn, error");
    assert_eq!(
        error.to_string(),
        "无效日志级别 ` verbose `；期望以下之一：trace, debug, info, warn, error"
    );

    let filter_error = LogLevelFilter::from_str("verbose").unwrap_err();
    assert_eq!(
        filter_error.to_string(),
        "无效日志级别 `verbose`；期望以下之一：off, trace, debug, info, warn, error"
    );
    assert_ne!(error, filter_error);
}

#[test]
fn parse_error_exposes_code() {
    let error: ParseLogLevelError = LogLevel::from_str("nope").unwrap_err();

    assert_eq!(error.code(), LogErrorCode::ParseLevel);
    assert_eq!(error.error_code().as_str(), "LOG_PARSE_LEVEL");
}
