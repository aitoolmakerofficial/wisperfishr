//! Model files: the models folder (`ModelStore`) and verified downloads after user
//! confirmation (Art. 8.2).

mod archive;
mod downloader;
mod fs_store;
mod http_download;
mod records;
mod verifier;

pub use downloader::{DownloadCancelListener, ModelDownloader};
pub use fs_store::FsModelStore;
pub use records::{Records, FILE_NAME as RECORDS_FILE};
pub use verifier::ModelVerifier;

use crate::core::error::CoreError;

/// Why a download stopped.
#[derive(Debug)]
enum Stop {
    Cancelled,
    Failed(CoreError),
}
