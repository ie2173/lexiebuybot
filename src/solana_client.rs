use anyhow::{Context, Result};
use solana_client::rpc_client::RpcClient;
use solana_sdk::{
    commitment_config::CommitmentConfig,
    pubkey::Pubkey,
    signature::Signature,
    transaction::Transaction,
};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct SolanaClientManager {
    client: Arc<RpcClient>,
}

impl SolanaClientManager {
    pub fn new(rpc_url: &str) -> Self {
        let client = RpcClient::new_with_timeout_and_commitment(
            rpc_url.to_string(),
            Duration::from_secs(30),
            CommitmentConfig::confirmed(),
        );

        log::info!("Connected to Solana RPC: {}", rpc_url);

        Self {
            client: Arc::new(client),
        }
    }

    /// Get SOL balance in lamports
    pub fn get_balance(&self, pubkey: &Pubkey) -> Result<u64> {
        self.client
            .get_balance(pubkey)
            .context("Failed to get SOL balance")
    }

    /// Get SOL balance in SOL (human-readable)
    pub fn get_balance_sol(&self, pubkey: &Pubkey) -> Result<f64> {
        let lamports = self.get_balance(pubkey)?;
        Ok(lamports as f64 / 1_000_000_000.0)
    }

    /// Get latest blockhash
    pub fn get_latest_blockhash(&self) -> Result<solana_sdk::hash::Hash> {
        self.client
            .get_latest_blockhash()
            .context("Failed to get latest blockhash")
    }

    /// Send and confirm transaction
    pub fn send_and_confirm_transaction(
        &self,
        transaction: &Transaction,
    ) -> Result<Signature> {
        let signature = self
            .client
            .send_and_confirm_transaction(transaction)
            .map_err(|e| {
                log::error!("🚨 Transaction error details: {}", e);
                anyhow::anyhow!("Failed to send and confirm transaction: {}", e)
            })?;

        log::info!("Transaction confirmed: {}", signature);
        Ok(signature)
    }

    /// Get transaction with retries
    pub fn get_transaction_with_retries(
        &self,
        signature: &Signature,
        max_retries: u32,
    ) -> Result<solana_transaction_status::EncodedConfirmedTransactionWithStatusMeta> {
        let mut retries = 0;
        loop {
            match self.client.get_transaction(signature, solana_transaction_status::UiTransactionEncoding::Json) {
                Ok(tx) => return Ok(tx),
                Err(e) if retries < max_retries => {
                    retries += 1;
                    log::warn!("Failed to get transaction (attempt {}/{}): {}", retries, max_retries, e);
                    std::thread::sleep(Duration::from_secs(2));
                }
                Err(e) => return Err(e).context("Failed to get transaction after max retries"),
            }
        }
    }

    /// Check if account exists
    pub fn account_exists(&self, pubkey: &Pubkey) -> Result<bool> {
        match self.client.get_account(pubkey) {
            Ok(_) => Ok(true),
            Err(_) => Ok(false),
        }
    }

    pub fn client(&self) -> Arc<RpcClient> {
        Arc::clone(&self.client)
    }
}
