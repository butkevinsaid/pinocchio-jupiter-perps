//! Minimal `#![no_std]` Pinocchio CPI wrapper program using `pinocchio-jupiter-perps`.
//!
//! Benchmarked directly against the equivalent Anchor program (`perps-cpi-anchor`) for both
//! compute units (CU) and compiled `.so` ELF binary size.

#![no_std]

use core::hint::black_box;
use pinocchio::{
    account_info::AccountInfo, no_allocator, nostd_panic_handler, program_entrypoint,
    program_error::ProgramError, pubkey::Pubkey, ProgramResult,
};
use pinocchio_jupiter_perps::{
    AddLiquidity2, AddLiquidity2Params, CreateIncreasePositionMarketRequest,
    CreateIncreasePositionMarketRequestParams, Custody, InstantIncreasePosition,
    InstantIncreasePositionParams, Pool, Position, PositionRequest, RemoveLiquidity2,
    RemoveLiquidity2Params, Side, Swap2, Swap2Params,
};

program_entrypoint!(process_instruction);
no_allocator!();
nostd_panic_handler!();

/// Anchor-compatible 8-byte discriminators for the 6 benchmarked wrapper instructions.
/// Matches `perps-cpi-anchor` instruction names identically.
pub const IX_PARSE_ALL_ACCOUNTS: [u8; 8] = [121, 189, 113, 235, 187, 22, 50, 202];
pub const IX_CREATE_INCREASE_MARKET_REQ: [u8; 8] = [184, 85, 199, 24, 105, 171, 156, 56];
pub const IX_INSTANT_INCREASE_POSITION: [u8; 8] = [164, 126, 68, 182, 223, 166, 64, 183];
pub const IX_ADD_LIQUIDITY2: [u8; 8] = [228, 162, 78, 28, 70, 219, 116, 115];
pub const IX_REMOVE_LIQUIDITY2: [u8; 8] = [230, 215, 82, 127, 241, 101, 227, 146];
pub const IX_SWAP2: [u8; 8] = [65, 75, 63, 76, 235, 91, 91, 136];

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

#[inline(always)]
fn read_i64(data: &[u8], off: &mut usize) -> Result<i64, ProgramError> {
    Ok(read_u64(data, off)? as i64)
}

