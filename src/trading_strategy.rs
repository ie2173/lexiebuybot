use anyhow::Result;
use crate::pool_state::{PoolState, PoolStateReader};
use crate::price_tracker::{PriceTracker, TradeType};

/// Configuration for trading strategy
#[derive(Debug, Clone)]
pub struct StrategyConfig {
    pub min_profit_margin: f64,     // Minimum profit % to take trades (e.g., 0.01 = 1%)
    pub max_price_impact: f64,      // Maximum acceptable price impact % (e.g., 2.0 = 2%)
    pub scalp_enabled: bool,        // Enable scalping mode
    pub scalp_interval_minutes: u64, // How often to check for scalp opportunities
    pub max_position_size_sol: f64, // Maximum SOL to use in a single trade
    pub min_sol_reserve: f64,       // Minimum SOL to keep in wallet for fees
    pub max_sell_fraction: f64,     // Maximum fraction of token holdings to sell in one trade
    pub dip_buy_enabled: bool,      // Enable buying when price dips below break-even
    pub dip_buy_threshold: f64,     // How far below break-even to trigger dip buy (e.g., 0.05 = 5%)
}

impl Default for StrategyConfig {
    fn default() -> Self {
        Self {
            min_profit_margin: 0.01,       // 1% minimum profit
            max_price_impact: 2.0,          // 2% max impact
            scalp_enabled: false,           // Disabled by default
            scalp_interval_minutes: 5,      // Check every 5 minutes
            max_position_size_sol: 0.1,     // 0.1 SOL max per trade
            min_sol_reserve: 0.05,          // Keep 0.05 SOL for fees
            max_sell_fraction: 0.10,        // Sell at most 10% of holdings by default
            dip_buy_enabled: true,          // Enable dip buying by default
            dip_buy_threshold: 0.05,        // Buy when price is 5% below break-even
        }
    }
}

/// Trading decision
#[derive(Debug, Clone, PartialEq)]
pub enum TradeDecision {
    Buy { amount_sol: f64, reason: String },
    Sell { amount_tokens: f64, reason: String },
    Hold { reason: String },
}

/// Implements trading logic with profit targeting
pub struct TradingStrategy {
    config: StrategyConfig,
    pool_reader: PoolStateReader,
    price_tracker: PriceTracker,
}

impl TradingStrategy {
    pub fn new(
        config: StrategyConfig,
        pool_reader: PoolStateReader,
    ) -> Self {
        Self {
            config,
            pool_reader,
            price_tracker: PriceTracker::new(1000), // Keep last 1000 trades
        }
    }
    
    /// Fetch current pool state
    pub fn fetch_pool_state(&self) -> Result<PoolState> {
        self.pool_reader.fetch_pool_state()
    }
    
    /// Main decision engine - determines what action to take
    pub fn make_decision(
        &mut self,
        current_sol_balance: f64,
        current_token_balance: f64,
        pool_state: &PoolState,
    ) -> Result<TradeDecision> {
        // Get current price
        let current_price = pool_state.price_b_in_a();
        
        log::info!("🧠 Analyzing trading opportunity...");
        log::info!("   Current price: {:.10} SOL/token", current_price);
        log::info!("   SOL balance: {:.6}", current_sol_balance);
        log::info!("   Token balance: {:.2}", current_token_balance);
        // If we have no previous buys recorded for this session, seed an initial buy
        // so the bot has a reference price to track for future sells.
        if self.price_tracker.get_average_buy_price().is_none() {
            let initial_buy_sol = current_sol_balance.min(self.config.max_position_size_sol);
            if initial_buy_sol >= 0.001 {
                log::info!("🔰 No previous buys found - placing initial seed buy of {:.6} SOL", initial_buy_sol);
                return Ok(TradeDecision::Buy {
                    amount_sol: initial_buy_sol,
                    reason: "Initial seed buy on startup to establish entry price".to_string(),
                });
            }
        }
        
        // Check if we have tokens to potentially sell
        if current_token_balance > 1.0 {
            if let Some(decision) = self.check_sell_opportunity(
                current_token_balance,
                current_price,
                pool_state,
            )? {
                return Ok(decision);
            }
        }
        
        // Check if we should buy
        if current_sol_balance > 0.01 {
            if let Some(decision) = self.check_buy_opportunity(
                current_sol_balance,
                current_price,
                pool_state,
            )? {
                return Ok(decision);
            }
        }
        
        Ok(TradeDecision::Hold {
            reason: "No profitable opportunity at current price".to_string(),
        })
    }
    
    /// Check if selling would be profitable
    fn check_sell_opportunity(
        &mut self,
        token_balance: f64,
        current_price: f64,
        pool_state: &PoolState,
    ) -> Result<Option<TradeDecision>> {
        // Check if sell would be profitable based on last buy
        if !self.price_tracker.is_sell_profitable(current_price, self.config.min_profit_margin) {
            return Ok(None);
        }
        
        // Calculate how much we can sell with acceptable price impact
        let max_sell = self.calculate_max_trade_size(
            current_price,
            false, // selling tokens
            pool_state,
        )?;
        // By default, cap sell to a fraction of holdings to avoid dumping entire position
        let mut sell_amount = token_balance.min(max_sell);
        let sell_cap = token_balance * self.config.max_sell_fraction;
        if sell_amount > sell_cap {
            log::warn!("⚠️  Sell amount {:.6} exceeds max_sell_fraction {:.2}% of holdings; capping to {:.6}", sell_amount, self.config.max_sell_fraction * 100.0, sell_cap);
            sell_amount = sell_cap;
        }

        // (removed hard cap `max_sell_tokens`) rely on max_sell_fraction and price impact calculations
        
        if sell_amount < 1.0 {
            return Ok(None);
        }
        
        Ok(Some(TradeDecision::Sell {
            amount_tokens: sell_amount,
            reason: format!(
                "Profitable sell opportunity at {:.10} SOL/token (min profit {:.2}%)",
                current_price,
                self.config.min_profit_margin * 100.0
            ),
        }))
    }
    
