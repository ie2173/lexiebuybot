mod balance_tracker;
mod cli;
mod config;
mod dex_handler;
mod scheduler;
mod setup;
mod solana_client;
mod token_handler;
mod wallet;
mod pool_state;
mod price_tracker;
mod trading_strategy;

use anyhow::{Context, Result};
use balance_tracker::BalanceTracker;
use clap::Parser;
use cli::{Cli, Commands};
use config::Config;
use dex_handler::DexHandler;
use scheduler::Scheduler;
use solana_client::SolanaClientManager;
use std::sync::Arc;
use tokio::sync::Mutex;
use token_handler::TokenHandler;
use wallet::WalletManager;
use pool_state::PoolStateReader;
use trading_strategy::{TradingStrategy, StrategyConfig, TradeDecision};
use price_tracker::TradeType;

/// Main bot execution logic with intelligent trading
async fn execute_buy_cycle(
    wallet_manager: Arc<WalletManager>,
    dex_handler: Arc<DexHandler>,
    balance_tracker: Arc<Mutex<BalanceTracker>>,
    trading_strategy: Arc<Mutex<TradingStrategy>>,
    use_intelligent_trading: bool,
    config: Config,
) -> Result<()> {
    log::info!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    if use_intelligent_trading {
        log::info!("Starting intelligent trading cycle");
    } else {
        log::info!("Starting progressive buy cycle");
    }
    log::info!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    // Lock the balance tracker for this cycle
    let mut tracker = balance_tracker.lock().await;

    // Step 1: Log current balances
    tracker.log_balances()?;

    if use_intelligent_trading {
        // Use intelligent trading strategy
        drop(tracker); // Release lock before strategy operations
        execute_intelligent_trade(
            wallet_manager,
            dex_handler,
            balance_tracker.clone(),
            trading_strategy,
            config,
        ).await?;
    } else {
        // Use original progressive buying strategy
        execute_progressive_buy(
            wallet_manager,
            dex_handler,
            &mut tracker,
        ).await?;
    }

    log::info!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    log::info!("Cycle completed");
    log::info!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    Ok(())
}

