use core::mem::{align_of, size_of};
use pinocchio::{
    account_info::{AccountInfo, Ref},
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::{
    error::PerpsError,
    state::check_discriminator,
    types::{Fees, Limit, PoolApr, Secp256k1Pubkey},
    ID,
};

/// Fixed-size `#[repr(C)]` tail of the Jupiter Perpetuals `Pool` account, located
/// immediately after the Borsh-encoded `name: String` and `custodies: Vec<Pubkey>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct PoolTail {
    pub aum_usd: [u8; 16],
    pub limit: Limit,
    pub fees: Fees,
    pub pool_apr: PoolApr,
    pub max_request_execution_sec: [u8; 8],
    pub bump: u8,
    pub lp_token_bump: u8,
    pub inception_time: [u8; 8],
    pub parameter_update_oracle: Secp256k1Pubkey,
    pub aum_usd_updated_at: [u8; 8],
}

const _: () = assert!(size_of::<PoolTail>() == 211);
const _: () = assert!(align_of::<PoolTail>() == 1);

impl PoolTail {
    #[inline(always)]
    pub const fn aum_usd(&self) -> u128 {
        u128::from_le_bytes(self.aum_usd)
    }

    #[inline(always)]
    pub const fn max_request_execution_sec(&self) -> i64 {
        i64::from_le_bytes(self.max_request_execution_sec)
    }

    #[inline(always)]
    pub const fn inception_time(&self) -> i64 {
        i64::from_le_bytes(self.inception_time)
    }

    #[inline(always)]
    pub const fn aum_usd_updated_at(&self) -> i64 {
        i64::from_le_bytes(self.aum_usd_updated_at)
    }
}

/// Zero-copy view over a Jupiter Perpetuals `Pool` account.
///
/// Borrows `name`, `custodies`, and the `#[repr(C)]` [`PoolTail`] directly from the
/// account's raw byte slice with zero copies and zero heap allocations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pool<'a> {
    pub name: &'a str,
    pub custodies: &'a [Pubkey],
    pub tail: &'a PoolTail,
}

impl<'a> Pool<'a> {
    /// Anchor discriminator: `sha256("account:Pool")[..8]`.
    pub const DISCRIMINATOR: [u8; 8] = [241, 154, 109, 4, 17, 177, 109, 188];

    /// Minimum possible byte length (8-byte discriminator + empty string + empty vec + `PoolTail`).
    pub const MIN_LEN: usize = 8 + 4 + 4 + size_of::<PoolTail>();

    /// Parses a `Pool` directly from raw account data (including the 8-byte discriminator).
    #[inline]
    pub fn from_bytes(data: &'a [u8]) -> Result<Self, PerpsError> {
        if data.len() < Self::MIN_LEN {
            return Err(PerpsError::AccountDataTooSmall);
        }
        if !check_discriminator(data, &Self::DISCRIMINATOR) {
            return Err(PerpsError::InvalidDiscriminator);
        }

        let mut offset = 8usize;

        // name: Borsh String (u32 LE len + UTF-8 bytes)
        let name_len = u32::from_le_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        offset += 4;

        let name_end = offset.checked_add(name_len).ok_or(PerpsError::LengthOverflow)?;
        if name_end.checked_add(4).ok_or(PerpsError::LengthOverflow)? > data.len() {
            return Err(PerpsError::AccountDataTooSmall);
        }
        let name = core::str::from_utf8(&data[offset..name_end])
            .map_err(|_| PerpsError::InvalidUtf8)?;
        offset = name_end;

        // custodies: Borsh Vec<Pubkey> (u32 LE count + count * 32 bytes)
        let custodies_len = u32::from_le_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        offset += 4;

        let custodies_bytes = custodies_len
            .checked_mul(32)
            .ok_or(PerpsError::LengthOverflow)?;
        let custodies_end = offset
            .checked_add(custodies_bytes)
            .ok_or(PerpsError::LengthOverflow)?;
        let tail_end = custodies_end
            .checked_add(size_of::<PoolTail>())
            .ok_or(PerpsError::LengthOverflow)?;
        if tail_end > data.len() {
            return Err(PerpsError::AccountDataTooSmall);
        }

        // SAFETY:
        // - `Pubkey` is `[u8; 32]`, which has alignment 1 and no invalid bit patterns.
        // - `custodies_end <= data.len()` guarantees `custodies_len * 32` bytes are in bounds.
        let custodies = unsafe {
            core::slice::from_raw_parts(data.as_ptr().add(offset) as *const Pubkey, custodies_len)
        };

        // SAFETY:
        // - `PoolTail` is `#[repr(C)]` with `align_of::<PoolTail>() == 1` and consists solely
        //   of byte arrays / `u8`, so every bit pattern is valid.
        // - `tail_end <= data.len()` guarantees `size_of::<PoolTail>()` bytes are in bounds.
        let tail = unsafe { &*(data.as_ptr().add(custodies_end) as *const PoolTail) };

        Ok(Self {
            name,
            custodies,
            tail,
        })
    }

    /// Validates owner (`PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu`), borrows account data,
    /// and validates the `Pool` layout, returning a zero-copy borrow guard [`PoolRef`].
    #[inline]
    pub fn from_account_info(account: &'a AccountInfo) -> Result<PoolRef<'a>, ProgramError> {
        if account.owner() != &ID {
            return Err(PerpsError::InvalidAccountOwner.into());
        }
        let data = account.try_borrow_data()?;
        let _ = Pool::from_bytes(&data)?;
        Ok(PoolRef { data })
    }

    #[inline(always)]
    pub const fn aum_usd(&self) -> u128 {
        self.tail.aum_usd()
    }

    #[inline(always)]
    pub const fn bump(&self) -> u8 {
        self.tail.bump
    }

    #[inline(always)]
    pub const fn lp_token_bump(&self) -> u8 {
        self.tail.lp_token_bump
    }
}

/// Borrow guard holding a validated `Pool` account's data slice.
pub struct PoolRef<'a> {
    data: Ref<'a, [u8]>,
}

impl<'a> PoolRef<'a> {
    /// Returns a zero-copy [`Pool`] view borrowing from the guarded account data.
    #[inline(always)]
    pub fn get(&self) -> Pool<'_> {
        // SAFETY: Validated in `Pool::from_account_info` over the same immutable borrow.
        unsafe { Pool::from_bytes(&self.data).unwrap_unchecked() }
    }
}
