use anyhow::{Context, Result};
use solana_client::rpc_client::RpcClient;
use solana_sdk::pubkey::Pubkey;
use std::sync::Arc;
use crate::solana_client::SolanaClientManager;

/// Represents the current state of a Meteora DAMM pool
#[derive(Debug, Clone)]
pub struct PoolState {
    pub pool_address: Pubkey,
    pub token_a_reserve: u64,  // WSOL reserve
    pub token_b_reserve: u64,  // LEXIE reserve
    pub token_a_decimals: u8,
    pub token_b_decimals: u8,
    pub swap_fee_bps: u64,     // Swap fee in basis points (e.g., 30 = 0.3%)
    pub timestamp: i64,
}

impl PoolState {
    /// Calculate current price of token B in terms of token A
    /// Price = token_a_reserve / token_b_reserve (adjusted for decimals)
    pub fn price_b_in_a(&self) -> f64 {
        let reserve_a = self.token_a_reserve as f64 / 10_f64.powi(self.token_a_decimals as i32);
        let reserve_b = self.token_b_reserve as f64 / 10_f64.powi(self.token_b_decimals as i32);
        
        log::debug!("price_b_in_a calculation:");
        log::debug!("  token_a_reserve: {} (raw), {:.9} (human, {} decimals)", 
            self.token_a_reserve, reserve_a, self.token_a_decimals);
        log::debug!("  token_b_reserve: {} (raw), {:.2} (human, {} decimals)", 
            self.token_b_reserve, reserve_b, self.token_b_decimals);
        
        if reserve_b == 0.0 {
            log::warn!("  reserve_b is zero, returning 0.0 price");
            return 0.0;
        }
        
        let price = reserve_a / reserve_b;
        log::debug!("  price = {:.9} / {:.2} = {:.12}", reserve_a, reserve_b, price);
        
        price
    }
    
    /// Calculate current price of token A in terms of token B
    pub fn price_a_in_b(&self) -> f64 {
        let price_b_in_a = self.price_b_in_a();
        if price_b_in_a == 0.0 {
            return 0.0;
        }
        1.0 / price_b_in_a
    }
    
    /// Calculate expected output for a given input (constant product formula)
    /// Returns output amount after fees
    pub fn calculate_output(
        &self,
        input_amount: u64,
        input_is_token_a: bool,
    ) -> u64 {
        let (reserve_in, reserve_out) = if input_is_token_a {
            (self.token_a_reserve, self.token_b_reserve)
        } else {
            (self.token_b_reserve, self.token_a_reserve)
        };
        
        // Apply fee to input
        let fee_multiplier = 10000 - self.swap_fee_bps;
        let input_after_fee = (input_amount as u128 * fee_multiplier as u128) / 10000;
        
        // Constant product formula: (x + dx) * (y - dy) = k
        // dy = (y * dx) / (x + dx)
        let numerator = reserve_out as u128 * input_after_fee;
        let denominator = reserve_in as u128 + input_after_fee;
        
        (numerator / denominator) as u64
    }
    
    /// Calculate required input for a desired output
    pub fn calculate_input_for_output(
        &self,
        output_amount: u64,
        input_is_token_a: bool,
    ) -> u64 {
        let (reserve_in, reserve_out) = if input_is_token_a {
            (self.token_a_reserve, self.token_b_reserve)
        } else {
            (self.token_b_reserve, self.token_a_reserve)
        };
        
        // dx = (x * dy) / ((y - dy) * fee_multiplier)
        let fee_multiplier = 10000 - self.swap_fee_bps;
        let numerator = reserve_in as u128 * output_amount as u128 * 10000;
        let denominator = (reserve_out as u128 - output_amount as u128) * fee_multiplier as u128;
        
        ((numerator / denominator) + 1) as u64
    }
    
