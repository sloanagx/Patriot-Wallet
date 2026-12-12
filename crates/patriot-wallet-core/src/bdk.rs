use crate::bitcoin_state::{BitcoinWalletState, BitcoinWalletStateStore};
use crate::{BitcoinAccountXpub, BitcoinSendIntent, Network, WalletError};
use bdk_esplora::{EsploraExt, esplora_client};
use bdk_wallet::{ChangeSet, KeychainKind, Wallet, chain::Merge};
use bitcoin::Network as BitcoinNetwork;

/// A BDK descriptor wallet containing public account data only.
///
/// It cannot sign because no private key is supplied to BDK.
pub struct BdkBitcoinWatchOnlyWallet {
    wallet: Wallet,
    network: Network,
    accumulated_state: ChangeSet,
}

/// A user-configured Esplora endpoint for one Bitcoin network.
///
/// Synchronizing with an endpoint reveals derived addresses to its operator.
pub struct BitcoinEsploraEndpoint {
    network: Network,
    base_url: String,
}

impl BitcoinEsploraEndpoint {
    pub fn new(network: Network, base_url: impl Into<String>) -> Result<Self, WalletError> {
        let base_url = base_url.into();

        if base_url.trim() != base_url || !base_url.starts_with("https://") {
            return Err(WalletError::InvalidEsploraEndpoint);
        }

        Ok(Self { network, base_url })
    }
}

impl BdkBitcoinWatchOnlyWallet {
    pub fn from_bip84_account(account: &BitcoinAccountXpub) -> Result<Self, WalletError> {
        let xpub = account.encoded();
        let receive_descriptor = format!("wpkh({xpub}/0/*)");
        let change_descriptor = format!("wpkh({xpub}/1/*)");

        let bitcoin_network = match account.network() {
            Network::Mainnet => BitcoinNetwork::Bitcoin,
            Network::Testnet => BitcoinNetwork::Testnet,
        };

        let mut wallet = Wallet::create(receive_descriptor, change_descriptor)
            .network(bitcoin_network)
            .create_wallet_no_persist()
            .map_err(|_| WalletError::BdkWalletCreationFailed)?;

        let accumulated_state = wallet
            .take_staged()
            .ok_or(WalletError::BdkWalletCreationFailed)?;

        Ok(Self {
            wallet,
            network: account.network(),
            accumulated_state,
        })
    }

    /// Captures the complete state while retaining it for subsequent saves.
    pub(crate) fn state_snapshot(&mut self) -> ChangeSet {
        if let Some(changes) = self.wallet.take_staged() {
            self.accumulated_state.merge(changes);
        }

        self.accumulated_state.clone()
    }

    /// Atomically saves the complete public watch-only state.
    ///
    /// If saving fails, the accumulated state remains available for retry.
    pub fn save_state(&mut self, path: impl Into<std::path::PathBuf>) -> Result<(), WalletError> {
        let state = BitcoinWalletState::new(self.state_snapshot());
        BitcoinWalletStateStore::new(path).save(&state)
    }

    /// Loads saved state only if it matches the expected account and network.
    ///
    /// A missing file returns None. Invalid or mismatched state returns an error.
    pub fn load_state(
        account: &BitcoinAccountXpub,
        path: impl Into<std::path::PathBuf>,
    ) -> Result<Option<Self>, WalletError> {
        let Some(accumulated_state) = BitcoinWalletStateStore::new(path).load()? else {
            return Ok(None);
        };

        let bitcoin_network = match account.network() {
            Network::Mainnet => BitcoinNetwork::Bitcoin,
            Network::Testnet => BitcoinNetwork::Testnet,
        };

        let xpub = account.encoded();
        let genesis_hash =
            bitcoin::blockdata::constants::genesis_block(bitcoin_network).block_hash();

        let wallet = Wallet::load()
            .descriptor(KeychainKind::External, Some(format!("wpkh({xpub}/0/*)")))
            .descriptor(KeychainKind::Internal, Some(format!("wpkh({xpub}/1/*)")))
            .check_network(bitcoin_network)
            .check_genesis_hash(genesis_hash)
            .load_wallet_no_persist(accumulated_state.clone())
            .map_err(|_| WalletError::BdkWalletLoadFailed)?
            .ok_or(WalletError::InvalidStoredWalletState)?;

        Ok(Some(Self {
            wallet,
            network: account.network(),
            accumulated_state,
        }))
    }

