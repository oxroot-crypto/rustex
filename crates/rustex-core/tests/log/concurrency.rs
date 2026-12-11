//! 多线程共享 Logger 的原子输出测试。

use std::{
    collections::BTreeSet,
    sync::{Arc, Barrier},
    thread,
};

use rustex_core::log::{LogConfig, LogFormat, LogLevel, LogLevelFilter, Logger, TextSink};
use serde_json::Value;

use crate::support::{CountingClock, SharedBuffer};

const THREADS: usize = 8;
const RECORDS_PER_THREAD: usize = 100;

fn expected_messages() -> BTreeSet<String> {
    let mut messages = BTreeSet::new();
    for thread_id in 0..THREADS {
        for message_id in 0..RECORDS_PER_THREAD {
            messages.insert(format!("thread-{thread_id}-message-{message_id}"));
        }
    }
    messages
}

fn expected_text_lines() -> BTreeSet<String> {
    expected_messages()
        .into_iter()
        .map(|message| format!("1970-01-01T00:00:00.000Z info concurrency: {message}"))
        .collect()
}

#[test]
fn concurrent_text_logging_keeps_records_atomic() {
    let buffer = SharedBuffer::default();
    let logger = Arc::new(
        LogConfig::new(LogLevelFilter::Info, LogFormat::Text).build_logger(buffer.clone()),
    );

    let handles: Vec<_> = (0..THREADS)
        .map(|thread_id| {
            let logger = Arc::clone(&logger);
            thread::spawn(move || {
                for message_id in 0..RECORDS_PER_THREAD {
                    let message = format!("thread-{thread_id}-message-{message_id}");
                    logger
                        .log_at(0, LogLevel::Info, "concurrency", &message)
                        .unwrap();
                }
            })
        })
        .collect();

    for handle in handles {
        handle.join().unwrap();
    }

    let lines: BTreeSet<String> = buffer.lines().into_iter().collect();
    assert_eq!(
        lines.len(),
        THREADS * RECORDS_PER_THREAD,
        "记录数不足说明出现穿插或丢失"
    );
    assert_eq!(lines, expected_text_lines());
}

#[test]
fn concurrent_json_logging_keeps_records_atomic() {
    let buffer = SharedBuffer::default();
    let logger = Arc::new(
        LogConfig::new(LogLevelFilter::Info, LogFormat::Json).build_logger(buffer.clone()),
    );

    let handles: Vec<_> = (0..THREADS)
        .map(|thread_id| {
            let logger = Arc::clone(&logger);
            thread::spawn(move || {
                for message_id in 0..RECORDS_PER_THREAD {
                    let message = format!("thread-{thread_id}-message-{message_id}");
                    logger
                        .log_at(0, LogLevel::Info, "concurrency", &message)
                        .unwrap();
                }
            })
        })
        .collect();

    for handle in handles {
        handle.join().unwrap();
    }

    let lines = buffer.lines();
    assert_eq!(lines.len(), THREADS * RECORDS_PER_THREAD);

    let messages: BTreeSet<String> = lines
        .iter()
        .map(|line| {
            let value: Value = serde_json::from_str(line).unwrap();
            assert_eq!(value["level"], "info");
            assert_eq!(value["target"], "concurrency");
            value["message"].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(messages, expected_messages());
}

#[test]
fn concurrent_mixed_levels_are_filtered_exactly() {
    let buffer = SharedBuffer::default();
    let logger = Arc::new(
        LogConfig::new(LogLevelFilter::Warn, LogFormat::Text).build_logger(buffer.clone()),
    );

    let handles: Vec<_> = (0..THREADS)
        .map(|thread_id| {
            let logger = Arc::clone(&logger);
            thread::spawn(move || {
                for message_id in 0..RECORDS_PER_THREAD {
                    let message = format!("thread-{thread_id}-message-{message_id}");
                    for level in LogLevel::ALL {
                        logger.log_at(0, level, "mixed", &message).unwrap();
                    }
                }
            })
        })
        .collect();

    for handle in handles {
        handle.join().unwrap();
    }

    let expected: BTreeSet<String> = expected_messages()
        .into_iter()
        .flat_map(|message| {
            [
                format!("1970-01-01T00:00:00.000Z warn mixed: {message}"),
                format!("1970-01-01T00:00:00.000Z error mixed: {message}"),
            ]
        })
        .collect();
    let lines: BTreeSet<String> = buffer.lines().into_iter().collect();

    assert_eq!(lines.len(), THREADS * RECORDS_PER_THREAD * 2);
    assert_eq!(lines, expected);
}

#[test]
fn concurrent_logging_reads_injected_clock_once_per_emitted_record() {
    let buffer = SharedBuffer::default();
    let clock = Arc::new(CountingClock::new(77));
    let logger = Arc::new(Logger::with_clock(
        LogLevelFilter::Info,
        TextSink::new(buffer.clone()),
        clock.clone(),
    ));
    let barrier = Arc::new(Barrier::new(THREADS));

    let handles: Vec<_> = (0..THREADS)
        .map(|thread_id| {
            let logger = Arc::clone(&logger);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                for message_id in 0..RECORDS_PER_THREAD {
                    logger
                        .info("clock", &format!("thread-{thread_id}-message-{message_id}"))
                        .unwrap();
                    logger.trace("clock", "filtered").unwrap();
                }
            })
        })
        .collect();

    for handle in handles {
        handle.join().unwrap();
    }

    assert_eq!(clock.calls(), THREADS * RECORDS_PER_THREAD);
    let lines = buffer.lines();
    assert_eq!(lines.len(), THREADS * RECORDS_PER_THREAD);
    assert!(
        lines
            .iter()
            .all(|line| line.starts_with("1970-01-01T00:00:00.077Z info clock: ")),
        "所有输出必须使用注入时钟的固定时间戳"
    );
}
