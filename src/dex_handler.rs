use anyhow::{Context, Result};
use solana_client::rpc_client::RpcClient;
use solana_sdk::{
    instruction::{AccountMeta, Instruction},
    pubkey::Pubkey,
    signature::Keypair,
    signer::Signer,
    transaction::Transaction,
    system_instruction,
};
use spl_token::native_mint::ID as NATIVE_MINT;
use spl_associated_token_account::get_associated_token_address_with_program_id;
use std::sync::Arc;
use std::str::FromStr;
use crate::solana_client::SolanaClientManager;

/// Meteora DAMM v2 program ID
const METEORA_PROGRAM_ID: &str = "cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG";

/// Pool authority for the LEXIE-WSOL pool
const POOL_AUTHORITY: &str = "HLnpSz9h2S4hiLQ43rnSD9XkcUThA7B8hQMKmDaiTLcC";

/// WSOL vault address
const WSOL_VAULT: &str = "BUofu1cTYBZBPQFh93pB4fzwZtVHAhGupgjVPm9f6XQz";

/// LEXIE vault address
const LEXIE_VAULT: &str = "EYy9ZJD3tczshw4tMEiuSunUzuLkZEyBj792AX9jDD5c";

/// SPL Token Program
const TOKEN_PROGRAM_ID: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";

/// Token 2022 Program
const TOKEN_2022_PROGRAM_ID: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";

/// LEXIE token mint
const LEXIE_TOKEN_MINT: &str = "TBnNgpq4YZk3p3pMeXpBCPfJH9Bn25v3UahMCr6cyai";

/// Meteora DEX Handler for executing swaps on DAMM v2
pub struct DexHandler {
    pool_address: Pubkey,
    solana_client: SolanaClientManager,
    max_slippage_bps: u64,
    lexie_token: Pubkey,
    dry_run: bool,
}

impl DexHandler {
    pub fn new(
        pool_address: Pubkey,
        solana_client: SolanaClientManager,
        max_slippage_bps: u64,
        lexie_token: Pubkey,
        dry_run: bool,
    ) -> Self {
        log::info!("Initialized DEX handler for Meteora DAMM v2 pool: {}", pool_address);
        log::info!("  WSOL Vault: {}", WSOL_VAULT);
        log::info!("  LEXIE Vault: {}", LEXIE_VAULT);
        log::info!("  Pool Authority: {}", POOL_AUTHORITY);
        if dry_run {
            log::warn!("  🧪 DRY-RUN MODE: No transactions will be sent!");
        }
        Self {
            pool_address,
            solana_client,
            max_slippage_bps,
            lexie_token,
            dry_run,
        }
    }

