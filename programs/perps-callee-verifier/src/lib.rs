//! Minimal SBF callee loaded at `PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu` in Mollusk SVM.
//!
//! Verifies that incoming CPI calls from BOTH the Pinocchio wrapper and the Anchor wrapper
//! arrive with the exact Anchor 8-byte discriminator, exact account count, exact signer/writable
//! flags, and exact Borsh instruction data length.

#![no_std]

use pinocchio::{
    account_info::AccountInfo, no_allocator, nostd_panic_handler, program_entrypoint,
    program_error::ProgramError, pubkey::Pubkey, ProgramResult,
};
use pinocchio_jupiter_perps::{
    AddLiquidity2, AddLiquidity2Params, CreateIncreasePositionMarketRequest,
    CreateIncreasePositionMarketRequestParams, InstantIncreasePosition,
    InstantIncreasePositionParams, RemoveLiquidity2, RemoveLiquidity2Params, Swap2, Swap2Params,
};

program_entrypoint!(process_instruction);
no_allocator!();
nostd_panic_handler!();

#[inline(always)]
fn check_flags(acc: &AccountInfo, writable: bool, signer: bool) -> Result<(), ProgramError> {
    if writable && !acc.is_writable() {
        return Err(ProgramError::Custom(9001));
    }
    if signer && !acc.is_signer() {
        return Err(ProgramError::Custom(9002));
    }
    Ok(())
}

pub fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    data: &[u8],
) -> ProgramResult {
    if data.len() < 8 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let disc: [u8; 8] = [
        data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
    ];

    match disc {
        CreateIncreasePositionMarketRequestParams::DISCRIMINATOR => {
            if accounts.len() != CreateIncreasePositionMarketRequest::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            check_flags(&accounts[0], true, true)?; // owner
            check_flags(&accounts[1], true, false)?; // funding_account
            check_flags(&accounts[4], true, false)?; // position
            check_flags(&accounts[5], true, false)?; // position_request
            check_flags(&accounts[6], true, false)?; // position_request_ata
            // 8 disc + 8 size + 8 collateral + 1 side + 8 slippage + (1|9) jup_min + 8 counter
            if data.len() != 42 && data.len() != 50 {
                return Err(ProgramError::InvalidInstructionData);
            }
            Ok(())
        }
        InstantIncreasePositionParams::DISCRIMINATOR => {
            if accounts.len() != InstantIncreasePosition::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            check_flags(&accounts[0], false, true)?; // keeper
            check_flags(&accounts[1], false, true)?; // api_keeper
            check_flags(&accounts[2], true, true)?; // owner
            check_flags(&accounts[5], true, false)?; // pool
            check_flags(&accounts[6], true, false)?; // position
            check_flags(&accounts[7], true, false)?; // custody
            check_flags(&accounts[10], true, false)?; // collateral_custody
            check_flags(&accounts[13], true, false)?; // collateral_custody_token_account
            // 8 disc + 8 size + (1|9) collateral + 1 side + 8 slippage + 8 request_time
            if data.len() != 34 && data.len() != 42 {
                return Err(ProgramError::InvalidInstructionData);
            }
            Ok(())
        }
        AddLiquidity2Params::DISCRIMINATOR => {
            if accounts.len() != AddLiquidity2::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            check_flags(&accounts[0], false, true)?; // owner
            check_flags(&accounts[1], true, false)?; // funding_account
            check_flags(&accounts[2], true, false)?; // lp_token_account
            check_flags(&accounts[5], true, false)?; // pool
            check_flags(&accounts[6], true, false)?; // custody
            check_flags(&accounts[9], true, false)?; // custody_token_account
            check_flags(&accounts[10], true, false)?; // lp_token_mint
            // 8 disc + 8 token_in + 8 min_lp + (1|9) pre_swap
            if data.len() != 25 && data.len() != 33 {
                return Err(ProgramError::InvalidInstructionData);
            }
            Ok(())
        }
        RemoveLiquidity2Params::DISCRIMINATOR => {
            if accounts.len() != RemoveLiquidity2::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            check_flags(&accounts[0], false, true)?; // owner
            check_flags(&accounts[1], true, false)?; // receiving_account
            check_flags(&accounts[2], true, false)?; // lp_token_account
            check_flags(&accounts[5], true, false)?; // pool
            check_flags(&accounts[6], true, false)?; // custody
            check_flags(&accounts[9], true, false)?; // custody_token_account
            check_flags(&accounts[10], true, false)?; // lp_token_mint
            if data.len() != RemoveLiquidity2Params::MAX_DATA_LEN {
                return Err(ProgramError::InvalidInstructionData);
            }
            Ok(())
        }
        Swap2Params::DISCRIMINATOR => {
            if accounts.len() != Swap2::ACCOUNT_COUNT {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            check_flags(&accounts[0], false, true)?; // owner
            check_flags(&accounts[1], true, false)?; // funding_account
            check_flags(&accounts[2], true, false)?; // receiving_account
            check_flags(&accounts[5], true, false)?; // pool
            check_flags(&accounts[6], true, false)?; // receiving_custody
            check_flags(&accounts[9], true, false)?; // receiving_custody_token_account
            check_flags(&accounts[10], true, false)?; // dispensing_custody
            check_flags(&accounts[13], true, false)?; // dispensing_custody_token_account
            if data.len() != Swap2Params::MAX_DATA_LEN {
                return Err(ProgramError::InvalidInstructionData);
            }
            Ok(())
        }
        // Mock DEX swap leg for atomic arb tests: applies signed i64 delta to accounts[0] SPL amount.
        [b'S', b'I', b'M', b'D', b'E', b'X', b'0', b'1'] => {
            if accounts.is_empty() || data.len() < 16 {
                return Err(ProgramError::InvalidInstructionData);
            }
            let delta = i64::from_le_bytes([
                data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15],
            ]);
            let mut acc_data = accounts[0].try_borrow_mut_data()?;
            if acc_data.len() < 72 {
                return Err(ProgramError::InvalidAccountData);
            }
            let cur = u64::from_le_bytes([
                acc_data[64], acc_data[65], acc_data[66], acc_data[67], acc_data[68], acc_data[69],
                acc_data[70], acc_data[71],
            ]);
            let next = if delta >= 0 {
                cur.checked_add(delta as u64).ok_or(ProgramError::ArithmeticOverflow)?
            } else {
                cur.checked_sub(delta.unsigned_abs()).ok_or(ProgramError::InsufficientFunds)?
            };
            acc_data[64..72].copy_from_slice(&next.to_le_bytes());
            Ok(())
        }
        _ => Err(ProgramError::Custom(9999)),
    }
}
