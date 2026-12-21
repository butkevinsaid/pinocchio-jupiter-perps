//! Zero-dependency, `#![no_std]` Pinocchio interface for the Jupiter Perpetuals program
//! (`PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu`).
//!
//! Provides:
//! - Sound, zero-copy `#[repr(C)]` account parsers (`align_of == 1`, zero padding, zero heap
//!   allocation) for [`Pool`], [`Custody`], [`Position`], and [`PositionRequest`].
//! - Stack-allocated raw CPI builders for:
//!   - [`CreateIncreasePositionMarketRequest`] (`create_increase_position_market_request`)
//!   - [`InstantIncreasePosition`] (`instant_increase_position`)
//!   - [`AddLiquidity2`] (`add_liquidity2`)
//!   - [`RemoveLiquidity2`] (`remove_liquidity2`)
//!   - [`Swap2`] (`swap2`)

#![no_std]

pub mod error;
pub mod instructions;
pub mod state;
pub mod types;

pub use error::PerpsError;
pub use instructions::{
    AddLiquidity2, AddLiquidity2Params, CreateIncreasePositionMarketRequest,
    CreateIncreasePositionMarketRequestParams, InstantIncreasePosition,
    InstantIncreasePositionParams, RemoveLiquidity2, RemoveLiquidity2Params, Swap2, Swap2Params,
};
pub use state::{
    Custody, Pool, PoolRef, PoolTail, Position, PositionRequest, PositionRequestHeader,
    PositionRequestRef,
};
pub use types::{
    Assets, BorrowLendParams, Fees, FundingRateState, JumpRateState, Limit, OracleParams,
    OracleType, Permissions, PoolApr, PriceImpactBuffer, PricingParams, RequestChange, RequestType,
    Secp256k1Pubkey, Side,
};

/// Jupiter Perpetuals Program ID: `PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu`.
pub const ID: pinocchio::pubkey::Pubkey = [
    5, 177, 243, 202, 241, 148, 98, 239, 135, 96, 240, 171, 222, 117, 205, 61, 158, 227, 27, 58,
    50, 198, 32, 232, 148, 18, 46, 156, 155, 129, 69, 250,
];

/// Returns `true` if `id` equals the Jupiter Perpetuals program ID.
#[inline(always)]
pub fn check_id(id: &pinocchio::pubkey::Pubkey) -> bool {
    id == &ID
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{align_of, size_of};

    #[test]
    fn layout_invariants() {
        assert_eq!(size_of::<PoolTail>(), 211);
        assert_eq!(align_of::<PoolTail>(), 1);
        assert_eq!(size_of::<Custody>(), 1052);
        assert_eq!(align_of::<Custody>(), 1);
        assert_eq!(size_of::<Position>(), 202);
        assert_eq!(align_of::<Position>(), 1);
        assert_eq!(size_of::<PositionRequestHeader>(), 195);
        assert_eq!(align_of::<PositionRequestHeader>(), 1);
    }

    #[test]
    fn encode_fixed_instructions() {
        let mut buf = [0u8; Swap2Params::MAX_DATA_LEN];
        let len = Swap2Params {
            amount_in: 1_000_000,
            min_amount_out: 990_000,
        }
        .encode(&mut buf);
        assert_eq!(len, 24);
        assert_eq!(&buf[..8], &Swap2Params::DISCRIMINATOR);
        assert_eq!(&buf[8..16], &1_000_000u64.to_le_bytes());
        assert_eq!(&buf[16..24], &990_000u64.to_le_bytes());

        let mut rbuf = [0u8; RemoveLiquidity2Params::MAX_DATA_LEN];
        let rlen = RemoveLiquidity2Params {
            lp_amount_in: 500,
            min_amount_out: 400,
        }
        .encode(&mut rbuf);
        assert_eq!(rlen, 24);
        assert_eq!(&rbuf[..8], &RemoveLiquidity2Params::DISCRIMINATOR);
    }

    #[test]
    fn encode_optional_instructions() {
        let mut buf = [0u8; AddLiquidity2Params::MAX_DATA_LEN];
        let len_none = AddLiquidity2Params {
            token_amount_in: 100,
            min_lp_amount_out: 50,
            token_amount_pre_swap: None,
        }
        .encode(&mut buf);
        assert_eq!(len_none, 25);
        assert_eq!(buf[24], 0);

        let len_some = AddLiquidity2Params {
            token_amount_in: 100,
            min_lp_amount_out: 50,
            token_amount_pre_swap: Some(77),
        }
        .encode(&mut buf);
        assert_eq!(len_some, 33);
        assert_eq!(buf[24], 1);
        assert_eq!(&buf[25..33], &77u64.to_le_bytes());
    }
}
