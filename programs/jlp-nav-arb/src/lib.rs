//! `jlp-nav-arb`: Zero-allocation `#![no_std]` Pinocchio atomic JLP NAV arbitrage executor.
//!
//! Captures secondary-DEX (Orca/Meteora) JLP price lag against Jupiter Perps' oracle-driven
//! mint/burn NAV (`add_liquidity2` / `remove_liquidity2`) in a single atomic transaction:
//!
//! - **`IX_ARB_MINT_AND_SELL` (DEX JLP > Perps NAV)**:
//!   1. Snapshot starting quote (USDC) SPL Token balance.
//!   2. Zero-copy parse `Pool`, `Custody`, and `lp_token_mint` supply to verify on-chain JLP NAV
//!      and `allow_add_liquidity`.
//!   3. CPI `add_liquidity2` on Jupiter Perps (mint JLP at oracle NAV).
//!   4. CPI secondary DEX swap (sell JLP for USDC on Orca/Meteora via `remaining_accounts`).
//!   5. Reload quote SPL Token balance and hard-revert (`UnprofitableArb`) if
//!      `end_balance < start_balance + min_profit`.
//!
//! - **`IX_ARB_BUY_AND_BURN` (DEX JLP < Perps NAV)**:
//!   1. Snapshot starting quote (USDC) SPL Token balance.
//!   2. CPI secondary DEX swap (buy discounted JLP on Orca/Meteora via `remaining_accounts`).
//!   3. Zero-copy parse `Pool` & `Custody` (`allow_remove_liquidity`).
//!   4. CPI `remove_liquidity2` on Jupiter Perps (burn JLP for USDC at higher oracle NAV).
//!   5. Reload quote SPL Token balance and hard-revert (`UnprofitableArb`) if
//!      `end_balance < start_balance + min_profit`.

#![no_std]

use core::mem::MaybeUninit;
use pinocchio::{
    account_info::AccountInfo,
    cpi::slice_invoke,
    instruction::{AccountMeta, Instruction},
    no_allocator, nostd_panic_handler, program_entrypoint,
    program_error::ProgramError,
    pubkey::Pubkey,
    ProgramResult,
};
use pinocchio_jupiter_perps::{
    AddLiquidity2, AddLiquidity2Params, Custody, Pool, RemoveLiquidity2, RemoveLiquidity2Params,
};

program_entrypoint!(process_instruction);
no_allocator!();
nostd_panic_handler!();

pub const IX_ARB_MINT_AND_SELL: u8 = 0;
pub const IX_ARB_BUY_AND_BURN: u8 = 1;

/// Maximum accounts forwarded to the secondary DEX leg (Orca Whirlpool / Meteora DLMM).
pub const MAX_DEX_ACCOUNTS: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ArbError {
    InvalidSplAccount = 8000,
    UnprofitableArb = 8001,
    CustodyActionDisabled = 8002,
    NavBoundViolated = 8003,
    TooManyDexAccounts = 8004,
    MathOverflow = 8005,
}

impl From<ArbError> for ProgramError {
    #[inline(always)]
    fn from(e: ArbError) -> Self {
        ProgramError::Custom(e as u32)
    }
}

/// Zero-copy read of SPL Token `Account::amount` (offset 64..72 of the 165-byte SPL layout).
#[inline(always)]
fn read_spl_token_amount(acc: &AccountInfo) -> Result<u64, ProgramError> {
    let data = acc.try_borrow_data()?;
    if data.len() < 72 {
        return Err(ArbError::InvalidSplAccount.into());
    }
    Ok(u64::from_le_bytes([
        data[64], data[65], data[66], data[67], data[68], data[69], data[70], data[71],
    ]))
}

/// Zero-copy read of SPL `Mint::supply` (offset 36..44 of the 82-byte SPL Mint layout).
#[inline(always)]
fn read_spl_mint_supply(acc: &AccountInfo) -> Result<u64, ProgramError> {
    let data = acc.try_borrow_data()?;
    if data.len() < 44 {
        return Err(ArbError::InvalidSplAccount.into());
    }
    Ok(u64::from_le_bytes([
        data[36], data[37], data[38], data[39], data[40], data[41], data[42], data[43],
    ]))
}