    /// Returns a deterministic receive address without marking it as used.
    pub fn receive_address_at(&self, index: u32) -> String {
        self.wallet
            .peek_address(KeychainKind::External, index)
            .address
            .to_string()
    }

    /// Returns a deterministic change address without marking it as used.
    pub fn change_address_at(&self, index: u32) -> String {
        self.wallet
            .peek_address(KeychainKind::Internal, index)
            .address
            .to_string()
    }

    /// Performs a read-only full scan through the configured Esplora endpoint.
    ///
    /// Updates remain in memory until the caller successfully calls save_state.
    pub fn full_scan(
        &mut self,
        endpoint: &BitcoinEsploraEndpoint,
        stop_gap: usize,
    ) -> Result<(), WalletError> {
        if endpoint.network != self.network {
            return Err(WalletError::EsploraNetworkMismatch);
        }

        if stop_gap == 0 {
            return Err(WalletError::InvalidSyncConfiguration);
        }

        let client = esplora_client::Builder::new(&endpoint.base_url).build_blocking();
        let update = client
            .full_scan(self.wallet.start_full_scan(), stop_gap, 5)
            .map_err(|_| WalletError::EsploraSyncFailed)?;

        self.wallet
            .apply_update(update)
            .map_err(|_| WalletError::EsploraSyncFailed)?;

        Ok(())
    }

    /// Builds an unsigned payment using the wallet's current local state.
    ///
    /// Save the wallet state before exporting the PSBT so any change-address
    /// reservation is persisted. This method does not sign or broadcast.
    pub fn build_unsigned_payment(
        &mut self,
        intent: &BitcoinSendIntent,
    ) -> Result<bitcoin::Psbt, WalletError> {
        if intent.network() != self.network {
            return Err(WalletError::WalletNetworkMismatch);
        }

        let bitcoin_network = match self.network {
            Network::Mainnet => BitcoinNetwork::Bitcoin,
            Network::Testnet => BitcoinNetwork::Testnet,
        };

        let recipient = intent
            .recipient()
            .as_str()
            .parse::<bitcoin::Address<bitcoin::address::NetworkUnchecked>>()
            .map_err(|_| WalletError::InvalidAddress)?
            .require_network(bitcoin_network)
            .map_err(|_| WalletError::AddressNetworkMismatch)?;

        let mut builder = self.wallet.build_tx();
        builder.add_recipient(
            recipient.script_pubkey(),
            bitcoin::Amount::from_sat(intent.amount().sats()),
        );
        builder.fee_rate(intent.fee_rate().as_bitcoin());

        builder.finish().map_err(|error| match error {
            bdk_wallet::error::CreateTxError::CoinSelection(_) => WalletError::InsufficientFunds,
            _ => WalletError::BitcoinTransactionBuildFailed,
        })
    }

    /// Checks whether an output belongs to a script recognized
    /// by this wallet's current address index.
    pub fn recognizes_output(&self, output: &crate::BitcoinPsbtOutput) -> bool {
        self.wallet.is_mine(output.script_pubkey.clone())
    }

    /// Total confirmed and unconfirmed balance in satoshis from the latest scan.
    pub fn balance_sats(&self) -> u64 {
        self.wallet.balance().total().to_sat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Asset, AssetId, BitcoinAddressValidator, BitcoinAmount, BitcoinFeeRate, Blockchain,
        RecipientAddress, RecoveryPhrase, derive_bitcoin_bip84_account,
    };

    fn payment_to(wallet: &BdkBitcoinWatchOnlyWallet, network: Network) -> BitcoinSendIntent {
        let asset = AssetId::new(Asset::Bitcoin, Blockchain::Bitcoin).expect("valid Bitcoin asset");

        let recipient = RecipientAddress::parse(
            asset,
            network,
            &wallet.receive_address_at(0),
            &BitcoinAddressValidator,
        )
        .expect("valid recipient");

        BitcoinSendIntent::new(
            network,
            recipient,
            BitcoinAmount::from_sats(25_000),
            BitcoinFeeRate::from_sat_per_vb(2).expect("valid fee rate"),
        )
        .expect("valid payment intent")
    }

    #[test]
    fn unsigned_payment_rejects_an_empty_wallet() {
        let account = testnet_account();
        let mut wallet =
            BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).expect("wallet should create");
        let intent = payment_to(&wallet, Network::Testnet);