    /// Execute a swap on Meteora DAMM v2
    /// This handles WSOL wrapping, swap execution, and WSOL unwrapping
    /// Execute a swap on Meteora DAMM v2
/// This handles WSOL wrapping, swap execution, and WSOL unwrapping
pub fn execute_swap(
    &self,
    wallet: &Keypair,
    input_amount: u64,
    minimum_output_amount: u64,
) -> Result<String> {
    log::info!("═══════════════════════════════════════");
    if self.dry_run {
        log::warn!("🧪 DRY-RUN MODE: Simulating swap (no real transactions)");
    } else {
        log::info!("Preparing Meteora DAMM v2 swap");
    }
    log::info!("  Input: {} lamports ({:.6} SOL)", input_amount, input_amount as f64 / 1_000_000_000.0);
    log::info!("  Minimum Output: {} tokens", minimum_output_amount);
    log::info!("═══════════════════════════════════════");

    if self.dry_run {
        return self.execute_swap_dry_run(wallet, input_amount, minimum_output_amount);
    }

    // Step 1: Create/prepare WSOL account
    log::info!("Step 1: Preparing WSOL account...");
    let wsol_account = self.prepare_wsol_account(wallet, input_amount)?;
    log::info!("  WSOL Account: {}", wsol_account);

    // Step 2: Get user's LEXIE token account
    log::info!("Step 2: Getting LEXIE token account...");
    let lexie_account = get_associated_token_address_with_program_id(
        &wallet.pubkey(),
        &self.lexie_token,
        &Pubkey::from_str(TOKEN_2022_PROGRAM_ID)?,
    );
    log::info!("  LEXIE Account: {}", lexie_account);

    // Step 2.5: Ensure LEXIE account exists (create if needed)
    log::info!("Step 2.5: Ensuring LEXIE account exists...");
    self.ensure_lexie_account(wallet, &lexie_account)?;

    // Step 3: Build and execute swap instruction
    log::info!("Step 3: Building swap instruction...");
    let swap_instruction = self.build_meteora_swap_instruction(
        wallet.pubkey(),
        wsol_account,
        lexie_account,
        input_amount,
        minimum_output_amount,
    )?;

    let recent_blockhash = self.solana_client.get_latest_blockhash()?;
    let transaction = Transaction::new_signed_with_payer(
        &[swap_instruction.clone()],
        Some(&wallet.pubkey()),
        &[wallet],
        recent_blockhash,
    );

    // Diagnostic: log fee-payer balance so we can rule out insufficient-fee issues
    match self.solana_client.get_balance(&wallet.pubkey()) {
        Ok(sol_balance) => log::info!("  Fee-payer SOL balance: {} lamports ({:.6} SOL)", sol_balance, sol_balance as f64 / 1_000_000_000.0),
        Err(e) => log::warn!("  Could not read fee-payer balance: {}", e),
    }

    // Diagnostic: simulate transaction before sending to capture program/runtime errors
    log::info!("Step 3.5: Simulating swap transaction before send...");
    match self.solana_client.client().simulate_transaction(&transaction) {
        Ok(simulation) => {
            if let Some(err) = simulation.value.err {
                log::error!("  ⚠️  Simulation indicates transaction would fail: {:?}", err);
                anyhow::bail!("Simulation failed: {:?}", err);
            } else {
                log::info!("  ✅ Simulation successful; proceeding to send (logs below)");
                if let Some(logs) = simulation.value.logs {
                    for l in logs.iter().take(12) {
                        log::info!("    {}", l);
                    }
                    if logs.len() > 12 {
                        log::info!("    ... and {} more log lines", logs.len() - 12);
                    }
                }
            }
        }
        Err(e) => {
            log::warn!("  ⚠️  Simulation RPC call failed: {}. Will attempt to send transaction anyway.", e);
        }
    }

    log::info!("Step 4: Sending swap transaction...");

    // Attempt send, with a one-time retry if blockhash is rejected
    let signature = match self.solana_client.send_and_confirm_transaction(&transaction) {
        Ok(sig) => sig,
        Err(e) => {
            let s = e.to_string();
            if s.contains("Blockhash not found") || s.contains("Transaction simulation failed: Blockhash not found") {
                log::warn!("  ⚠️  Blockhash not found when sending transaction; retrying with fresh blockhash");
                let recent_blockhash = self.solana_client.get_latest_blockhash()?;
                let retry_tx = Transaction::new_signed_with_payer(
                    &[swap_instruction.clone()],
                    Some(&wallet.pubkey()),
                    &[wallet],
                    recent_blockhash,
                );

                self.solana_client.send_and_confirm_transaction(&retry_tx)?
            } else {
                return Err(e);
            }
        }
    };
    log::info!("✅ Swap executed successfully!");
    log::info!("  Transaction: {}", signature);
    log::info!("  Solscan: https://solscan.io/tx/{}", signature);

    // Step 5: Close WSOL account to unwrap remaining SOL
    log::info!("Step 5: Closing WSOL account...");
    self.close_wsol_account(wallet, &wsol_account)?;
    log::info!("  WSOL account closed, SOL returned to wallet");

    log::info!("═══════════════════════════════════════");
    Ok(signature.to_string())
}

    /// Execute swap in dry-run mode - simulates without sending transactions
    fn execute_swap_dry_run(
        &self,
        wallet: &Keypair,
        input_amount: u64,
        minimum_output_amount: u64,
    ) -> Result<String> {
        // Step 1: Simulate WSOL account preparation
        log::info!("Step 1: [DRY-RUN] Would prepare WSOL account...");
        let wsol_account = get_associated_token_address_with_program_id(
            &wallet.pubkey(),
            &NATIVE_MINT,
            &Pubkey::from_str(TOKEN_PROGRAM_ID)?,
        );
        log::info!("  WSOL Account: {}", wsol_account);
        log::info!("  Would create/fund with {} lamports", input_amount);

        // step 1.5: Ensure LEXIE token account exists
        // Step 2: Get user's LEXIE token account
log::info!("Step 2: [DRY-RUN] Getting LEXIE token account...");
let lexie_account = get_associated_token_address_with_program_id(
    &wallet.pubkey(),
    &self.lexie_token,
    &Pubkey::from_str(TOKEN_2022_PROGRAM_ID)?,
);
log::info!("  LEXIE Account: {}", lexie_account);

// NEW: Check if LEXIE account exists
let lexie_exists = self.solana_client.account_exists(&lexie_account)?;
if !lexie_exists {
    log::warn!("  ⚠️  LEXIE account does not exist yet");
    log::warn!("  ⚠️  In real mode, this will be created automatically");
    log::warn!("  ⚠️  Continuing simulation anyway...");
}

        // Step 2: Get user's LEXIE token account
        log::info!("Step 2: [DRY-RUN] Getting LEXIE token account...");
        let lexie_account = get_associated_token_address_with_program_id(
            &wallet.pubkey(),
            &self.lexie_token,
            &Pubkey::from_str(TOKEN_2022_PROGRAM_ID)?,
        );
        log::info!("  LEXIE Account: {}", lexie_account);

        // Step 3: Build swap instruction
        log::info!("Step 3: [DRY-RUN] Building swap instruction...");
        let swap_instruction = self.build_meteora_swap_instruction(
            wallet.pubkey(),
            wsol_account,
            lexie_account,
            input_amount,
            minimum_output_amount,
        )?;

        log::info!("  Instruction built successfully!");
        log::info!("  Program: {}", swap_instruction.program_id);
        log::info!("  Accounts: {} accounts", swap_instruction.accounts.len());
        log::info!("  Data: {} bytes", swap_instruction.data.len());

        // Step 4: Simulate the transaction
        log::info!("Step 4: [DRY-RUN] Simulating transaction...");
        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &[swap_instruction],
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );

        // Use Solana's simulate_transaction RPC call
        match self.solana_client.client().simulate_transaction(&transaction) {
            Ok(simulation) => {
                log::info!("✅ Transaction simulation successful!");
                log::info!("  Compute units consumed: {:?}", simulation.value.units_consumed);
                
                if let Some(logs) = simulation.value.logs {
                    log::info!("  Transaction logs:");
                    for log in logs.iter().take(10) {
                        log::info!("    {}", log);
                    }
                    if logs.len() > 10 {
                        log::info!("    ... and {} more log lines", logs.len() - 10);
                    }
                }

                if let Some(err) = simulation.value.err {
                    log::error!("  ⚠️  Simulation would fail with error: {:?}", err);
                    log::error!("  This means the transaction would fail on mainnet!");
                    anyhow::bail!("Simulation failed: {:?}", err);
                }
            }
            Err(e) => {
                log::error!("  ❌ Simulation failed: {}", e);
                log::error!("  This likely means:");
                log::error!("    - RPC doesn't support simulation");
                log::error!("    - Network connectivity issue");
                log::error!("    - Invalid transaction structure");
                return Err(e.into());
            }
        }

        // Step 5: Simulate WSOL account closing
        log::info!("Step 5: [DRY-RUN] Would close WSOL account...");
        log::info!("  Would return remaining SOL to wallet");

        log::info!("═══════════════════════════════════════");
        log::info!("🧪 DRY-RUN COMPLETE");
        log::info!("  All checks passed!");
        log::info!("  Transaction would succeed on mainnet");
        log::info!("  Set DRY_RUN=false to execute for real");
        log::info!("═══════════════════════════════════════");

