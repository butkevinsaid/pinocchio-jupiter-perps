use core::mem::{align_of, size_of};
use pinocchio::{
    account_info::{AccountInfo, Ref},
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::{
    error::PerpsError,
    state::check_discriminator,
    types::{
        Assets, BorrowLendParams, FundingRateState, JumpRateState, OracleParams, Permissions,
        PriceImpactBuffer, PricingParams,
    },
    ID,
};

/// Zero-copy `#[repr(C)]` layout for a Jupiter Perpetuals `Custody` account (body after the
/// 8-byte Anchor discriminator).
///
/// Alignment is 1 and there is zero compiler padding, making direct pointer casting from any
/// `&[u8]` slice completely sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Custody {
    pub pool: Pubkey,
    pub mint: Pubkey,
    pub token_account: Pubkey,
    pub decimals: u8,
    pub is_stable: u8,
    pub oracle: OracleParams,
    pub pricing: PricingParams,
    pub permissions: Permissions,
    pub target_ratio_bps: [u8; 8],
    pub assets: Assets,
    pub funding_rate_state: FundingRateState,
    pub bump: u8,
    pub token_account_bump: u8,
    pub increase_position_bps: [u8; 8],
    pub decrease_position_bps: [u8; 8],
    pub max_position_size_usd: [u8; 8],
    pub doves_oracle: Pubkey,
    pub jump_rate_state: JumpRateState,
    pub doves_ag_oracle: Pubkey,
    pub price_impact_buffer: PriceImpactBuffer,
    pub borrow_lend_parameters: BorrowLendParams,
    pub borrows_funding_rate_state: FundingRateState,
    pub debt: [u8; 16],
    pub borrow_lend_interests_accured: [u8; 16],
    pub borrow_limit_in_token_amount: [u8; 8],
    pub min_interest_fee_bps: [u8; 8],
    pub min_interest_fee_grace_period_seconds: [u8; 8],
}

const _: () = assert!(size_of::<Custody>() == 1052);
const _: () = assert!(align_of::<Custody>() == 1);

impl Custody {
    /// Anchor discriminator: `sha256("account:Custody")[..8]`.
    pub const DISCRIMINATOR: [u8; 8] = [1, 184, 48, 81, 93, 131, 63, 145];

    /// Minimum byte length including the 8-byte discriminator (`8 + 1052 = 1060`).
    /// On mainnet, Jupiter Perps allocates `Custody` accounts at 2000 bytes with trailing padding.
    pub const MIN_LEN: usize = 8 + size_of::<Self>();

    /// Zero-copy cast from raw account data (including the 8-byte discriminator).
    #[inline(always)]
    pub fn from_bytes(data: &[u8]) -> Result<&Self, PerpsError> {
        if data.len() < Self::MIN_LEN {
            return Err(PerpsError::AccountDataTooSmall);
        }
        if !check_discriminator(data, &Self::DISCRIMINATOR) {
            return Err(PerpsError::InvalidDiscriminator);
        }
        // SAFETY:
        // - `Custody` is `#[repr(C)]` with `align_of::<Custody>() == 1`.
        // - Every field is a byte array or `u8`, so all bit patterns are valid.
        // - `data.len() >= 8 + size_of::<Self>()` guarantees valid bounds.
        Ok(unsafe { &*(data.as_ptr().add(8) as *const Self) })
    }

    /// Validates owner and discriminator, returning a zero-copy `Ref<&Custody>`.
    #[inline]
    pub fn from_account_info(account: &AccountInfo) -> Result<Ref<'_, Self>, ProgramError> {
        if account.owner() != &ID {
            return Err(PerpsError::InvalidAccountOwner.into());
        }
        let data = account.try_borrow_data()?;
        let _ = Self::from_bytes(&data)?;
        Ok(Ref::map(data, |bytes| unsafe {
            Self::from_bytes(bytes).unwrap_unchecked()
        }))
    }

    #[inline(always)]
    pub const fn is_stable(&self) -> bool {
        self.is_stable != 0
    }

    #[inline(always)]
    pub const fn target_ratio_bps(&self) -> u64 {
        u64::from_le_bytes(self.target_ratio_bps)
    }

    #[inline(always)]
    pub const fn increase_position_bps(&self) -> u64 {
        u64::from_le_bytes(self.increase_position_bps)
    }

    #[inline(always)]
    pub const fn decrease_position_bps(&self) -> u64 {
        u64::from_le_bytes(self.decrease_position_bps)
    }

    #[inline(always)]
    pub const fn max_position_size_usd(&self) -> u64 {
        u64::from_le_bytes(self.max_position_size_usd)
    }

    #[inline(always)]
    pub const fn debt(&self) -> u128 {
        u128::from_le_bytes(self.debt)
    }

    #[inline(always)]
    pub const fn borrow_lend_interests_accured(&self) -> u128 {
        u128::from_le_bytes(self.borrow_lend_interests_accured)
    }

    #[inline(always)]
    pub const fn borrow_limit_in_token_amount(&self) -> u64 {
        u64::from_le_bytes(self.borrow_limit_in_token_amount)
    }

    #[inline(always)]
    pub const fn min_interest_fee_bps(&self) -> u64 {
        u64::from_le_bytes(self.min_interest_fee_bps)
    }

    #[inline(always)]
    pub const fn min_interest_fee_grace_period_seconds(&self) -> u64 {
        u64::from_le_bytes(self.min_interest_fee_grace_period_seconds)
    }
}
