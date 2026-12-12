use std::{env, path::PathBuf, process::ExitCode};

use patriot_wallet_core::{
    Asset, AssetId, BdkBitcoinWatchOnlyWallet, BitcoinAddressValidator, BitcoinAmount,
    BitcoinEsploraEndpoint, BitcoinFeeRate, BitcoinSendIntent, Blockchain,
    DogecoinAddressValidator, EthereumAddressValidator, Network, PersistentBitcoinReceiveAccount,
    PersistentDogecoinReceiveAccount, PersistentEthereumReceiveAccount, RecipientAddress,
    SolanaAddressValidator, WalletId, create_testnet_dogecoin_receive_account,
    create_testnet_ethereum_receive_account, create_testnet_solana_receive_account,
    create_testnet_wallet, export_bitcoin_psbt, inspect_bitcoin_psbt,
    issue_next_testnet_solana_receive_address, load_bitcoin_psbt,
    restore_testnet_dogecoin_receive_account, restore_testnet_ethereum_receive_account,
    restore_testnet_solana_receive_account, restore_testnet_wallet,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("Error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut arguments = env::args().skip(1);
    let command = arguments.next().ok_or_else(usage)?;

    match command.as_str() {
        "validate-ethereum-address" => validate_ethereum_address(arguments),
        "validate-dogecoin-address" => validate_dogecoin_address(arguments),
        "new-ethereum-receive-address" => new_ethereum_receive_address(arguments),
        "validate-solana-address" => validate_solana_address(arguments),
        "verify-testnet-wallet" => verify_testnet_wallet(arguments),
        "new-receive-address" => new_receive_address(arguments),
        "create-dogecoin-testnet-account" => create_dogecoin_testnet_account(arguments),
        "new-dogecoin-receive-address" => new_dogecoin_receive_address(arguments),
        "create-ethereum-testnet-account" => create_ethereum_testnet_account(arguments),
        "create-solana-testnet-account" => create_solana_testnet_account(arguments),
        "new-solana-receive-address" => new_solana_receive_address(arguments),
        "inspect-psbt" => inspect_psbt(arguments),
        "verify-solana-testnet-account" => verify_solana_testnet_account(arguments),
        "ethereum-token-receive-address" => ethereum_token_receive_address(arguments),
        "verify-dogecoin-testnet-account" => verify_dogecoin_testnet_account(arguments),
        "verify-ethereum-testnet-account" => verify_ethereum_testnet_account(arguments),
        "create-testnet" => create_testnet(arguments),
        "testnet-balance" => testnet_balance(arguments),
        "cached-testnet-balance" => cached_testnet_balance(arguments),
        "create-testnet-psbt" => create_testnet_psbt(arguments),
        "wallet-info" => wallet_info(arguments),
        _ => Err(usage()),
    }
}

fn create_dogecoin_testnet_account(
    mut arguments: impl Iterator<Item = String>,
) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let mut account =
        create_testnet_dogecoin_receive_account(wallet_id, PathBuf::from(metadata_path))
            .map_err(|error| format!("{error:?}"))?;

    let address = account
        .issue_next_receive_address()
        .map_err(|error| format!("{error:?}"))?;

    println!("Dogecoin testnet receive account created.");
    println!("First receive address: {}", address.encoded());
    println!("Metadata: public watch-only data only.");
    Ok(())
}

fn new_dogecoin_receive_address(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let mut account = PersistentDogecoinReceiveAccount::load(PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    let address = account
        .issue_next_receive_address()
        .map_err(|error| format!("{error:?}"))?;

    println!(
        "New Dogecoin testnet receive address: {}",
        address.encoded()
    );
    println!("Address index: {}", address.index());
    Ok(())
}

fn create_ethereum_testnet_account(
    mut arguments: impl Iterator<Item = String>,
) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let mut account =
        create_testnet_ethereum_receive_account(wallet_id, PathBuf::from(metadata_path))
            .map_err(|error| format!("{error:?}"))?;

    let address = account
        .issue_next_receive_address()
        .map_err(|error| format!("{error:?}"))?;

    println!("Ethereum testnet receive account created.");
    println!("First receive address: {}", address.encoded());
    println!("Metadata: public watch-only data only.");
    Ok(())
}

fn create_solana_testnet_account(
    mut arguments: impl Iterator<Item = String>,
) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let address = create_testnet_solana_receive_account(wallet_id, PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    println!("Solana testnet receive account created.");
    println!("First receive address: {}", address.encoded());
    println!("Account index: {}", address.account_index());
    println!("Metadata: public watch-only data only.");
    Ok(())
}

fn new_solana_receive_address(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let address =
        issue_next_testnet_solana_receive_address(wallet_id, PathBuf::from(metadata_path))
            .map_err(|error| format!("{error:?}"))?;

    println!("New Solana testnet receive address: {}", address.encoded());
    println!("Account index: {}", address.account_index());
    Ok(())
}

