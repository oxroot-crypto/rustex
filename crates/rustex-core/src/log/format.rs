//! 文本 Sink 的时间戳与转义格式化。
//!
//! 只被 [`TextSink`](super::TextSink) 使用；保持 UTC、毫秒精度与单行输出。

use std::io::{self, Write};

/// 一天的毫秒数。
const MILLIS_PER_DAY: u64 = 86_400_000;
/// 一小时的毫秒数。
const MILLIS_PER_HOUR: u64 = 3_600_000;
/// 一分钟的毫秒数。
const MILLIS_PER_MINUTE: u64 = 60_000;
/// 一秒的毫秒数。
const MILLIS_PER_SECOND: u64 = 1_000;
/// 一分钟的秒数。
const SECONDS_PER_MINUTE: u64 = 60;
/// 纪元偏移：1970-01-01 在 Hinnant 算法中的天数偏移。
const CIVIL_EPOCH_OFFSET_DAYS: i64 = 719_468;
/// 400 年周期内的天数。
const DAYS_PER_ERA: i64 = 146_097;
/// Hinnant 算法中 4 年周期的天数修正基数。
const DAYS_PER_4_YEARS: i64 = 1_460;
/// Hinnant 算法中 100 年周期的天数修正基数。
const DAYS_PER_100_YEARS: i64 = 36_524;
/// Hinnant 算法中 400 年周期的天数修正基数。
const DAYS_PER_400_YEARS: i64 = 146_096;
/// 平年天数。
const DAYS_PER_YEAR: i64 = 365;
/// 一个纪元包含的年数。
const YEARS_PER_ERA: i64 = 400;
/// 闰年周期。
const YEARS_PER_LEAP_CYCLE: i64 = 4;
/// 世纪周期。
const YEARS_PER_CENTURY: i64 = 100;
/// 月份公式乘数（Hinnant `civil_from_days`）。
const MONTH_FORMULA_FACTOR: i64 = 5;
/// 月份公式偏移（Hinnant `civil_from_days`）。
const MONTH_FORMULA_OFFSET: i64 = 2;
/// 月份公式除数（Hinnant `civil_from_days`）。
const MONTH_FORMULA_DIVISOR: i64 = 153;
/// 月份滚动阈值（Hinnant `civil_from_days`）。
const MONTH_ROLLOVER_THRESHOLD: i64 = 10;
/// 月份滚动偏移（Hinnant `civil_from_days`）。
const MONTH_ROLLOVER_OFFSET: i64 = 3;
/// 月份滚动减数（Hinnant `civil_from_days`）。
const MONTH_ROLLOVER_SUBTRAHEND: i64 = 9;
/// 二月在 1 基月份中的序号。
const MONTH_FEBRUARY: i64 = 2;

/// 以 RFC 3339 形式的 UTC 文本写入时间戳（毫秒精度）。
pub(crate) fn write_timestamp<W: Write>(writer: &mut W, timestamp_ms: u64) -> io::Result<()> {
    let days = timestamp_ms / MILLIS_PER_DAY;
    let millis_of_day = timestamp_ms % MILLIS_PER_DAY;

    // u64 毫秒上限对应约 2.1e11 天，远小于 i64::MAX，因此转换不会回绕。
    let (year, month, day) = civil_from_days(days as i64);
    let hour = millis_of_day / MILLIS_PER_HOUR;
    let minute = (millis_of_day / MILLIS_PER_MINUTE) % SECONDS_PER_MINUTE;
    let second = (millis_of_day / MILLIS_PER_SECOND) % SECONDS_PER_MINUTE;
    let millis = millis_of_day % MILLIS_PER_SECOND;

    write!(
        writer,
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z"
    )
}

/// 把自 1970-01-01 起的天数转换为公历年月日。
///
/// 使用 Howard Hinnant 的 `civil_from_days` 算法；输入为 proleptic Gregorian
/// 日历，不处理闰秒。
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let shifted = days_since_epoch + CIVIL_EPOCH_OFFSET_DAYS;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - (DAYS_PER_ERA - 1)
    } / DAYS_PER_ERA;
    let day_of_era = shifted - era * DAYS_PER_ERA;
    let year_of_era = (day_of_era - day_of_era / DAYS_PER_4_YEARS
        + day_of_era / DAYS_PER_100_YEARS
        - day_of_era / DAYS_PER_400_YEARS)
        / DAYS_PER_YEAR;
    let year = year_of_era + era * YEARS_PER_ERA;
    let day_of_year = day_of_era
        - (DAYS_PER_YEAR * year_of_era + year_of_era / YEARS_PER_LEAP_CYCLE
            - year_of_era / YEARS_PER_CENTURY);
    let month_prime =
        (MONTH_FORMULA_FACTOR * day_of_year + MONTH_FORMULA_OFFSET) / MONTH_FORMULA_DIVISOR;
    let day = day_of_year
        - (MONTH_FORMULA_DIVISOR * month_prime + MONTH_FORMULA_OFFSET) / MONTH_FORMULA_FACTOR
        + 1;
    let month = if month_prime < MONTH_ROLLOVER_THRESHOLD {
        month_prime + MONTH_ROLLOVER_OFFSET
    } else {
        month_prime - MONTH_ROLLOVER_SUBTRAHEND
    };

    (
        year + i64::from(month <= MONTH_FEBRUARY),
        month as u32,
        day as u32,
    )
}

/// 写入转义后的文本，保证不会产生原始换行。
///
/// 转义规则见模块契约 2.3 节：反斜杠、换行、回车、制表与其它控制字符。
pub(crate) fn write_escaped<W: Write>(writer: &mut W, value: &str) -> io::Result<()> {
    let mut plain_start = 0;

    for (index, character) in value.char_indices() {
        if !needs_escape(character) {
            continue;
        }

        writer.write_all(&value.as_bytes()[plain_start..index])?;
        match character {
            '\\' => writer.write_all(b"\\\\")?,
            '\n' => writer.write_all(b"\\n")?,
            '\r' => writer.write_all(b"\\r")?,
            '\t' => writer.write_all(b"\\t")?,
            other => write!(writer, "\\u{{{:X}}}", other as u32)?,
        }
        plain_start = index + character.len_utf8();
    }

    writer.write_all(&value.as_bytes()[plain_start..])
}

/// 判断字符是否需要转义。
fn needs_escape(character: char) -> bool {
    matches!(character, '\\' | '\n' | '\r' | '\t') || character.is_control()
}
