//! 日志输出的性质测试（PBT）。

use proptest::prelude::*;
use rustex_core::log::{LogConfig, LogFormat, LogLevel, LogLevelFilter};
use serde_json::Value;

use crate::support::SharedBuffer;

fn assert_timestamp_shape(value: &str) -> Result<(), TestCaseError> {
    let (date, time) = value
        .split_once('T')
        .ok_or_else(|| TestCaseError::fail(format!("缺少 T 分隔符：{value}")))?;
    let date_parts: Vec<&str> = date.split('-').collect();

    prop_assert_eq!(date_parts.len(), 3, "日期必须为 YYYY-MM-DD：{}", value);
    prop_assert!(date_parts[0].len() >= 4, "年份至少 4 位：{}", value);
    prop_assert_eq!(date_parts[1].len(), 2, "月份必须两位：{}", value);
    prop_assert_eq!(date_parts[2].len(), 2, "日期必须两位：{}", value);
    prop_assert!(time.ends_with('Z'), "时间必须以 Z 结尾：{}", value);
    prop_assert_eq!(time.len(), 13, "时间必须为 HH:MM:SS.mmmZ：{}", value);
    prop_assert!(value.is_ascii(), "时间戳必须为 ASCII：{}", value);
    Ok(())
}

const MILLIS_PER_DAY: u64 = 86_400_000;
const MILLIS_PER_HOUR: u64 = 3_600_000;
const MILLIS_PER_MINUTE: u64 = 60_000;
const MILLIS_PER_SECOND: u64 = 1_000;

/// Hinnant `days_from_civil` 的测试侧逆变换，用于校验时间戳格式往返。
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = i64::from((month + 9) % 12);
    let day_of_year = (153 * month_prime + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// 解析 `YYYY-MM-DDTHH:MM:SS.mmmZ` 并还原为 Unix 毫秒。
fn parse_timestamp_ms(value: &str) -> Option<u64> {
    let (date, time) = value.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let time = time.strip_suffix('Z')?;
    let mut time_parts = time.split(':');
    let hour: u32 = time_parts.next()?.parse().ok()?;
    let minute: u32 = time_parts.next()?.parse().ok()?;
    let seconds_millis = time_parts.next()?;
    if time_parts.next().is_some() {
        return None;
    }
    let (second, millis) = seconds_millis.split_once('.')?;
    let second: u32 = second.parse().ok()?;
    let millis: u32 = millis.parse().ok()?;
    if hour > 23 || minute > 59 || second > 59 || millis > 999 {
        return None;
    }

    let days = u64::try_from(days_from_civil(year, month, day)).ok()?;
    let total = u128::from(days) * u128::from(MILLIS_PER_DAY)
        + u128::from(hour) * u128::from(MILLIS_PER_HOUR)
        + u128::from(minute) * u128::from(MILLIS_PER_MINUTE)
        + u128::from(second) * u128::from(MILLIS_PER_SECOND)
        + u128::from(millis);
    u64::try_from(total).ok()
}

/// 解码文本 Sink 的转义规则，验证转义无损。
fn unescape_text(value: &str) -> Option<String> {
    let mut output = String::with_capacity(value.len());
    let mut characters = value.chars();

    while let Some(character) = characters.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }

        match characters.next()? {
            '\\' => output.push('\\'),
            'n' => output.push('\n'),
            'r' => output.push('\r'),
            't' => output.push('\t'),
            'u' => {
                if characters.next()? != '{' {
                    return None;
                }
                let mut hex = String::new();
                loop {
                    let digit = characters.next()?;
                    if digit == '}' {
                        break;
                    }
                    if !digit.is_ascii_hexdigit() {
                        return None;
                    }
                    hex.push(digit);
                }
                output.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            _ => return None,
        }
    }

    Some(output)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn timestamp_format_shape_is_stable(timestamp in any::<u64>()) {
        let buffer = SharedBuffer::default();
        let logger =
            LogConfig::new(LogLevelFilter::Info, LogFormat::Text).build_logger(buffer.clone());

        logger
            .log_at(timestamp, LogLevel::Info, "prop", "message")
            .unwrap();

        let output = buffer.contents();
        prop_assert_eq!(output.matches('\n').count(), 1);
        let line = output.strip_suffix('\n').unwrap();
        let timestamp_text = line.split_once(' ').unwrap().0;
        assert_timestamp_shape(timestamp_text)?;
    }

    #[test]
    fn text_output_has_single_line_shape(
        target in any::<String>(),
        message in any::<String>(),
    ) {
        let buffer = SharedBuffer::default();
        let logger =
            LogConfig::new(LogLevelFilter::Info, LogFormat::Text).build_logger(buffer.clone());

        logger
            .log_at(0, LogLevel::Info, &target, &message)
            .unwrap();

        let output = buffer.contents();
        prop_assert_eq!(output.matches('\n').count(), 1);
        prop_assert!(output.ends_with('\n'));
        prop_assert!(!output.contains('\r'));
        prop_assert!(output.starts_with("1970-01-01T00:00:00.000Z info "));
    }

    #[test]
    fn json_output_round_trips_through_serde_json(
        timestamp in any::<u64>(),
        target in any::<String>(),
        message in any::<String>(),
    ) {
        let buffer = SharedBuffer::default();
        let logger =
            LogConfig::new(LogLevelFilter::Info, LogFormat::Json).build_logger(buffer.clone());

        logger
            .log_at(timestamp, LogLevel::Info, &target, &message)
            .unwrap();

        let output = buffer.contents();
        prop_assert_eq!(output.matches('\n').count(), 1);
        let value: Value = serde_json::from_str(output.trim_end()).unwrap();
        prop_assert_eq!(&value["timestamp_ms"], &Value::from(timestamp));
        prop_assert_eq!(value["level"].as_str(), Some("info"));
        prop_assert_eq!(value["target"].as_str(), Some(target.as_str()));
        prop_assert_eq!(value["message"].as_str(), Some(message.as_str()));
    }

    #[test]
    fn timestamp_text_round_trips_to_original_millis(timestamp in any::<u64>()) {
        let buffer = SharedBuffer::default();
        let logger =
            LogConfig::new(LogLevelFilter::Info, LogFormat::Text).build_logger(buffer.clone());

        logger
            .log_at(timestamp, LogLevel::Info, "prop", "message")
            .unwrap();

        let output = buffer.contents();
        let line = output.strip_suffix('\n').unwrap();
        let timestamp_text = line.split_once(' ').unwrap().0;
        prop_assert_eq!(parse_timestamp_ms(timestamp_text), Some(timestamp));
    }

    #[test]
    fn text_escaping_round_trips_and_stays_single_line(message in any::<String>()) {
        let buffer = SharedBuffer::default();
        let logger = LogConfig::new(LogLevelFilter::Info, LogFormat::Text)
            .build_logger(buffer.clone());

        logger.log_at(0, LogLevel::Info, "", &message).unwrap();

        let output = buffer.contents();
        prop_assert_eq!(output.matches('\n').count(), 1);
        let line = output.strip_suffix('\n').unwrap();
        prop_assert!(line.chars().all(|character| !character.is_control()));

        let prefix = "1970-01-01T00:00:00.000Z info : ";
        let payload = line.strip_prefix(prefix).unwrap();
        prop_assert_eq!(unescape_text(payload), Some(message));
    }
}
