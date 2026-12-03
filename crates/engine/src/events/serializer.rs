use crate::events::RecordedEvent;
use std::backtrace::Backtrace;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, thiserror::Error)]
pub enum FilesystemGameEventLogWriterCreationError {
    #[error("Expected a folder but given a file with path {}", p.display())]
    GivenFileWhenExpectedFolder { p: PathBuf, backtrace: Backtrace },

    // todo: lazy to not have these separated out by branch
    #[error("Io error interfacing with filesystem: {err}")]
    IoError {
        #[from]
        err: std::io::Error,
        backtrace: Backtrace,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum FilesystemGameEventLogWriterRecordError {
    #[error("Io error interfacing with filesystem: {err}")]
    IoError {
        #[from]
        err: std::io::Error,
        backtrace: Backtrace,
    },

    #[error("Failed to serialize an event: {err}")]
    FailedToSerializeEvent {
        #[from]
        err: rkyv::rancor::Error,
        backtrace: Backtrace,
    },
}

pub struct FilesystemGameEventLogWriter {
    handle: BufWriter<File>,
}

impl FilesystemGameEventLogWriter {
    fn open(
        p: &Path,
    ) -> Result<FilesystemGameEventLogWriter, FilesystemGameEventLogWriterCreationError> {
        let a = OpenOptions::new().create_new(true).open(p)?;

        Ok(FilesystemGameEventLogWriter {
            handle: BufWriter::new(a),
        })
    }

    pub fn open_in_log_folder(
        p: &Path,
    ) -> Result<FilesystemGameEventLogWriter, FilesystemGameEventLogWriterCreationError> {
        if p.is_file() {
            return Err(
                FilesystemGameEventLogWriterCreationError::GivenFileWhenExpectedFolder {
                    p: p.to_path_buf(),
                    backtrace: Backtrace::capture(),
                },
            );
        }

        if !p.exists() {
            std::fs::create_dir(p)?;
        }

        let now = SystemTime::now();

        let mut file_path = PathBuf::from(p);

        file_path.push(format!(
            "./tetris_game_{}.log",
            now.duration_since(UNIX_EPOCH)
                .expect("current time should be past epoch")
                .as_millis()
        ));

        Self::open(&file_path)
    }

    pub fn record(
        &mut self,
        _t: u128,
        _discriminant: u8,
        event: &RecordedEvent,
    ) -> Result<(), FilesystemGameEventLogWriterRecordError> {
        writeln!(&mut self.handle)?;

        let b = rkyv::to_bytes::<rkyv::rancor::Error>(event)?;

        self.handle.write_all(&b)?;

        Ok(())
    }
}
