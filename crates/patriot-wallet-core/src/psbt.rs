use atomicwrites::{AtomicFile, DisallowOverwrite};
use bitcoin::Psbt;
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

use crate::WalletError;

/// Exports a PSBT without overwriting an existing file.
pub fn export_bitcoin_psbt(psbt: &Psbt, path: impl AsRef<Path>) -> Result<(), WalletError> {
    let serialized = psbt.serialize();

    let file = AtomicFile::new(path.as_ref(), DisallowOverwrite);

    file.write(|temporary_file| temporary_file.write_all(&serialized))
        .map_err(|_| WalletError::PsbtExportFailed)?;

    Ok(())
}

/// Loads a binary PSBT for inspection.
pub fn load_bitcoin_psbt(path: impl AsRef<Path>) -> Result<Psbt, WalletError> {
    const MAX_PSBT_SIZE: u64 = 4 * 1024 * 1024;

    let file = File::open(path).map_err(|_| WalletError::PsbtReadFailed)?;

    let mut bytes = Vec::new();

    file.take(MAX_PSBT_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| WalletError::PsbtReadFailed)?;

    if bytes.len() as u64 > MAX_PSBT_SIZE {
        return Err(WalletError::InvalidPsbt);
    }

    let mut remaining = bytes.as_slice();

    let psbt =
        Psbt::deserialize_from_reader(&mut remaining).map_err(|_| WalletError::InvalidPsbt)?;

    if !remaining.is_empty() {
        return Err(WalletError::InvalidPsbt);
    }

    Ok(psbt)
}

/// An individual Bitcoin transaction output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitcoinPsbtOutput {
    pub index: usize,
    pub amount_sats: u64,
    pub script_pubkey: bitcoin::ScriptBuf,
}

impl BitcoinPsbtOutput {
    pub fn address(&self, network: crate::Network) -> Option<String> {
        let network = match network {
            crate::Network::Mainnet => bitcoin::Network::Bitcoin,
            crate::Network::Testnet => bitcoin::Network::Testnet,
        };

        bitcoin::Address::from_script(&self.script_pubkey, network)
            .ok()
            .map(|address| address.to_string())
    }
}

/// A read-only summary of a Bitcoin PSBT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitcoinPsbtSummary {
    pub input_count: usize,
    pub output_count: usize,
    pub total_output_sats: u64,
    pub fee_sats: Option<u64>,
    pub outputs: Vec<BitcoinPsbtOutput>,
}