#[inline(always)]
fn read_opt_u64(data: &[u8], off: &mut usize) -> Result<Option<u64>, ProgramError> {
    if *off >= data.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    let tag = data[*off];
    *off += 1;
    match tag {
        0 => Ok(None),
        1 => Ok(Some(read_u64(data, off)?)),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}

#[inline(always)]
fn read_side(data: &[u8], off: &mut usize) -> Result<Side, ProgramError> {
    if *off >= data.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    let b = data[*off];
    *off += 1;
    Side::from_u8(b).map_err(Into::into)
}

pub fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    data: &[u8],
) -> ProgramResult {
    if data.len() < 8 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let disc = [
        data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
    ];
    let mut off = 8usize;

    match disc {
        IX_PARSE_ALL_ACCOUNTS => {
            if accounts.len() < 4 {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            let pool_ref = Pool::from_account_info(&accounts[0])?;
            let pool = pool_ref.get();
            let custody = Custody::from_account_info(&accounts[1])?;
            let position = Position::from_account_info(&accounts[2])?;
            let req_ref = PositionRequest::from_account_info(&accounts[3])?;
            let req = req_ref.get();

            // Force field reads so LLVM cannot optimize away parsing.
            let checksum = (pool.aum_usd() as u64)
                .wrapping_add(pool.custodies.len() as u64)
                .wrapping_add(custody.assets.owned())
                .wrapping_add(custody.pricing.max_leverage())
                .wrapping_add(position.size_usd())
                .wrapping_add(position.price())
                .wrapping_add(req.header.size_usd_delta())
                .wrapping_add(req.counter);
            black_box(checksum);
            Ok(())
        }
        IX_CREATE_INCREASE_MARKET_REQ => {
            if accounts.len() < CreateIncreasePositionMarketRequest::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            if !accounts[0].is_signer() {
                return Err(ProgramError::MissingRequiredSignature);
            }
            let size_usd_delta = read_u64(data, &mut off)?;
            let collateral_token_delta = read_u64(data, &mut off)?;
            let side = read_side(data, &mut off)?;
            let price_slippage = read_u64(data, &mut off)?;
            let jupiter_minimum_out = read_opt_u64(data, &mut off)?;
            let counter = read_u64(data, &mut off)?;

            // Zero-copy validate Pool & Custody before CPI (realistic DeFi wrapper).
            {
                let pool_ref = Pool::from_account_info(&accounts[3])?;
                let custody = Custody::from_account_info(&accounts[7])?;
                black_box(pool_ref.get().aum_usd());
                black_box(custody.assets.owned());
            }

            CreateIncreasePositionMarketRequest {
                owner: &accounts[0],
                funding_account: &accounts[1],
                perpetuals: &accounts[2],
                pool: &accounts[3],
                position: &accounts[4],
                position_request: &accounts[5],
                position_request_ata: &accounts[6],
                custody: &accounts[7],
                collateral_custody: &accounts[8],
                input_mint: &accounts[9],
                referral: if accounts[10].key() == accounts[15].key() {
                    None
                } else {
                    Some(&accounts[10])
                },
                token_program: &accounts[11],
                associated_token_program: &accounts[12],
                system_program: &accounts[13],
                event_authority: &accounts[14],
                program: &accounts[15],
                params: CreateIncreasePositionMarketRequestParams {
                    size_usd_delta,
                    collateral_token_delta,
                    side,
                    price_slippage,
                    jupiter_minimum_out,
                    counter,
                },
            }
            .invoke()
        }
        IX_INSTANT_INCREASE_POSITION => {
            if accounts.len() < InstantIncreasePosition::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            if !accounts[0].is_signer() || !accounts[1].is_signer() || !accounts[2].is_signer() {
                return Err(ProgramError::MissingRequiredSignature);
            }
            let size_usd_delta = read_u64(data, &mut off)?;
            let collateral_token_delta = read_opt_u64(data, &mut off)?;
            let side = read_side(data, &mut off)?;
            let price_slippage = read_u64(data, &mut off)?;
            let request_time = read_i64(data, &mut off)?;

            {
                let pool_ref = Pool::from_account_info(&accounts[5])?;
                let position = Position::from_account_info(&accounts[6])?;
                let custody = Custody::from_account_info(&accounts[7])?;
                black_box(pool_ref.get().aum_usd());
                black_box(position.size_usd());
                black_box(custody.assets.owned());
            }

            InstantIncreasePosition {
                keeper: &accounts[0],
                api_keeper: &accounts[1],
                owner: &accounts[2],
                funding_account: &accounts[3],
                perpetuals: &accounts[4],
                pool: &accounts[5],
                position: &accounts[6],
                custody: &accounts[7],
                custody_doves_price_account: &accounts[8],
                custody_pythnet_price_account: &accounts[9],
                collateral_custody: &accounts[10],
                collateral_custody_doves_price_account: &accounts[11],
                collateral_custody_pythnet_price_account: &accounts[12],
                collateral_custody_token_account: &accounts[13],
                token_ledger: if accounts[14].key() == accounts[19].key() {
                    None
                } else {
                    Some(&accounts[14])
                },
                referral: if accounts[15].key() == accounts[19].key() {
                    None
                } else {
                    Some(&accounts[15])
                },
                token_program: &accounts[16],
                system_program: &accounts[17],
                event_authority: &accounts[18],
                program: &accounts[19],
                params: InstantIncreasePositionParams {
                    size_usd_delta,
                    collateral_token_delta,
                    side,
                    price_slippage,
                    request_time,
                },
            }
            .invoke()
        }
        IX_ADD_LIQUIDITY2 => {
            if accounts.len() < AddLiquidity2::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            if !accounts[0].is_signer() {
                return Err(ProgramError::MissingRequiredSignature);
            }
            let token_amount_in = read_u64(data, &mut off)?;
            let min_lp_amount_out = read_u64(data, &mut off)?;
            let token_amount_pre_swap = read_opt_u64(data, &mut off)?;

            {
                let pool_ref = Pool::from_account_info(&accounts[5])?;
                let custody = Custody::from_account_info(&accounts[6])?;
                black_box(pool_ref.get().aum_usd());
                black_box(custody.assets.owned());
            }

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
                    token_amount_pre_swap,
                },
            }
            .invoke()
        }
        IX_REMOVE_LIQUIDITY2 => {
            if accounts.len() < RemoveLiquidity2::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            if !accounts[0].is_signer() {
                return Err(ProgramError::MissingRequiredSignature);
            }
            let lp_amount_in = read_u64(data, &mut off)?;
            let min_amount_out = read_u64(data, &mut off)?;

            {
                let pool_ref = Pool::from_account_info(&accounts[5])?;
                let custody = Custody::from_account_info(&accounts[6])?;
                black_box(pool_ref.get().aum_usd());
                black_box(custody.assets.owned());
            }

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
            .invoke()
        }
        IX_SWAP2 => {
            if accounts.len() < Swap2::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            if !accounts[0].is_signer() {
                return Err(ProgramError::MissingRequiredSignature);
            }
            let amount_in = read_u64(data, &mut off)?;
            let min_amount_out = read_u64(data, &mut off)?;

            {
                let pool_ref = Pool::from_account_info(&accounts[5])?;
                let recv_custody = Custody::from_account_info(&accounts[6])?;
                let disp_custody = Custody::from_account_info(&accounts[10])?;
                black_box(pool_ref.get().aum_usd());
                black_box(recv_custody.assets.owned());
                black_box(disp_custody.assets.owned());
            }

            Swap2 {
                owner: &accounts[0],
                funding_account: &accounts[1],
                receiving_account: &accounts[2],
                transfer_authority: &accounts[3],
                perpetuals: &accounts[4],
                pool: &accounts[5],
                receiving_custody: &accounts[6],
                receiving_custody_doves_price_account: &accounts[7],
                receiving_custody_pythnet_price_account: &accounts[8],
                receiving_custody_token_account: &accounts[9],
                dispensing_custody: &accounts[10],
                dispensing_custody_doves_price_account: &accounts[11],
                dispensing_custody_pythnet_price_account: &accounts[12],
                dispensing_custody_token_account: &accounts[13],
                token_program: &accounts[14],
                event_authority: &accounts[15],
                program: &accounts[16],
                params: Swap2Params {
                    amount_in,
                    min_amount_out,
                },
            }
            .invoke()
        }
        _ => Err(ProgramError::InvalidInstructionData),
    }
}
