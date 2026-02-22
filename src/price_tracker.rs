use anyhow::Result;
use std::collections::VecDeque;
use chrono::{DateTime, Utc};

/// Represents a single trade with its price and break-even calculation
#[derive(Debug, Clone)]
pub struct TradeEntry {
    pub timestamp: DateTime<Utc>,
    pub trade_type: TradeType,
    pub sol_amount: f64,
    pub token_amount: f64,
    pub price_per_token: f64,      // SOL per token (execution price)
    pub pool_spot_price: f64,      // Pool spot price at time of trade (for fair comparison)
    pub break_even_price: f64,     // Minimum sell price to break even (based on pool spot price)
    pub network_fee: f64,          // Network fees paid in SOL
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TradeType {
    Buy,
    Sell,
}

/// Tracks historical prices and calculates profitability
pub struct PriceTracker {
    trades: VecDeque<TradeEntry>,
    max_history: usize,
    swap_fee_bps: u64,          // Swap fee in basis points
    network_fee_sol: f64,       // Estimated network fee per transaction
    session_start: Option<DateTime<Utc>>, // Start time for current trading session (set after first buy)
}

impl PriceTracker {
    pub fn new(max_history: usize) -> Self {
        log::info!("📊 Initializing PriceTracker with empty trade history");
        Self {
            trades: VecDeque::with_capacity(max_history),
            max_history,
            swap_fee_bps: 30,       // 0.3% default
            network_fee_sol: 0.00005, // ~0.00005 SOL per transaction
            session_start: None,
        }
    }

    /// Clear all recorded trades and reset the session start.
    /// Use this to wipe historical buy/sell/price data so calculations
    /// are based on future trades only.
    pub fn reset(&mut self) {
        self.trades.clear();
        self.session_start = None;
        log::info!("📊 PriceTracker: cleared trade history and reset session start");
    }
    
    /// Record a new trade
    /// 
    /// IMPORTANT: `pool_spot_price` should be the pool's reserve-ratio price at time of trade,
    /// NOT the execution price (sol_amount/token_amount). This ensures fair comparison when
    /// checking profitability later, since we compare against the same pool spot price.
    pub fn record_trade(
        &mut self,
        trade_type: TradeType,
        sol_amount: f64,
        token_amount: f64,
        network_fee: f64,
        pool_spot_price: f64,
    ) {
        let price_per_token = sol_amount / token_amount;
        
        // Calculate break-even price based on POOL SPOT PRICE (not execution price)
        // This ensures we compare apples-to-apples when checking if current pool price is profitable
        let break_even_price = self.calculate_break_even(
            pool_spot_price,  // Use pool spot price, not execution price
            trade_type,
            network_fee,
            sol_amount,
            token_amount,
        );
        
        let timestamp = Utc::now();

        // If this is the first buy and the session hasn't started, set the session start
        if trade_type == TradeType::Buy && self.session_start.is_none() {
            self.session_start = Some(timestamp);
            log::info!("📊 Session started at {} (first successful buy)", timestamp);
        }

        let entry = TradeEntry {
            timestamp,
            trade_type,
            sol_amount,
            token_amount,
            price_per_token,
            pool_spot_price,
            break_even_price,
            network_fee,
        };

        self.trades.push_back(entry);
        
        // Keep only max_history entries
        while self.trades.len() > self.max_history {
            self.trades.pop_front();
        }
        
        log::info!("📊 Trade recorded:");
        log::info!("   Type: {:?}", trade_type);
        log::info!("   Execution price: {:.10} SOL per token", price_per_token);
        log::info!("   Pool spot price: {:.10} SOL per token", pool_spot_price);
        log::info!("   Break-even (from spot): {:.10} SOL per token", break_even_price);
        log::info!("   Amount: {:.6} tokens for {:.6} SOL", token_amount, sol_amount);
    }
    