        assert!(matches!(
            wallet.build_unsigned_payment(&intent),
            Err(WalletError::InsufficientFunds)
        ));
    }

    #[test]
    fn unsigned_payment_rejects_the_wrong_wallet_network() {
        let phrase = RecoveryPhrase::generate_24().expect("valid phrase");
        let seed = phrase.derive_seed();
        let mainnet_account = derive_bitcoin_bip84_account(&seed, Network::Mainnet)
            .expect("mainnet account should derive");
        let mainnet_wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&mainnet_account)
            .expect("mainnet wallet should create");
        let intent = payment_to(&mainnet_wallet, Network::Mainnet);

        let account = testnet_account();
        let mut testnet_wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account)
            .expect("testnet wallet should create");

        assert!(matches!(
            testnet_wallet.build_unsigned_payment(&intent),
            Err(WalletError::WalletNetworkMismatch)
        ));
    }
    #[test]
    fn funded_wallet_builds_an_unsigned_payment_with_change() {
        use bitcoin::{
            Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness,
            absolute, hashes::Hash, transaction,
        };

        let account = testnet_account();
        let mut wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).unwrap();
        let receive = wallet.wallet.reveal_next_address(KeychainKind::External);

        let funding = Transaction {
            version: transaction::Version::TWO,
            lock_time: absolute::LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint {
                    txid: Txid::from_byte_array([2; 32]),
                    vout: 0,
                },
                script_sig: ScriptBuf::new(),
                sequence: Sequence::MAX,
                witness: Witness::default(),
            }],
            output: vec![TxOut {
                value: Amount::from_sat(50_000),
                script_pubkey: receive.address.script_pubkey(),
            }],
        };

        let funding_txid = funding.compute_txid();
        wallet
            .wallet
            .apply_unconfirmed_txs([(funding, 1_700_000_000)]);

        // Use a separate wallet as the recipient.
        let recipient_account = testnet_account();
        let recipient_wallet =
            BdkBitcoinWatchOnlyWallet::from_bip84_account(&recipient_account).unwrap();
        let intent = payment_to(&recipient_wallet, Network::Testnet);
        let recipient_script = recipient_wallet
            .wallet
            .peek_address(KeychainKind::External, 0)
            .address
            .script_pubkey();

        let psbt = wallet
            .build_unsigned_payment(&intent)
            .expect("funded wallet should build payment");

        assert_eq!(psbt.unsigned_tx.input.len(), 1);
        assert_eq!(
            psbt.unsigned_tx.input[0].previous_output,
            OutPoint {
                txid: funding_txid,
                vout: 0,
            }
        );
        assert_eq!(psbt.unsigned_tx.output.len(), 2);

        let payment = psbt
            .unsigned_tx
            .output
            .iter()
            .find(|output| output.script_pubkey == recipient_script)
            .expect("recipient output should exist");
        assert_eq!(payment.value.to_sat(), 25_000);

        let change = psbt
            .unsigned_tx
            .output
            .iter()
            .find(|output| output.script_pubkey != recipient_script)
            .expect("change output should exist");
        assert!(wallet.wallet.is_mine(change.script_pubkey.clone()));

        // Verify ownership detection through the PSBT inspector.
        let summary = crate::inspect_bitcoin_psbt(&psbt).expect("PSBT inspection should succeed");

        let recipient_output = summary
            .outputs
            .iter()
            .find(|output| output.script_pubkey == recipient_script)
            .expect("recipient output should exist");

        let change_output = summary
            .outputs
            .iter()
            .find(|output| output.script_pubkey == change.script_pubkey)
            .expect("change output should exist");

        assert!(!wallet.recognizes_output(recipient_output));
        assert!(wallet.recognizes_output(change_output));
        assert!(recipient_wallet.recognizes_output(recipient_output));
        assert!(!recipient_wallet.recognizes_output(change_output));

        let fee = psbt.fee().expect("fee should be calculable").to_sat();
        assert!(fee > 0);
        assert_eq!(payment.value.to_sat() + change.value.to_sat() + fee, 50_000);

        for input in &psbt.unsigned_tx.input {
            assert!(input.script_sig.is_empty());
            assert!(input.witness.is_empty());
        }

        for input in &psbt.inputs {
            assert!(input.partial_sigs.is_empty());
            assert!(input.final_script_sig.is_none());
            assert!(input.final_script_witness.is_none());
        }

        // Export the unsigned transaction.
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("payment.psbt");

        wallet
            .save_state(directory.path().join("state.json"))
            .unwrap();

        crate::export_bitcoin_psbt(&psbt, &path).expect("PSBT export should succeed");

        // Reopen and verify the exported transaction.
        let bytes = std::fs::read(&path).unwrap();
        let restored = crate::load_bitcoin_psbt(&path).expect("exported PSBT should load");

        assert_eq!(restored, psbt);

        // Refuse to overwrite an existing export.
        let result = crate::export_bitcoin_psbt(&psbt, &path);

        assert!(matches!(result, Err(WalletError::PsbtExportFailed)));

        assert_eq!(std::fs::read(&path).unwrap(), bytes);

        let mut corrupted = bytes.clone();
        corrupted.extend_from_slice(b"unexpected trailing data");

        std::fs::write(&path, corrupted).unwrap();

        assert!(matches!(
            crate::load_bitcoin_psbt(&path),
            Err(WalletError::InvalidPsbt)
        ));
    }

    fn testnet_account() -> BitcoinAccountXpub {
        let phrase = RecoveryPhrase::generate_24().expect("generation should succeed");
        let seed = phrase.derive_seed();

        derive_bitcoin_bip84_account(&seed, Network::Testnet)
            .expect("testnet account derivation should succeed")
    }

    #[test]
    fn bdk_receive_descriptor_matches_existing_bip84_derivation() {
        let account = testnet_account();
        let expected = account
            .derive_receive_address(0)
            .expect("receive address should derive");

        let bdk_wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account)
            .expect("BDK wallet should create");

        assert_eq!(bdk_wallet.receive_address_at(0), expected.encoded());
    }

    #[test]
    fn bdk_derives_testnet_receive_and_change_addresses() {
        let account = testnet_account();
        let bdk_wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account)
            .expect("BDK wallet should create");

        let receive = bdk_wallet.receive_address_at(0);
        let change = bdk_wallet.change_address_at(0);

        assert!(receive.starts_with("tb1q"));
        assert!(change.starts_with("tb1q"));
        assert_ne!(receive, change);
    }

    #[test]
    fn endpoint_requires_https_and_has_an_explicit_network() {
        assert!(BitcoinEsploraEndpoint::new(Network::Testnet, "https://example.test/api").is_ok());
        assert!(matches!(
            BitcoinEsploraEndpoint::new(Network::Testnet, "http://example.test/api"),
            Err(WalletError::InvalidEsploraEndpoint)
        ));
    }

    #[test]
    fn sync_rejects_an_endpoint_for_the_wrong_network_before_connecting() {
        let account = testnet_account();
        let mut bdk_wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account)
            .expect("BDK wallet should create");
        let endpoint = BitcoinEsploraEndpoint::new(Network::Mainnet, "https://example.test/api")
            .expect("endpoint should be valid");

        let result = bdk_wallet.full_scan(&endpoint, 20);

        assert!(matches!(result, Err(WalletError::EsploraNetworkMismatch)));
    }

    #[test]
    fn snapshots_preserve_initial_state_and_accumulate_address_updates() {
        let account = testnet_account();
        let mut wallet =
            BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).expect("wallet should create");

        wallet.wallet.reveal_next_address(KeychainKind::External);
        let first = wallet.state_snapshot();

        wallet.wallet.reveal_next_address(KeychainKind::External);
        let second = wallet.state_snapshot();

        assert!(second.descriptor.is_some());
        assert!(second.change_descriptor.is_some());
        assert_eq!(second.network, Some(BitcoinNetwork::Testnet));
        assert_eq!(second.local_chain, first.local_chain);

        assert_eq!(first.indexer.last_revealed.values().copied().max(), Some(0));
        assert_eq!(
            second.indexer.last_revealed.values().copied().max(),
            Some(1)
        );

        // Capturing again without changes must preserve the complete state.
        assert_eq!(wallet.state_snapshot(), second);
    }

    #[test]
    fn wallet_state_can_be_saved_multiple_times() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("bitcoin-state.json");
        let account = testnet_account();
        let mut wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).unwrap();

        wallet.save_state(&path).unwrap();

        wallet.wallet.reveal_next_address(KeychainKind::External);
        wallet.save_state(&path).unwrap();

        let stored = BitcoinWalletStateStore::new(&path)
            .load()
            .unwrap()
            .expect("saved state should exist");

        assert_eq!(stored, wallet.state_snapshot());
        assert!(stored.descriptor.is_some());
        assert_eq!(
            stored.indexer.last_revealed.values().copied().max(),
            Some(0)
        );
    }

    #[test]
    fn failed_save_can_be_retried_without_losing_state() {
        let directory = tempfile::tempdir().unwrap();
        let blocked_parent = directory.path().join("not-a-directory");
        std::fs::write(&blocked_parent, b"blocks directory creation").unwrap();

        let account = testnet_account();
        let mut wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).unwrap();
        wallet.wallet.reveal_next_address(KeychainKind::External);

        let expected = wallet.state_snapshot();

        assert!(matches!(
            wallet.save_state(blocked_parent.join("state.json")),
            Err(WalletError::WalletStateStorageFailed)
        ));

        let valid_path = directory.path().join("state.json");
        wallet.save_state(&valid_path).unwrap();

        let stored = BitcoinWalletStateStore::new(valid_path)
            .load()
            .unwrap()
            .expect("retried save should exist");

        assert_eq!(stored, expected);
    }

    #[test]
    fn restored_wallet_continues_from_saved_address_index() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.json");
        let account = testnet_account();
        let mut original = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).unwrap();

        original.wallet.reveal_next_address(KeychainKind::External);
        original.wallet.reveal_next_address(KeychainKind::External);
        original.save_state(&path).unwrap();

        let mut restored = BdkBitcoinWatchOnlyWallet::load_state(&account, &path)
            .unwrap()
            .expect("saved wallet should load");

        assert_eq!(
            restored.receive_address_at(0),
            original.receive_address_at(0)
        );
        assert_eq!(restored.change_address_at(0), original.change_address_at(0));

        let next = restored.wallet.reveal_next_address(KeychainKind::External);
        assert_eq!(next.index, 2);

        restored.save_state(&path).unwrap();

        let mut reloaded = BdkBitcoinWatchOnlyWallet::load_state(&account, &path)
            .unwrap()
            .unwrap();

        assert_eq!(
            reloaded
                .wallet
                .reveal_next_address(KeychainKind::External)
                .index,
            3
        );
    }

    #[test]
    fn saved_state_from_another_account_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.json");
        let account = testnet_account();
        let other_account = testnet_account();
        let mut wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).unwrap();

        wallet.save_state(&path).unwrap();

        assert!(matches!(
            BdkBitcoinWatchOnlyWallet::load_state(&other_account, &path),
            Err(WalletError::BdkWalletLoadFailed)
        ));
    }

    #[test]
    fn saved_state_with_wrong_network_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.json");
        let account = testnet_account();
        let mut wallet = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).unwrap();

        let mut state = wallet.state_snapshot();
        state.network = Some(BitcoinNetwork::Bitcoin);

        BitcoinWalletStateStore::new(&path)
            .save(&BitcoinWalletState::new(state))
            .unwrap();

        assert!(matches!(
            BdkBitcoinWatchOnlyWallet::load_state(&account, &path),
            Err(WalletError::BdkWalletLoadFailed)
        ));
    }

    #[test]
    fn received_transaction_and_balance_survive_reopening() {
        use bitcoin::{
            Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness,
            absolute, hashes::Hash, transaction,
        };

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.json");
        let account = testnet_account();
        let mut original = BdkBitcoinWatchOnlyWallet::from_bip84_account(&account).unwrap();

        let receive = original.wallet.reveal_next_address(KeychainKind::External);

        let payment = Transaction {
            version: transaction::Version::TWO,
            lock_time: absolute::LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint {
                    txid: Txid::from_byte_array([1; 32]),
                    vout: 0,
                },
                script_sig: ScriptBuf::new(),
                sequence: Sequence::MAX,
                witness: Witness::default(),
            }],
            output: vec![TxOut {
                value: Amount::from_sat(50_000),
                script_pubkey: receive.address.script_pubkey(),
            }],
        };

        let txid = payment.compute_txid();
        original
            .wallet
            .apply_unconfirmed_txs([(payment.clone(), 1_700_000_000)]);

        assert_eq!(original.balance_sats(), 50_000);
        original.save_state(&path).unwrap();
        drop(original);

        let mut restored = BdkBitcoinWatchOnlyWallet::load_state(&account, &path)
            .unwrap()
            .expect("saved wallet should load");

        assert_eq!(restored.balance_sats(), 50_000);

        let stored_payment = restored
            .wallet
            .tx_graph()
            .get_tx(txid)
            .expect("received transaction should survive reopening");

        assert_eq!(stored_payment.as_ref(), &payment);

        // Saving again without new updates must retain the transaction.
        restored.save_state(&path).unwrap();
        drop(restored);

        let reopened = BdkBitcoinWatchOnlyWallet::load_state(&account, &path)
            .unwrap()
            .unwrap();

        assert_eq!(reopened.balance_sats(), 50_000);
        assert!(reopened.wallet.tx_graph().get_tx(txid).is_some());
    }
}
