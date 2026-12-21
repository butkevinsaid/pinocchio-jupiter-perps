use core::mem::{align_of, size_of};
use pinocchio::{
    account_info::{AccountInfo, Ref},
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::{
    error::PerpsError,
    state::check_discriminator,
    types::{RequestChange, RequestType, Side},
    ID,
};

/// Fixed-size `#[repr(C)]` header of a Jupiter Perpetuals `PositionRequest` account
/// (located immediately after the 8-byte Anchor discriminator, before the Borsh `Option` fields).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct PositionRequestHeader {
    pub owner: Pubkey,
    pub pool: Pubkey,
    pub custody: Pubkey,
    pub position: Pubkey,
    pub mint: Pubkey,
    pub open_time: [u8; 8],
    pub update_time: [u8; 8],
    pub size_usd_delta: [u8; 8],
    pub collateral_delta: [u8; 8],
    pub request_change: u8,
    pub request_type: u8,
    pub side: u8,
}

const _: () = assert!(size_of::<PositionRequestHeader>() == 195);
const _: () = assert!(align_of::<PositionRequestHeader>() == 1);

impl PositionRequestHeader {
    #[inline(always)]
    pub const fn open_time(&self) -> i64 {
        i64::from_le_bytes(self.open_time)
    }
    #[inline(always)]
    pub const fn update_time(&self) -> i64 {
        i64::from_le_bytes(self.update_time)
    }
    #[inline(always)]
    pub const fn size_usd_delta(&self) -> u64 {
        u64::from_le_bytes(self.size_usd_delta)
    }
    #[inline(always)]
    pub const fn collateral_delta(&self) -> u64 {
        u64::from_le_bytes(self.collateral_delta)
    }
    #[inline(always)]
    pub const fn request_change(&self) -> Result<RequestChange, PerpsError> {
        RequestChange::from_u8(self.request_change)
    }
    #[inline(always)]
    pub const fn request_type(&self) -> Result<RequestType, PerpsError> {
        RequestType::from_u8(self.request_type)
    }
    #[inline(always)]
    pub const fn side(&self) -> Result<Side, PerpsError> {
        Side::from_u8(self.side)
    }
}

/// Zero-copy view over a Jupiter Perpetuals `PositionRequest` account.
///
/// The 195-byte fixed prefix is cast zero-copy as `&'a PositionRequestHeader`; the trailing
/// Borsh `Option<T>` fields are decoded in a single bounds-checked pass with zero heap allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PositionRequest<'a> {
    pub header: &'a PositionRequestHeader,
    pub price_slippage: Option<u64>,
    pub jupiter_minimum_out: Option<u64>,
    pub pre_swap_amount: Option<u64>,
    pub trigger_price: Option<u64>,
    pub trigger_above_threshold: Option<bool>,
    pub entire_position: Option<bool>,
    pub executed: bool,
    pub counter: u64,
    pub bump: u8,
    pub referral: Option<&'a Pubkey>,
}

#[inline(always)]
fn read_bool(data: &[u8], offset: &mut usize) -> Result<bool, PerpsError> {
    if *offset >= data.len() {
        return Err(PerpsError::AccountDataTooSmall);
    }
    let b = data[*offset];
    *offset += 1;
    match b {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(PerpsError::InvalidBoolOrOptionTag),
    }
}

#[inline(always)]
fn read_opt_u64(data: &[u8], offset: &mut usize) -> Result<Option<u64>, PerpsError> {
    let is_some = read_bool(data, offset)?;
    if !is_some {
        return Ok(None);
    }
    let end = *offset + 8;
    if end > data.len() {
        return Err(PerpsError::AccountDataTooSmall);
    }
    let val = u64::from_le_bytes([
        data[*offset],
        data[*offset + 1],
        data[*offset + 2],
        data[*offset + 3],
        data[*offset + 4],
        data[*offset + 5],
        data[*offset + 6],
        data[*offset + 7],
    ]);
    *offset = end;
    Ok(Some(val))
}

#[inline(always)]
fn read_opt_bool(data: &[u8], offset: &mut usize) -> Result<Option<bool>, PerpsError> {
    let is_some = read_bool(data, offset)?;
    if !is_some {
        return Ok(None);
    }
    Ok(Some(read_bool(data, offset)?))
}

