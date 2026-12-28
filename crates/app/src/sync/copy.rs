//! The portfolio as it travels: a complete copy of the database, like a backup, compressed.

use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Seek, Write},
    path::Path,
};

use flate2::{Compression, bufread::ZlibDecoder, write::ZlibEncoder};
use portfolio_core::{Backup, Error};
use tempfile::NamedTempFile;

use crate::{ApiError, Portfolio};

/// Names this format to the other device, which refuses another one before any data is sent. The
/// version that goes with it is the one of the database.
pub const PURPOSE: &str = "portfolio-database-zlib";
/// Compressed. 100,000 transactions with 600,000 prices take 23 MB.
pub const MAX_LENGTH: u64 = 64 << 20;

/// A copy to send.
pub struct Copy {
    pub content: BufReader<File>,
    pub length: u64,
    /// Number of restores before it, for [`Portfolio::merge_received`].
    pub restores: u32,
}

impl Copy {
    pub fn of(portfolio: &Portfolio) -> Result<Self, ApiError> {
        let unavailable = |_| ApiError::StoreUnavailable;
        let workspace = portfolio.workspace()?;
        let copy = NamedTempFile::new_in(&workspace).map_err(unavailable)?;
        // The portfolio is only locked for this. What is changed later goes with the next exchange.
        let restores = portfolio.copy_to(copy.path())?;
        let source = File::open(copy.path()).map_err(unavailable)?;
        let mut content = compress(source, &workspace).map_err(unavailable)?;
        let length = content.metadata().map_err(unavailable)?.len();
        content.rewind().map_err(unavailable)?;
        Ok(Self {
            content: BufReader::new(content),
            length,
            restores,
        })
    }
}

fn compress(mut source: File, workspace: &Path) -> io::Result<File> {
    let target = BufWriter::new(tempfile::tempfile_in(workspace)?);
    // Prices compress almost as well at this level, several times faster.
    let mut encoder = ZlibEncoder::new(target, Compression::fast());
    io::copy(&mut source, &mut encoder)?;
    let mut target = encoder.finish()?;
    target.flush()?;
    Ok(target.into_inner()?)
}

/// Checks what the other device sent, like a backup that anyone may have made. [`Backup::read`]
/// bounds the unpacked size.
pub fn read(mut received: File, workspace: &Path) -> Result<Backup, ApiError> {
    received.rewind().map_err(|_| ApiError::StoreUnavailable)?;
    let content = ZlibDecoder::new(BufReader::new(received));
    Backup::read(content, workspace).map_err(|error| match error {
        // Of the decoder.
        Error::Io(error) if error.kind() == io::ErrorKind::InvalidInput => ApiError::PeerData,
        error => match ApiError::from_backup(error) {
            ApiError::FileUnreadable => ApiError::StoreUnavailable,
            _ => ApiError::PeerData,
        },
    })
}

#[cfg(test)]
mod tests {
    use jiff::{Timestamp, ZonedDateTime};
    use portfolio_core::Store;

    use super::*;

    #[test]
    fn a_copy_arrives_whole_or_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let portfolio = Portfolio::in_folder(folder.path().to_owned(), ZonedDateTime::now);
        let workspace = portfolio.workspace().unwrap();
        let mut copy = Copy::of(&portfolio).unwrap();
        let mut bytes = Vec::new();
        io::copy(&mut copy.content, &mut bytes).unwrap();
        assert_eq!(copy.length, bytes.len() as u64);
        let read = |bytes: &[u8]| {
            let mut file = tempfile::tempfile().unwrap();
            file.write_all(bytes).unwrap();
            read(file, &workspace).map(|_| ())
        };
        assert_eq!(read(&bytes), Ok(()));
        for cut in [0, 1, 10, bytes.len() / 2, bytes.len() - 1] {
            assert_eq!(read(&bytes[..cut]), Err(ApiError::PeerData), "{cut}");
        }
        for changed in [0, 5, bytes.len() / 2, bytes.len() - 1] {
            let mut bytes = bytes.clone();
            bytes[changed] ^= 0x55;
            assert_eq!(read(&bytes), Err(ApiError::PeerData), "{changed}");
        }
    }

    /// A few kilobytes that would fill the disk.
    #[test]
    fn the_unpacked_size_is_bounded() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory(Box::new(Timestamp::now)).unwrap();
        let database = folder.path().join("copy");
        store.back_up(&database).unwrap();
        let mut encoder = ZlibEncoder::new(tempfile::tempfile().unwrap(), Compression::fast());
        io::copy(&mut File::open(&database).unwrap(), &mut encoder).unwrap();
        let zeros = vec![0; 1 << 20];
        for _ in 0..300 {
            encoder.write_all(&zeros).unwrap();
        }
        let packed = encoder.finish().unwrap();
        assert!(packed.metadata().unwrap().len() < 4 << 20);
        assert_eq!(
            read(packed, folder.path()).map(|_| ()),
            Err(ApiError::PeerData)
        );
    }
}
