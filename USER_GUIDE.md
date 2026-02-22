# Lexie Buy Bot — Beginner Setup & Usage Guide

This guide is written for a user with no terminal or coding experience. Follow the numbered steps exactly. Copy any command shown and paste it into the Terminal app.

---

## Quick overview

- `lexieBuyBot` is a small program you run from the Terminal that can perform scheduled buys/sells for the LEXIE token on Solana.
- You will configure it once using an interactive setup that writes a `.env` file (do not share this file).

---

## 1) Open Terminal

On macOS, press `Command+Space`, type `Terminal`, and press Enter.

---

## 2) Install Rust (one-time)

This step provides the `cargo` command which builds and installs the bot.

1. Paste into Terminal and press Enter:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

2. Follow the install prompts (press Enter to accept defaults). After it finishes, restart Terminal or run:

```bash
source $HOME/.cargo/env
```

3. Verify install:

```bash
rustc --version
cargo --version
```

You should see version numbers printed.

---

## 3) Go to the project folder

If the project is in `Documents/lexie/buybot` run:

```bash
cd ~/Documents/lexie/buybot
```

If the folder is somewhere else, open Finder, locate the project folder, right-click and choose "New Terminal at Folder" (or open Terminal and `cd` to that path).

---

## 4) Install the `lexieBuyBot` command

Run:

```bash
cargo install --path .
```

This compiles and installs a small command `lexieBuyBot` to `~/.cargo/bin`. After this you can run `lexieBuyBot` from any folder.

If you prefer not to install globally, you can run it from the project folder with:

```bash
cargo run --release -- <command>
# Example: cargo run --release -- setup
```

---

## 5) Interactive configuration (easy)

Run the interactive wizard which creates a `.env` file with all required settings:

```bash
lexieBuyBot setup
```

- For most prompts a sensible default is shown — press Enter to accept it.
- For the private key prompt, paste your wallet private key (it will be hidden while you type/paste).
- Keep the `.env` file private and secure.

---

## 6) Run the bot

Start the bot with:

```bash
lexieBuyBot start
```

Useful variants:

- Dry-run (no real transactions):

```bash
lexieBuyBot start --dry-run
```

- Run a single cycle and exit (good for testing):

```bash
lexieBuyBot start --once
```

- Silent (no log output):

```bash
lexieBuyBot -s start
```

- Override the default interval (run every 5 minutes):

```bash
lexieBuyBot start --interval 5
```

---

## 7) Stop and status

- To stop a running bot safely:

```bash
lexieBuyBot stop
```

- To see current wallet balance and whether the bot is running:

```bash
lexieBuyBot status
```

---

## 8) Safety tips

- Start with `--dry-run` and `--once` until you are confident.
- Use small amounts for your first real trades.
- Never share your private key or the `.env` file.
- Monitor the first few runs closely.

---

## 9) Common problems & fixes

- `command not found`: ensure `~/.cargo/bin` is in your PATH. Add to `~/.zshrc`:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

- `xcode-select`: If asked, install macOS command-line tools:

```bash
xcode-select --install
```

- If you get an RPC or low-balance error, check the `.env` values and fund the wallet if needed.

---

## 10) Want help?

- Run `lexieBuyBot --help` for commands and options.
- If something fails, copy the exact Terminal output and share it with a helper.

---

## 11) Uninstall

```bash
cargo uninstall lexieBuyBot || rm ~/.cargo/bin/lexieBuyBot
```

---

If you'd like, I can also add a short checklist PDF or a step-by-step screenshot guide. Reply and tell me which you'd prefer.
