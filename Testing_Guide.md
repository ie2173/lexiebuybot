# Testing Guide

## 🧪 How to Test Without Risking Real Funds

There are several ways to test the bot safely before using real money on mainnet.

---

## ✅ Option 1: DRY-RUN MODE (Recommended)

**Best for:** Quick validation that everything works without spending SOL

### How It Works

- Builds real transactions with your wallet
- Uses Solana's `simulate_transaction` RPC to validate
- Shows exactly what would happen
- **Does not send any transactions**
- **Does not spend any SOL**

### Setup

1. **Enable dry-run in `.env`:**

```bash
DRY_RUN=true
```

2. **Run the bot:**

```bash
cargo run --release
```

### What You'll See

```
🧪 DRY-RUN MODE: Simulating swap (no real transactions)
Step 1: [DRY-RUN] Would prepare WSOL account...
  WSOL Account: ABC123...
  Would create/fund with 145000000 lamports

Step 2: [DRY-RUN] Getting LEXIE token account...
  LEXIE Account: DEF456...

Step 3: [DRY-RUN] Building swap instruction...
  Instruction built successfully!
  Program: cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG
  Accounts: 9 accounts
  Data: 24 bytes

Step 4: [DRY-RUN] Simulating transaction...
✅ Transaction simulation successful!
  Compute units consumed: 50000
  Transaction logs:
    Program cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG invoke [1]
    ... (logs showing what would happen)

🧪 DRY-RUN COMPLETE
  All checks passed!
  Transaction would succeed on mainnet
  Set DRY_RUN=false to execute for real
```

### What Dry-Run Tests

✅ Wallet is valid and accessible
✅ Transaction builds correctly  
✅ All account addresses are correct
✅ Instruction data is properly formatted
✅ RPC connection works
✅ Simulation succeeds (transaction would work)

### Limitations

⚠️ **Does NOT test:**

- Actual WSOL wrapping/unwrapping (simulated only)
- Real token transfers
- Actual pool interaction
- Network fees

### When Dry-Run Fails

If simulation fails, you'll see:

```
⚠️  Simulation would fail with error: InvalidInstruction
This means the transaction would fail on mainnet!
```

**Common reasons:**

1. **Instruction discriminator is wrong** → Update in `dex_handler.rs` line 165
2. **Account order is wrong** → Should match your transaction
3. **RPC doesn't support simulation** → Use a better RPC endpoint

---

## Option 2: Devnet Testing

**Best for:** Full end-to-end testing with real transactions (but worthless tokens)

### Prerequisites

You need:

- Devnet SOL (free from faucet)
- Pool must exist on devnet (or you create one)
- Token must exist on devnet

### Setup

1. **Get devnet SOL:**

```bash
# Change Solana config to devnet
solana config set --url devnet

# Get free devnet SOL
solana airdrop 2

# Verify balance
solana balance
```

2. **Update `.env`:**

```bash
SOLANA_RPC_URL=https://api.devnet.solana.com
DRY_RUN=false

# Use devnet addresses (if pool exists on devnet)
METEORA_POOL_ADDRESS=<devnet_pool_address>
LEXIE_TOKEN_ADDRESS=<devnet_token_address>
```

3. **Run the bot:**

```bash
cargo run --release
```

### ⚠️ Challenge: Pool Might Not Exist on Devnet

Your LEXIE-WSOL pool likely only exists on mainnet. To test on devnet, you'd need to:

1. Deploy LEXIE token to devnet
2. Create a Meteora pool on devnet
3. Add liquidity

**This is complex!** That's why dry-run mode is recommended.

---

## Option 3: Mainnet with Tiny Amounts

**Best for:** Final validation before scaling up

### Setup

1. **Use a test wallet with minimal funds:**

```bash
# Create a new wallet just for testing
solana-keygen new -o test-wallet.json

# Send only 0.01 SOL to it
solana transfer <test-wallet-address> 0.01 --from <main-wallet>
```

2. **Set conservative limits in `.env`:**

```bash
DRY_RUN=false
MIN_SOL_RESERVE=0.009  # Keep almost everything as reserve

# This means with 0.01 SOL, only 0.001 SOL will be used for buying
```

