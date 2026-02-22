use clap::{Parser, Subcommand};

/// 🤖 Lexie Buy Bot — Solana trading bot for the LEXIE token on Meteora DAMM v2
#[derive(Parser, Debug)]
#[command(name = "lexieBuyBot", version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Suppress all log output (silent mode)
    #[arg(long, short = 's', global = true)]
    pub silent: bool,

    /// Path to .env file (default: .env in current directory)
    #[arg(long, global = true, default_value = ".env")]
    pub env_file: String,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Start the trading bot
    Start {
        /// Run in dry-run mode (no real transactions)
        #[arg(long)]
        dry_run: bool,

        /// Override the trading interval in minutes
        #[arg(long)]
        interval: Option<u64>,

        /// Enable intelligent trading mode
        #[arg(long)]
        intelligent: Option<bool>,

        /// Enable scalping mode
        #[arg(long)]
        scalp: Option<bool>,

        /// Run a single cycle then exit (don't loop)
        #[arg(long)]
        once: bool,
    },

    /// Stop / deactivate the bot (kills any running background instance)
    Stop,

    /// Show current bot status (balances, P&L, config)
    Status,

    /// Interactive setup — create or update the .env file
    Setup,
}
