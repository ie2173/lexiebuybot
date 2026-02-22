#!/bin/bash

# Solana Buy Bot - Quick Setup Script
# This script helps you set up the bot quickly

set -e

echo "🚀 Solana Buy Bot - Setup Wizard"
echo "================================="
echo ""

# Check if Rust is installed
if ! command -v cargo &> /dev/null; then
    echo "❌ Rust is not installed!"
    echo "Please install Rust from https://rustup.rs"
    exit 1
fi

echo "✅ Rust found: $(rustc --version)"
echo ""

# Check if .env exists
if [ -f .env ]; then
    echo "⚠️  .env file already exists"
    read -p "Do you want to overwrite it? (y/N): " overwrite
    if [[ ! $overwrite =~ ^[Yy]$ ]]; then
        echo "Keeping existing .env file"
    else
        cp .env.example .env
        echo "✅ Created new .env file from template"
    fi
else
    cp .env.example .env
    echo "✅ Created .env file from template"
fi

echo ""
echo "📝 Now you need to edit .env and add your private key"
echo ""
echo "Required configuration:"
echo "  1. PRIVATE_KEY - Your wallet's private key (base58 encoded)"
echo ""
echo "Optional configuration:"
echo "  2. SOLANA_RPC_URL - Use a paid RPC for better performance"
echo "  3. INTERVAL_MINUTES - Change the buy interval (default: 60)"
echo "  4. MIN_SOL_RESERVE - Adjust the minimum SOL to keep (default: 0.05)"
echo ""
echo "To edit the configuration:"
echo "  nano .env        (or use your preferred editor)"
echo ""

read -p "Would you like to edit .env now? (y/N): " edit_now
if [[ $edit_now =~ ^[Yy]$ ]]; then
    ${EDITOR:-nano} .env
fi

echo ""
echo "🔧 Building the project..."
cargo build --release

echo ""
echo "✅ Setup complete!"
echo ""
echo "⚠️  IMPORTANT REMINDERS:"
echo ""
echo "1. 🔐 Security:"
echo "   - Never commit your .env file to git"
echo "   - Use a dedicated trading wallet with limited funds"
echo "   - Test with small amounts first"
echo ""
echo "2. 🚧 Meteora Integration:"
echo "   - The swap functionality is NOT fully implemented"
echo "   - You need to complete the Meteora integration"
echo "   - See TODO.md for details"
echo ""
echo "3. 💰 Funding:"
echo "   - Ensure your wallet has sufficient SOL"
echo "   - Keep more than MIN_SOL_RESERVE for fees"
echo ""
echo "4. 📊 Testing:"
echo "   - Start with a very small test amount"
echo "   - Monitor the first few cycles closely"
echo ""
echo "To run the bot:"
echo "  cargo run --release"
echo ""
echo "To run with debug logging:"
echo "  RUST_LOG=debug cargo run"
echo ""
echo "For more information, see README.md"
echo ""
