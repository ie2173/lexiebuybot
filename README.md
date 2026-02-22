# Solana Buy Bot

An automated trading bot for buying tokens on Solana via Meteora DEX with a progressive percentage-based buying strategy.

## 🎯 Features

- ⏰ **Time-based execution** - Runs at configurable intervals (default: 1 hour)
- 📊 **Progressive buying strategy** - Starts at 10% and gradually increases
- 🔐 **Secure wallet management** - Environment-based private key storage
- 📈 **Balance tracking** - Monitors SOL and token balances
- 🔄 **Meteora DEX integration** - (Requires completion - see below)
- 🛡️ **Slippage protection** - Configurable maximum slippage
- 📝 **Comprehensive logging** - Detailed execution logs

## 📊 Buying Strategy

The bot uses a progressive percentage strategy:

1. **First buy**: 10% of available balance
2. **Second buy**: 15% of available balance
3. **Third buy**: 20% of available balance
4. **Fourth buy**: 22.5% of available balance
5. **Fifth buy**: 25% of available balance
6. **Subsequent buys**: Increment by 1.25% each time (26.25%, 27.5%, 28.75%, etc.)

The bot continues until the available balance (after reserve) is too small for a meaningful transaction.

## 🚀 Setup

### Prerequisites

- Rust 1.70+ installed ([rustup.rs](https://rustup.rs))
- A Solana wallet with some SOL for transactions
- RPC endpoint (default uses public mainnet, but paid RPC recommended for production)

### Installation

1. Clone or download this repository:

```bash
cd solana-buy-bot
```

2. Copy the example environment file:

```bash
cp .env.example .env
```

3. Edit `.env` with your configuration:

```bash
# Required: Your wallet's private key (base58 encoded)
PRIVATE_KEY=your_private_key_here

# Optional: Use a paid RPC for better performance
SOLANA_RPC_URL=https://your-rpc-url.com

# Other settings have sensible defaults
```

### Getting Your Private Key

**⚠️ SECURITY WARNING**: Never share your private key or commit it to git!

From Phantom/Solflare:

1. Export your private key (it will be in base58 format)
2. Paste it into the `.env` file

From Solana CLI:

```bash
# If you have a Solana keypair file
solana-keygen pubkey ~/.config/solana/id.json
# Your private key is the base58 string in that file
```

### Build and Install

```bash
# Build the project (release)
cargo build --release

# Or install the binary locally (adds to your cargo bin)
cargo install --path .
```

### Install Globally (make `lexiebuybot` available)

You can install the CLI so the command is available system-wide as `lexiebuybot`.

Recommended (uses Cargo):

```bash
# Installs the binary to ~/.cargo/bin (make sure this is in your PATH)
cargo install --path .

# Verify the binary location (should be in $HOME/.cargo/bin)
which lexieBuyBot || echo "$HOME/.cargo/bin/lexieBuyBot"
```

If the installed binary name is `lexieBuyBot` (CamelCase) and you prefer the lowercase
command `lexiebuybot`, create a symlink into a directory on your PATH (macOS example uses /usr/local/bin):

```bash
# Create a lowercase alias for convenience (may require sudo)
sudo ln -s "$HOME/.cargo/bin/lexieBuyBot" /usr/local/bin/lexiebuybot

# Now you can run:
lexiebuybot start --dry-run
```

Alternative (copy release binary):

```bash
# Build release binary and copy to /usr/local/bin
cargo build --release
sudo cp target/release/lexieBuyBot /usr/local/bin/lexiebuybot
sudo chmod +x /usr/local/bin/lexiebuybot
```

Notes:

- Ensure `~/.cargo/bin` is on your PATH (add `export PATH="$HOME/.cargo/bin:$PATH"` to your shell profile).
- If you prefer not to use `sudo`, you can add `~/.cargo/bin` to your PATH and invoke the binary directly as `lexieBuyBot`.
- Creating a symlink or copying the binary is a local machine operation; CI/CD or deployment systems may require different install steps.

### CLI Usage

This project exposes a CLI binary named `lexieBuyBot` (see `Cargo.toml`). Use the subcommands and flags below to control the bot.

- Start the bot (normal):

```bash
# from the repository root (release binary)
./target/release/lexieBuyBot start
```

- Start in dry-run mode, override interval and run once:

```bash
./target/release/lexieBuyBot start --dry-run --interval 30 --once
```

- Interactive setup to create/update the `.env` file:

```bash
./target/release/lexieBuyBot setup --env-file ./config.env
```

- Show current status (balances, config):

```bash
./target/release/lexieBuyBot status
```

- Stop a running background instance (best-effort):

```bash
./target/release/lexieBuyBot stop
```

Global flags:

- `--env-file <path>` (default: `.env`) — path to your environment file
- `--silent` / `-s` — suppress all log output

For development with debug logs you can run:

```bash
RUST_LOG=debug cargo run -- start --dry-run
```

## ⚙️ Configuration

All configuration is done via environment variables in `.env`:

| Variable                | Default                                        | Description                             |
| ----------------------- | ---------------------------------------------- | --------------------------------------- |
| `SOLANA_RPC_URL`        | `https://api.mainnet-beta.solana.com`          | Solana RPC endpoint                     |
| `PRIVATE_KEY`           | (required)                                     | Your wallet's private key (base58)      |
| `LEXIE_TOKEN_ADDRESS`   | `TBnNgpq4YZk3p3pMeXpBCPfJH9Bn25v3UahMCr6cyai`  | Token to buy                            |
| `METEORA_POOL_ADDRESS`  | `H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM` | Meteora pool address                    |
| `INTERVAL_MINUTES`      | `60`                                           | Minutes between buy attempts            |
| `MIN_SOL_RESERVE`       | `0.05`                                         | Minimum SOL to keep for fees            |
| `MAX_SLIPPAGE_BPS`      | `100`                                          | Max slippage in basis points (100 = 1%) |
| `PRIORITY_FEE_LAMPORTS` | `1000`                                         | Priority fee for transactions           |
| `RUST_LOG`              | `info`                                         | Log level (info, debug, warn, error)    |

## 🚧 Implementation Status

### ✅ Completed Components

- [x] Configuration management
- [x] Wallet loading and management
- [x] Solana RPC client singleton
- [x] Token2022 handler
- [x] Balance tracking with progressive percentage logic
- [x] Time-based scheduler
- [x] Error handling and logging
- [x] Project structure and documentation

### ⚠️ Requires Completion: Meteora Integration

The Meteora DEX swap functionality is **not fully implemented**. You need to:

1. **Get Meteora Program Details**:
   - Find the Meteora program ID for the pool type you're using
   - Understand the instruction format (check Meteora docs or SDK)

2. **Implement Swap Instruction** in `src/dex_handler.rs`:

   ```rust
   fn build_meteora_swap_instruction(
       &self,
       user_pubkey: Pubkey,
       input_amount: u64,
       minimum_output_amount: u64,
   ) -> Result<Instruction>
   ```

3. **Required Accounts** (typical Meteora swap):
   - Pool account
   - Pool authority (PDA)
   - User's source token account (wrapped SOL or SOL)
   - User's destination token account (LEXIE)
   - Pool's token A vault
   - Pool's token B vault
   - Token program ID(s)
   - Possibly: pool fee account, oracle account

4. **Instruction Data**:
   - Amount to swap
   - Minimum output amount
   - Any other Meteora-specific parameters

5. **Resources**:
   - [Meteora Documentation](https://docs.meteora.ag/)
   - Meteora SDK (if available)
   - On-chain program analysis tools

### Optional Enhancements

- [ ] Implement swap simulation for better minimum output calculation
- [ ] Add gas price optimization
- [ ] Transaction history logging to JSON file
- [ ] Dry-run mode for testing
- [ ] Multi-wallet support
- [ ] Stop-loss/take-profit conditions
- [ ] CLI for interactive setup
- [ ] Background service mode

## 🏃 Running the Bot (CLI)

Use the `start` subcommand to run the bot. Examples:

- Start normally (release binary):

```bash
./target/release/lexieBuyBot start
```

- Start in dry-run mode with debug logging:

```bash
RUST_LOG=debug ./target/release/lexieBuyBot start --dry-run
```

- Start once and exit (single cycle):

```bash
./target/release/lexieBuyBot start --once
```

The `start` command will:

1. Load configuration from the `.env` file (or the `--env-file` path)
2. Initialize components (RPC client, wallet, trackers)
3. Check balances
4. Execute a buy cycle (or simulate when `--dry-run`)
5. Loop at the configured `INTERVAL_MINUTES` unless `--once` is used

### Testing

```bash
# Run tests
cargo test

# Run the CLI in development mode
RUST_LOG=debug cargo run -- start --dry-run
```

### Background Operation

Run the release binary in a detached session (screen/tmux) or use `nohup` / service manager.

Examples:

```bash
# Detach with tmux
tmux new -s buy-bot
./target/release/lexieBuyBot start
# detach with Ctrl+B, D

# Or use nohup
nohup ./target/release/lexieBuyBot start > bot.log 2>&1 &
```

On Windows: run the `lexieBuyBot` binary in its own PowerShell window or use Task Scheduler.

## 📝 Logging

The bot provides detailed logs:

```
🚀 Solana Buy Bot Starting...
✅ Configuration loaded
✅ Wallet loaded: ABC123...
💰 Initial SOL balance: 1.5 SOL
🤖 Bot is ready!
⏰ Scheduler triggered at 2025-01-22 10:00:00 UTC
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
Starting buy cycle execution
Buy #1: 10% of available balance = 145000000 lamports (0.145 SOL)
🔄 Executing swap on Meteora...
✅ Swap successful!
📈 Final balances:
SOL Balance: 1.355 SOL
LEXIE Balance: 1250.5 tokens
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
```

## 🔒 Security Best Practices

1. **Never commit `.env` file** - It's in `.gitignore` for a reason
2. **Use a dedicated trading wallet** - Don't use your main wallet
3. **Start with small amounts** - Test with minimal SOL first
4. **Use paid RPC in production** - Public RPCs have rate limits
5. **Monitor regularly** - Check logs and balances frequently
6. **Keep minimum reserve** - Ensure enough SOL for fees

## 🐛 Troubleshooting

### "Failed to load configuration"

- Check that `.env` file exists
- Verify all required variables are set
- Ensure `PRIVATE_KEY` is valid base58

### "Insufficient SOL balance"

- Your balance is below `MIN_SOL_RESERVE`
- Add more SOL to your wallet

### "Meteora swap instruction not implemented"

- Expected until you complete the Meteora integration
- See "Implementation Status" section above

### RPC rate limiting

- Switch to a paid RPC provider (Helius, QuickNode, etc.)
- Increase `INTERVAL_MINUTES` to reduce request frequency

## 📚 Project Structure

```
solana-buy-bot/
├── Cargo.toml              # Dependencies and build config
├── .env                    # Configuration (not in git)
├── .env.example            # Example configuration
├── README.md               # This file
└── src/
    ├── main.rs             # Main bot orchestration
    ├── config.rs           # Configuration loading
    ├── wallet.rs           # Wallet management
    ├── solana_client.rs    # RPC client singleton
    ├── token_handler.rs    # Token2022 interactions
    ├── balance_tracker.rs  # Balance monitoring & strategy
    ├── dex_handler.rs      # Meteora swap execution
    └── scheduler.rs        # Time-based execution
```

## 🤝 Contributing

When sharing this bot with others, consider:

1. Adding a CLI setup wizard
2. Better error messages for common issues
3. More detailed Meteora integration guide
4. Example configurations for different strategies

## ⚖️ License

This is a personal trading bot. Use at your own risk.

## ⚠️ Disclaimer

This bot is for educational purposes. Trading cryptocurrencies involves risk. Always:

- Test thoroughly before using real funds
- Understand the code before running it
- Never invest more than you can afford to lose
- Comply with your local regulations

---

**Built with 🦀 Rust and ❤️ for Solana**