#[inline(always)]
fn read_opt_pubkey<'a>(
    data: &'a [u8],
    offset: &mut usize,
) -> Result<Option<&'a Pubkey>, PerpsError> {
    let is_some = read_bool(data, offset)?;
    if !is_some {
        return Ok(None);
    }
    let end = *offset + 32;
    if end > data.len() {
        return Err(PerpsError::AccountDataTooSmall);
    }
    // SAFETY: `Pubkey` is `[u8; 32]` (alignment 1) and `end <= data.len()`.
    let pk = unsafe { &*(data.as_ptr().add(*offset) as *const Pubkey) };
    *offset = end;
    Ok(Some(pk))
}

impl<'a> PositionRequest<'a> {
    /// Anchor discriminator: `sha256("account:PositionRequest")[..8]`.
    pub const DISCRIMINATOR: [u8; 8] = [12, 38, 250, 199, 46, 154, 32, 216];

    /// Minimum possible byte length (8 disc + 195 header + 6×1 None + 1 executed + 8 counter + 1 bump + 1 None = 220).
    pub const MIN_LEN: usize = 8 + size_of::<PositionRequestHeader>() + 6 + 1 + 8 + 1 + 1;

    /// Parses a `PositionRequest` directly from raw account data (including the 8-byte discriminator).
    #[inline]
    pub fn from_bytes(data: &'a [u8]) -> Result<Self, PerpsError> {
        if data.len() < Self::MIN_LEN {
            return Err(PerpsError::AccountDataTooSmall);
        }
        if !check_discriminator(data, &Self::DISCRIMINATOR) {
            return Err(PerpsError::InvalidDiscriminator);
        }

        // SAFETY: `PositionRequestHeader` is `#[repr(C)]`, align 1, all byte arrays/`u8`.
        let header = unsafe { &*(data.as_ptr().add(8) as *const PositionRequestHeader) };
        let mut offset = 8 + size_of::<PositionRequestHeader>();

        let price_slippage = read_opt_u64(data, &mut offset)?;
        let jupiter_minimum_out = read_opt_u64(data, &mut offset)?;
        let pre_swap_amount = read_opt_u64(data, &mut offset)?;
        let trigger_price = read_opt_u64(data, &mut offset)?;
        let trigger_above_threshold = read_opt_bool(data, &mut offset)?;
        let entire_position = read_opt_bool(data, &mut offset)?;
        let executed = read_bool(data, &mut offset)?;

        if offset + 9 > data.len() {
            return Err(PerpsError::AccountDataTooSmall);
        }
        let counter = u64::from_le_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
            data[offset + 4],
            data[offset + 5],
            data[offset + 6],
            data[offset + 7],
        ]);
        offset += 8;

        let bump = data[offset];
        offset += 1;

        let referral = read_opt_pubkey(data, &mut offset)?;

        Ok(Self {
            header,
            price_slippage,
            jupiter_minimum_out,
            pre_swap_amount,
            trigger_price,
            trigger_above_threshold,
            entire_position,
            executed,
            counter,
            bump,
            referral,
        })
    }

    /// Validates owner and discriminator, returning a zero-copy borrow guard [`PositionRequestRef`].
    #[inline]
    pub fn from_account_info(
        account: &'a AccountInfo,
    ) -> Result<PositionRequestRef<'a>, ProgramError> {
        if account.owner() != &ID {
            return Err(PerpsError::InvalidAccountOwner.into());
        }
        let data = account.try_borrow_data()?;
        let _ = PositionRequest::from_bytes(&data)?;
        Ok(PositionRequestRef { data })
    }
}

/// Borrow guard holding a validated `PositionRequest` account's data slice.
pub struct PositionRequestRef<'a> {
    data: Ref<'a, [u8]>,
}

impl<'a> PositionRequestRef<'a> {
    /// Returns a zero-copy [`PositionRequest`] view borrowing from the guarded account data.
    #[inline(always)]
    pub fn get(&self) -> PositionRequest<'_> {
        // SAFETY: Validated in `PositionRequest::from_account_info` over the same immutable borrow.
        unsafe { PositionRequest::from_bytes(&self.data).unwrap_unchecked() }
    }
}
