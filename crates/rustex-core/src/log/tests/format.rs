//! 时间戳与文本转义格式化测试。

use crate::log::format::{write_escaped, write_timestamp};

fn timestamp(timestamp_ms: u64) -> String {
    let mut buffer = Vec::new();
    write_timestamp(&mut buffer, timestamp_ms).unwrap();
    String::from_utf8(buffer).unwrap()
}

fn escaped(value: &str) -> String {
    let mut buffer = Vec::new();
    write_escaped(&mut buffer, value).unwrap();
    String::from_utf8(buffer).unwrap()
}

fn assert_timestamp_shape(value: &str) {
    let (date, time) = value.split_once('T').expect("时间戳必须包含 T");
    let date_parts: Vec<&str> = date.split('-').collect();

    assert_eq!(date_parts.len(), 3, "日期必须为 YYYY-MM-DD：{value}");
    assert!(date_parts[0].len() >= 4, "年份至少 4 位：{value}");
    assert_eq!(date_parts[1].len(), 2, "月份必须两位：{value}");
    assert_eq!(date_parts[2].len(), 2, "日期必须两位：{value}");
    assert!(time.ends_with('Z'), "必须以 Z 结尾：{value}");
    assert_eq!(time.len(), 13, "时间必须为 HH:MM:SS.mmmZ：{value}");
    assert!(value.is_ascii(), "时间戳必须为 ASCII：{value}");
}

#[test]
fn formats_epoch_and_millisecond_boundaries() {
    assert_eq!(timestamp(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(timestamp(1), "1970-01-01T00:00:00.001Z");
    assert_eq!(timestamp(999), "1970-01-01T00:00:00.999Z");
    assert_eq!(timestamp(1_000), "1970-01-01T00:00:01.000Z");
    assert_eq!(timestamp(86_400_000), "1970-01-02T00:00:00.000Z");
    assert_eq!(timestamp(86_400_001), "1970-01-02T00:00:00.001Z");
}

#[test]
fn formats_known_dates_including_leap_day() {
    assert_eq!(timestamp(951_782_400_000), "2000-02-29T00:00:00.000Z");
    assert_eq!(timestamp(1_709_210_096_789), "2024-02-29T12:34:56.789Z");
}

#[test]
fn formats_century_boundary() {
    assert_eq!(timestamp(4_107_542_400_000), "2100-03-01T00:00:00.000Z");
}

#[test]
fn formats_max_timestamp_without_panic() {
    let output = timestamp(u64::MAX);

    assert_timestamp_shape(&output);
    assert!(!output.contains('\n'));
    assert!(!output.contains('\r'));
}

#[test]
fn escapes_control_characters() {
    assert_eq!(
        escaped("a\\b\nc\rd\te\u{0000}f\u{0085}g"),
        r"a\\b\nc\rd\te\u{0}f\u{85}g"
    );
    assert_eq!(escaped(""), "");
    assert_eq!(escaped("plain text"), "plain text");
}

#[test]
fn preserves_unicode() {
    let value = "你好 🚀 café — Ελληνικά";

    assert_eq!(escaped(value), value);
    assert_eq!(escaped("emoji 🚨\n第二行"), r"emoji 🚨\n第二行");
}
