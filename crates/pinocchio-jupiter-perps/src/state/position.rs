use core::mem::{align_of, size_of};
use pinocchio::{
    account_info::{AccountInfo, Ref},
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::{error::PerpsError, state::check_discriminator, types::Side, ID};

/// Zero-copy `#[repr(C)]` layout for a Jupiter Perpetuals `Position` account (body after the
/// 8-byte Anchor discriminator).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Position {
    pub owner: Pubkey,
    pub pool: Pubkey,
    pub custody: Pubkey,
    pub collateral_custody: Pubkey,
    pub open_time: [u8; 8],
    pub update_time: [u8; 8],
    pub side: u8,
    pub price: [u8; 8],
    pub size_usd: [u8; 8],
    pub collateral_usd: [u8; 8],
    pub realised_pnl_usd: [u8; 8],
    pub cumulative_interest_snapshot: [u8; 16],
    pub locked_amount: [u8; 8],
    pub bump: u8,
}

const _: () = assert!(size_of::<Position>() == 202);
const _: () = assert!(align_of::<Position>() == 1);

impl Position {
    /// Anchor discriminator: `sha256("account:Position")[..8]`.
    pub const DISCRIMINATOR: [u8; 8] = [170, 188, 143, 228, 122, 64, 247, 208];

    /// Minimum byte length including the 8-byte discriminator (`8 + 202 = 210`).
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
        // - `Position` is `#[repr(C)]` with `align_of::<Position>() == 1`.
        // - Every field is a byte array or `u8`, so all bit patterns are valid.
        // - `data.len() >= 8 + size_of::<Self>()` guarantees valid bounds.
        Ok(unsafe { &*(data.as_ptr().add(8) as *const Self) })
    }

    /// Validates owner and discriminator, returning a zero-copy `Ref<Position>`.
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
    pub const fn open_time(&self) -> i64 {
        i64::from_le_bytes(self.open_time)
    }

    #[inline(always)]
    pub const fn update_time(&self) -> i64 {
        i64::from_le_bytes(self.update_time)
    }

    #[inline(always)]
    pub const fn side(&self) -> Result<Side, PerpsError> {
        Side::from_u8(self.side)
    }

    #[inline(always)]
    pub const fn price(&self) -> u64 {
        u64::from_le_bytes(self.price)
    }

    #[inline(always)]
    pub const fn size_usd(&self) -> u64 {
        u64::from_le_bytes(self.size_usd)
    }

    #[inline(always)]
    pub const fn collateral_usd(&self) -> u64 {
        u64::from_le_bytes(self.collateral_usd)
    }

    #[inline(always)]
    pub const fn realised_pnl_usd(&self) -> i64 {
        i64::from_le_bytes(self.realised_pnl_usd)
    }

    #[inline(always)]
    pub const fn cumulative_interest_snapshot(&self) -> u128 {
        u128::from_le_bytes(self.cumulative_interest_snapshot)
    }

    #[inline(always)]
    pub const fn locked_amount(&self) -> u64 {
        u64::from_le_bytes(self.locked_amount)
    }
}
