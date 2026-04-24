# 🏪 Franchise Royalty Contract

> A Soroban smart contract on Stellar that records franchise agreements on-chain and automatically collects royalty payments from franchisees.

---

## 📋 Project Description

**Franchise Royalty Contract** is a trustless, on-chain system for managing franchise relationships. It replaces error-prone spreadsheets and manual wire transfers with an immutable ledger of franchise terms and programmable royalty collection — all settled via Stellar's fast, near-zero-fee network.

Franchisors deploy once, register each franchisee branch as an on-chain agreement, and franchisees pay royalties directly through the contract. Every payment is transparent, auditable, and cannot be disputed.

---

## ⚙️ What It Does

| Action | Who | Description |
|--------|-----|-------------|
| `initialize` | Franchisor | Deploys and configures the contract with a payment token |
| `create_agreement` | Franchisor | Records franchise terms (rate, minimum, duration) on-chain |
| `pay_royalty` | Franchisee | Pays royalties against a reported gross revenue figure |
| `terminate_agreement` | Franchisor | Deactivates a franchise agreement |
| `get_agreement` | Anyone | Reads stored agreement details |
| `calculate_royalty` | Anyone | Simulates how much royalty is owed for a given revenue |

**Payment flow:**

```
Franchisee reports gross revenue
        │
        ▼
Contract calculates: max(revenue × royalty_bps / 10000, min_royalty)
        │
        ▼
Stellar Asset Contract transfers tokens: Franchisee → Franchisor
        │
        ▼
Agreement's total_collected is updated on-chain
```

---

## ✨ Features

- **On-Chain Agreement Records** — Every franchise's terms (royalty rate, minimum payment, start/end dates, franchisee address) are stored permanently in Soroban persistent storage.

- **Automatic Royalty Collection** — Franchisees call `pay_royalty` with their gross revenue; the contract computes the correct amount and triggers a token transfer atomically. No manual invoicing.

- **Minimum Royalty Floor** — Each agreement defines a floor (`min_royalty`) that is charged regardless of reported revenue, protecting the franchisor from under-reporting.

- **Basis-Point Rate Precision** — Royalty rates are expressed in basis points (1 bps = 0.01%), supporting fractional percentages like 2.5% (250 bps) with integer arithmetic — no floating point.

- **Expiry Enforcement** — Agreements with an `end_date` automatically reject payments after that timestamp. Franchisor can also manually terminate any agreement at any time.

- **Audit Trail via Events** — Every agreement creation, royalty payment, and termination emits a Stellar event, making off-chain monitoring and accounting straightforward.

- **Any SAC Token** — Works with any Stellar Asset Contract token (XLM, USDC, or custom assets) configured at initialization.

- **Full Test Suite** — Comprehensive unit tests covering happy paths, minimum floor enforcement, expiry, and termination edge cases.

---

## 🚀 Getting Started

### Prerequisites

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Add the WebAssembly target
rustup target add wasm32-unknown-unknown

# Install the Stellar CLI
cargo install --locked stellar-cli --features opt
```

### Build

```bash
cd franchise-royalty
stellar contract build
```

The compiled `.wasm` will be at:
```
target/wasm32-unknown-unknown/release/franchise_royalty.wasm
```

### Run Tests

```bash
cargo test
```

### Deploy to Testnet

```bash
# Fund a test account
stellar keys generate --global franchisor --network testnet --fund

# Deploy
stellar contract deploy \
  --wasm target/wasm32-unknown-unknown/release/franchise_royalty.wasm \
  --source franchisor \
  --network testnet
```

### Initialize

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source franchisor \
  --network testnet \
  -- initialize \
  --franchisor <FRANCHISOR_ADDRESS> \
  --royalty_token <TOKEN_SAC_ADDRESS>
```

### Create a Franchise Agreement

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source franchisor \
  --network testnet \
  -- create_agreement \
  --franchisee <FRANCHISEE_ADDRESS> \
  --name "Jaipur Branch #1" \
  --royalty_bps 500 \
  --min_royalty 10000000 \
  --start_date 1700000000 \
  --end_date 0
```

> `royalty_bps 500` = 5% | `min_royalty 10000000` = 100 XLM (in stroops)

### Franchisee Pays Royalty

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source franchisee \
  --network testnet \
  -- pay_royalty \
  --agreement_id 1 \
  --gross_revenue 200000000
```

---

## 🗂️ Project Structure

```
franchise-royalty/
├── Cargo.toml          # Dependencies and build profiles
└── src/
    └── lib.rs          # Contract logic + tests
```

---

## 🔐 Security Notes

- All state-changing functions require the caller's signature via `require_auth()`.
- Royalty token transfers are atomic — if the franchisee lacks funds, the entire transaction reverts.
- Basis-point arithmetic uses `checked_mul` to guard against overflow.
- Only the franchisor address set at initialization can create or terminate agreements.

---

## 📄 License

MIT
wallet address: GBSH6YKXWXODPXQ5UMN2IKT6G5ODSURXKYEU5WQGXHVEIBSQZ6OWMIUI

contract address: CCACKE5CF7ROOZ7INMXCT4OJX5CB6FZK27VSCI2L5WLJPQ2XNKFOTVWI

https://stellar.expert/explorer/testnet/contract/CCACKE5CF7ROOZ7INMXCT4OJX5CB6FZK27VSCI2L5WLJPQ2XNKFOTVWI

<img width="1918" height="875" alt="image" src="https://github.com/user-attachments/assets/d522c03b-e340-4d5f-a4de-08471e426c1e" />