/// Computes exact JLP oracle NAV in 1e6 USD (`aum_usd * 1e6 / lp_supply`) using pure `u128` math.
#[inline(always)]
pub fn compute_jlp_nav_e6(aum_usd_e6: u128, lp_supply_e6: u64) -> Result<u64, ProgramError> {
    if lp_supply_e6 == 0 {
        return Err(ArbError::MathOverflow.into());
    }
    let nav = aum_usd_e6
        .checked_mul(1_000_000)
        .ok_or(ArbError::MathOverflow)?
        / (lp_supply_e6 as u128);
    Ok(nav as u64)
}

#[inline(always)]
fn read_u64(data: &[u8], off: &mut usize) -> Result<u64, ProgramError> {
    if *off + 8 > data.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    let v = u64::from_le_bytes([
        data[*off],
        data[*off + 1],
        data[*off + 2],
        data[*off + 3],
        data[*off + 4],
        data[*off + 5],
        data[*off + 6],
        data[*off + 7],
    ]);
    *off += 8;
    Ok(v)
}

/// Stack-allocated passthrough CPI to the secondary DEX program (Orca Whirlpool / Meteora DLMM).
/// `dex_program` is `remaining[0]`, followed by the DEX instruction's accounts `remaining[1..]`.
#[inline]
fn invoke_dex_leg(remaining: &[AccountInfo], dex_ix_data: &[u8]) -> ProgramResult {
    if remaining.is_empty() {
        return Err(ProgramError::NotEnoughAccountKeys);
    }
    let dex_program = &remaining[0];
    let dex_accounts = &remaining[1..];
    let count = dex_accounts.len();
    if count > MAX_DEX_ACCOUNTS {
        return Err(ArbError::TooManyDexAccounts.into());
    }

    let mut metas: [MaybeUninit<AccountMeta>; MAX_DEX_ACCOUNTS] =
        [const { MaybeUninit::uninit() }; MAX_DEX_ACCOUNTS];
    let mut infos: [MaybeUninit<&AccountInfo>; MAX_DEX_ACCOUNTS] =
        [const { MaybeUninit::uninit() }; MAX_DEX_ACCOUNTS];

    let mut i = 0;
    while i < count {
        let acc = &dex_accounts[i];
        metas[i].write(AccountMeta {
            pubkey: acc.key(),
            is_writable: acc.is_writable(),
            is_signer: acc.is_signer(),
        });
        infos[i].write(acc);
        i += 1;
    }

    // SAFETY: First `count` elements of both `metas` and `infos` were initialized above.
    let metas_slice = unsafe { core::slice::from_raw_parts(metas.as_ptr() as *const AccountMeta, count) };
    let infos_slice = unsafe { core::slice::from_raw_parts(infos.as_ptr() as *const &AccountInfo, count) };

    let ix = Instruction {
        program_id: dex_program.key(),
        accounts: metas_slice,
        data: dex_ix_data,
    };

    slice_invoke(&ix, infos_slice)
}