        Ok("DRY-RUN-SIMULATION".to_string())
    }

    /// Build Meteora DAMM v2 swap instruction with real account addresses
   fn build_meteora_swap_instruction(
    &self,
    user_pubkey: Pubkey,
    user_wsol_account: Pubkey,
    user_lexie_account: Pubkey,
    input_amount: u64,
    minimum_output_amount: u64,
) -> Result<Instruction> {
    let program_id = Pubkey::from_str(METEORA_PROGRAM_ID)?;
    let pool_authority = Pubkey::from_str(POOL_AUTHORITY)?;
    let wsol_vault = Pubkey::from_str(WSOL_VAULT)?;
    let lexie_vault = Pubkey::from_str(LEXIE_VAULT)?;
    let token_program = Pubkey::from_str(TOKEN_PROGRAM_ID)?;
    let token_2022_program = Pubkey::from_str(TOKEN_2022_PROGRAM_ID)?;
    
    // Additional accounts from your transaction
    let wsol_mint = NATIVE_MINT;
    let lexie_mint = self.lexie_token;
    let event_authority = Pubkey::from_str("3rmHSu74h1ZcmAisVcWerTCiRDQbUrBKmcwptYGjHfet")?;

    // CRITICAL: Account order MUST match your transaction exactly!
    // Based on transaction with 14 accounts in this order:
    let accounts = vec![
        AccountMeta::new_readonly(pool_authority, false),     // 0: HLnpSz9h2S4hiLQ43rnSD9XkcUThA7B8hQMKmDaiTLcC
        AccountMeta::new(self.pool_address, false),           // 1: H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM
        AccountMeta::new(user_wsol_account, false),           // 2: User WSOL (4DbpLgc...)
        AccountMeta::new(user_lexie_account, false),          // 3: User LEXIE (EqZVAo4...)
        AccountMeta::new(lexie_vault, false),                 // 4: EYy9ZJD3tczshw4tMEiuSunUzuLkZEyBj792AX9jDD5c
        AccountMeta::new(wsol_vault, false),                  // 5: BUofu1cTYBZBPQFh93pB4fzwZtVHAhGupgjVPm9f6XQz
        AccountMeta::new_readonly(lexie_mint, false),         // 6: TBnNgpq4YZk3p3pMeXpBCPfJH9Bn25v3UahMCr6cyai
        AccountMeta::new_readonly(wsol_mint, false),          // 7: So11111111111111111111111111111111111111112
        AccountMeta::new_readonly(user_pubkey, true),         // 8: User signer (BcdwN7p...)
        AccountMeta::new_readonly(token_2022_program, false), // 9: TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb
        AccountMeta::new_readonly(token_program, false),      // 10: TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA
        AccountMeta::new_readonly(program_id, false),         // 11: cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG
        AccountMeta::new_readonly(event_authority, false),    // 12: 3rmHSu74h1ZcmAisVcWerTCiRDQbUrBKmcwptYGjHfet
        AccountMeta::new_readonly(program_id, false),         // 13: cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG
    ];

    // Build instruction data - discriminator was already correct!
    let mut instruction_data = Vec::new();
    
    // Discriminator (already correct)
    instruction_data.extend_from_slice(&[248, 198, 158, 145, 225, 117, 135, 200]);
    
    // Amount in (u64, little-endian)
    instruction_data.extend_from_slice(&input_amount.to_le_bytes());
    
    // Minimum amount out (u64, little-endian)
    instruction_data.extend_from_slice(&minimum_output_amount.to_le_bytes());

    log::debug!("Swap instruction data: {:?}", instruction_data);
    log::debug!("Total accounts: {}", accounts.len());

    Ok(Instruction {
        program_id,
        accounts,
        data: instruction_data,
    })
}

    /// Calculate minimum output amount based on slippage tolerance
    pub fn calculate_minimum_output(
        &self,
        expected_output: u64,
    ) -> u64 {
        let slippage_multiplier = 1.0 - (self.max_slippage_bps as f64 / 10000.0);
        (expected_output as f64 * slippage_multiplier) as u64
    }

    /// Calculate minimum output with extra slippage buffer (in bps)
    pub fn calculate_minimum_output_with_extra(
        &self,
        expected_output: u64,
        extra_slippage_bps: u64,
    ) -> u64 {
        let total_bps = self.max_slippage_bps.saturating_add(extra_slippage_bps);
        let slippage_multiplier = 1.0 - (total_bps as f64 / 10000.0);
        let min_out = (expected_output as f64 * slippage_multiplier) as u64;
        if min_out == 0 { 1 } else { min_out }
    }

    /// Prepare WSOL account for swap (create if needed, fund, and sync)
    fn prepare_wsol_account(
        &self,
        wallet: &Keypair,
        amount: u64,
    ) -> Result<Pubkey> {
        let wsol_account = get_associated_token_address_with_program_id(
            &wallet.pubkey(),
            &NATIVE_MINT,
            &Pubkey::from_str(TOKEN_PROGRAM_ID)?,
        );

        // Check if WSOL account already exists
        let account_exists = self.solana_client.account_exists(&wsol_account)?;

        let mut instructions = Vec::new();

        if !account_exists {
            // Create associated token account for WSOL
            let create_ata_ix = spl_associated_token_account::instruction::create_associated_token_account(
                &wallet.pubkey(),
                &wallet.pubkey(),
                &NATIVE_MINT,
                &Pubkey::from_str(TOKEN_PROGRAM_ID)?,
            );
            instructions.push(create_ata_ix);
        }

        // Transfer SOL to WSOL account
        let transfer_ix = system_instruction::transfer(
            &wallet.pubkey(),
            &wsol_account,
            amount,
        );
        instructions.push(transfer_ix);

        // Sync native to update WSOL balance
        let sync_ix = spl_token::instruction::sync_native(
            &Pubkey::from_str(TOKEN_PROGRAM_ID)?,
            &wsol_account,
        )?;
        instructions.push(sync_ix);

        // Send all instructions in one transaction
        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &instructions,
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );

        self.solana_client.send_and_confirm_transaction(&transaction)?;
        log::info!("  WSOL account prepared and funded with {} lamports", amount);

        Ok(wsol_account)
    }

    /// Close WSOL account to unwrap SOL back to wallet
    fn close_wsol_account(
        &self,
        wallet: &Keypair,
        wsol_account: &Pubkey,
    ) -> Result<()> {
        let close_ix = spl_token::instruction::close_account(
            &Pubkey::from_str(TOKEN_PROGRAM_ID)?,
            wsol_account,
            &wallet.pubkey(),
            &wallet.pubkey(),
            &[],
        )?;

        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &[close_ix],
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );

        self.solana_client.send_and_confirm_transaction(&transaction)?;
        Ok(())
    }


    /// Ensure LEXIE token account exists, create if needed