/// Execute intelligent trading with profit targeting
async fn execute_intelligent_trade(
    wallet_manager: Arc<WalletManager>,
    dex_handler: Arc<DexHandler>,
    balance_tracker: Arc<Mutex<BalanceTracker>>,
    trading_strategy: Arc<Mutex<TradingStrategy>>,
    config: Config,
) -> Result<()> {
    let tracker = balance_tracker.lock().await;
    
    // Get current balances
    let sol_balance = tracker.get_sol_balance_human()?;
    let token_balance = tracker.get_token_balance_human()?;
    let min_sol_reserve = tracker.get_min_sol_reserve_human();
    
    drop(tracker); // Release lock
    
    let mut strategy = trading_strategy.lock().await;
    
    // Fetch current pool state
    log::info!("📊 Fetching pool state...");
    let pool_state = match strategy.fetch_pool_state() {
        Ok(state) => {
            log::info!("   Current price: {:.10} SOL per token", state.price_b_in_a());
            
            // Validate pool fee is acceptable
            if state.swap_fee_bps > config.max_pool_fee_bps {
                log::error!("❌ Pool fee {} bps ({:.2}%) exceeds maximum acceptable {} bps ({:.2}%)", 
                    state.swap_fee_bps, 
                    state.swap_fee_bps as f64 / 100.0,
                    config.max_pool_fee_bps,
                    config.max_pool_fee_bps as f64 / 100.0
                );
                log::error!("   Refusing to trade on this pool due to excessive fees");
                return Ok(());
            }
            
            state
        }
        Err(e) => {
            log::error!("Failed to fetch pool state: {}", e);
            log::warn!("Falling back to progressive buy strategy");
            drop(strategy);
            let mut tracker = balance_tracker.lock().await;
            return execute_progressive_buy(wallet_manager, dex_handler, &mut tracker).await;
        }
    };
    
    // Calculate available balance for trading
    let available_sol = (sol_balance - min_sol_reserve).max(0.0);
    
    // Make trading decision
    let decision = strategy.make_decision(
        available_sol,
        token_balance,
        &pool_state,
    )?;
    
    match decision {
        TradeDecision::Buy { amount_sol, reason } => {
            log::info!("💰 BUY SIGNAL: {}", reason);
            log::info!("   Amount: {:.6} SOL", amount_sol);
            
            // Calculate expected output and minimum with slippage
            let amount_lamports = (amount_sol * 1_000_000_000.0) as u64;
            let expected_output = pool_state.calculate_output(amount_lamports, true);
            let minimum_output = dex_handler.calculate_minimum_output(expected_output);
            
            let expected_output_human = expected_output as f64 / 10_f64.powi(pool_state.token_b_decimals as i32);
            let minimum_output_human = minimum_output as f64 / 10_f64.powi(pool_state.token_b_decimals as i32);
            log::info!("   Expected output: {} tokens (raw: {})", expected_output_human, expected_output);
            log::info!("   Minimum output: {} tokens (raw: {}) with slippage", minimum_output_human, minimum_output);
            
            // Execute buy
            // Debug: re-fetch pool state immediately before executing swap to get freshest reserves
            match strategy.fetch_pool_state() {
                Ok(pre_state) => {
                    log::info!("🔎 Pre-swap pool price: {:.10} SOL/LEXIE", pre_state.price_b_in_a());
                    log::info!("🔎 Pre-swap reserves: SOL={} (decimals {}), LEXIE={} (decimals {})",
                        pre_state.token_a_reserve, pre_state.token_a_decimals, pre_state.token_b_reserve, pre_state.token_b_decimals
                    );
                    let pre_expected_output = pre_state.calculate_output(amount_lamports, true);
                    log::info!("🔎 Pre-swap expected output (fresh): {} tokens (raw)", pre_expected_output);
                }
                Err(e) => log::warn!("Could not re-fetch pool state before swap: {}", e),
            }

            match dex_handler.execute_swap(&wallet_manager.keypair(), amount_lamports, minimum_output) {
                Ok(signature) => {
                    log::info!("✅ Buy executed successfully!");
                    log::info!("   Transaction: {}", signature);
                    
                    // Wait for balances to update
                    tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                    
                    // Record trade and sanity-check expected vs actual
                    let tracker = balance_tracker.lock().await;
                    let new_token_balance = tracker.get_token_balance_human()?;
                    drop(tracker);

                    let tokens_received = new_token_balance - token_balance;
                    log::info!("   Tokens received: {:.6}", tokens_received);

                    // Sanity: compare expected (human) vs actual
                    let expected_human = expected_output as f64 / 10_f64.powi(pool_state.token_b_decimals as i32);
                    log::info!("   Sanity check - expected (human): {:.6} tokens, actual received: {:.6} tokens", expected_human, tokens_received);
                    
                    // Record trade with POOL SPOT PRICE (not execution price) for fair profit comparison
                    let pool_spot_price = pool_state.price_b_in_a();
                    strategy.record_trade(
                        TradeType::Buy,
                        amount_sol,
                        tokens_received,
                        0.00015, // Estimated network fees for WSOL + swap + close
                        pool_spot_price,
                    );

                    // Debug: fetch post-buy pool state to confirm reserves moved as expected
                    match strategy.fetch_pool_state() {
                        Ok(post_state) => {
                            log::info!("🔎 Post-buy pool price: {:.10} SOL/LEXIE", post_state.price_b_in_a());
                            log::info!("🔎 Post-buy reserves: SOL={} (decimals {}), LEXIE={} (decimals {})",
                                post_state.token_a_reserve, post_state.token_a_decimals, post_state.token_b_reserve, post_state.token_b_decimals
                            );
                            let post_expected_output = post_state.calculate_output(amount_lamports, true);
                            log::info!("🔎 Post-buy expected output (using post-buy reserves): {} tokens (raw)", post_expected_output);
                        }
                        Err(e) => log::warn!("Could not fetch pool state after buy: {}", e),
                    }
                    
                    // Increment buy count for progressive strategy tracking
                    let mut tracker = balance_tracker.lock().await;
                    tracker.increment_buy_count();
                }
                Err(e) => {
                    log::error!("❌ Buy failed: {}", e);
                    return Err(e);
                }
            }
        }
        
        TradeDecision::Sell { amount_tokens, reason } => {
            log::info!("💸 SELL SIGNAL: {}", reason);
            log::info!("   Amount: {:.2} tokens", amount_tokens);
            
            // Sanity checks before executing sell
            let current_price = pool_state.price_b_in_a();
            
            // 1) Validate price isn't spurious compared to average buy price
            let mut should_skip_sell = false;
            if let Some(avg_price) = strategy.get_price_tracker().get_average_buy_price() {
                if avg_price > 0.0 && current_price / avg_price > 1000.0 {
                    log::warn!("⚠️  Price jump looks spurious (ratio {:.2}x), skipping sell", current_price / avg_price);
                    should_skip_sell = true;
                }
            }

            if should_skip_sell {
                log::info!("   Skipping sell due to sanity check failures");
            } else {
                // 2) Compute expected SOL output and check profitability
                log::info!("🔍 DEBUG main.rs: amount_tokens={}, token_b_decimals={}", amount_tokens, pool_state.token_b_decimals);
                let input_amount_raw = (amount_tokens * 10f64.powi(pool_state.token_b_decimals as i32)) as u64;
                log::info!("🔍 DEBUG main.rs: input_amount_raw={}", input_amount_raw);
                let expected_output_lamports = pool_state.calculate_output(input_amount_raw, false);
                // Apply a conservative multiplier to expected output to avoid optimistic rounding
                let adjusted_expected = (expected_output_lamports as f64 * (1.0 - config.sell_output_conservative_pct)) as u64;

                // Scale extra slippage by trade fraction of pool (more aggressive for larger trades)
                let trade_fraction = if pool_state.token_b_reserve > 0 {
                    input_amount_raw as f64 / pool_state.token_b_reserve as f64
                } else { 0.0 };
                // scaled_extra_bps: 0.5 * trade_fraction * 10000 (i.e., 0.5 * trade_fraction in basis points)
                let mut scaled_extra_bps = (trade_fraction * 10000.0 * 0.5) as u64;
                if scaled_extra_bps > 2000 { scaled_extra_bps = 2000; } // cap scaled extra to 2000 bps (20%)

                let mut total_extra = config.sell_extra_slippage_bps.saturating_add(scaled_extra_bps);
                if total_extra > 4000 { total_extra = 4000; } // hard cap at 40% slippage

                let minimum_output_lamports = dex_handler.calculate_minimum_output_with_extra(
                    adjusted_expected,
                    total_extra,
                );
                
                let expected_sol = expected_output_lamports as f64 / 1_000_000_000.0;
                let estimated_network_fee = 0.00015;
                let net_sol = expected_sol - estimated_network_fee;

                log::info!("   Expected output: {:.9} SOL", expected_sol);
                log::info!("   Minimum output: {} lamports ({:.9} SOL) with slippage", minimum_output_lamports, minimum_output_lamports as f64 / 1_000_000_000.0);
                log::info!("   Net expected (after fees): {:.9} SOL", net_sol);

                // 3) Check price impact
                let impact = pool_state.calculate_price_impact(input_amount_raw, false);
                if impact > strategy.get_config().max_price_impact {
                    log::warn!("⚠️  Sell would exceed max price impact ({:.2}% > {:.2}%), skipping", impact, strategy.get_config().max_price_impact);
                    should_skip_sell = true;
                }

                if !should_skip_sell {
                    // Execute sell
                    // Compute minimum acceptable net proceeds (lamports) before attempting to send
                    // Required profit (in lamports) = expected_output_lamports * min_profit_margin
                    let required_profit_lamports = (expected_output_lamports as f64 * config.min_profit_margin) as u64;
                    // Estimated network fee in lamports (use the same conservative estimate as earlier)
                    let estimated_network_fee_lamports = (0.00015 * 1_000_000_000.0) as u64;
                    let min_acceptable_net_lamports = required_profit_lamports.saturating_add(estimated_network_fee_lamports);

                    match dex_handler.execute_sell(&wallet_manager.keypair(), input_amount_raw, minimum_output_lamports, min_acceptable_net_lamports) {
                        Ok(signature) => {
                            log::info!("✅ Sell executed successfully!");
                            log::info!("   Transaction: {}", signature);
                            
                            // Wait for balances to update
                            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                            
                            // Record trade
                            let tracker = balance_tracker.lock().await;
                            let new_token_balance = tracker.get_token_balance_human()?;
                            drop(tracker);
                            
                            let tokens_sold = token_balance - new_token_balance;
                            log::info!("   Tokens sold: {:.2}", tokens_sold);
                            
                            // Record trade with pool spot price for fair comparison
                            strategy.record_trade(
                                TradeType::Sell,
                                expected_sol,
                                tokens_sold,
                                estimated_network_fee,
                                current_price, // Use pool spot price captured before the sell
                            );
                            // Debug: fetch post-sell pool state to confirm reserves moved as expected
                            match strategy.fetch_pool_state() {
                                Ok(post_state) => {
                                    log::info!("🔎 Post-sell pool price: {:.10} SOL/LEXIE", post_state.price_b_in_a());
                                    log::info!("🔎 Post-sell reserves: SOL={} (decimals {}), LEXIE={} (decimals {})",
                                        post_state.token_a_reserve, post_state.token_a_decimals, post_state.token_b_reserve, post_state.token_b_decimals
                                    );
                                }
                                Err(e) => log::warn!("Could not fetch pool state after sell: {}", e),
                            }
                        }
                        Err(e) => {
                            log::error!("❌ Sell failed: {}", e);
                            return Err(e);
                        }
                    }
                }
            }
        }
        
        TradeDecision::Hold { reason } => {
            log::info!("⏸️  HOLD: {}", reason);
            log::info!("   No profitable opportunity at current price");
        }
    }
    
    // Show current P&L and statistics
    let current_price = pool_state.price_b_in_a();
    let pnl = strategy.get_pnl(token_balance, current_price);
    
    log::info!("📊 Trading Statistics:");
    log::info!("   Current P&L: {:.6} SOL", pnl);
    
    if let Some(avg_price) = strategy.get_price_tracker().get_average_buy_price() {
        log::info!("   Average buy price: {:.10} SOL/token", avg_price);
        let unrealized_pnl_pct = ((current_price - avg_price) / avg_price) * 100.0;
        log::info!("   Unrealized P&L: {:.2}%", unrealized_pnl_pct);
    }
    
    if let Some(last_trade) = strategy.get_price_tracker().get_last_trade() {
        log::info!("   Last trade: {:?} at {:.10} SOL/token", last_trade.trade_type, last_trade.price_per_token);
        log::info!("   Break-even: {:.10} SOL/token", last_trade.break_even_price);
    }
    
    // Log final balances
    drop(strategy);
    let tracker = balance_tracker.lock().await;
    log::info!("📈 Final balances:");
    tracker.log_balances()?;
    
    Ok(())
}

