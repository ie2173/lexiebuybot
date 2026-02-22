# Meteora Integration Guide

This guide walks through implementing the Meteora swap functionality step-by-step.

## 🎯 Goal

Implement `build_meteora_swap_instruction()` in `src/dex_handler.rs` to execute swaps on Meteora pools.

## 📋 Prerequisites

Before starting, gather this information:

1. **Pool Address**: `H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM` (already configured)
2. **Pool Type**: DAMM V2
3. **Program ID**: `cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG`
4. **Token Addresses**: SOL: `So11111111111111111111111111111111111111112`
 Lexie: `TBnNgpq4YZk3p3pMeXpBCPfJH9Bn25v3UahMCr6cyai`

## 🔍 Step 1: Identify Pool Type

### Using Solscan

1. Go to: https://solscan.io/account/H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM
2. Look at "Owner Program" - this tells you which Meteora program
3. Check "Account Data" to understand pool structure

### Using Solana CLI

```bash
solana account H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM
```

### Common Meteora Programs

- **DLMM (Dynamic Liquidity Market Maker)**: `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo`
- **Legacy Pools**: Various program IDs

## 🔍 Step 2: Find Pool Accounts

Once you know the program, you need to find the pool's accounts.

### Method 1: Analyze Existing Swap Transaction

1. Make a small swap on Meteora's UI
2. Copy the transaction signature
3. View on Solscan: https://solscan.io/tx/YOUR_SIGNATURE
4. Look at "Program Instruction Logs" to see all accounts

### Method 2: Read Pool Account Data

```rust
// Example code to read pool account
use solana_client::rpc_client::RpcClient;
use solana_sdk::pubkey::Pubkey;

let client = RpcClient::new("https://api.mainnet-beta.solana.com");
let pool = Pubkey::from_str("H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM")?;
let account = client.get_account(&pool)?;

// Parse account data based on pool structure
// This will vary by pool type
```

### Required Accounts (Typical)

1. **Pool**: `H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM`
2. **Pool Authority**: `cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG`
3. **Token A Vault**: see above for mint for sol
4. **Token B Vault**: see above for mint for lexie
5. **User Source Account**: `BcdwN7phquhSnU5N1JHvnS9KFTT6coN4HqRCbDWuADn`
6. **User Destination Account**: `EqZVAo4krjkWB2zjXKYzp3GzyPCt9EUvHBk3DskjBK5x`
7. **Token Program**:  Token-2022

## 🔧 Step 3: Understand Instruction Format

### For Anchor-based Programs

Meteora might use Anchor. If so, instructions use a discriminator (first 8 bytes).

```rust
use anchor_lang::prelude::*;

// Instruction discriminator is SHA256("global:swap")[..8]
const SWAP_DISCRIMINATOR: [u8; 8] = [0x01, 0x02, ...]; // Get actual values
```

### For Borsh-serialized Instructions

```rust
use borsh::{BorshSerialize, BorshDeserialize};

#[derive(BorshSerialize, BorshDeserialize)]
struct SwapInstruction {
    amount_in: u64,
    minimum_amount_out: u64,
    // Other fields specific to Meteora
}
```

## 💻 Step 4: Implementation Example

Here's a template based on a typical DLMM pool:

```rust
use solana_sdk::{
    instruction::{AccountMeta, Instruction},
    pubkey::Pubkey,
};
use borsh::BorshSerialize;

fn build_meteora_swap_instruction(
    &self,
    user_pubkey: Pubkey,
    input_amount: u64,
    minimum_output_amount: u64,
) -> Result<Instruction> {
    // 1. Define the Meteora program ID
    let meteora_program_id = Pubkey::from_str("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo")?;
    
    // 2. Get pool accounts (these need to be derived/fetched)
    let pool_authority = derive_pool_authority(&self.pool_address)?;
    let token_a_vault = get_token_vault_a(&self.pool_address)?;
    let token_b_vault = get_token_vault_b(&self.pool_address)?;
    
    // 3. Get user's token accounts
    let user_token_a = get_associated_token_address_with_program_id(
        &user_pubkey,
        &NATIVE_MINT, // SOL
        &TOKEN_PROGRAM_ID,
    );
    
    let user_token_b = get_associated_token_address_with_program_id(
        &user_pubkey,
        &self.lexie_token, // LEXIE
        &TOKEN_2022_PROGRAM_ID,
    );
    
    // 4. Build account list
    let accounts = vec![
        AccountMeta::new(self.pool_address, false),
        AccountMeta::new_readonly(pool_authority, false),
        AccountMeta::new(user_token_a, false),
        AccountMeta::new(user_token_b, false),
        AccountMeta::new(token_a_vault, false),
        AccountMeta::new(token_b_vault, false),
        AccountMeta::new_readonly(user_pubkey, true), // Signer
        AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
        AccountMeta::new_readonly(TOKEN_2022_PROGRAM_ID, false),
        // Add other accounts as needed (fee account, oracle, etc.)
    ];
    
    // 5. Build instruction data
    #[derive(BorshSerialize)]
    struct SwapData {
        instruction: u8, // Swap instruction ID
        amount_in: u64,
        minimum_amount_out: u64,
    }
    
    let data = SwapData {
        instruction: 1, // Get actual instruction ID
        amount_in: input_amount,
        minimum_amount_out: minimum_output_amount,
    };
    
    let instruction_data = data.try_to_vec()?;
    
    // 6. Create instruction
    Ok(Instruction {
        program_id: meteora_program_id,
        accounts,
        data: instruction_data,
    })
}

// Helper: Derive pool authority (PDA)
fn derive_pool_authority(pool: &Pubkey) -> Result<Pubkey> {
    let (pda, _bump) = Pubkey::find_program_address(
        &[b"authority", pool.as_ref()],
        &Pubkey::from_str("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo")?,
    );
    Ok(pda)
}

// Helper: Get vault addresses (need to fetch from pool account)
fn get_token_vault_a(pool: &Pubkey) -> Result<Pubkey> {
    // This needs to read from pool account data
    // For now, return placeholder
    todo!("Fetch from pool account data")
}
```