fn create_testnet(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let mut wallet = create_testnet_wallet(wallet_id, PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    let first_address = wallet
        .issue_next_receive_address()
        .map_err(|error| format!("{error:?}"))?;

    println!("Testnet wallet created.");
    println!("Wallet ID: {}", wallet.wallet_id().as_str());
    println!("First receive address: {}", first_address.encoded());
    println!("Recovery phrase: stored in the operating-system credential vault.");
    println!("Metadata: public watch-only data only.");
    Ok(())
}

fn new_receive_address(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let mut account = PersistentBitcoinReceiveAccount::load(PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    let address = account
        .issue_next_receive_address()
        .map_err(|error| format!("{error:?}"))?;

    println!("New Bitcoin testnet receive address: {}", address.encoded());
    println!("Address index: {}", address.index());
    Ok(())
}

fn new_ethereum_receive_address(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let mut account = PersistentEthereumReceiveAccount::load(PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    let address = account
        .issue_next_receive_address()
        .map_err(|error| format!("{error:?}"))?;

    println!(
        "New Ethereum testnet receive address: {}",
        address.encoded()
    );
    println!("Address index: {}", address.index());
    Ok(())
}

fn ethereum_token_receive_address(
    mut arguments: impl Iterator<Item = String>,
) -> Result<(), String> {
    let token = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let token = match token.as_str() {
        "usdt" => Asset::TetherUsd,
        "usdc" => Asset::UsdCoin,
        _ => return Err("Token must be usdt or usdc.".to_string()),
    };

    let asset = AssetId::new(token, Blockchain::Ethereum).map_err(|error| format!("{error:?}"))?;

    let account = PersistentEthereumReceiveAccount::load(PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    let address = account
        .last_issued_receive_address()
        .map_err(|error| format!("{error:?}"))?;

    println!(
        "{} on Ethereum testnet receive address: {}",
        asset.asset.ticker(),
        address.encoded()
    );
    println!("Address index: {}", address.index());
    println!("This is the same account address used for ETH.");
    Ok(())
}

fn validate_ethereum_address(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let address = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let asset = AssetId::new(Asset::Ethereum, Blockchain::Ethereum)
        .map_err(|error| format!("{error:?}"))?;

    let recipient =
        RecipientAddress::parse(asset, Network::Testnet, address, &EthereumAddressValidator)
            .map_err(|error| format!("{error:?}"))?;

    println!("Valid Ethereum address: {}", recipient.as_str());
    Ok(())
}

fn validate_solana_address(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let address = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let asset =
        AssetId::new(Asset::Solana, Blockchain::Solana).map_err(|error| format!("{error:?}"))?;

    let recipient =
        RecipientAddress::parse(asset, Network::Testnet, address, &SolanaAddressValidator)
            .map_err(|error| format!("{error:?}"))?;

    println!("Valid Solana address: {}", recipient.as_str());
    Ok(())
}

fn validate_dogecoin_address(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let address = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let asset = AssetId::new(Asset::Dogecoin, Blockchain::Dogecoin)
        .map_err(|error| format!("{error:?}"))?;

    let recipient =
        RecipientAddress::parse(asset, Network::Testnet, address, &DogecoinAddressValidator)
            .map_err(|error| format!("{error:?}"))?;

    println!("Valid Dogecoin testnet address: {}", recipient.as_str());
    Ok(())
}

fn testnet_balance(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let metadata_path = PathBuf::from(arguments.next().ok_or_else(usage)?);

    if arguments.next().is_some() {
        return Err(usage());
    }

    let account = PersistentBitcoinReceiveAccount::load(&metadata_path)
        .map_err(|error| format!("{error:?}"))?;

    if account.metadata().network != Network::Testnet {
        return Err("testnet-balance only accepts testnet metadata".to_string());
    }

    // Append a suffix so the state file stays separate from account metadata.
    let mut state_filename = metadata_path.as_os_str().to_os_string();
    state_filename.push(".bitcoin-state.json");
    let state_path = PathBuf::from(state_filename);

    let mut watch_only = account
        .watch_only_wallet_with_state(&state_path)
        .map_err(|error| format!("{error:?}"))?;

    let endpoint =
        BitcoinEsploraEndpoint::new(Network::Testnet, "https://mempool.space/testnet/api")
            .map_err(|error| format!("{error:?}"))?;

    watch_only
        .full_scan(&endpoint, 20)
        .map_err(|error| format!("{error:?}"))?;

    watch_only
        .save_state(&state_path)
        .map_err(|error| format!("Could not save Bitcoin state: {error:?}"))?;

    println!(
        "Bitcoin testnet balance: {} sats",
        watch_only.balance_sats()
    );
    println!("Bitcoin state saved to: {}", state_path.display());

    Ok(())
}

fn inspect_psbt(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let path = PathBuf::from(arguments.next().ok_or_else(usage)?);

    let network = match arguments.next().as_deref() {
        Some("testnet") => Network::Testnet,
        Some("mainnet") => Network::Mainnet,
        _ => return Err(usage()),
    };

    if arguments.next().is_some() {
        return Err(usage());
    }

    let psbt =
        load_bitcoin_psbt(&path).map_err(|error| format!("Could not load PSBT: {error:?}"))?;

    let summary = inspect_bitcoin_psbt(&psbt)
        .map_err(|error| format!("Could not inspect PSBT: {error:?}"))?;

    println!("Bitcoin PSBT Summary");
    println!("--------------------");
    println!("Address display network: {network:?}");
    println!("Inputs: {}", summary.input_count);
    println!("Outputs: {}", summary.output_count);
    println!("Total output value: {} sats", summary.total_output_sats);

    match summary.fee_sats {
        Some(fee) => println!("Transaction fee: {fee} sats"),
        None => println!("Transaction fee: Unknown"),
    }

    println!();
    println!("Transaction Outputs");
    println!("-------------------");

    for output in &summary.outputs {
        println!("Output #{}", output.index);
        println!("  Amount: {} sats", output.amount_sats);

        match output.address(network) {
            Some(address) => println!("  Address: {address}"),
            None => println!("  Script: {}", output.script_pubkey),
        }

        println!();
    }

    println!("Total output value includes any change.");
    println!("The selected network controls address formatting.");
    println!("Values are based on the supplied PSBT and are unverified.");

    Ok(())
}

fn create_testnet_psbt(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let metadata_path = PathBuf::from(arguments.next().ok_or_else(usage)?);
    let address = arguments.next().ok_or_else(usage)?;
    let amount = arguments.next().ok_or_else(usage)?;
    let fee_rate = arguments.next().ok_or_else(usage)?;
    let output_path = PathBuf::from(arguments.next().ok_or_else(usage)?);

    if arguments.next().is_some() {
        return Err(usage());
    }

    if output_path.extension().and_then(|ext| ext.to_str()) != Some("psbt") {
        return Err("Output file must have a .psbt extension.".to_string());
    }

    if output_path.exists() {
        return Err("Output file already exists.".to_string());
    }

    let amount = amount
        .parse::<u64>()
        .map_err(|_| "Invalid amount in satoshis.".to_string())?;

    let fee_rate = fee_rate
        .parse::<u64>()
        .map_err(|_| "Invalid fee rate.".to_string())?;

    let fee_rate =
        BitcoinFeeRate::from_sat_per_vb(fee_rate).map_err(|error| format!("{error:?}"))?;

    let asset =
        AssetId::new(Asset::Bitcoin, Blockchain::Bitcoin).map_err(|error| format!("{error:?}"))?;

    let recipient =
        RecipientAddress::parse(asset, Network::Testnet, &address, &BitcoinAddressValidator)
            .map_err(|error| format!("{error:?}"))?;

    let intent = BitcoinSendIntent::new(
        Network::Testnet,
        recipient,
        BitcoinAmount::from_sats(amount),
        fee_rate,
    )
    .map_err(|error| format!("{error:?}"))?;

    let (mut wallet, state_path) = load_saved_testnet_wallet(&metadata_path)?;

    let psbt = wallet
        .build_unsigned_payment(&intent)
        .map_err(|error| format!("{error:?}"))?;

    let fee = psbt
        .fee()
        .map_err(|_| "Could not calculate transaction fee.".to_string())?
        .to_sat();

    wallet
        .save_state(&state_path)
        .map_err(|error| format!("Could not save wallet state: {error:?}"))?;

    export_bitcoin_psbt(&psbt, &output_path)
        .map_err(|error| format!("Could not export PSBT: {error:?}"))?;

    println!("Unsigned Bitcoin testnet transaction created.");
    println!("Recipient: {address}");
    println!("Amount: {amount} sats");
    println!("Transaction fee: {fee} sats");
    println!("Saved to: {}", output_path.display());
    println!("Built from saved wallet data, which may be outdated.");
    println!("Transaction has not been signed or broadcast.");

    Ok(())
}

fn load_saved_testnet_wallet(
    metadata_path: &std::path::Path,
) -> Result<(BdkBitcoinWatchOnlyWallet, PathBuf), String> {
    let account = PersistentBitcoinReceiveAccount::load(metadata_path)
        .map_err(|error| format!("{error:?}"))?;

    if account.metadata().network != Network::Testnet {
        return Err("Only Bitcoin testnet metadata is supported.".to_string());
    }

    let mut state_filename = metadata_path.as_os_str().to_os_string();
    state_filename.push(".bitcoin-state.json");
    let state_path = PathBuf::from(state_filename);

    let wallet = account
        .load_watch_only_wallet_state(&state_path)
        .map_err(|error| format!("{error:?}"))?
        .ok_or_else(|| "No saved Bitcoin state found. Run testnet-balance first.".to_string())?;

    Ok((wallet, state_path))
}

fn cached_testnet_balance(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let metadata_path = PathBuf::from(arguments.next().ok_or_else(usage)?);

    if arguments.next().is_some() {
        return Err(usage());
    }

    let (wallet, _) = load_saved_testnet_wallet(&metadata_path)?;

    println!(
        "Cached Bitcoin testnet balance: {} sats",
        wallet.balance_sats()
    );

    println!("Saved data only; this balance may be outdated.");

    Ok(())
}

fn verify_solana_testnet_account(
    mut arguments: impl Iterator<Item = String>,
) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let account = restore_testnet_solana_receive_account(wallet_id, PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    println!("Solana recovery verification passed.");
    println!("Next account index: {}", account.next_account_index());
    Ok(())
}

fn verify_dogecoin_testnet_account(
    mut arguments: impl Iterator<Item = String>,
) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let account = restore_testnet_dogecoin_receive_account(wallet_id, PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    println!("Dogecoin recovery verification passed.");
    println!(
        "Next receive-address index: {}",
        account.next_receive_index()
    );
    Ok(())
}

fn verify_ethereum_testnet_account(
    mut arguments: impl Iterator<Item = String>,
) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let account = restore_testnet_ethereum_receive_account(wallet_id, PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    println!("Ethereum recovery verification passed.");
    println!(
        "Next receive-address index: {}",
        account.next_receive_index()
    );
    Ok(())
}

fn verify_testnet_wallet(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let wallet_id = arguments.next().ok_or_else(usage)?;
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let wallet_id = WalletId::new(wallet_id).map_err(|error| format!("{error:?}"))?;

    let wallet = restore_testnet_wallet(wallet_id, PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    println!("Wallet recovery verification passed.");
    println!("Wallet ID: {}", wallet.wallet_id().as_str());
    println!(
        "Next receive-address index: {}",
        wallet.next_receive_index()
    );
    Ok(())
}

fn wallet_info(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let metadata_path = arguments.next().ok_or_else(usage)?;

    if arguments.next().is_some() {
        return Err(usage());
    }

    let account = PersistentBitcoinReceiveAccount::load(PathBuf::from(metadata_path))
        .map_err(|error| format!("{error:?}"))?;

    let metadata = account.metadata();

    println!("Wallet information");
    println!("Network: {:?}", metadata.network);
    println!("Account public key: {}", metadata.account_xpub);
    println!(
        "Next receive-address index: {}",
        metadata.next_receive_address_index
    );
    println!("This command does not access the recovery phrase.");
    Ok(())
}

fn usage() -> String {
    "Usage:\n  patriot-wallet-cli create-testnet <wallet-id> <metadata-path>\n  patriot-wallet-cli create-ethereum-testnet-account <wallet-id> <metadata-path>\n  patriot-wallet-cli create-solana-testnet-account <wallet-id> <metadata-path>\n   patriot-wallet-cli verify-solana-testnet-account <wallet-id> <metadata-path>\n  patriot-wallet-cli create-dogecoin-testnet-account <wallet-id> <metadata-path>\n  patriot-wallet-cli wallet-info <metadata-path>\n  patriot-wallet-cli new-receive-address <metadata-path>\n  patriot-wallet-cli new-ethereum-receive-address <metadata-path>\n patriot-wallet-cli ethereum-token-receive-address <usdt|usdc> <metadata-path>\n  patriot-wallet-cli new-solana-receive-address <wallet-id> <metadata-path>\n  patriot-wallet-cli new-dogecoin-receive-address <metadata-path>\n  patriot-wallet-cli testnet-balance <metadata-path>\n patriot-wallet-cli cached-testnet-balance <metadata-path>patriot-wallet-cli create-testnet-psbt <metadata-path> <recipient> <amount-sats> <fee-sat-vb> <output.psbt>\n  \n  patriot-wallet-cli validate-ethereum-address <address>\n  patriot-wallet-cli validate-solana-address <address>\n  patriot-wallet-cli validate-dogecoin-address <address>\n  patriot-wallet-cli verify-testnet-wallet <wallet-id> <metadata-path>\n patriot-wallet-cli verify-ethereum-testnet-account <wallet-id> <metadata-path>\n   patriot-wallet-cli verify-dogecoin-testnet-account <wallet-id> <metadata-path>\n patriot-wallet-cli inspect-psbt <psbt-path> <testnet|mainnet>"
        .to_string()
}