/// Execute original progressive buy strategy
async fn execute_progressive_buy(
    wallet_manager: Arc<WalletManager>,
    dex_handler: Arc<DexHandler>,
    tracker: &mut BalanceTracker,
) -> Result<()> {
    // Step 2: Calculate buy amount based on percentage strategy
    let buy_amount = match tracker.calculate_buy_amount()? {
        Some(amount) => amount,
        None => {
            log::warn!("⚠️  Skipping buy: insufficient balance or below minimum threshold");
            return Ok(());
        }
    };
    

    // Step 3: Simulate swap to get expected output
    let expected_output = dex_handler.simulate_swap(buy_amount)?;
    let minimum_output = if expected_output > 1 {
        dex_handler.calculate_minimum_output(expected_output)
    } else {
        1 // Conservative minimum if simulation not available
    };

    log::info!("📊 Buy parameters:");
    log::info!("   Input: {} lamports ({:.6} SOL)", buy_amount, buy_amount as f64 / 1_000_000_000.0);
    log::info!("   Expected output: {} tokens", expected_output);
    log::info!("   Minimum output: {} tokens (with slippage protection)", minimum_output);

    // Step 4: Execute the swap
    log::info!("🔄 Executing swap on Meteora DAMM v2...");
    
    match dex_handler.execute_swap(&wallet_manager.keypair(), buy_amount, minimum_output) {
        Ok(signature) => {
            log::info!("✅ Swap successful!");
            log::info!("   Transaction: {}", signature);
            log::info!("   Solscan: https://solscan.io/tx/{}", signature);
            
            // Increment buy count after successful purchase
            tracker.increment_buy_count();
            
            // Wait a moment for transaction to settle
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
        }
        Err(e) => {
            log::error!("❌ Swap failed: {}", e);
            log::error!("   Check transaction details on Solscan if a signature was generated");
            log::error!("   Common issues:");
            log::error!("     - Slippage exceeded (market moved too much)");
            log::error!("     - Insufficient liquidity in pool");
            log::error!("     - RPC timeout or connection issue");
            log::error!("     - Incorrect instruction discriminator (may need adjustment)");
            return Err(e);
        }
    }

    // Step 5: Log updated balances
    log::info!("📈 Final balances:");
    tracker.log_balances()?;

    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logger — silent mode sets Off, otherwise Info
    let log_level = if cli.silent {
        log::LevelFilter::Off
    } else {
        log::LevelFilter::Info
    };
    env_logger::Builder::from_default_env()
        .filter_level(log_level)
        .init();

    match cli.command {
        Commands::Setup => {
            setup::run_interactive_setup(&cli.env_file)?;
            return Ok(());
        }

        Commands::Stop => {
            return stop_bot().await;
        }

        Commands::Status => {
            // Ensure .env exists before querying status
            if !setup::ensure_env_or_setup(&cli.env_file)? {
                return Ok(());
            }
            return show_status(&cli.env_file).await;
        }

        Commands::Start { dry_run, interval, intelligent, scalp, once } => {
            // Ensure .env exists; if not, offer interactive setup
            if !setup::ensure_env_or_setup(&cli.env_file)? {
                return Ok(());
            }

            run_bot(dry_run, interval, intelligent, scalp, once, &cli.env_file).await?;
        }
    }

    Ok(())
}