    /// Check if buying would be profitable
    fn check_buy_opportunity(
        &mut self,
        sol_balance: f64,
        current_price: f64,
        pool_state: &PoolState,
    ) -> Result<Option<TradeDecision>> {
        // Check for dip-buying opportunity: price dropped significantly below break-even
        let mut dip_buy_reason: Option<String> = None;
        if self.config.dip_buy_enabled {
            if let Some(break_even) = self.price_tracker.get_last_break_even_price() {
                let dip_threshold_price = break_even * (1.0 - self.config.dip_buy_threshold);
                if current_price <= dip_threshold_price {
                    let dip_pct = ((break_even - current_price) / break_even) * 100.0;
                    log::info!("📉 DIP DETECTED: Price {:.10} is {:.2}% below break-even {:.10}",
                        current_price, dip_pct, break_even);
                    dip_buy_reason = Some(format!(
                        "Dip buy: price {:.2}% below break-even (threshold {:.1}%)",
                        dip_pct, self.config.dip_buy_threshold * 100.0
                    ));
                }
            }
        }

        // If scalping is enabled and we have a previous sell, check if buy-back is profitable
        if self.config.scalp_enabled && dip_buy_reason.is_none() {
            if !self.price_tracker.is_buy_profitable(current_price, self.config.min_profit_margin) {
                return Ok(None);
            }
        }
        
        // Calculate max buy size with acceptable price impact
        let max_buy_sol = self.calculate_max_trade_size(
            current_price,
            true, // buying tokens
            pool_state,
        )?;
        
        // Reserve SOL for transaction fees and rent
        let available_sol = (sol_balance - self.config.min_sol_reserve).max(0.0);
        
        let buy_amount_sol = available_sol
            .min(max_buy_sol)
            .min(self.config.max_position_size_sol);
        
        if buy_amount_sol < 0.001 {
            return Ok(None);
        }
        
        // If no dip detected and scalping not triggered, skip the buy
        // (We only want to buy on dips or scalp opportunities, not randomly)
        if dip_buy_reason.is_none() && !self.config.scalp_enabled {
            return Ok(None);
        }
        
        let reason = dip_buy_reason.unwrap_or_else(|| {
            format!("Scalp buy opportunity at {:.10} SOL/token", current_price)
        });
        
        Ok(Some(TradeDecision::Buy {
            amount_sol: buy_amount_sol,
            reason,
        }))
    }
    
    /// Calculate maximum trade size that keeps price impact under limit
    fn calculate_max_trade_size(
        &self,
        _current_price: f64,
        buying_tokens: bool,
        pool_state: &PoolState,
    ) -> Result<f64> {
        // Binary search for max trade size
        let mut low = if buying_tokens { 0.001 } else { 1.0 };
        let mut high = if buying_tokens { 1.0 } else { 1_000_000.0 };
        let mut best = low;
        
        for _ in 0..20 {
            let mid = (low + high) / 2.0;
            
            let test_amount = if buying_tokens {
                (mid * 10_f64.powi(pool_state.token_a_decimals as i32)) as u64 // Convert SOL to lamports
            } else {
                (mid * 10_f64.powi(pool_state.token_b_decimals as i32)) as u64 // Convert tokens to raw units (use actual decimals)
            };
            
            let impact = pool_state.calculate_price_impact(test_amount, buying_tokens);
            
            if impact <= self.config.max_price_impact {
                best = mid;
                low = mid;
            } else {
                high = mid;
            }
        }
        
        log::info!("🔍 DEBUG calculate_max_trade_size: returning best={} (buying_tokens={})", best, buying_tokens);
        Ok(best)
    }
    
    /// Record a completed trade
    /// 
    /// `pool_spot_price` should be the pool's reserve-ratio spot price at time of trade
    pub fn record_trade(
        &mut self,
        trade_type: TradeType,
        sol_amount: f64,
        token_amount: f64,
        network_fee: f64,
        pool_spot_price: f64,
    ) {
        self.price_tracker.record_trade(trade_type, sol_amount, token_amount, network_fee, pool_spot_price);
    }
    
    /// Get current profit/loss
    pub fn get_pnl(&self, current_token_balance: f64, current_price: f64) -> f64 {
        self.price_tracker.calculate_total_pnl(current_token_balance, current_price)
    }
    
    /// Get price tracker for analysis
    pub fn get_price_tracker(&self) -> &PriceTracker {
        &self.price_tracker
    }
    
    /// Get strategy config
    pub fn get_config(&self) -> &StrategyConfig {
        &self.config
    }
    
    /// Update config
    pub fn update_config(&mut self, config: StrategyConfig) {
        self.config = config;
    }

    /// Reset any historical trade data used by the strategy (delegates to PriceTracker)
    pub fn reset_history(&mut self) {
        self.price_tracker.reset();
        log::info!("TradingStrategy: cleared price/trade history");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solana_sdk::pubkey::Pubkey;
    use crate::solana_client::SolanaClientManager;

    #[test]
    fn test_strategy_default_config() {
        let config = StrategyConfig::default();
        assert_eq!(config.min_profit_margin, 0.01);
        assert_eq!(config.max_price_impact, 2.0);
        assert!(!config.scalp_enabled);
    }

    #[test]
    fn test_max_trade_size_calculation() {
        // Would need a mock pool state to properly test
        // Placeholder for now
    }
}
