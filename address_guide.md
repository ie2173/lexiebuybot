# Meteora DAMM v2 Account Addresses

## ✅ All Addresses Confirmed and Implemented

These addresses were extracted from your actual successful swap transaction on Solscan.

### Pool Information

```
Pool Address:     H9bq9tEJ4KFm64RdTspfm7Z6Kg8yHkijKxBF8erBbQwM
Program ID:       cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG
Pool Type:        DAMM v2 (Meteora)
Pool Authority:   HLnpSz9h2S4hiLQ43rnSD9XkcUThA7B8hQMKmDaiTLcC
```

### Token Mints

```
WSOL Mint:        So11111111111111111111111111111111111111112
LEXIE Mint:       TBnNgpq4YZk3p3pMeXpBCPfJH9Bn25v3UahMCr6cyai
```

### Pool Vaults (Critical!)

```
WSOL Vault:       BUofu1cTYBZBPQFh93pB4fzwZtVHAhGupgjVPm9f6XQz
LEXIE Vault:      EYy9ZJD3tczshw4tMEiuSunUzuLkZEyBj792AX9jDD5c
```

### Token Programs

```
SPL Token:        TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA
Token 2022:       TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb
```

### Your Reference Transaction

```
Transaction:      4jET8f79QvobZY8asdhY3FL6R2FRpgrTAnfCWanwWduWq66KmKzXHyZsNVxZXRuMVxgnzT9nzhwir9FhdYiefsQo
Solscan Link:     https://solscan.io/tx/4jET8f79QvobZY8asdhY3FL6R2FRpgrTAnfCWanwWduWq66KmKzXHyZsNVxZXRuMVxgnzT9nzhwir9FhdYiefsQo
```

## 🎯 Implementation Status

✅ **All these addresses are now hardcoded in `src/dex_handler.rs`**

The swap instruction uses these accounts in this order:

1. Pool
2. Pool Authority
3. User (signer)
4. User WSOL Account
5. User LEXIE Account
6. WSOL Vault
7. LEXIE Vault
8. Token Program
9. Token 2022 Program

## 📝 Notes

- **Pool Authority** is NOT a PDA - it's a static address specific to this pool
- **Vaults** hold the actual tokens for the pool
- **User accounts** are derived ATAs based on the user's wallet
- **WSOL** requires wrapping/unwrapping SOL before/after the swap

## ⚠️ If Swap Fails

The only thing that might need adjustment is the **instruction discriminator** (first 8 bytes of instruction data).

Current discriminator: `[248, 198, 158, 145, 225, 117, 135, 200]`

To find the correct one, look at your reference transaction's instruction data.

See `IMPLEMENTATION_NOTES.md` for details on how to extract and update it.

---

**Status: Ready to test! 🚀**