/// Write a PID file so `stop` can find the running instance
fn write_pid_file() -> Result<()> {
    let pid = std::process::id();
    std::fs::write(".lexieBuyBot.pid", pid.to_string())?;
    Ok(())
}

fn remove_pid_file() {
    let _ = std::fs::remove_file(".lexieBuyBot.pid");
}

/// Stop a running bot instance by reading its PID file
async fn stop_bot() -> Result<()> {
    let pid_path = std::path::Path::new(".lexieBuyBot.pid");
    if !pid_path.exists() {
        println!("No running bot instance found (no .lexieBuyBot.pid file).");
        return Ok(());
    }
    let pid_str = std::fs::read_to_string(pid_path)?;
    let pid: i32 = pid_str.trim().parse().context("Invalid PID in .lexieBuyBot.pid")?;

    println!("Sending SIGTERM to bot process (PID {})...", pid);
    unsafe {
        libc::kill(pid, libc::SIGTERM);
    }
    let _ = std::fs::remove_file(pid_path);
    println!("✅ Stop signal sent.");
    Ok(())
}

/// Show current wallet status
async fn show_status(env_file: &str) -> Result<()> {
    dotenv::from_filename(env_file).ok();
    let config = Config::from_env().context("Failed to load configuration")?;
    let wallet_manager = WalletManager::new(&config.private_key).context("Failed to load wallet")?;
    let solana_client = SolanaClientManager::new(&config.rpc_url);

    let sol_balance = solana_client.get_balance_sol(&wallet_manager.pubkey())?;
    let token_handler = TokenHandler::new(solana_client.client());

    println!("╔══════════════════════════════════════════════════╗");
    println!("║          🤖 Lexie Buy Bot — Status              ║");
    println!("╚══════════════════════════════════════════════════╝");
    println!("  Wallet:  {}", wallet_manager.pubkey());
    println!("  SOL:     {:.6} SOL", sol_balance);
    println!("  Token:   {}", config.lexie_token);
    println!("  Pool:    {}", config.meteora_pool);
    println!("  RPC:     {}", config.rpc_url);
    println!("  Mode:    {}", if config.intelligent_trading_enabled { "Intelligent Trading" } else { "Progressive Buying" });
    println!("  Dry-run: {}", config.dry_run);

    // Check for running instance
    let pid_path = std::path::Path::new(".lexieBuyBot.pid");
    if pid_path.exists() {
        println!("  Running: ✅ (PID file found)");
    } else {
        println!("  Running: ❌ (no PID file)");
    }

    let _ = token_handler; // keep alive for potential future use
    Ok(())
}

