# `pinocchio-jupiter-perps`

Zero-dependency, `#![no_std]` Pinocchio SDK, Anchor-vs-Pinocchio Mollusk SVM benchmark suite, autonomous-agent PDA risk vault (`perps-guard`), and a **5.2k CU atomic JLP NAV arbitrage executor (`jlp-nav-arb`)** for **Jupiter Perpetuals** (`PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu`).

## Benchmark Results (Mollusk SVM, Cloned Mainnet Accounts)

Measured in Mollusk SVM (`platform-tools v1.59`, `opt-level = "z"`, `lto = true`, `strip = true`) against live mainnet `Pool`, SOL & USDC `Custody`, `Position`, and `PositionRequest` accounts committed in [`fixtures/mainnet/`](fixtures/mainnet/):

### 1. Pinocchio vs. Standard Anchor (Compute Units)

| Instruction | Pinocchio (CU) | Anchor (CU) | Saved (CU) | Reduction | Speedup |
|---|---:|---:|---:|---:|---:|
| `parse_all_accounts` (4 mainnet accs) | **1,277** | 19,769 | 18,492 | -93.5% | **15.48x** |
| `create_increase_position_market_request` (16 accs) | **3,761** | 28,708 | 24,947 | -86.9% | **7.63x** |
| `instant_increase_position` (20 accs) | **4,469** | 34,075 | 29,606 | -86.9% | **7.62x** |
| `add_liquidity2` (14 accs) | **3,674** | 26,577 | 22,903 | -86.2% | **7.23x** |
| `remove_liquidity2` (14 accs) | **3,649** | 26,350 | 22,701 | -86.2% | **7.22x** |
| `swap2` (17 accs) | **3,827** | 39,633 | 35,806 | -90.3% | **10.36x** |

### 2. Atomic JLP NAV Arbitrage Executor (`jlp-nav-arb`)

| Path | Measured Overhead | Notes |
|---|---:|---|
| `arb_mint_and_sell` (2 CPIs + NAV + SPL profit guard) | **5,213 CU** | Full atomic mint → DEX sell → balance check |
| `arb_buy_and_burn` (2 CPIs + NAV + SPL profit guard) | **5,210 CU** | Full atomic DEX buy → burn → balance check |
| Pre-flight NAV bound fast-revert (`8003`) | **1,172 CU** | Aborts before any CPI if oracle NAV already moved |
| Custody disabled fast-revert (`8002`) | **593 CU** | Aborts before any CPI if mint/burn paused |
| Raced / negative-slippage revert (`8001`) | **5,211–5,218 CU** | Atomically rolls back both legs + flash loan |

Compared to Anchor's **~26.5k CU** just to wrap a single `add_liquidity2` / `remove_liquidity2` CPI, the entire 2-CPI Pinocchio arb executor + profit guard runs in **~5.2k CU** — leaving >97% of a 200k CU default budget (and >99% of a 1.4M CU tx) for the flash loan, Orca/Meteora CLMM swap, and Jupiter Perps internal execution.

### 3. Compiled SBF ELF Binary Size

| Program | Binary Size | Size (KB) | vs. Anchor |
|---|---:|---:|---:|
| `jlp_nav_arb.so` | **27,912 bytes** | **27.26 KB** | **-87.4% (8.0x smaller)** |
| `perps_guard.so` | **32,224 bytes** | **31.47 KB** | **-85.5% (6.9x smaller)** |
| `perps_cpi_pinocchio.so` | **35,928 bytes** | **35.09 KB** | **-83.8% (6.2x smaller)** |
| `perps_cpi_anchor.so` | 222,248 bytes | 217.04 KB | baseline |

---

## Workspace Overview

