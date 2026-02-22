use anyhow::{Context, Result};
use solana_sdk::pubkey::Pubkey;
use std::env;
use std::str::FromStr;

#[derive(Debug, Clone)]
pub struct Config {
    pub rpc_url: String,
    pub private_key: String,
    pub lexie_token: Pubkey,
    pub meteora_pool: Pubkey,
    pub interval_minutes: u64,
    pub min_sol_reserve: f64,
    pub max_slippage_bps: u64,
    pub priority_fee_lamports: u64,
    pub dry_run: bool,
    
    // Intelligent trading options
    pub intelligent_trading_enabled: bool,
    pub min_profit_margin: f64,
    pub max_price_impact: f64,
    pub scalp_enabled: bool,
    pub max_position_size_sol: f64,
    
    // Pool safety checks
    pub max_pool_fee_bps: u64,  // Maximum acceptable pool fee in basis points
    pub sell_extra_slippage_bps: u64, // Extra slippage allowance (bps) to apply for sells
    pub sell_output_conservative_pct: f64, // Fraction to reduce expected sell output by (e.g., 0.005 = 0.5%)
    pub reset_history_on_start: bool, // If true, wipe previous trade history on startup
    
    // Dip buying
    pub dip_buy_enabled: bool,      // Enable buying when price dips below break-even
    pub dip_buy_threshold: f64,     // How far below break-even to trigger dip buy (e.g., 0.05 = 5%)
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenv::dotenv().ok(); // Load .env file if it exists

        let rpc_url = env::var("SOLANA_RPC_URL")
            .context("SOLANA_RPC_URL not set")?;

        let private_key = env::var("PRIVATE_KEY")
            .context("PRIVATE_KEY not set")?;

        let lexie_token = Pubkey::from_str(
            &env::var("LEXIE_TOKEN_ADDRESS")
                .unwrap_or_else(|_| "TBnNgpq4YZk3p3pMeXpBCPfJH9Bn25v3UahMCr6cyai".to_string())
        ).context("Invalid LEXIE_TOKEN_ADDRESS")?;

        let meteora_pool = Pubkey::from_str(
            &env::var("METEORA_POOL_ADDRESS")
                .unwrap_or_else(|_| "H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM".to_string())
        ).context("Invalid METEORA_POOL_ADDRESS")?;

        let interval_minutes = env::var("INTERVAL_MINUTES")
            .unwrap_or_else(|_| "60".to_string())
            .parse()
            .context("Invalid INTERVAL_MINUTES")?;

        let min_sol_reserve = env::var("MIN_SOL_RESERVE")
            .unwrap_or_else(|_| "0.05".to_string())
            .parse()
            .context("Invalid MIN_SOL_RESERVE")?;

        let max_slippage_bps = env::var("MAX_SLIPPAGE_BPS")
            .unwrap_or_else(|_| "100".to_string())
            .parse()
            .context("Invalid MAX_SLIPPAGE_BPS")?;

        let priority_fee_lamports = env::var("PRIORITY_FEE_LAMPORTS")
            .unwrap_or_else(|_| "1000".to_string())
            .parse()
            .context("Invalid PRIORITY_FEE_LAMPORTS")?;

        let dry_run = env::var("DRY_RUN")
            .unwrap_or_else(|_| "false".to_string())
            .parse::<bool>()
            .unwrap_or(false);

        // Intelligent trading configuration
        let intelligent_trading_enabled = env::var("INTELLIGENT_TRADING_ENABLED")
            .unwrap_or_else(|_| "false".to_string())
            .parse::<bool>()
            .unwrap_or(false);

        let min_profit_margin = env::var("MIN_PROFIT_MARGIN")
            .unwrap_or_else(|_| "0.01".to_string())
            .parse()
            .context("Invalid MIN_PROFIT_MARGIN")?;

        let max_price_impact = env::var("MAX_PRICE_IMPACT")
            .unwrap_or_else(|_| "2.0".to_string())
            .parse()
            .context("Invalid MAX_PRICE_IMPACT")?;

        let scalp_enabled = env::var("SCALP_ENABLED")
            .unwrap_or_else(|_| "false".to_string())
            .parse::<bool>()
            .unwrap_or(false);

        let max_position_size_sol = env::var("MAX_POSITION_SIZE_SOL")
            .unwrap_or_else(|_| "0.1".to_string())
            .parse()
            .context("Invalid MAX_POSITION_SIZE_SOL")?;

        let max_pool_fee_bps = env::var("MAX_POOL_FEE_BPS")
            .unwrap_or_else(|_| "100".to_string())
            .parse()
            .context("Invalid MAX_POOL_FEE_BPS")?;

        let sell_extra_slippage_bps = env::var("SELL_EXTRA_SLIPPAGE_BPS")
            .unwrap_or_else(|_| "200".to_string())
            .parse()
            .context("Invalid SELL_EXTRA_SLIPPAGE_BPS")?;

        let sell_output_conservative_pct = env::var("SELL_OUTPUT_CONSERVATIVE_PCT")
            .unwrap_or_else(|_| "0.005".to_string())
            .parse()
            .context("Invalid SELL_OUTPUT_CONSERVATIVE_PCT")?;

        let reset_history_on_start = env::var("RESET_HISTORY_ON_START")
            .unwrap_or_else(|_| "false".to_string())
            .parse::<bool>()
            .unwrap_or(false);

        let dip_buy_enabled = env::var("DIP_BUY_ENABLED")
            .unwrap_or_else(|_| "true".to_string())
            .parse::<bool>()
            .unwrap_or(true);

        let dip_buy_threshold = env::var("DIP_BUY_THRESHOLD")
            .unwrap_or_else(|_| "0.05".to_string())
            .parse()
            .context("Invalid DIP_BUY_THRESHOLD")?;

        Ok(Self {
            rpc_url,
            private_key,
            lexie_token,
            meteora_pool,
            interval_minutes,
            min_sol_reserve,
            max_slippage_bps,
            priority_fee_lamports,
            dry_run,
            intelligent_trading_enabled,
            min_profit_margin,
            max_price_impact,
            scalp_enabled,
            max_position_size_sol,
            max_pool_fee_bps,
            sell_extra_slippage_bps,
            sell_output_conservative_pct,
            reset_history_on_start,
            dip_buy_enabled,
            dip_buy_threshold,
        })
    }

    pub fn min_sol_reserve_lamports(&self) -> u64 {
        (self.min_sol_reserve * 1_000_000_000.0) as u64
    }
}