    /// Calculate break-even price accounting for all fees
    /// 
    /// IMPORTANT: `pool_spot_price` should be the pool's reserve-ratio price, NOT execution price.
    /// This ensures apples-to-apples comparison when checking profitability.
    fn calculate_break_even(
        &self,
        pool_spot_price: f64,
        trade_type: TradeType,
        _network_fee: f64,
        _sol_amount: f64,
        _token_amount: f64,
    ) -> f64 {
        match trade_type {
            TradeType::Buy => {
                // For a buy: need pool price to rise above entry spot price + fees
                // Using pool spot price ensures we compare apples-to-apples
                // (entry spot price vs current spot price)
                
                // Only need to cover the exit swap fee (entry fee already "priced in" to spot)
                let fee_rate = self.swap_fee_bps as f64 / 10000.0;
                let swap_fee_multiplier = 1.0 + fee_rate;  // Just exit fee
                
                // Break-even = pool_spot_price * (1 + exit_fee)
                let break_even = pool_spot_price * swap_fee_multiplier;

                break_even
            }
            TradeType::Sell => {
                // For a sell: need pool price to drop below sell spot price - fees to buy back
                let fee_rate = self.swap_fee_bps as f64 / 10000.0;
                let swap_fee_multiplier = 1.0 + fee_rate;
                
                // Break-even = pool_spot_price / (1 + entry_fee)
                let break_even = pool_spot_price / swap_fee_multiplier;
                
                break_even
            }
        }
    }
    
    /// Check if selling now would be profitable based on last buy
    pub fn is_sell_profitable(&self, current_price: f64, min_profit_margin: f64) -> bool {
        // If session hasn't started yet (no successful buy), don't allow sells
        let session_start = match self.session_start {
            Some(ts) => ts,
            None => return false,
        };

        // Find the last buy trade that occurred during the current session
        let last_buy = self.trades.iter().rev().find(|t| t.trade_type == TradeType::Buy && t.timestamp >= session_start);
        
        match last_buy {
            Some(buy) => {
                let min_profitable_price = buy.break_even_price * (1.0 + min_profit_margin);
                let is_profitable = current_price >= min_profitable_price;
                
                if is_profitable {
                    let profit_pct = ((current_price - buy.break_even_price) / buy.break_even_price) * 100.0;
                    log::info!("💰 Sell would be profitable!");
                    log::info!("   Buy price: {:.10} SOL/token", buy.price_per_token);
                    log::info!("   Break-even: {:.10} SOL/token", buy.break_even_price);
                    log::info!("   Current: {:.10} SOL/token", current_price);
                    log::info!("   Profit: {:.2}%", profit_pct);
                } else {
                    let needed_increase = ((min_profitable_price - current_price) / current_price) * 100.0;
                    log::debug!("⏸️  Sell not yet profitable");
                    log::debug!("   Current: {:.10} SOL/token", current_price);
                    log::debug!("   Need: {:.10} SOL/token ({:.2}% higher)", min_profitable_price, needed_increase);
                }
                
                is_profitable
            }
            None => {
                log::debug!("No previous buy found - considering sell not profitable");
                false
            }
        }
    }
    
    /// Check if buying now would be profitable (for scalping after a sell)
    pub fn is_buy_profitable(&self, current_price: f64, min_profit_margin: f64) -> bool {
        // Find the last sell trade that occurred during the current session, if session started
        let last_sell = match self.session_start {
            Some(session_start) => self.trades.iter().rev().find(|t| t.trade_type == TradeType::Sell && t.timestamp >= session_start),
            None => None,
        };
        
        match last_sell {
            Some(sell) => {
                let max_profitable_price = sell.break_even_price / (1.0 + min_profit_margin);
                let is_profitable = current_price <= max_profitable_price;
                
                if is_profitable {
                    let profit_pct = ((sell.break_even_price - current_price) / current_price) * 100.0;
                    log::info!("💰 Buy would be profitable!");
                    log::info!("   Sell price: {:.10} SOL/token", sell.price_per_token);
                    log::info!("   Break-even: {:.10} SOL/token", sell.break_even_price);
                    log::info!("   Current: {:.10} SOL/token", current_price);
                    log::info!("   Profit: {:.2}%", profit_pct);
                } else {
                    let needed_decrease = ((current_price - max_profitable_price) / current_price) * 100.0;
                    log::debug!("⏸️  Buy not yet profitable");
                    log::debug!("   Current: {:.10} SOL/token", current_price);
                    log::debug!("   Need: {:.10} SOL/token ({:.2}% lower)", max_profitable_price, needed_decrease);
                }
                
                is_profitable
            }
            None => {
                // No previous sell - buying is fine for initial position
                log::debug!("No previous sell found - allowing buy");
                true
            }
        }
    }
    
    /// Get the break-even price from the last buy (for dip-buying logic)
    pub fn get_last_break_even_price(&self) -> Option<f64> {
        let session_start = match self.session_start {
            Some(ts) => ts,
            None => return None,
        };

        // Find the last buy trade in this session
        self.trades.iter().rev()
            .find(|t| t.trade_type == TradeType::Buy && t.timestamp >= session_start)
            .map(|buy| buy.break_even_price)
    }
    