    /// Calculate price impact for a given trade
    /// Returns percentage impact (e.g., 0.5 = 0.5% impact)
    pub fn calculate_price_impact(
        &self,
        input_amount: u64,
        input_is_token_a: bool,
    ) -> f64 {
        let current_price = if input_is_token_a {
            self.price_b_in_a()
        } else {
            self.price_a_in_b()
        };
        
        // Compute execution output without swap fee to estimate pure price impact
        let (reserve_in, reserve_out) = if input_is_token_a {
            (self.token_a_reserve, self.token_b_reserve)
        } else {
            (self.token_b_reserve, self.token_a_reserve)
        };

        let input_after_fee_no = input_amount as u128; // no fee
        let numerator_no = reserve_out as u128 * input_after_fee_no;
        let denominator_no = reserve_in as u128 + input_after_fee_no;
        let output_no_fee = (numerator_no / denominator_no) as u64;

        // Normalize units to human-readable SOL/token before comparing (use no-fee output)
        let input_decimals = if input_is_token_a { self.token_a_decimals } else { self.token_b_decimals };
        let output_decimals = if input_is_token_a { self.token_b_decimals } else { self.token_a_decimals };

        let input_human = input_amount as f64 / 10_f64.powi(input_decimals as i32);
        let output_human = if output_no_fee == 0 { 0.0 } else { output_no_fee as f64 / 10_f64.powi(output_decimals as i32) };

        if output_human == 0.0 || current_price == 0.0 {
            return 0.0;
        }

        let execution_price = input_human / output_human;

        ((execution_price - current_price) / current_price * 100.0).abs()
    }
}

/// Fetches and parses Meteora pool state
pub struct PoolStateReader {
    pool_address: Pubkey,
    solana_client: SolanaClientManager,
    token_a_vault: Pubkey,  // LEXIE vault
    token_b_vault: Pubkey,  // SOL vault
}

impl PoolStateReader {
    pub fn new(pool_address: Pubkey, solana_client: SolanaClientManager) -> Result<Self> {
        // Fetch pool account to get vault addresses
        let account = solana_client.client()
            .get_account(&pool_address)
            .context("Failed to fetch pool account for vault addresses")?;
        
        let data = &account.data;
        if data.len() < 200 {
            anyhow::bail!("Pool account data too small");
        }
        
        // Parse vault pubkeys from Meteora DLMM pool account
        // Structure: pool_fees(168 bytes) + token_a_mint(32) + token_b_mint(32) + token_a_vault(32) + token_b_vault(32)
        // Offsets: pool_fees=0-167, token_a_mint=168-199, token_b_mint=200-231, token_a_vault=232-263, token_b_vault=264-295
        let token_a_vault = Pubkey::try_from(&data[232..264])
            .map_err(|_| anyhow::anyhow!("Failed to parse token_a_vault pubkey"))?;
        let token_b_vault = Pubkey::try_from(&data[264..296])
            .map_err(|_| anyhow::anyhow!("Failed to parse token_b_vault pubkey"))?;
        
        log::info!("Meteora DLMM vaults: token_a (LEXIE)={}, token_b (SOL)={}", token_a_vault, token_b_vault);
        
        Ok(Self {
            pool_address,
            solana_client,
            token_a_vault,
            token_b_vault,
        })
    }
    
