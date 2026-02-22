use anyhow::{Context, Result};
use solana_client::rpc_client::RpcClient;
use solana_sdk::program_pack::Pack;
use solana_sdk::pubkey::Pubkey;
use spl_associated_token_account::get_associated_token_address_with_program_id;
use spl_token_2022::ID as TOKEN_2022_PROGRAM_ID;
use std::sync::Arc;

pub struct TokenHandler {
    client: Arc<RpcClient>,
}

impl TokenHandler {
    pub fn new(client: Arc<RpcClient>) -> Self {
        Self { client }
    }

    /// Get the associated token account address for a wallet and token mint
    pub fn get_associated_token_address(
        &self,
        wallet_pubkey: &Pubkey,
        token_mint: &Pubkey,
    ) -> Pubkey {
        get_associated_token_address_with_program_id(
            wallet_pubkey,
            token_mint,
            &TOKEN_2022_PROGRAM_ID,
        )
    }

    /// Get token balance in base units
    pub fn get_token_balance(&self, token_account: &Pubkey) -> Result<u64> {
        match self.client.get_token_account_balance(token_account) {
            Ok(balance) => {
                let amount = balance
                    .amount
                    .parse::<u64>()
                    .context("Failed to parse token balance")?;
                Ok(amount)
            }
            Err(e) => {
                // Account might not exist yet
                log::debug!("Token account doesn't exist or error: {}", e);
                Ok(0)
            }
        }
    }

    /// Get token balance with decimals (human-readable)
    pub fn get_token_balance_with_decimals(
        &self,
        token_account: &Pubkey,
    ) -> Result<f64> {
        match self.client.get_token_account_balance(token_account) {
            Ok(balance) => Ok(balance.ui_amount.unwrap_or(0.0)),
            Err(_) => Ok(0.0),
        }
    }

    /// Check if associated token account exists
    pub fn token_account_exists(&self, token_account: &Pubkey) -> bool {
        self.client.get_account(token_account).is_ok()
    }

    /// Get token account info including mint and owner
    pub fn get_token_account_info(
        &self,
        token_account: &Pubkey,
    ) -> Result<spl_token_2022::state::Account> {
        let account_data = self
            .client
            .get_account(token_account)
            .context("Failed to get token account")?;

        let token_account_info = spl_token_2022::state::Account::unpack(&account_data.data)
            .context("Failed to unpack token account data")?;

        Ok(token_account_info)
    }

    /// Log token balance for a wallet
    pub fn log_token_balance(
        &self,
        wallet_pubkey: &Pubkey,
        token_mint: &Pubkey,
        token_name: &str,
    ) -> Result<()> {
        let token_account = self.get_associated_token_address(wallet_pubkey, token_mint);
        
        let balance = self.get_token_balance_with_decimals(&token_account)?;
        
        log::info!(
            "{} balance: {} (Account: {})",
            token_name,
            balance,
            token_account
        );

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solana_sdk::pubkey::Pubkey;
    use std::str::FromStr;

    #[test]
    fn test_get_associated_token_address() {
        // Use mainnet RPC for testing
        let client = Arc::new(RpcClient::new("https://api.mainnet-beta.solana.com".to_string()));
        let handler = TokenHandler::new(client);

        let wallet = Pubkey::from_str("11111111111111111111111111111111").unwrap();
        let mint = Pubkey::from_str("TBnNgpq4YZk3p3pMeXpBCPfJH9Bn25v3UahMCr6cyai").unwrap();

        let ata = handler.get_associated_token_address(&wallet, &mint);
        
        // ATA should be deterministic
        assert_ne!(ata, Pubkey::default());
    }
}