3. **Export test wallet key to `.env`:**

```bash
# Get base58 key from test-wallet.json
PRIVATE_KEY=<your_test_wallet_base58_key>
```

4. **Run ONE cycle:**

```bash
# Modify code temporarily to run once, or just Ctrl+C after first cycle
cargo run --release
```

5. **Verify on Solscan:**

- Check the transaction succeeded
- Verify you received LEXIE tokens
- Check remaining SOL balance

### Progressive Testing Strategy

```
Test 1: 0.001 SOL (first buy at 10% of ~0.001 available)
  ↓ Success?
Test 2: 0.01 SOL
  ↓ Success?
Test 3: 0.1 SOL
  ↓ Success?
Production: Scale up gradually
```

---

## 🎯 Recommended Testing Flow

### Phase 1: Validation (Dry-Run)

```bash
# 1. Enable dry-run
DRY_RUN=true

# 2. Run the bot
cargo run --release

# 3. Check simulation succeeds
# If fails → Fix discriminator or accounts
```

### Phase 2: Tiny Real Test

```bash
# 1. Disable dry-run
DRY_RUN=false

# 2. Use test wallet with 0.01 SOL
# 3. Set MIN_SOL_RESERVE=0.009

# 4. Run ONE cycle
cargo run --release
# Press Ctrl+C after first swap

# 5. Verify on Solscan
```

### Phase 3: Monitor a Few Cycles

```bash
# 1. Increase to 0.1 SOL in wallet
# 2. Lower MIN_SOL_RESERVE to 0.05
# 3. Let it run for 3-5 cycles
# 4. Monitor each transaction
```

### Phase 4: Production

```bash
# 1. Use your main wallet
# 2. Fund with desired amount
# 3. Set normal MIN_SOL_RESERVE
# 4. Monitor regularly
```

---

## 🔍 What to Check During Testing

### In Dry-Run Mode:

- [ ] Simulation succeeds (no errors)
- [ ] Compute units are reasonable (<100k)
- [ ] Logs show expected flow
- [ ] All 9 accounts are listed correctly

### In Real Testing:

- [ ] Transaction confirms on Solscan
- [ ] LEXIE tokens received in your account
- [ ] SOL balance decreased by expected amount
- [ ] No error messages in logs
- [ ] Buy count increments correctly
- [ ] Percentage increases as expected

---

## 🐛 Troubleshooting

### Dry-Run Simulation Fails

**Error:** `InvalidInstruction`

```bash
# Fix: Update instruction discriminator
# Edit src/dex_handler.rs line 165
# Get correct discriminator from your successful transaction
```

**Error:** `AccountNotFound`

```bash
# Fix: Wrong account address
# Verify all addresses in dex_handler.rs match your transaction
```

**Error:** `RPC request failed`

```bash
# Fix: Use better RPC endpoint
# Update SOLANA_RPC_URL in .env to a paid RPC like Helius
```

### Real Transaction Fails

**Error:** `Slippage exceeded`

```bash
# Fix: Increase MAX_SLIPPAGE_BPS in .env
# Or reduce buy amount
```

**Error:** `Insufficient funds`

```bash
# Fix: Add more SOL to wallet
# Or lower MIN_SOL_RESERVE
```

---

## 📊 Comparison Matrix

| Method             | Cost     | Risk     | Complexity | Confidence |
| ------------------ | -------- | -------- | ---------- | ---------- |
| **Dry-Run**        | Free     | None     | Easy       | 90%        |
| **Devnet**         | Free     | None     | Hard       | 95%        |
| **Mainnet (tiny)** | ~$0.001  | Very Low | Easy       | 99%        |
| **Mainnet (full)** | Variable | Medium   | Easy       | 100%       |

---

## 🎯 Quick Start: Testing Right Now

```bash
# 1. Edit .env
DRY_RUN=true

# 2. Build
cargo build --release

# 3. Run
cargo run --release

# 4. Watch the output
# If simulation succeeds → You're good to go!
# If simulation fails → Check the error and fix

# 5. When ready for real
DRY_RUN=false
# Use tiny amounts first!
```

---

**Remember:** Always test with small amounts first, even after dry-run succeeds!