    /// Get average entry price across all buys
    pub fn get_average_buy_price(&self) -> Option<f64> {
        // If session hasn't started, return None
        let session_start = match self.session_start {
            Some(ts) => ts,
            None => return None,
        };

        // Only include buys from the current session
        let buys: Vec<&TradeEntry> = self.trades.iter()
            .filter(|t| t.trade_type == TradeType::Buy && t.timestamp >= session_start)
            .collect();
        
        if buys.is_empty() {
            return None;
        }
        
        let total_sol: f64 = buys.iter().map(|t| t.sol_amount).sum();
        let total_tokens: f64 = buys.iter().map(|t| t.token_amount).sum();
        
        Some(total_sol / total_tokens)
    }
    
    /// Calculate total profit/loss across all trades
    pub fn calculate_total_pnl(&self, current_token_balance: f64, current_price: f64) -> f64 {
        // Consider only trades from the current session
        // If session hasn't started, P&L is 0
        let session_start = match self.session_start {
            Some(ts) => ts,
            None => return 0.0,
        };

        let total_spent: f64 = self.trades.iter()
            .filter(|t| t.trade_type == TradeType::Buy && t.timestamp >= session_start)
            .map(|t| t.sol_amount + t.network_fee)
            .sum();

        let total_received: f64 = self.trades.iter()
            .filter(|t| t.trade_type == TradeType::Sell && t.timestamp >= session_start)
            .map(|t| t.sol_amount - t.network_fee)
            .sum();
        
        let current_value = current_token_balance * current_price;
        
        // PnL = (current_value + total_received) - total_spent
        current_value + total_received - total_spent
    }
    
    /// Get recent price trend
    pub fn get_price_trend(&self, lookback_count: usize) -> Option<PriceTrend> {
        if self.trades.len() < 2 {
            return None;
        }
        
        let recent: Vec<&TradeEntry> = self.trades.iter()
            .rev()
            .take(lookback_count)
            .collect();
        
        if recent.len() < 2 {
            return None;
        }
        
        let first_price = recent.last()?.price_per_token;
        let last_price = recent.first()?.price_per_token;
        
        let change_pct = ((last_price - first_price) / first_price) * 100.0;
        
        Some(if change_pct > 1.0 {
            PriceTrend::StrongUp
        } else if change_pct > 0.1 {
            PriceTrend::SlightUp
        } else if change_pct < -1.0 {
            PriceTrend::StrongDown
        } else if change_pct < -0.1 {
            PriceTrend::SlightDown
        } else {
            PriceTrend::Sideways
        })
    }
    
    /// Get all trades
    pub fn get_trades(&self) -> &VecDeque<TradeEntry> {
        &self.trades
    }
    
    /// Get last trade
    pub fn get_last_trade(&self) -> Option<&TradeEntry> {
        self.trades.back()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PriceTrend {
    StrongUp,
    SlightUp,
    Sideways,
    SlightDown,
    StrongDown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_break_even_calculation() {
        let mut tracker = PriceTracker::new(100);
        
        // Record a buy at 0.001 SOL per token (pool spot price)
        // Execution got slightly better price (0.1 SOL / 100 tokens = 0.001)
        let pool_spot_price = 0.001;
        tracker.record_trade(TradeType::Buy, 0.1, 100.0, 0.00005, pool_spot_price);
        
        let last = tracker.get_last_trade().unwrap();
        
        // Break-even should be higher than pool spot price due to fees
        assert!(last.break_even_price > last.pool_spot_price);
        
        // Should account for ~0.6% in fees (0.3% entry + 0.3% exit)
        let fee_impact = (last.break_even_price - last.pool_spot_price) / last.pool_spot_price;
        assert!(fee_impact > 0.005 && fee_impact < 0.01); // Between 0.5% and 1%
    }
    
    #[test]
    fn test_profitable_sell() {
        let mut tracker = PriceTracker::new(100);
        
        // Buy at 0.001 pool spot price
        tracker.record_trade(TradeType::Buy, 0.1, 100.0, 0.00005, 0.001);
        
        // Check if selling at higher price is profitable
        assert!(tracker.is_sell_profitable(0.0015, 0.01)); // 50% higher, profitable
        assert!(!tracker.is_sell_profitable(0.00101, 0.01)); // Only 1% higher, not profitable
    }
}
