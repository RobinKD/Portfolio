//! Backups with a password, in the age format (<https://age-encryption.org/v1>), so that the
//! standard `age` tool can open them too.

use std::{
    fs::File,
    io::{self, BufReader, Read, Write},
    iter,
};

use age::{DecryptError, Decryptor, Encryptor, scrypt, secrecy::SecretString};

use crate::ApiError;

type Result<T> = std::result::Result<T, ApiError>;

const FORMAT: &[u8] = b"age-encryption.org/v1\n";
/// A header with a password takes about 150 bytes. A longer one is not read, because its cost
/// grows with its size.
const MAX_HEADER: usize = 1024;
const HEADER_END: &[u8] = b"\n--- ";

/// Guessing one password costs 2^17 rounds of scrypt: 128 MiB of memory and a fraction of a second,
/// which a phone can afford.
const WORK_FACTOR: u8 = 17;
/// What the standard tool uses, 256 MiB. A file asking for more could exhaust a phone.
const MAX_WORK_FACTOR: u8 = 18;

/// Whether the file is encrypted. Reads its start.
pub fn is_encrypted(source: impl Read) -> io::Result<bool> {
    let mut start = Vec::new();
    source.take(FORMAT.len() as u64).read_to_end(&mut start)?;
    Ok(start == FORMAT)
}

pub fn encrypt(mut content: impl Read, target: impl Write, password: SecretString) -> Result<()> {
    let failed = |_: io::Error| ApiError::StoreUnavailable;
    let mut recipient = scrypt::Recipient::new(password);
    recipient.set_work_factor(WORK_FACTOR);
    let encryptor = Encryptor::with_recipients(iter::once(&recipient as _));
    // Impossible with a single recipient.
    let encryptor = encryptor.map_err(|_| ApiError::FileNotWritten)?;
    let mut output = encryptor.wrap_output(target).map_err(failed)?;
    io::copy(&mut content, &mut output).map_err(failed)?;
    output.finish().map_err(failed)?.flush().map_err(failed)
}

/// Checks the password and gives the content, which is checked while it is read.
pub fn decrypt(source: File, password: SecretString) -> Result<impl Read> {
    let mut start = Vec::new();
    (&source)
        .take(MAX_HEADER as u64)
        .read_to_end(&mut start)
        .map_err(|_| ApiError::FileUnreadable)?;
    if !start
        .windows(HEADER_END.len())
        .any(|bytes| bytes == HEADER_END)
    {
        return Err(ApiError::BackupDamaged);
    }
    let source = BufReader::new(io::Cursor::new(start).chain(source));
    let decryptor = Decryptor::new_buffered(source).map_err(|_| ApiError::BackupDamaged)?;
    if !decryptor.is_scrypt() {
        // Encrypted for a key, which this application never does.
        return Err(ApiError::NotABackup);
    }
    let mut identity = scrypt::Identity::new(password);
    identity.set_max_work_factor(MAX_WORK_FACTOR);
    decryptor
        .decrypt(iter::once(&identity as _))
        .map_err(|error| match error {
            DecryptError::DecryptionFailed => ApiError::WrongPassword,
            DecryptError::ExcessiveWork { .. } => ApiError::BackupTooCostly,
            _ => ApiError::BackupDamaged,
        })
}
