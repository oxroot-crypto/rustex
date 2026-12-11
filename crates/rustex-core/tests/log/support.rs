//! 日志端到端测试共享设施。

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};

use rustex_core::{
    clock::Clock,
    log::{LogError, LogRecord, LogSink},
};

/// 可克隆的共享字节缓冲区。
#[derive(Debug, Clone, Default)]
pub(crate) struct SharedBuffer {
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl SharedBuffer {
    pub(crate) fn contents(&self) -> String {
        String::from_utf8(self.bytes.lock().unwrap().clone()).unwrap()
    }

    pub(crate) fn lines(&self) -> Vec<String> {
        self.contents().lines().map(str::to_owned).collect()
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

/// 在写入阶段失败的写入器。
#[derive(Debug, Clone, Copy)]
pub(crate) struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "write failed"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// 测试结束自动清理的临时文件。
pub(crate) struct TempFile {
    path: PathBuf,
}

impl TempFile {
    pub(crate) fn new(file_name: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);

        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "rustex-log-test-{}-{id}-{file_name}",
            std::process::id()
        ));
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn read_to_string(&self) -> String {
        fs::read_to_string(&self.path).expect("应能读取临时日志文件")
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        // 清理失败不影响测试结论；临时目录由操作系统最终回收。
        fs::remove_file(&self.path).ok();
    }
}

/// 固定返回指定时间戳并统计读取次数的时钟。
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

/// 仅 flush 阶段失败的写入器。
#[derive(Debug, Clone, Copy)]
pub(crate) struct FlushFailingWriter;

impl Write for FlushFailingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("flush failed"))
    }
}

/// 首次写入时 panic 的写入器；用于验证互斥锁中毒恢复。
#[derive(Debug)]
pub(crate) struct PanicOnceWriter {
    bytes: Vec<u8>,
    panicked: bool,
}

impl PanicOnceWriter {
    pub(crate) fn new() -> Self {
        Self {
            bytes: Vec::new(),
            panicked: false,
        }
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

impl Write for PanicOnceWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if !self.panicked {
            self.panicked = true;
            panic!("模拟写入器 panic");
        }
        self.bytes.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// 首次写入失败、随后恢复正常的写入器；用于验证错误后 Sink 仍可使用。
#[derive(Debug)]
pub(crate) struct FailOnceWriter {
    bytes: Vec<u8>,
    failed: bool,
}

impl FailOnceWriter {
    pub(crate) fn new() -> Self {
        Self {
            bytes: Vec::new(),
            failed: false,
        }
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

impl Write for FailOnceWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if !self.failed {
            self.failed = true;
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "write failed"));
        }
        self.bytes.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// 统计 `emit` 次数的自定义 Sink，用于验证 `Arc` / `Box` 转发。
#[derive(Debug, Default)]
pub(crate) struct CountingSink {
    calls: AtomicUsize,
}

impl CountingSink {
    pub(crate) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl LogSink for CountingSink {
    fn emit(&self, _record: &LogRecord<'_>) -> Result<(), LogError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}