pub fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    data: &[u8],
) -> ProgramResult {
    let (&tag, rest) = data
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;
    let mut off = 0usize;

    // Accounts 0..14 are the exact 14 accounts for `add_liquidity2` / `remove_liquidity2`.
    // Accounts 14.. are `[dex_program, ...dex_accounts]` for the Orca/Meteora swap leg.
    if accounts.len() < 15 {
        return Err(ProgramError::NotEnoughAccountKeys);
    }
    if !accounts[0].is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }

    match tag {
        IX_ARB_MINT_AND_SELL => {
            let token_amount_in = read_u64(rest, &mut off)?;
            let min_lp_amount_out = read_u64(rest, &mut off)?;
            let max_nav_e6 = read_u64(rest, &mut off)?;
            let min_profit = read_u64(rest, &mut off)?;
            let dex_ix_data = &rest[off..];

            let quote_ata = &accounts[1];
            let start_balance = read_spl_token_amount(quote_ata)?;

            // Zero-copy pre-flight: verify Custody allows add_liquidity & JLP NAV <= max_nav_e6.
            {
                let pool_ref = Pool::from_account_info(&accounts[5])?;
                let custody = Custody::from_account_info(&accounts[6])?;
                if !custody.permissions.allow_add_liquidity() {
                    return Err(ArbError::CustodyActionDisabled.into());
                }
                let lp_supply = read_spl_mint_supply(&accounts[10])?;
                let nav_e6 = compute_jlp_nav_e6(pool_ref.get().aum_usd(), lp_supply)?;
                if max_nav_e6 > 0 && nav_e6 > max_nav_e6 {
                    return Err(ArbError::NavBoundViolated.into());
                }
            }

            // Leg 1: Mint JLP at Jupiter Perps oracle NAV.
            AddLiquidity2 {
                owner: &accounts[0],
                funding_account: &accounts[1],
                lp_token_account: &accounts[2],
                transfer_authority: &accounts[3],
                perpetuals: &accounts[4],
                pool: &accounts[5],
                custody: &accounts[6],
                custody_doves_price_account: &accounts[7],
                custody_pythnet_price_account: &accounts[8],
                custody_token_account: &accounts[9],
                lp_token_mint: &accounts[10],
                token_program: &accounts[11],
                event_authority: &accounts[12],
                program: &accounts[13],
                params: AddLiquidity2Params {
                    token_amount_in,
                    min_lp_amount_out,
                    token_amount_pre_swap: None,
                },
            }
            .invoke()?;

            // Leg 2: Sell freshly minted JLP on secondary DEX (Orca/Meteora).
            invoke_dex_leg(&accounts[14..], dex_ix_data)?;

            // Atomic profit-revert guard.
            let end_balance = read_spl_token_amount(quote_ata)?;
            let required = start_balance
                .checked_add(min_profit)
                .ok_or(ArbError::MathOverflow)?;
            if end_balance < required {
                return Err(ArbError::UnprofitableArb.into());
            }
            Ok(())
        }

        IX_ARB_BUY_AND_BURN => {
            let lp_amount_in = read_u64(rest, &mut off)?;
            let min_amount_out = read_u64(rest, &mut off)?;
            let min_nav_e6 = read_u64(rest, &mut off)?;
            let min_profit = read_u64(rest, &mut off)?;
            let dex_ix_data = &rest[off..];

            let quote_ata = &accounts[1];
            let start_balance = read_spl_token_amount(quote_ata)?;

            // Zero-copy pre-flight: verify Custody allows remove_liquidity & JLP NAV >= min_nav_e6.
            {
                let pool_ref = Pool::from_account_info(&accounts[5])?;
                let custody = Custody::from_account_info(&accounts[6])?;
                if !custody.permissions.allow_remove_liquidity() {
                    return Err(ArbError::CustodyActionDisabled.into());
                }
                let lp_supply = read_spl_mint_supply(&accounts[10])?;
                let nav_e6 = compute_jlp_nav_e6(pool_ref.get().aum_usd(), lp_supply)?;
                if nav_e6 < min_nav_e6 {
                    return Err(ArbError::NavBoundViolated.into());
                }
            }

            // Leg 1: Buy discounted JLP on secondary DEX (Orca/Meteora).
            invoke_dex_leg(&accounts[14..], dex_ix_data)?;

            // Leg 2: Burn JLP into USDC at Jupiter Perps oracle NAV.
            RemoveLiquidity2 {
                owner: &accounts[0],
                receiving_account: &accounts[1],
                lp_token_account: &accounts[2],
                transfer_authority: &accounts[3],
                perpetuals: &accounts[4],
                pool: &accounts[5],
                custody: &accounts[6],
                custody_doves_price_account: &accounts[7],
                custody_pythnet_price_account: &accounts[8],
                custody_token_account: &accounts[9],
                lp_token_mint: &accounts[10],
                token_program: &accounts[11],
                event_authority: &accounts[12],
                program: &accounts[13],
                params: RemoveLiquidity2Params {
                    lp_amount_in,
                    min_amount_out,
                },
            }
            .invoke()?;

            // Atomic profit-revert guard.
            let end_balance = read_spl_token_amount(quote_ata)?;
            let required = start_balance
                .checked_add(min_profit)
                .ok_or(ArbError::MathOverflow)?;
            if end_balance < required {
                return Err(ArbError::UnprofitableArb.into());
            }
            Ok(())
        }

        _ => Err(ProgramError::InvalidInstructionData),
    }
}
