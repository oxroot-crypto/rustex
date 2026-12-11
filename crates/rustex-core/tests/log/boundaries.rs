//! 日志边界端到端测试：时间戳日历边界、空值、Unicode、控制字符与超长负载。

use rustex_core::log::{JsonSink, LogLevel, LogLevelFilter, Logger, TextSink};
use serde_json::Value;

use crate::support::SharedBuffer;

fn text_line(timestamp_ms: u64, target: &str, message: &str) -> String {
    let buffer = SharedBuffer::default();
    {
        let logger = Logger::new(LogLevelFilter::Trace, TextSink::new(buffer.clone()));
        logger
            .log_at(timestamp_ms, LogLevel::Info, target, message)
            .unwrap();
    }
    buffer.contents()
}

fn json_line(timestamp_ms: u64, target: &str, message: &str) -> String {
    let buffer = SharedBuffer::default();
    {
        let logger = Logger::new(LogLevelFilter::Trace, JsonSink::new(buffer.clone()));
        logger
            .log_at(timestamp_ms, LogLevel::Info, target, message)
            .unwrap();
    }
    buffer.contents()
}

#[test]
fn timestamps_are_exact_at_calendar_boundaries() {
    let cases = [
        (0, "1970-01-01T00:00:00.000Z"),
        (1, "1970-01-01T00:00:00.001Z"),
        (999, "1970-01-01T00:00:00.999Z"),
        (1_000, "1970-01-01T00:00:01.000Z"),
        (86_400_000, "1970-01-02T00:00:00.000Z"),
        (951_782_400_000, "2000-02-29T00:00:00.000Z"),
        (1_709_210_096_789, "2024-02-29T12:34:56.789Z"),
        (4_107_542_400_000, "2100-03-01T00:00:00.000Z"),
        (u64::MAX, "584556019-04-03T14:25:51.615Z"),
    ];

    for (timestamp_ms, expected_timestamp) in cases {
        assert_eq!(
            text_line(timestamp_ms, "edge", "boundary"),
            format!("{expected_timestamp} info edge: boundary\n")
        );

        let output = json_line(timestamp_ms, "edge", "boundary");
        assert_eq!(output.matches('\n').count(), 1);
        let value: Value = serde_json::from_str(output.trim_end()).unwrap();
        assert_eq!(value["timestamp_ms"].as_u64(), Some(timestamp_ms));
    }
}

#[test]
fn empty_and_unicode_payloads_are_lossless() {
    assert_eq!(text_line(0, "", ""), "1970-01-01T00:00:00.000Z info : \n");

    let target = "模块::日志";
    let message = "你好 🚀 café Ελληνικά";
    assert_eq!(
        text_line(0, target, message),
        format!("1970-01-01T00:00:00.000Z info {target}: {message}\n")
    );

    let output = json_line(0, target, message);
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["target"], target);
    assert_eq!(value["message"], message);
}

#[test]
fn control_characters_are_escaped_and_json_round_trips() {
    let controls: String = (0u32..=0x9F)
        .filter_map(char::from_u32)
        .filter(|character| character.is_control())
        .collect();

    let text = text_line(0, "esc", &controls);
    assert_eq!(text.matches('\n').count(), 1);
    let body = text.strip_suffix('\n').expect("文本行必须以单个换行结尾");
    assert!(
        body.chars().all(|character| !character.is_control()),
        "转义后不得残留任何原始控制字符"
    );
    for expected in [
        "\\u{0}", "\\u{1F}", "\\u{7F}", "\\u{9F}", "\\n", "\\r", "\\t",
    ] {
        assert!(body.contains(expected), "缺少转义 {expected}：{body}");
    }

    let output = json_line(0, "esc", &controls);
    assert_eq!(output.matches('\n').count(), 1);
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["message"].as_str(), Some(controls.as_str()));
}

#[test]
fn long_payloads_are_not_truncated() {
    let message = format!("{}{}", "a".repeat(100_000), "🚀终".repeat(10_000));

    let text = text_line(0, "long", &message);
    assert!(text.len() > 100_000);
    assert!(text.ends_with(&format!("long: {message}\n")));

    let output = json_line(0, "long", &message);
    let value: Value = serde_json::from_str(output.trim_end()).unwrap();
    assert_eq!(value["message"].as_str(), Some(message.as_str()));
}

#[test]
fn json_line_keeps_stable_key_order_and_compact_escaping() {
    let output = json_line(0, "a\nb", "c\t\"d\"\\");

    assert_eq!(
        output,
        "{\"timestamp_ms\":0,\"level\":\"info\",\"target\":\"a\\nb\",\"message\":\"c\\t\\\"d\\\"\\\\\"}\n"
    );
}
