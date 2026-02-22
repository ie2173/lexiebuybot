use anyhow::Result;
use solana_sdk::pubkey::Pubkey;
use crate::solana_client::SolanaClientManager;
use crate::token_handler::TokenHandler;

pub struct BalanceTracker {
    wallet_pubkey: Pubkey,
    token_mint: Pubkey,
    min_sol_reserve: u64,
    solana_client: SolanaClientManager,
    token_handler: TokenHandler,
    buy_count: u32,
}

impl BalanceTracker {
    pub fn new(
        wallet_pubkey: Pubkey,
        token_mint: Pubkey,
        min_sol_reserve: u64,
        solana_client: SolanaClientManager,
        token_handler: TokenHandler,
    ) -> Self {
        Self {
            wallet_pubkey,
            token_mint,
            min_sol_reserve,
            solana_client,
            token_handler,
            buy_count: 0,
        }
    }

    /// Calculate buy percentage based on buy count
    /// Calculate buy percentage based on buy count
    /// Ramp from 2.0% up to a hard cap of 5.0%
    /// Each buy increases the percentage by 0.5% until the cap is reached.
    pub fn calculate_buy_percentage(&self) -> f64 {
        let base = 2.0_f64; // starting percentage
        let increment = 0.5_f64; // percentage increase per buy
        let pct = base + (self.buy_count as f64 * increment);
        pct.min(5.0)
    }

    /// Get current SOL balance
    pub fn get_sol_balance(&self) -> Result<u64> {
        self.solana_client.get_balance(&self.wallet_pubkey)
    }

    /// Get current SOL balance in human-readable format
    pub fn get_sol_balance_human(&self) -> Result<f64> {
        self.solana_client.get_balance_sol(&self.wallet_pubkey)
    }

    /// Get the configured minimum SOL reserve in human-readable SOL
    pub fn get_min_sol_reserve_human(&self) -> f64 {
        self.min_sol_reserve as f64 / 1_000_000_000.0
    }

    /// Get current token balance
    pub fn get_token_balance(&self) -> Result<u64> {
        let token_account = self.token_handler.get_associated_token_address(
            &self.wallet_pubkey,
            &self.token_mint,
        );
        self.token_handler.get_token_balance(&token_account)
    }

    /// Get current token balance in human-readable format
    pub fn get_token_balance_human(&self) -> Result<f64> {
        let token_account = self.token_handler.get_associated_token_address(
            &self.wallet_pubkey,
            &self.token_mint,
        );
        self.token_handler.get_token_balance_with_decimals(&token_account)
    }

    /// Calculate how much SOL should be used for the next buy
    pub fn calculate_buy_amount(&self) -> Result<Option<u64>> {
        let balance = self.get_sol_balance()?;
        
        // Check if we have enough SOL above reserve
        if balance <= self.min_sol_reserve {
            log::warn!(
                "Insufficient SOL balance. Balance: {} lamports, Reserve: {} lamports",
                balance,
                self.min_sol_reserve
            );
            return Ok(None);
        }

        let available_balance = balance - self.min_sol_reserve;
        let buy_percentage = self.calculate_buy_percentage();
        let buy_amount = (available_balance as f64 * (buy_percentage / 100.0)) as u64;

        // Ensure we have at least some minimum amount to make a transaction worthwhile
        // Let's say minimum 0.001 SOL (1,000,000 lamports)
        if buy_amount < 1_000_000 {
            log::warn!(
                "Calculated buy amount too small: {} lamports ({:.4} SOL)",
                buy_amount,
                buy_amount as f64 / 1_000_000_000.0
            );
            return Ok(None);
        }

        log::info!(
            "Buy #{}: {}% of available balance = {} lamports ({:.4} SOL)",
            self.buy_count + 1,
            buy_percentage,
            buy_amount,
            buy_amount as f64 / 1_000_000_000.0
        );

        Ok(Some(buy_amount))
    }

    /// Increment buy count after successful purchase
    pub fn increment_buy_count(&mut self) {
        self.buy_count += 1;
    }

    /// Reset internal counters (e.g., buy count) to forget previous buys.
    pub fn reset(&mut self) {
        self.buy_count = 0;
        log::info!("BalanceTracker: reset buy count and cleared historical counters");
    }

    /// Log all balances
    pub fn log_balances(&self) -> Result<()> {
        let sol_balance = self.get_sol_balance_human()?;
        let token_balance = self.get_token_balance_human()?;

        log::info!("═══════════════════════════════════════");
        log::info!("Wallet: {}", self.wallet_pubkey);
        log::info!("SOL Balance: {:.6} SOL", sol_balance);
        log::info!("LEXIE Balance: {:.6} tokens", token_balance);
        log::info!("Buy Count: {}", self.buy_count);
        log::info!("Next Buy Percentage: {:.2}%", self.calculate_buy_percentage());
        log::info!("═══════════════════════════════════════");

        Ok(())
    }

    pub fn get_buy_count(&self) -> u32 {
        self.buy_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_mock_tracker() -> BalanceTracker {
        use solana_client::rpc_client::RpcClient;
        use std::sync::Arc;

        let client = SolanaClientManager::new("https://api.mainnet-beta.solana.com");
        let token_handler = TokenHandler::new(client.client());
        
        BalanceTracker {
            wallet_pubkey: Pubkey::new_unique(),
            token_mint: Pubkey::new_unique(),
            min_sol_reserve: 50_000_000,
            solana_client: client,
            token_handler,
            buy_count: 0,
        }
    }

    #[test]
    fn test_buy_percentage_progression() {
        let mut tracker = create_mock_tracker();
        // Expect progression: 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0 (cap)
        assert_eq!(tracker.calculate_buy_percentage(), 2.0);
        tracker.increment_buy_count();

        assert_eq!(tracker.calculate_buy_percentage(), 2.5);
        tracker.increment_buy_count();

        assert_eq!(tracker.calculate_buy_percentage(), 3.0);
        tracker.increment_buy_count();

        assert_eq!(tracker.calculate_buy_percentage(), 3.5);
        tracker.increment_buy_count();

        assert_eq!(tracker.calculate_buy_percentage(), 4.0);
        tracker.increment_buy_count();

        assert_eq!(tracker.calculate_buy_percentage(), 4.5);
        tracker.increment_buy_count();

        assert_eq!(tracker.calculate_buy_percentage(), 5.0);
    }
}
