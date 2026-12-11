//! 日志单元测试共享设施。

use std::{
    io::{self, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::{
    clock::Clock,
    log::{LogError, LogLevel, LogRecord, LogSink},
};

/// 可克隆的共享字节缓冲区，便于在 Sink 归还所有权后检查输出。
#[derive(Debug, Clone, Default)]
pub(crate) struct SharedBuffer {
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl SharedBuffer {
    pub(crate) fn contents(&self) -> String {
        String::from_utf8(self.bytes.lock().unwrap().clone()).unwrap()
    }
}

impl Write for SharedBuffer {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.bytes.lock().unwrap().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// 同时记录输出与 flush 次数的写入器。
#[derive(Debug, Clone, Default)]
pub(crate) struct TrackingWriter {
    bytes: SharedBuffer,
    flushes: Arc<AtomicUsize>,
}

impl TrackingWriter {
    pub(crate) fn contents(&self) -> String {
        self.bytes.contents()
    }

    pub(crate) fn flush_count(&self) -> usize {
        self.flushes.load(Ordering::SeqCst)
    }
}

impl Write for TrackingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.bytes.write_all(buffer)?;
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// 可配置在写入或 flush 阶段失败的写入器。
#[derive(Debug, Clone, Copy)]
pub(crate) struct FailingWriter {
    pub(crate) fail_write: bool,
    pub(crate) fail_flush: bool,
}

impl Write for FailingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if self.fail_write {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "write failed"))
        } else {
            Ok(buffer.len())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.fail_flush {
            Err(io::Error::other("flush failed"))
        } else {
            Ok(())
        }
    }
}

/// 捕获记录内容的计数 Sink。
#[derive(Debug, Default)]
pub(crate) struct CountingSink {
    calls: AtomicUsize,
    records: Mutex<Vec<OwnedRecord>>,
}

impl CountingSink {
    pub(crate) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    pub(crate) fn records(&self) -> Vec<OwnedRecord> {
        self.records.lock().unwrap().clone()
    }
}

/// 从借用记录复制出的拥有所有权记录，便于断言。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnedRecord {
    pub(crate) timestamp_ms: u64,
    pub(crate) level: LogLevel,
    pub(crate) target: String,
    pub(crate) message: String,
}

impl LogSink for CountingSink {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.records.lock().unwrap().push(OwnedRecord {
            timestamp_ms: record.timestamp_ms(),
            level: record.level(),
            target: record.target().to_owned(),
            message: record.message().to_owned(),
        });
        Ok(())
    }
}

/// 固定返回给定时间戳并统计读取次数的时钟。
#[derive(Debug)]
pub(crate) struct CountingClock {
    calls: AtomicUsize,
    timestamp_ms: u64,
}

impl CountingClock {
    pub(crate) fn new(timestamp_ms: u64) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            timestamp_ms,
        }
    }

    pub(crate) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Clock for CountingClock {
    fn now_ms(&self) -> u64 {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.timestamp_ms
    }
}

/// 始终返回写错误的 Sink。
#[derive(Debug)]
pub(crate) struct FailingSink;

impl LogSink for FailingSink {
    fn emit(&self, _record: &LogRecord<'_>) -> Result<(), LogError> {
        Err(LogError::Write {
            sink: "test",
            source: io::Error::other("sink failed"),
        })
    }
}
