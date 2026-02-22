# TODO: Meteora Integration

This file outlines the specific tasks needed to complete the Meteora DEX integration.

## 🎯 Critical Path: Meteora Swap Implementation

### 1. Research Meteora Pool Type

The pool address you're using is: `H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM`

**Tasks:**
- [ ] Determine which Meteora pool type this is (DLMM, Standard AMM, etc.)
- [ ] Find the corresponding program ID
- [ ] Locate the pool's instruction format documentation

**Resources:**
- Meteora Docs: https://docs.meteora.ag/
- Meteora GitHub: https://github.com/mercurial-finance
- On-chain program analysis: https://solscan.io/account/H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM

### 2. Find Pool Accounts

**Tasks:**
- [ ] Identify the pool's token vaults (A and B)
- [ ] Find the pool authority (PDA)
- [ ] Determine if there's a pool fee account
- [ ] Check for oracle or other required accounts

**How to find:**
```bash
# Using Solana CLI
solana account H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM

# Or check on Solscan
https://solscan.io/account/H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM
```

### 3. Understand Instruction Format

**Tasks:**
- [ ] Get the instruction discriminator for swap
- [ ] Understand the instruction data structure
- [ ] Determine if using Borsh, Anchor, or raw bytes

**Example instruction data structure:**
```rust
// This is a placeholder - actual structure will vary
struct SwapInstruction {
    amount_in: u64,
    minimum_amount_out: u64,
    // Other fields...
}
```

### 4. Implement build_meteora_swap_instruction()

Location: `src/dex_handler.rs`

**Required information:**
1. Program ID
2. Instruction discriminator
3. All required accounts in correct order
4. Instruction data format

**Example template to complete:**
```rust
fn build_meteora_swap_instruction(
    &self,
    user_pubkey: Pubkey,
    input_amount: u64,
    minimum_output_amount: u64,
) -> Result<Instruction> {
    // TODO: Replace with actual Meteora program ID
    let program_id = Pubkey::from_str("YOUR_METEORA_PROGRAM_ID")?;

    // TODO: Get all required accounts
    let accounts = vec![
        AccountMeta::new(self.pool_address, false),           // Pool
        AccountMeta::new_readonly(pool_authority, false),     // Pool authority PDA
        AccountMeta::new(user_source_account, false),         // User's SOL/WSOL account
        AccountMeta::new(user_destination_account, false),    // User's LEXIE account
        AccountMeta::new(pool_token_a_vault, false),          // Pool's token A vault
        AccountMeta::new(pool_token_b_vault, false),          // Pool's token B vault
        AccountMeta::new_readonly(token_program_id, false),   // Token program
        // Add any other required accounts...
    ];

    // TODO: Serialize instruction data
    let data = SwapInstructionData {
        amount_in: input_amount,
        minimum_amount_out: minimum_output_amount,
    };
    let instruction_data = data.try_to_vec()?; // Using Borsh

    Ok(Instruction {
        program_id,
        accounts,
        data: instruction_data,
    })
}
```

### 5. Implement Swap Simulation

Location: `src/dex_handler.rs::simulate_swap()`

**Tasks:**
- [ ] Fetch pool account data
- [ ] Parse pool reserves
- [ ] Calculate expected output using pool's pricing formula
- [ ] Account for fees
- [ ] Return expected output amount

**Typical constant product formula:**
```rust
// For standard AMM (x * y = k)
let output = (input_amount * reserve_out) / (reserve_in + input_amount);
// Minus fees
let output_after_fees = output * (1.0 - fee_rate);
```

### 6. Handle Wrapped SOL

Meteora might require wrapped SOL (WSOL) instead of native SOL.

**Tasks:**
- [ ] Check if pool uses WSOL or native SOL
- [ ] If WSOL needed, implement:
  - [ ] Create WSOL account if it doesn't exist
  - [ ] Wrap SOL → WSOL before swap
  - [ ] Close WSOL account after swap (to unwrap)

**Wrap/unwrap helpers:**
```rust
// Create WSOL account and transfer SOL
create_associated_token_account()
system_instruction::transfer() // Send SOL to WSOL account
sync_native() // Sync WSOL balance

// After swap, close WSOL account to get SOL back
close_account()
```

## 🔍 Testing Strategy

### Unit Tests
- [ ] Test percentage calculation logic
- [ ] Test minimum output calculation with slippage
- [ ] Test buy amount calculation with various balances

### Integration Tests (Devnet)
- [ ] Deploy test tokens on devnet
- [ ] Create test Meteora pool
- [ ] Test swap execution end-to-end
- [ ] Test error handling (insufficient balance, slippage exceeded)

### Mainnet Testing
- [ ] Start with tiny amounts (0.001 SOL)
- [ ] Verify transaction on Solscan
- [ ] Check token receipt
- [ ] Monitor for ~3-5 cycles before increasing amounts

## 🛠️ Alternative Approaches

If Meteora integration is too complex, consider:

### Option 1: Use Meteora SDK/Client
```toml
# Add to Cargo.toml if available
meteora-client = "x.x.x"
```

### Option 2: Use Jupiter Aggregator
Jupiter supports Meteora pools and has a well-documented API:
- https://station.jup.ag/docs/apis/swap-api
- Simpler integration
- Better routing across multiple DEXs

### Option 3: Manual Instruction Analysis
1. Make a swap manually on Meteora UI
2. Copy the transaction signature
3. Analyze the transaction on Solscan
4. Reverse-engineer the instruction format

## 📚 Reference Materials

### Meteora Resources
- Docs: https://docs.meteora.ag/
- GitHub: https://github.com/mercurial-finance
- Discord: (Check Meteora's website for link)

### Solana Token Program
- SPL Token: https://spl.solana.com/token
- Token-2022: https://spl.solana.com/token-2022

### Related Projects
- Jupiter Aggregator: https://jup.ag/
- Raydium: https://raydium.io/
- Orca: https://www.orca.so/

## ✅ Completion Checklist

Before going live:
- [ ] Meteora swap instruction fully implemented
- [ ] Swap simulation working correctly
- [ ] WSOL wrapping/unwrapping if needed
- [ ] Error handling for all edge cases
- [ ] Tested on devnet with test tokens
- [ ] Tested on mainnet with minimal amounts
- [ ] Slippage protection verified
- [ ] Transaction confirmation working
- [ ] Logging all transaction details
- [ ] Balance tracking accurate

## 🚀 Next Steps

1. **Immediate:** Research the specific Meteora pool type and program ID
2. **Short-term:** Implement basic swap instruction
3. **Medium-term:** Add swap simulation and WSOL handling
4. **Long-term:** Add additional features (gas optimization, etc.)

---

**Note:** Once Meteora integration is complete, update this TODO with any lessons learned for future reference!
