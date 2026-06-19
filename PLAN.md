# CollateralVault — Wave Program Contribution Plan

## Overview

This contract is an active participant in the Wave Program.
Maintainers will post scoped issues each sprint cycle across four work tracks.
Contributors pick up issues, submit PRs, and earn points upon merge.

---

## Work Tracks

### 1. Bug Fixes
Small, isolated fixes with zero risk to core protocol logic.

**Example issues:**
- `[bug] withdraw allows zero amount when balance is also zero`
- `[bug] extend_ttl not called after full withdrawal (entry left to expire)`
- `[bug] initialize does not validate admin is not zero address`

**Points range:** 50 – 100 per issue
**Skill level:** Beginner – Intermediate

---

### 2. New Features / Getters
Read-only and state-mutating functions scoped to single responsibilities.

**Example issues:**
- `[feat] get_total_depositors — return count of unique depositors`
- `[feat] get_vault_total — aggregate balance across all users`
- `[feat] transfer_collateral — move balance between two authorized users`
- `[feat] set_deposit_cap — admin-configurable per-user max balance`

**Points range:** 100 – 200 per issue
**Skill level:** Intermediate

---

### 3. Testing
Expand coverage on edge cases and auth scenarios.

**Example issues:**
- `[test] assert events are emitted with correct data on deposit`
- `[test] verify pause state is preserved across TTL bump`
- `[test] fuzz deposit amounts including i128::MAX boundary`
- `[test] assert get_balance auth rejects unauthorized caller`

**Points range:** 50 – 150 per issue
**Skill level:** Beginner – Intermediate

---

### 4. Documentation
Inline code comments, README improvements, and usage guides.

**Example issues:**
- `[docs] add NatSpec-style comments to all public functions`
- `[docs] document error codes with recovery suggestions`
- `[docs] write testnet deployment walkthrough with Stellar CLI`
- `[docs] add architecture diagram showing storage key layout`

**Points range:** 30 – 75 per issue
**Skill level:** Beginner

---

## Sprint Cycle

| Phase | Duration | Activity |
|---|---|---|
| Issue posting | Day 1 | Maintainer opens scoped issues with labels |
| Contribution window | Days 2 – 6 | Contributors claim and submit PRs |
| Review & merge | Day 7 | Maintainer reviews, merges, awards points |

---

## Contribution Rules

- One issue per contributor per sprint
- PRs must include tests for any logic change
- All code must pass `cargo test` before review
- Documentation issues require a working example

---

*Maintainer: [@Meme11030](https://github.com/Meme11030)*
