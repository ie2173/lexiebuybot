use anyhow::{Context, Result};
use solana_sdk::signature::Keypair;
use solana_sdk::signer::Signer;
use std::sync::Arc;

pub struct WalletManager {
    keypair: Arc<Keypair>,
}

impl WalletManager {
    /// Load keypair from base58 encoded private key string
    pub fn new(private_key_base58: &str) -> Result<Self> {
        let bytes = bs58::decode(private_key_base58)
            .into_vec()
            .context("Failed to decode base58 private key")?;

        let keypair = Keypair::from_bytes(&bytes)
            .context("Failed to create keypair from bytes")?;

        log::info!("Wallet loaded: {}", keypair.pubkey());

        Ok(Self {
            keypair: Arc::new(keypair),
        })
    }

    pub fn keypair(&self) -> Arc<Keypair> {
        Arc::clone(&self.keypair)
    }

    pub fn pubkey(&self) -> solana_sdk::pubkey::Pubkey {
        self.keypair.pubkey()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wallet_creation() {
        // Generate a fresh test keypair and encode as base58 for parsing
        use solana_sdk::signature::Keypair;

        let kp = Keypair::new();
        let encoded = bs58::encode(kp.to_bytes()).into_string();
        let wallet = WalletManager::new(&encoded);
        assert!(wallet.is_ok());
    }
}