/// Core bot startup extracted from the old main()
async fn run_bot(
    dry_run_override: bool,
    interval_override: Option<u64>,
    intelligent_override: Option<bool>,
    scalp_override: Option<bool>,
    run_once: bool,
    env_file: &str,
) -> Result<()> {
    // Load .env from specified path
    dotenv::from_filename(env_file).ok();

    log::info!("🚀 Lexie Buy Bot Starting...");
    log::info!("═══════════════════════════════════════════════════════════");

    // Load configuration
    let mut config = Config::from_env().context("Failed to load configuration")?;

    // Apply CLI overrides
    if dry_run_override {
        config.dry_run = true;
    }
    if let Some(interval) = interval_override {
        config.interval_minutes = interval;
    }
    if let Some(intelligent) = intelligent_override {
        config.intelligent_trading_enabled = intelligent;
    }
    if let Some(scalp) = scalp_override {
        config.scalp_enabled = scalp;
    }

    log::info!("✅ Configuration loaded");
    log::info!("   RPC URL: {}", config.rpc_url);
    log::info!("   Token: {}", config.lexie_token);
    log::info!("   Pool: {}", config.meteora_pool);
    log::info!("   Interval: {} minutes", config.interval_minutes);
    log::info!("   Min SOL Reserve: {:.6} SOL", config.min_sol_reserve);
    
    if config.intelligent_trading_enabled {
        log::info!("   🧠 Intelligent Trading: ENABLED");
        log::info!("   Min Profit Margin: {:.1}%", config.min_profit_margin * 100.0);
        log::info!("   Max Price Impact: {:.1}%", config.max_price_impact);
        if config.scalp_enabled {
            log::info!("   💰 Scalping Mode: ENABLED");
        }
        if config.dip_buy_enabled {
            log::info!("   📉 Dip Buying: ENABLED (threshold: {:.1}% below break-even)", config.dip_buy_threshold * 100.0);
        }
    } else {
        log::info!("   📊 Mode: Progressive Buying");
    }

    if config.dry_run {
        log::info!("   🧪 DRY-RUN MODE: No real transactions will be sent");
    }

    // Initialize wallet
    let wallet_manager = Arc::new(
        WalletManager::new(&config.private_key).context("Failed to load wallet")?
    );
    log::info!("✅ Wallet loaded: {}", wallet_manager.pubkey());

    // Initialize Solana client
    let solana_client = SolanaClientManager::new(&config.rpc_url);
    log::info!("✅ Connected to Solana RPC");

    // Check initial wallet balance
    let initial_balance = solana_client.get_balance_sol(&wallet_manager.pubkey())?;
    log::info!("💰 Initial SOL balance: {:.6} SOL", initial_balance);

    if initial_balance < config.min_sol_reserve {
        log::error!("❌ Insufficient SOL balance!");
        log::error!("   Current: {:.6} SOL", initial_balance);
        log::error!("   Required minimum: {:.6} SOL", config.min_sol_reserve);
        anyhow::bail!("Insufficient SOL balance to operate");
    }

    // Initialize token handler
    let token_handler = TokenHandler::new(solana_client.client());
    log::info!("✅ Token handler initialized");

    // Initialize DEX handler
    let dex_handler = Arc::new(DexHandler::new(
        config.meteora_pool,
        solana_client.clone(),
        config.max_slippage_bps,
        config.lexie_token,
        config.dry_run,
    ));
    log::info!("✅ DEX handler initialized");

    // Initialize balance tracker
    let balance_tracker = Arc::new(Mutex::new(BalanceTracker::new(
        wallet_manager.pubkey(),
        config.lexie_token,
        config.min_sol_reserve_lamports(),
        solana_client.clone(),
        token_handler,
    )));
    log::info!("✅ Balance tracker initialized");

    // Initialize trading strategy (if enabled)
    let trading_strategy = if config.intelligent_trading_enabled {
        let pool_reader = PoolStateReader::new(
            config.meteora_pool,
            solana_client.clone(),
        )?;
        
        let strategy_config = StrategyConfig {
            min_profit_margin: config.min_profit_margin,
            max_price_impact: config.max_price_impact,
            scalp_enabled: config.scalp_enabled,
            scalp_interval_minutes: 5,
            max_position_size_sol: config.max_position_size_sol,
            min_sol_reserve: config.min_sol_reserve,
            max_sell_fraction: StrategyConfig::default().max_sell_fraction,
            dip_buy_enabled: config.dip_buy_enabled,
            dip_buy_threshold: config.dip_buy_threshold,
        };
        
        let strategy = TradingStrategy::new(strategy_config, pool_reader);
        log::info!("✅ Intelligent trading strategy initialized");
        
        Arc::new(Mutex::new(strategy))
    } else {
        // Create dummy strategy for non-intelligent mode
        let pool_reader = PoolStateReader::new(
            config.meteora_pool,
            solana_client.clone(),
        )?;
        Arc::new(Mutex::new(TradingStrategy::new(
            StrategyConfig::default(),
            pool_reader,
        )))
    };

    // Optionally wipe previous trade history and counters on startup
    if config.reset_history_on_start {
        log::warn!("⚠️ RESET_HISTORY_ON_START is enabled - wiping previous buys/sells and price history");
        // Clear strategy price history
        {
            let mut strat = trading_strategy.lock().await;
            strat.reset_history();
        }
        // Reset balance tracker counters
        {
            let mut bt = balance_tracker.lock().await;
            bt.reset();
        }
    }

    // Write PID file so `lexieBuyBot stop` can find us
    write_pid_file()?;
    log::info!("✅ PID file written");

    // Handle run-once mode
    if run_once {
        log::info!("🔂 Running a single cycle (--once mode)...");
        let use_intelligent = config.intelligent_trading_enabled;
        let result = execute_buy_cycle(
            wallet_manager,
            dex_handler,
            balance_tracker,
            trading_strategy,
            use_intelligent,
            config,
        ).await;
        remove_pid_file();
        return result;
    }

    // Initialize scheduler
    let scheduler = Scheduler::new(config.interval_minutes);
    log::info!("✅ Scheduler initialized");

    log::info!("═══════════════════════════════════════════════════════════");
    log::info!("🤖 Bot is ready!");
    log::info!("📅 First execution will start immediately");
    log::info!("⏰ Subsequent executions every {} minutes", config.interval_minutes);
    log::info!("═══════════════════════════════════════════════════════════");

    // Display testing reminder
    log::info!("");
    log::info!("⚠️  IMPORTANT: Test with small amounts first!");
    if !config.intelligent_trading_enabled {
        log::info!("⚠️  Using progressive buying strategy");
    } else {
        log::info!("⚠️  Using intelligent trading with profit targeting");
    }
    log::info!("⚠️  Recommended: Monitor first few cycles closely");
    log::info!("");

    // Run the scheduler
    let use_intelligent = config.intelligent_trading_enabled;
    let config_clone = config.clone();
    let result = scheduler
        .run_interval(move || {
            let wallet_manager = Arc::clone(&wallet_manager);
            let dex_handler = Arc::clone(&dex_handler);
            let balance_tracker = Arc::clone(&balance_tracker);
            let trading_strategy = Arc::clone(&trading_strategy);
            let config = config_clone.clone();

            async move {
                execute_buy_cycle(
                    wallet_manager,
                    dex_handler,
                    balance_tracker,
                    trading_strategy,
                    use_intelligent,
                    config,
                ).await
            }
        })
        .await;

    remove_pid_file();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_initialization() {
        // This ensures all modules compile correctly
        assert!(true);
    }
}