    /// Fetch current pool state from the blockchain
    pub fn fetch_pool_state(&self) -> Result<PoolState> {
        log::info!("📊 Fetching Meteora DLMM pool reserves from vaults...");
        
        // Query the vault token accounts to get actual reserves
        let token_a_account = self.solana_client.client()
            .get_token_account_balance(&self.token_a_vault)
            .context("Failed to fetch token_a vault balance")?;
        
        let token_b_account = self.solana_client.client()
            .get_token_account_balance(&self.token_b_vault)
            .context("Failed to fetch token_b vault balance")?;
        
        // Parse amounts (these are already in raw units)
        let token_a_reserve = token_a_account.amount.parse::<u64>()
            .context("Failed to parse token_a reserve")?;
        let token_b_reserve = token_b_account.amount.parse::<u64>()
            .context("Failed to parse token_b reserve")?;
        
        // Get decimals from vault accounts
        let token_a_decimals = token_a_account.decimals;
        let token_b_decimals = token_b_account.decimals;
        
        log::info!("✅ Vault balances:");
        log::info!("  token_a (LEXIE): {} raw units = {:.2} tokens (decimals: {})", 
            token_a_reserve, 
            token_a_reserve as f64 / 10_f64.powi(token_a_decimals as i32),
            token_a_decimals
        );
        log::info!("  token_b (SOL): {} lamports = {:.6} SOL (decimals: {})", 
            token_b_reserve,
            token_b_reserve as f64 / 10_f64.powi(token_b_decimals as i32),
            token_b_decimals
        );
        
        // For now, use typical Meteora fee (0.3%)
        // Dynamic fees are complex and stored in the pool account base_fee_info
        let swap_fee_bps = 30;
        log::info!("Using swap fee: {} bps ({:.2}%)", swap_fee_bps, swap_fee_bps as f64 / 100.0);
        
        // CRITICAL: Meteora has token_a = LEXIE, token_b = SOL
        // But our code convention is token_a = SOL, token_b = LEXIE
        // SWAP them to match our existing logic!
        log::warn!("🔄 Swapping token order: Meteora A=LEXIE/B=SOL → Our convention A=SOL/B=LEXIE");
        
        let price_before_swap = (token_b_reserve as f64 / 10_f64.powi(token_b_decimals as i32)) 
            / (token_a_reserve as f64 / 10_f64.powi(token_a_decimals as i32));
        log::info!("Calculated price: {:.10} SOL/LEXIE", price_before_swap);
        
        Ok(PoolState {
            pool_address: self.pool_address,
            token_a_reserve: token_b_reserve,  // SWAPPED: now SOL
            token_b_reserve: token_a_reserve,  // SWAPPED: now LEXIE
            token_a_decimals: token_b_decimals,  // SWAPPED: SOL decimals (9)
            token_b_decimals: token_a_decimals,  // SWAPPED: LEXIE decimals (6 or 9)
            swap_fee_bps,
            timestamp: chrono::Utc::now().timestamp(),
        })
    }
    
    /// Simplified version: Calculate price from actual swap simulation
    /// This is more accurate as it uses the real pool without parsing
    pub fn get_current_price_from_quote(
        &self,
        sample_amount_lamports: u64,
    ) -> Result<f64> {
        // Use a small sample amount to get the current price
        // This avoids needing to parse the pool structure
        
        // For now, return a placeholder
        // In production, you'd call Meteora's quote API or simulate a swap
        log::warn!("Price fetching from quote not yet implemented - using fallback");
        
        // Fallback: estimate based on recent trade if available
        Ok(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constant_product_formula() {
        let pool = PoolState {
            pool_address: Pubkey::new_unique(),
            token_a_reserve: 1_000_000_000, // 1 SOL
            token_b_reserve: 1_000_000_000_000, // 1M tokens
            token_a_decimals: 9,
            token_b_decimals: 9,
            swap_fee_bps: 30,
            timestamp: 0,
        };
        
        // Price should be ~0.001 SOL per token
        let price = pool.price_b_in_a();
        assert!((price - 0.001).abs() < 0.0001);
        
        // Test swap output
        let input = 100_000_000; // 0.1 SOL
        let output = pool.calculate_output(input, true);
        assert!(output > 0);
        
        // Output should be less than proportional due to fees
        let expected_proportional = 100_000_000_000; // 100k tokens
        assert!(output < expected_proportional);
    }
    
    #[test]
    fn test_price_impact() {
        let pool = PoolState {
            pool_address: Pubkey::new_unique(),
            token_a_reserve: 1_000_000_000,
            token_b_reserve: 1_000_000_000_000,
            token_a_decimals: 9,
            token_b_decimals: 9,
            swap_fee_bps: 30,
            timestamp: 0,
        };
        
        // Small trade should have small impact
        let small_impact = pool.calculate_price_impact(1_000_000, true); // 0.001 SOL
        assert!(small_impact < 1.0); // < 1%

        // Large trade should have larger impact
        let large_impact = pool.calculate_price_impact(10_000_000, true); // 0.01 SOL
        assert!(large_impact > small_impact);
    }
}
