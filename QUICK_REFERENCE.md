# Quick Reference Guide

## 🚀 Getting Started

```bash
# First time setup
./setup.sh

# Or manually:
cp .env.example .env
# Edit .env with your configuration
cargo build --release
```

## 🏃 Running the Bot

```bash
# Normal operation
cargo run --release

# With debug logging
RUST_LOG=debug cargo run

# Run in background (Linux/Mac)
screen -S buy-bot
cargo run --release
# Ctrl+A, then D to detach

# Reattach to background session
screen -r buy-bot

# Using nohup
nohup cargo run --release > bot.log 2>&1 &

# View logs
tail -f bot.log
```

## 🔍 Testing & Development

```bash
# Run tests
cargo test

# Run tests with output
cargo test -- --nocapture

# Run specific test
cargo test test_buy_percentage_progression

# Check code compiles without running
cargo check

# Format code
cargo fmt

# Run linter
cargo clippy
```

## 📊 Monitoring

```bash
# Check wallet balance
solana balance <YOUR_WALLET_ADDRESS>

# View recent transactions
solana transaction-history <YOUR_WALLET_ADDRESS>

# Check token balance (need token account address from logs)
spl-token balance <TOKEN_MINT> --owner <YOUR_WALLET_ADDRESS>

# Monitor logs in real-time
tail -f bot.log

# Search logs for errors
grep "ERROR" bot.log

# Search logs for successful swaps
grep "Swap successful" bot.log
```

## 🐛 Debugging

```bash
# Run with full debug output
RUST_LOG=debug cargo run 2>&1 | tee debug.log

# Check specific module
RUST_LOG=solana_buy_bot::dex_handler=debug cargo run

# Verify configuration
cat .env

# Test RPC connection
curl -X POST <YOUR_RPC_URL> \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}'

# Check account exists
solana account <ACCOUNT_ADDRESS>
```

## 🔧 Configuration Changes

```bash
# Edit configuration
nano .env

# After changing config, restart the bot
# (Ctrl+C to stop, then cargo run --release again)

# Verify changes loaded
cargo run --release 2>&1 | head -20
```

## 📈 Performance Optimization

```bash
# Build with maximum optimization
cargo build --release

# Profile the application
cargo install flamegraph
cargo flamegraph

# Check binary size
ls -lh target/release/solana-buy-bot

# Strip debug symbols (reduces size)
strip target/release/solana-buy-bot
```

## 🔐 Security Checks

```bash
# Ensure .env is not in git
git status

# Check file permissions (should not be world-readable)
ls -l .env

# Make .env readable only by owner
chmod 600 .env

# Audit dependencies for vulnerabilities
cargo audit
```

## 💾 Backup & Recovery

```bash
# Backup configuration
cp .env .env.backup

# Backup entire project
tar -czf solana-buy-bot-backup.tar.gz \
  --exclude=target \
  --exclude=.git \
  solana-buy-bot/

# Restore from backup
tar -xzf solana-buy-bot-backup.tar.gz
```

## 🛑 Stopping the Bot

```bash
# If running in foreground
Ctrl+C

# If running in screen
screen -r buy-bot
Ctrl+C
Ctrl+A, then D (to detach screen)

# If running with nohup
ps aux | grep solana-buy-bot
kill <PID>

# Force kill if needed
killall solana-buy-bot
```

## 📝 Common Issues & Solutions

### Issue: "Failed to load configuration"
```bash
# Check .env exists
ls -la .env

# Verify format
cat .env

# Ensure no extra spaces or quotes
# Fix: Remove quotes around values in .env
```

### Issue: "Insufficient SOL balance"
```bash
# Check actual balance
solana balance <YOUR_WALLET>

# Send more SOL to wallet
solana transfer <YOUR_WALLET> 0.1 --from <FUNDING_WALLET>
```

### Issue: "RPC rate limiting"
```bash
# Switch to paid RPC in .env
SOLANA_RPC_URL=https://your-paid-rpc.com

# Or increase interval
INTERVAL_MINUTES=120
```

### Issue: "Meteora swap failed"
```bash
# This is expected until Meteora integration is complete
# See TODO.md for implementation steps

# Check pool is valid
solana account H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM
```

## 🔗 Useful Links

- Solana Explorer: https://explorer.solana.com/
- Solscan: https://solscan.io/
- Meteora: https://app.meteora.ag/
- Helius RPC: https://helius.dev/
- QuickNode RPC: https://quicknode.com/

## 📞 Getting Help

1. Check README.md for detailed documentation
2. Review TODO.md for implementation tasks
3. Check logs for error messages
4. Search error messages online
5. Ask in Solana Discord/forums

## 🎯 Development Workflow

```bash
# 1. Make changes to code
nano src/main.rs

# 2. Check compilation
cargo check

# 3. Run tests
cargo test

# 4. Build
cargo build --release

# 5. Test with debug logging
RUST_LOG=debug cargo run

# 6. If good, run normally
cargo run --release
```

## 📊 Monitoring Best Practices

1. **Always monitor first few cycles** - Don't set and forget
2. **Check Solscan** - Verify transactions on chain
3. **Monitor RPC usage** - Watch for rate limiting
4. **Track balances** - Both SOL and token balances
5. **Save logs** - Keep for debugging and analysis

---

*For complete documentation, see README.md*