fn ensure_lexie_account(
    &self,
    wallet: &Keypair,
    lexie_account: &Pubkey,
) -> Result<()> {
    // Check if account exists
    let account_exists = self.solana_client.account_exists(lexie_account)?;

    if !account_exists {
        log::info!("  Creating LEXIE token account...");
        
        // Create associated token account for LEXIE (Token-2022)
        let create_ata_ix = spl_associated_token_account::instruction::create_associated_token_account(
            &wallet.pubkey(),
            &wallet.pubkey(),
            &self.lexie_token,
            &Pubkey::from_str(TOKEN_2022_PROGRAM_ID)?,
        );

        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &[create_ata_ix],
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );

        self.solana_client.send_and_confirm_transaction(&transaction)?;
        log::info!("  ✅ LEXIE account created: {}", lexie_account);
    } else {
        log::info!("  LEXIE account already exists: {}", lexie_account);
    }

    Ok(())
}

    /// Execute a sell (reverse swap: LEXIE → SOL)
    /// This handles the reverse swap, receives WSOL, and unwraps to SOL
    pub fn execute_sell(
        &self,
        wallet: &Keypair,
        input_token_amount: u64,
        minimum_output_lamports: u64,
        min_acceptable_net_lamports: u64,
    ) -> Result<String> {
        log::info!("═══════════════════════════════════════");
        log::info!("🔍 DEBUG execute_sell: input_token_amount={}", input_token_amount);
        if self.dry_run {
            log::warn!("🧪 DRY-RUN MODE: Simulating sell (no real transactions)");
        } else {
            log::info!("Preparing Meteora DAMM v2 sell (reverse swap)");
        }
        log::info!("  Input: {} tokens", input_token_amount);
        log::info!("  Minimum Output: {} lamports ({:.6} SOL)", minimum_output_lamports, minimum_output_lamports as f64 / 1_000_000_000.0);
        log::info!("═══════════════════════════════════════");

        if self.dry_run {
            return self.execute_sell_dry_run(wallet, input_token_amount, minimum_output_lamports);
        }

        // Step 1: Get user's LEXIE token account
        log::info!("Step 1: Getting LEXIE token account...");
        let lexie_account = get_associated_token_address_with_program_id(
            &wallet.pubkey(),
            &self.lexie_token,
            &Pubkey::from_str(TOKEN_2022_PROGRAM_ID)?,
        );
        log::info!("  LEXIE Account: {}", lexie_account);

        // Diagnostic: fetch and log user's LEXIE token account balance before attempting sell
        match self.solana_client.client().get_token_account_balance(&lexie_account) {
            Ok(bal) => {
                log::info!("  LEXIE account balance: {} raw units = {} tokens (decimals: {})", bal.amount, bal.amount.parse::<f64>().unwrap_or(0.0) / 10f64.powi(bal.decimals as i32), bal.decimals);
            }
            Err(e) => {
                log::warn!("  Could not fetch LEXIE account balance: {}", e);
            }
        }

        // Step 2: Prepare WSOL account to receive SOL
        log::info!("Step 2: Preparing WSOL account to receive...");
        let wsol_account = self.ensure_wsol_account(wallet)?;
        log::info!("  WSOL Account: {}", wsol_account);

        // Step 3: Build and execute reverse swap instruction
        log::info!("Step 3: Building reverse swap instruction...");
        let swap_instruction = self.build_meteora_reverse_swap_instruction(
            wallet.pubkey(),
            lexie_account,
            wsol_account,
            input_token_amount,
            minimum_output_lamports,
        )?;

        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &[swap_instruction],
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );

        // Diagnostic: log fee-payer balance so we can rule out insufficient-fee issues
        match self.solana_client.get_balance(&wallet.pubkey()) {
            Ok(sol_balance) => log::info!("  Fee-payer SOL balance: {} lamports ({:.6} SOL)", sol_balance, sol_balance as f64 / 1_000_000_000.0),
            Err(e) => log::warn!("  Could not read fee-payer balance: {}", e),
        }

        // Diagnostic: simulate transaction before sending to capture program/runtime errors
        log::info!("Step 3.5: Simulating reverse swap transaction before send...");

        // We will attempt the provided minimum, and if the DEX rejects with ExceededSlippage (6002)
        // we'll retry with progressively looser minimums to see if a slightly lower min-out will simulate.
        let mut chosen_minimum = minimum_output_lamports;
        let mut simulation_failed = false;
        let mut last_err_str: Option<String> = None;

        // multipliers to relax required minimum (no change, -5%, -10%, -20%, -40%)
        let relax_multipliers = [1.0_f64, 0.95, 0.90, 0.80, 0.60];

        for (attempt, mult) in relax_multipliers.iter().enumerate() {
            let trial_min = ((chosen_minimum as f64) * (*mult)) as u64;
            // rebuild instruction with trial minimum
            let trial_instr = self.build_meteora_reverse_swap_instruction(
                wallet.pubkey(),
                lexie_account,
                wsol_account,
                input_token_amount,
                trial_min,
            )?;

            let recent_blockhash = self.solana_client.get_latest_blockhash()?;
            let trial_tx = Transaction::new_signed_with_payer(
                &[trial_instr.clone()],
                Some(&wallet.pubkey()),
                &[wallet],
                recent_blockhash,
            );

            match self.solana_client.client().simulate_transaction(&trial_tx) {
                Ok(simulation) => {
                    if let Some(err) = simulation.value.err {
                        // Log simulation attempt and continue if it's slippage-related
                        log::warn!("  Simulation attempt {} failed: {:?}", attempt + 1, err);
                        if let Some(logs) = simulation.value.logs {
                            log::warn!("  Simulation logs (attempt {}):", attempt + 1);
                            for l in logs.iter().take(8) {
                                log::warn!("    {}", l);
                            }
                        }

                        let err_str = format!("{:?}", err);
                        last_err_str = Some(err_str.clone());
                        simulation_failed = true;

                        // If not slippage error, break and return original error
                        if !err_str.contains("Custom(6002)") && !err_str.contains("ExceededSlippage") {
                            break;
                        }

                        // Otherwise, continue to next relaxed multiplier
                        chosen_minimum = trial_min; // remember last attempted minimum
                        continue;
                    } else {
                        log::info!("  ✅ Simulation successful on attempt {} with minimum {} lamports", attempt + 1, trial_min);
                        if let Some(logs) = simulation.value.logs {
                            for l in logs.iter().take(12) {
                                log::info!("    {}", l);
                            }
                            if logs.len() > 12 {
                                log::info!("    ... and {} more log lines", logs.len() - 12);
                            }
                        }
                        chosen_minimum = trial_min;
                        simulation_failed = false;
                        last_err_str = None;
                        break;
                    }
                }
                Err(e) => {
                    log::warn!("  ⚠️  Simulation RPC call failed on attempt {}: {}. Will attempt next.", attempt + 1, e);
                    last_err_str = Some(e.to_string());
                    simulation_failed = true;
                }
            }
        }

        if simulation_failed {
            log::error!("  ⚠️  All simulation attempts failed or returned non-slippage error; aborting.");
            anyhow::bail!("Simulation failed: {:?}", last_err_str);
        }

        // If we reach here, `chosen_minimum` contains the minimum that succeeded (or original if succeeded initially)
        // Rebuild final transaction with chosen_minimum for sending
        let final_instr = self.build_meteora_reverse_swap_instruction(
            wallet.pubkey(),
            lexie_account,
            wsol_account,
            input_token_amount,
            chosen_minimum,
        )?;

        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &[final_instr.clone()],
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );

        // Profitability check: estimate network fee for this transaction and ensure
        // the net proceeds (chosen_minimum - estimated_fee - buffer) meet the caller's
        // `min_acceptable_net_lamports`. If not, abort before sending.
        log::info!("Step 4: Profitability check before sending...");
        let estimated_fee = match self.solana_client.client().get_fee_for_message(transaction.message()) {
            Ok(fee) => fee,
            Err(e) => {
                log::warn!("  ⚠️  Could not estimate fee via RPC: {}. Proceeding with conservative default.", e);
                // Conservative default fee (in lamports) if RPC doesn't support fee estimation
                5_000
            }
        };

        // Small buffer to cover any misc minor costs (rent rounding, additional instructions)
        let misc_buffer: u64 = 5_000;
        log::info!("  Estimated fee: {} lamports, buffer: {} lamports", estimated_fee, misc_buffer);

        if chosen_minimum.saturating_sub(estimated_fee.saturating_add(misc_buffer)) < min_acceptable_net_lamports {
            log::warn!("  ❌ Profitability check failed: chosen_minimum={} lamports would leave less than min acceptable net {} lamports after fees (estimated_fee+buffer={})", chosen_minimum, min_acceptable_net_lamports, estimated_fee + misc_buffer);
            anyhow::bail!("Aborting sell: not profitable after accounting for fees and buffer");
        }

        log::info!("Step 4: Sending reverse swap transaction...");
        let signature = self.solana_client.send_and_confirm_transaction(&transaction)?;
        log::info!("✅ Sell executed successfully!");
        log::info!("  Transaction: {}", signature);
        log::info!("  Solscan: https://solscan.io/tx/{}", signature);

        // Step 5: Close WSOL account to unwrap SOL back to wallet
        log::info!("Step 5: Closing WSOL account...");
        self.close_wsol_account(wallet, &wsol_account)?;
        log::info!("  WSOL account closed, SOL returned to wallet");

        log::info!("═══════════════════════════════════════");
        Ok(signature.to_string())
    }

    /// Execute sell in dry-run mode
    fn execute_sell_dry_run(
        &self,
        wallet: &Keypair,
        input_token_amount: u64,
        minimum_output_lamports: u64,
    ) -> Result<String> {
        log::info!("Step 1: [DRY-RUN] Getting LEXIE token account...");
        let lexie_account = get_associated_token_address_with_program_id(
            &wallet.pubkey(),
            &self.lexie_token,
            &Pubkey::from_str(TOKEN_2022_PROGRAM_ID)?,
        );
        log::info!("  LEXIE Account: {}", lexie_account);

        log::info!("Step 2: [DRY-RUN] Would prepare WSOL account to receive...");
        let wsol_account = get_associated_token_address_with_program_id(
            &wallet.pubkey(),
            &NATIVE_MINT,
            &Pubkey::from_str(TOKEN_PROGRAM_ID)?,
        );
        log::info!("  WSOL Account: {}", wsol_account);

        log::info!("Step 3: [DRY-RUN] Building reverse swap instruction...");
        let swap_instruction = self.build_meteora_reverse_swap_instruction(
            wallet.pubkey(),
            lexie_account,
            wsol_account,
            input_token_amount,
            minimum_output_lamports,
        )?;

        log::info!("  Instruction built successfully!");
        log::info!("  Program: {}", swap_instruction.program_id);
        log::info!("  Accounts: {} accounts", swap_instruction.accounts.len());
        log::info!("  Data: {} bytes", swap_instruction.data.len());

        log::info!("Step 4: [DRY-RUN] Simulating transaction...");
        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &[swap_instruction],
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );

        match self.solana_client.client().simulate_transaction(&transaction) {
            Ok(simulation) => {
                log::info!("✅ Transaction simulation successful!");
                log::info!("  Compute units consumed: {:?}", simulation.value.units_consumed);
                
                if let Some(logs) = simulation.value.logs {
                    log::info!("  Transaction logs:");
                    for log in logs.iter().take(10) {
                        log::info!("    {}", log);
                    }
                    if logs.len() > 10 {
                        log::info!("    ... and {} more log lines", logs.len() - 10);
                    }
                }

                if let Some(err) = simulation.value.err {
                    log::error!("  ⚠️  Simulation would fail with error: {:?}", err);
                    log::error!("  This means the transaction would fail on mainnet!");
                    anyhow::bail!("Simulation failed: {:?}", err);
                }
            }
            Err(e) => {
                log::error!("  ❌ Simulation failed: {}", e);
                return Err(e.into());
            }
        }

        log::info!("Step 5: [DRY-RUN] Would close WSOL account...");
        log::info!("  Would return SOL to wallet");

        log::info!("═══════════════════════════════════════");
        log::info!("🧪 DRY-RUN SELL COMPLETE");
        log::info!("  All checks passed!");
        log::info!("  Transaction would succeed on mainnet");
        log::info!("  Set DRY_RUN=false to execute for real");
        log::info!("═══════════════════════════════════════");

        Ok("DRY-RUN-SELL-SIMULATION".to_string())
    }

    /// Build Meteora reverse swap instruction (LEXIE → SOL)
    fn build_meteora_reverse_swap_instruction(
        &self,
        user_pubkey: Pubkey,
        user_lexie_account: Pubkey,
        user_wsol_account: Pubkey,
        input_token_amount: u64,
        minimum_output_lamports: u64,
    ) -> Result<Instruction> {
        let program_id = Pubkey::from_str(METEORA_PROGRAM_ID)?;
        let pool_authority = Pubkey::from_str(POOL_AUTHORITY)?;
        let wsol_vault = Pubkey::from_str(WSOL_VAULT)?;
        let lexie_vault = Pubkey::from_str(LEXIE_VAULT)?;
        let token_program = Pubkey::from_str(TOKEN_PROGRAM_ID)?;
        let token_2022_program = Pubkey::from_str(TOKEN_2022_PROGRAM_ID)?;
        
        let wsol_mint = NATIVE_MINT;
        let lexie_mint = self.lexie_token;
        let event_authority = Pubkey::from_str("3rmHSu74h1ZcmAisVcWerTCiRDQbUrBKmcwptYGjHfet")?;

        // Account order for reverse swap (LEXIE → SOL): keep pool's token A/B ordering
        // Many Meteora/Anchor constraints expect token_a_vault at index 4 and token_b_vault at index 5
        // so we preserve that ordering while swapping the user input/output accounts (2/3).
        let accounts = vec![
            AccountMeta::new_readonly(pool_authority, false),     // 0
            AccountMeta::new(self.pool_address, false),           // 1
            AccountMeta::new(user_lexie_account, false),          // 2: User LEXIE (input)
            AccountMeta::new(user_wsol_account, false),           // 3: User WSOL (output)
            AccountMeta::new(lexie_vault, false),                 // 4: LEXIE vault (pool.token_a_vault)
            AccountMeta::new(wsol_vault, false),                  // 5: WSOL vault (pool.token_b_vault)
            AccountMeta::new_readonly(lexie_mint, false),         // 6: LEXIE mint (token A)
            AccountMeta::new_readonly(wsol_mint, false),          // 7: WSOL mint (token B)
            AccountMeta::new_readonly(user_pubkey, true),         // 8
            AccountMeta::new_readonly(token_2022_program, false), // 9
            AccountMeta::new_readonly(token_program, false),      // 10
            AccountMeta::new_readonly(program_id, false),         // 11
            AccountMeta::new_readonly(event_authority, false),    // 12
            AccountMeta::new_readonly(program_id, false),         // 13
        ];

        // Build instruction data
        let mut instruction_data = Vec::new();
        instruction_data.extend_from_slice(&[248, 198, 158, 145, 225, 117, 135, 200]);
        instruction_data.extend_from_slice(&input_token_amount.to_le_bytes());
        instruction_data.extend_from_slice(&minimum_output_lamports.to_le_bytes());

        // Diagnostic: log account metas and data length for reverse swap instruction
        log::debug!("Reverse swap instruction program: {}", program_id);
        log::debug!("Reverse swap accounts (count={}):", accounts.len());
        for (i, acct) in accounts.iter().enumerate() {
            log::debug!("  idx {}: {} (is_signer={}, is_writable={})", i, acct.pubkey, acct.is_signer, acct.is_writable);
        }
        log::debug!("Reverse swap data length: {} bytes", instruction_data.len());

        Ok(Instruction {
            program_id,
            accounts,
            data: instruction_data,
        })
    }

    /// Ensure WSOL account exists (create if needed, but don't fund for receiving)
    fn ensure_wsol_account(&self, wallet: &Keypair) -> Result<Pubkey> {
        let wsol_account = get_associated_token_address_with_program_id(
            &wallet.pubkey(),
            &NATIVE_MINT,
            &Pubkey::from_str(TOKEN_PROGRAM_ID)?,
        );

        let account_exists = self.solana_client.account_exists(&wsol_account)?;

        if !account_exists {
            log::info!("  Creating WSOL account...");
            let create_ata_ix = spl_associated_token_account::instruction::create_associated_token_account(
                &wallet.pubkey(),
                &wallet.pubkey(),
                &NATIVE_MINT,
                &Pubkey::from_str(TOKEN_PROGRAM_ID)?,
            );

            let recent_blockhash = self.solana_client.get_latest_blockhash()?;
            let transaction = Transaction::new_signed_with_payer(
                &[create_ata_ix],
                Some(&wallet.pubkey()),
                &[wallet],
                recent_blockhash,
            );

            self.solana_client.send_and_confirm_transaction(&transaction)?;
            log::info!("  ✅ WSOL account created");
        } else {
            log::info!("  WSOL account already exists");
        }

        Ok(wsol_account)
    }

    /// Simulate swap to get expected output (OPTIONAL ENHANCEMENT)
    /// This would query the pool state and calculate expected output
    /// For now, we use a conservative minimum output (1 token)
    pub fn simulate_swap(&self, input_amount: u64) -> Result<u64> {
        // TODO: Implement pool state fetching and output calculation
        // This would need to:
        // 1. Fetch pool account data
        // 2. Parse reserves for WSOL and LEXIE
        // 3. Calculate output using pool's pricing curve
        // 4. Account for fees
        
        // For now, return a very conservative estimate
        log::warn!("⚠️  Swap simulation not implemented - using conservative minimum (1 token)");
        Ok(1)
    }

    pub fn get_pool_address(&self) -> &Pubkey {
        &self.pool_address
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minimum_output_calculation() {
        let client = SolanaClientManager::new("https://api.mainnet-beta.solana.com");
        let lexie_token = Pubkey::from_str(LEXIE_TOKEN_MINT).unwrap();
        let handler = DexHandler::new(
            Pubkey::new_unique(),
            client,
            100, // 1% slippage
            lexie_token,
            true, // dry_run
        );

        let expected = 1000000;
        let minimum = handler.calculate_minimum_output(expected);
        
        // Should be 1% less
        assert_eq!(minimum, 990000);
    }

    #[test]
    fn test_slippage_calculation() {
        let client = SolanaClientManager::new("https://api.mainnet-beta.solana.com");
        let lexie_token = Pubkey::from_str(LEXIE_TOKEN_MINT).unwrap();
        
        // Test 5% slippage
        let handler = DexHandler::new(
            Pubkey::new_unique(),
            client,
            500, // 5% slippage
            lexie_token,
            true, // dry_run
        );

        let expected = 1_000_000;
        let minimum = handler.calculate_minimum_output(expected);
        
        assert_eq!(minimum, 950_000);
    }
}