/// Inspects a PSBT without signing or broadcasting it.
pub fn inspect_bitcoin_psbt(psbt: &Psbt) -> Result<BitcoinPsbtSummary, WalletError> {
    let transaction = &psbt.unsigned_tx;

    if transaction.input.is_empty()
        || transaction.output.is_empty()
        || psbt.inputs.len() != transaction.input.len()
        || psbt.outputs.len() != transaction.output.len()
    {
        return Err(WalletError::InvalidPsbt);
    }

    let total_output_sats = transaction.output.iter().try_fold(0u64, |total, output| {
        total
            .checked_add(output.value.to_sat())
            .ok_or(WalletError::AmountOverflow)
    })?;

    let fee_sats = match psbt.fee() {
        Ok(fee) => Some(fee.to_sat()),
        Err(bitcoin::psbt::Error::MissingUtxo) => None,
        Err(_) => return Err(WalletError::InvalidPsbt),
    };

    let outputs = transaction
        .output
        .iter()
        .enumerate()
        .map(|(index, output)| BitcoinPsbtOutput {
            index,
            amount_sats: output.value.to_sat(),
            script_pubkey: output.script_pubkey.clone(),
        })
        .collect();

    Ok(BitcoinPsbtSummary {
        input_count: transaction.input.len(),
        output_count: transaction.output.len(),
        total_output_sats,
        fee_sats,
        outputs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn missing_psbt_file_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("missing.psbt");

        assert!(matches!(
            load_bitcoin_psbt(&path),
            Err(WalletError::PsbtReadFailed)
        ));
    }

    #[test]
    fn malformed_psbt_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("invalid.psbt");

        fs::write(&path, b"invalid transaction data").unwrap();

        assert!(matches!(
            load_bitcoin_psbt(&path),
            Err(WalletError::InvalidPsbt)
        ));
    }

    #[test]
    fn oversized_psbt_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("oversized.psbt");

        let oversized = vec![0u8; 4 * 1024 * 1024 + 1];
        fs::write(&path, oversized).unwrap();

        assert!(matches!(
            load_bitcoin_psbt(&path),
            Err(WalletError::InvalidPsbt)
        ));
    }

    #[test]
    fn inspection_reports_correct_transaction_summary() {
        use bitcoin::{
            Amount, OutPoint, ScriptBuf, Transaction, TxIn, TxOut, Txid, absolute, hashes::Hash,
            transaction,
        };

        let transaction = Transaction {
            version: transaction::Version::TWO,
            lock_time: absolute::LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint {
                    txid: Txid::from_byte_array([3; 32]),
                    vout: 0,
                },
                ..Default::default()
            }],
            output: vec![
                TxOut {
                    value: Amount::from_sat(25_000),
                    script_pubkey: ScriptBuf::new(),
                },
                TxOut {
                    value: Amount::from_sat(24_500),
                    script_pubkey: ScriptBuf::new(),
                },
            ],
        };

        let mut psbt = Psbt::from_unsigned_tx(transaction).expect("valid unsigned transaction");

        psbt.inputs[0].witness_utxo = Some(TxOut {
            value: Amount::from_sat(50_000),
            script_pubkey: ScriptBuf::new(),
        });

        let summary = inspect_bitcoin_psbt(&psbt).expect("inspection should succeed");

        assert_eq!(summary.input_count, 1);
        assert_eq!(summary.output_count, 2);
        assert_eq!(summary.total_output_sats, 49_500);
        assert_eq!(summary.fee_sats, Some(500));
        assert_eq!(summary.outputs.len(), 2);

        assert_eq!(summary.outputs[0].index, 0);
        assert_eq!(summary.outputs[0].amount_sats, 25_000);

        assert_eq!(summary.outputs[1].index, 1);
        assert_eq!(summary.outputs[1].amount_sats, 24_500);

        assert_eq!(
            summary.outputs[0].script_pubkey,
            psbt.unsigned_tx.output[0].script_pubkey
        );

        assert_eq!(
            summary.outputs[1].script_pubkey,
            psbt.unsigned_tx.output[1].script_pubkey
        );
    }

    #[test]
    fn inspection_reports_unknown_fee_when_input_value_is_missing() {
        use bitcoin::{
            Amount, OutPoint, ScriptBuf, Transaction, TxIn, TxOut, Txid, absolute, hashes::Hash,
            transaction,
        };

        let transaction = Transaction {
            version: transaction::Version::TWO,
            lock_time: absolute::LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint {
                    txid: Txid::from_byte_array([4; 32]),
                    vout: 0,
                },
                ..Default::default()
            }],
            output: vec![TxOut {
                value: Amount::from_sat(25_000),
                script_pubkey: ScriptBuf::new(),
            }],
        };

        let psbt = Psbt::from_unsigned_tx(transaction).expect("valid unsigned transaction");

        let summary = inspect_bitcoin_psbt(&psbt).expect("inspection should succeed");

        assert_eq!(summary.input_count, 1);
        assert_eq!(summary.output_count, 1);
        assert_eq!(summary.total_output_sats, 25_000);
        assert_eq!(summary.fee_sats, None);
    }

    #[test]
    fn inspection_rejects_negative_transaction_fees() {
        use bitcoin::{
            Amount, OutPoint, ScriptBuf, Transaction, TxIn, TxOut, Txid, absolute, hashes::Hash,
            transaction,
        };

        let transaction = Transaction {
            version: transaction::Version::TWO,
            lock_time: absolute::LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint {
                    txid: Txid::from_byte_array([5; 32]),
                    vout: 0,
                },
                ..Default::default()
            }],
            output: vec![TxOut {
                value: Amount::from_sat(60_000),
                script_pubkey: ScriptBuf::new(),
            }],
        };

        let mut psbt = Psbt::from_unsigned_tx(transaction).expect("valid unsigned transaction");

        psbt.inputs[0].witness_utxo = Some(TxOut {
            value: Amount::from_sat(50_000),
            script_pubkey: ScriptBuf::new(),
        });

        assert!(matches!(
            inspect_bitcoin_psbt(&psbt),
            Err(WalletError::InvalidPsbt)
        ));
    }

    #[test]
    fn output_address_respects_selected_network() {
        use bitcoin::{Address, Network as BitcoinNetwork, address::NetworkUnchecked};

        let address = "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7"
            .parse::<Address<NetworkUnchecked>>()
            .unwrap()
            .require_network(BitcoinNetwork::Testnet)
            .unwrap();

        let output = BitcoinPsbtOutput {
            index: 0,
            amount_sats: 25_000,
            script_pubkey: address.script_pubkey(),
        };

        let testnet = output.address(crate::Network::Testnet).unwrap();
        let mainnet = output.address(crate::Network::Mainnet).unwrap();

        assert_eq!(testnet, address.to_string());
        assert!(testnet.starts_with("tb1"));
        assert!(mainnet.starts_with("bc1"));
        assert_ne!(testnet, mainnet);
    }

    #[test]
    fn non_address_output_returns_none() {
        let output = BitcoinPsbtOutput {
            index: 0,
            amount_sats: 0,
            script_pubkey: bitcoin::ScriptBuf::new(),
        };

        assert_eq!(output.address(crate::Network::Testnet), None);
        assert_eq!(output.address(crate::Network::Mainnet), None);
    }
}