## 🔍 Step 5: Handle Wrapped SOL

Meteora likely requires wrapped SOL (WSOL) instead of native SOL.

### Implementation

Add to `src/dex_handler.rs`:

```rust
use spl_token::native_mint::NATIVE_MINT;
use spl_associated_token_account::{
    create_associated_token_account,
    get_associated_token_address,
};

async fn prepare_wsol_account(
    &self,
    wallet: &Keypair,
    amount: u64,
) -> Result<Pubkey> {
    let wsol_account = get_associated_token_address(
        &wallet.pubkey(),
        &NATIVE_MINT,
    );
    
    // Check if account exists
    if !self.solana_client.account_exists(&wsol_account)? {
        // Create WSOL account
        let create_ix = create_associated_token_account(
            &wallet.pubkey(),
            &wallet.pubkey(),
            &NATIVE_MINT,
            &TOKEN_PROGRAM_ID,
        );
        
        // Transfer SOL to WSOL account
        let transfer_ix = solana_sdk::system_instruction::transfer(
            &wallet.pubkey(),
            &wsol_account,
            amount,
        );
        
        // Sync native (makes SOL show as WSOL balance)
        let sync_ix = spl_token::instruction::sync_native(
            &TOKEN_PROGRAM_ID,
            &wsol_account,
        )?;
        
        // Send all instructions in one transaction
        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &[create_ix, transfer_ix, sync_ix],
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );
        
        self.solana_client.send_and_confirm_transaction(&transaction)?;
    } else {
        // Account exists, just transfer more SOL
        let transfer_ix = solana_sdk::system_instruction::transfer(
            &wallet.pubkey(),
            &wsol_account,
            amount,
        );
        
        let sync_ix = spl_token::instruction::sync_native(
            &TOKEN_PROGRAM_ID,
            &wsol_account,
        )?;
        
        let recent_blockhash = self.solana_client.get_latest_blockhash()?;
        let transaction = Transaction::new_signed_with_payer(
            &[transfer_ix, sync_ix],
            Some(&wallet.pubkey()),
            &[wallet],
            recent_blockhash,
        );
        
        self.solana_client.send_and_confirm_transaction(&transaction)?;
    }
    
    Ok(wsol_account)
}

async fn close_wsol_account(&self, wallet: &Keypair) -> Result<()> {
    let wsol_account = get_associated_token_address(
        &wallet.pubkey(),
        &NATIVE_MINT,
    );
    
    let close_ix = spl_token::instruction::close_account(
        &TOKEN_PROGRAM_ID,
        &wsol_account,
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
```

## 🧪 Step 6: Testing

### Test on Devnet First

1. Switch RPC to devnet
2. Get devnet SOL from faucet
3. Create test tokens
4. Test swap with small amounts

```bash
# Get devnet SOL
solana airdrop 2 --url devnet

# Test the bot
SOLANA_RPC_URL=https://api.devnet.solana.com cargo run
```

### Mainnet Testing Strategy

1. Start with 0.001 SOL
2. Monitor transaction on Solscan
3. Verify token receipt
4. Gradually increase amounts

## 🐛 Debugging Tips

### Enable Verbose Logging

```rust
log::debug!("Pool: {}", self.pool_address);
log::debug!("User: {}", user_pubkey);
log::debug!("Amount: {}", input_amount);
log::debug!("Accounts: {:#?}", accounts);
log::debug!("Data: {:?}", instruction_data);
```

### Simulate Transaction First

```rust
let simulation = self.solana_client.client()
    .simulate_transaction(&transaction)?;
    
log::debug!("Simulation result: {:#?}", simulation);
```

### Common Errors

| Error | Cause | Solution |
|-------|-------|----------|
| "Account not found" | Missing account in instruction | Add missing account |
| "Invalid account data" | Wrong account order | Reorder accounts |
| "Insufficient funds" | Not enough SOL/tokens | Check balances |
| "Signature verification failed" | Signer not included | Add wallet as signer |

## 📚 Resources

### Official Documentation
- Meteora Docs: https://docs.meteora.ag/
- Meteora GitHub: https://github.com/mercurial-finance

### Alternative: Use Jupiter

If Meteora proves too complex, Jupiter is easier:

```rust
// Jupiter API endpoint
let jupiter_api = "https://quote-api.jup.ag/v6";

// Get quote
let quote_url = format!(
    "{}/quote?inputMint={}&outputMint={}&amount={}&slippageBps={}",
    jupiter_api, input_mint, output_mint, amount, slippage
);

// Get swap transaction
let swap_url = format!("{}/swap", jupiter_api);
// POST with quote to get transaction to sign
```

## ✅ Checklist

Before marking complete:
- [x? ] Identified pool type and program ID
- [ x?] Found all required accounts
- [ ] Understood instruction format
- [ ] Implemented `build_meteora_swap_instruction()`
- [ ] Added WSOL wrapping if needed
- [ ] Tested on devnet
- [ ] Tested on mainnet with tiny amounts
- [ ] Verified transactions on Solscan
- [ ] Confirmed token receipt
- [ ] Updated documentation with findings

---

Good luck! This is the most complex part, but once done, the bot will be fully functional.
