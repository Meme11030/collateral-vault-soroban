# CollateralVault — Soroban Smart Contract

A production-grade **collateral vault** contract on Stellar's Soroban platform.
Core deliverable: a safe, authorized **read-only getter** (`get_balance`) backed by a complete deposit/withdraw lifecycle with admin controls, typed errors, and on-chain events.

---

## Public Interface

| Function | Auth required | Description |
|---|---|---|
| `initialize(admin)` | admin | One-time setup. Must be called before anything else. |
| `deposit(user, amount)` | user | Add collateral. Blocked while paused. |
| `get_balance(user)` | user | Read collateral balance (0 for unknown users). Readable while paused. |
| `withdraw(user, amount)` | user | Remove collateral. Blocked while paused. |
| `pause()` | admin | Halt deposits and withdrawals. |
| `unpause()` | admin | Resume operations. |
| `get_admin()` | — | Returns the current admin address. |
| `paused()` | — | Returns the current pause state. |

---

## Error Codes

| Code | Meaning |
|---|---|
| `NotInitialized (1)` | `initialize` has not been called yet |
| `ContractPaused (2)` | Vault is halted by admin |
| `InvalidAmount (3)` | Amount ≤ 0 |
| `AmountTooLarge (4)` | Deposit exceeds per-tx cap (1 quadrillion units) |
| `InsufficientBalance (5)` | Withdrawal exceeds user balance |
| `Unauthorized (6)` | Caller is not admin |
| `AlreadyInitialized (7)` | `initialize` called more than once |

---

## Events

| Event topic | Data | When |
|---|---|---|
| `("deposit", user)` | `(amount, new_balance)` | Successful deposit |
| `("withdraw", user)` | `(amount, new_balance)` | Successful withdrawal |
| `("paused", admin)` | `()` | Contract paused |
| `("unpaused", admin)` | `()` | Contract unpaused |

---

## Project Structure

```
collateral-vault/
├── Cargo.toml        # Pinned soroban-sdk 21.0.0, optimised release profile
├── src/
│   └── lib.rs        # Contract + 15 unit tests
├── .gitignore
└── README.md
```

---

## Prerequisites

```bash
# Rust stable 1.74+
rustup target add wasm32-unknown-unknown

# Stellar CLI
cargo install --locked stellar-cli --features opt
```

---

## Build

```bash
cargo build --target wasm32-unknown-unknown --release
```

Output: `target/wasm32-unknown-unknown/release/collateral_vault.wasm`

---

## Test

```bash
cargo test
```

15 unit tests — no network required.

---

## Deploy & Initialise (Testnet)

```bash
# 1. Deploy
stellar contract deploy \
  --wasm target/wasm32-unknown-unknown/release/collateral_vault.wasm \
  --source <DEPLOYER_SECRET> \
  --network testnet

# 2. Initialise (required before any user interaction)
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source <ADMIN_SECRET> \
  --network testnet \
  -- initialize \
  --admin <ADMIN_ADDRESS>
```

---

## Invoke `get_balance`

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source <USER_SECRET> \
  --network testnet \
  -- get_balance \
  --user <USER_ADDRESS>
```

---

## Production Notes

- **Typed errors** — clients match on `VaultError` codes, not string messages.
- **Events** — every state change is indexed and queryable by frontends/indexers.
- **Pause mechanism** — admin can halt the vault in an emergency without an upgrade.
- **Init guard** — `initialize` can only succeed once; double-init returns `AlreadyInitialized`.
- **TTL management** — both instance and per-user storage are bumped on every write using named constants (`LEDGER_BUMP_AMOUNT`, `LEDGER_THRESHOLD`).
- **Deposit cap** — single deposits are capped at 1 quadrillion units; `checked_add` guards against overflow.
- **Release profile** — `opt-level = "z"`, `lto = true`, `panic = "abort"`, `strip = "symbols"` for minimal, safe WASM.

---

## What's outside the contract (handled at protocol/infra level)

- Token transfer integration (SAC/SEP-41) — vault currently tracks units of account; pairing with a token contract is a separate integration step.
- Upgradeability — Soroban supports `update_current_contract_wasm`; add an admin-gated upgrade function when needed.
- Multi-sig admin — replace the single admin address with a multisig or timelock contract address at `initialize` time.