### 1. Zero-Dependency `#![no_std]` SDK ([`crates/pinocchio-jupiter-perps`](crates/pinocchio-jupiter-perps))
- **Zero transitive dependencies**: `cargo tree` resolves to only `pinocchio-jupiter-perps -> pinocchio v0.9.3` (no `std`, no `alloc`, no `borsh`).
- **Sound zero-copy `#[repr(C)]` account parsers** (`align_of == 1`, zero padding, compile-time layout assertions):
  - `Pool<'a>` + `PoolTail` (`[241, 154, 109, 4, 17, 177, 109, 188]`)
  - `Custody` (`[1, 184, 48, 81, 93, 131, 63, 145]`, 1,052-byte body)
  - `Position` (`[170, 188, 143, 228, 122, 64, 247, 208]`, 202-byte body)
  - `PositionRequest<'a>` + `PositionRequestHeader` (`[12, 38, 250, 199, 46, 154, 32, 216]`, 195-byte header + zero-alloc option tail)
- **Stack-allocated raw CPI builders**:
  - `CreateIncreasePositionMarketRequest` (16 accounts)
  - `InstantIncreasePosition` (20 accounts)
  - `AddLiquidity2` (14 accounts)
  - `RemoveLiquidity2` (14 accounts)
  - `Swap2` (17 accounts)
- **Off-chain mainnet decoder** ([`examples/decode_mainnet.rs`](crates/pinocchio-jupiter-perps/examples/decode_mainnet.rs)): fetches live `Pool` and all `Custody` accounts from public Solana RPC and decodes them with the exact same `#![no_std]` `#[repr(C)]` parsers (zero extra dev-dependencies).

### 2. `jlp-nav-arb` — Atomic JLP NAV vs. DEX Arbitrage Executor ([`programs/jlp-nav-arb`](programs/jlp-nav-arb))
Captures secondary-DEX (Orca/Meteora) JLP price lag against Jupiter Perps' oracle-driven mint/burn NAV in a single atomic transaction:
- Zero-copy `Pool.aum_usd` + SPL `Mint.supply` NAV calculation (`u128` fixed-point) and `Custody` permission check pre-flight.
- `IX_ARB_MINT_AND_SELL` (`add_liquidity2` → DEX sell) and `IX_ARB_BUY_AND_BURN` (DEX buy → `remove_liquidity2`).
- Zero-copy SPL Token `amount` balance snapshot (`data[64..72]`) with atomic `UnprofitableArb` revert guard.

### 3. `perps-guard` — Autonomous-Agent PDA Risk-Guardrail Vault ([`programs/perps-guard`](programs/perps-guard))
Zero-allocation `#![no_std]` Pinocchio PDA vault enforcing hard on-chain risk limits for autonomous agents:
- **Delegated operator model**: cold `owner` initializes and withdraws; hot `operator` can only route through `guarded_swap2` (**3,852 CU**) or `guarded_instant_increase_position` (**4,758 CU**).
- **Hard-revert invariants**: pause switch, `Clock::get()` slot cooldown, whitelisted custody mints & `Permissions`, single-trade `max_swap_in`, `Position` notional cap, and leverage cap.

### 4. Safety-Parity Matrix & Auto-Generated CU Benchmarks ([`benches/`](benches/))
- **Negative-test parity** ([`benches/tests/safety_parity.rs`](benches/tests/safety_parity.rs)): 15/15 adversarial cases (wrong owner, corrupted 8-byte Anchor discriminator, truncated account data across all 4 accounts, missing signer, truncated ix data, unknown ix discriminator) verified to fail identically in both Pinocchio and Anchor.
- **Auto-generated CU table** ([`benches/benches/compute_units.rs`](benches/benches/compute_units.rs)): `cargo bench` via `mollusk-svm-bencher` regenerates [`benches/out/compute_units.md`](benches/out/compute_units.md) directly from the committed mainnet fixtures.

## Reproducing

```bash
# 1. Core crate tests + live mainnet off-chain decoder (zero extra deps)
cd crates/pinocchio-jupiter-perps
cargo test && cargo tree
cargo run --example decode_mainnet

# 2. Build all SBF binaries (verifier, pinocchio wrapper, perps-guard, jlp-nav-arb, anchor wrapper)
./scripts/build_sbf.sh

# 3. Run all Mollusk tests (parser equivalence, perps-guard, jlp-nav-arb, safety-parity) + cargo bench
cd benches
cargo test -- --nocapture
cargo bench
```
