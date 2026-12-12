use std::{io::Write, path::Path};

use atomicwrites::{AtomicFile, DisallowOverwrite};
use bitcoin::Psbt;

use crate::WalletError;

/// Exports a PSBT without overwriting an existing file.
pub fn export_bitcoin_psbt(psbt: &Psbt, path: impl AsRef<Path>) -> Result<(), WalletError> {
    let serialized = psbt.serialize();

    let file = AtomicFile::new(path.as_ref(), DisallowOverwrite);

    file.write(|temporary_file| temporary_file.write_all(&serialized))
        .map_err(|_| WalletError::PsbtExportFailed)?;

    Ok(())
}
