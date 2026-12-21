use pinocchio::pubkey::Pubkey;

use crate::error::PerpsError;

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Side {
    None = 0,
    Long = 1,
    Short = 2,
}

impl Side {
    #[inline(always)]
    pub const fn from_u8(v: u8) -> Result<Self, PerpsError> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Long),
            2 => Ok(Self::Short),
            _ => Err(PerpsError::InvalidEnumVariant),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OracleType {
    None = 0,
    Test = 1,
    Pyth = 2,
}

impl OracleType {
    #[inline(always)]
    pub const fn from_u8(v: u8) -> Result<Self, PerpsError> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Test),
            2 => Ok(Self::Pyth),
            _ => Err(PerpsError::InvalidEnumVariant),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RequestChange {
    None = 0,
    Increase = 1,
    Decrease = 2,
}

impl RequestChange {
    #[inline(always)]
    pub const fn from_u8(v: u8) -> Result<Self, PerpsError> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Increase),
            2 => Ok(Self::Decrease),
            _ => Err(PerpsError::InvalidEnumVariant),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RequestType {
    Market = 0,
    Trigger = 1,
}

impl RequestType {
    #[inline(always)]
    pub const fn from_u8(v: u8) -> Result<Self, PerpsError> {
        match v {
            0 => Ok(Self::Market),
            1 => Ok(Self::Trigger),
            _ => Err(PerpsError::InvalidEnumVariant),
        }
    }
}

// ---------------------------------------------------------------------------
// Zero-copy #[repr(C)] nested structs (align_of == 1, zero padding)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Limit {
    pub max_aum_usd: [u8; 16],
    pub token_weightage_buffer_bps: [u8; 16],
    pub buffer: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<Limit>() == 40);
const _: () = assert!(core::mem::align_of::<Limit>() == 1);

impl Limit {
    #[inline(always)]
    pub const fn max_aum_usd(&self) -> u128 {
        u128::from_le_bytes(self.max_aum_usd)
    }

    #[inline(always)]
    pub const fn token_weightage_buffer_bps(&self) -> u128 {
        u128::from_le_bytes(self.token_weightage_buffer_bps)
    }

    #[inline(always)]
    pub const fn buffer(&self) -> u64 {
        u64::from_le_bytes(self.buffer)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Fees {
    pub swap_multiplier: [u8; 8],
    pub stable_swap_multiplier: [u8; 8],
    pub add_remove_liquidity_bps: [u8; 8],
    pub swap_bps: [u8; 8],
    pub tax_bps: [u8; 8],
    pub stable_swap_bps: [u8; 8],
    pub stable_swap_tax_bps: [u8; 8],
    pub liquidation_reward_bps: [u8; 8],
    pub protocol_share_bps: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<Fees>() == 72);
const _: () = assert!(core::mem::align_of::<Fees>() == 1);

impl Fees {
    #[inline(always)]
    pub const fn swap_multiplier(&self) -> u64 {
        u64::from_le_bytes(self.swap_multiplier)
    }
    #[inline(always)]
    pub const fn stable_swap_multiplier(&self) -> u64 {
        u64::from_le_bytes(self.stable_swap_multiplier)
    }
    #[inline(always)]
    pub const fn add_remove_liquidity_bps(&self) -> u64 {
        u64::from_le_bytes(self.add_remove_liquidity_bps)
    }
    #[inline(always)]
    pub const fn swap_bps(&self) -> u64 {
        u64::from_le_bytes(self.swap_bps)
    }
    #[inline(always)]
    pub const fn tax_bps(&self) -> u64 {
        u64::from_le_bytes(self.tax_bps)
    }
    #[inline(always)]
    pub const fn stable_swap_bps(&self) -> u64 {
        u64::from_le_bytes(self.stable_swap_bps)
    }
    #[inline(always)]
    pub const fn stable_swap_tax_bps(&self) -> u64 {
        u64::from_le_bytes(self.stable_swap_tax_bps)
    }
    #[inline(always)]
    pub const fn liquidation_reward_bps(&self) -> u64 {
        u64::from_le_bytes(self.liquidation_reward_bps)
    }
    #[inline(always)]
    pub const fn protocol_share_bps(&self) -> u64 {
        u64::from_le_bytes(self.protocol_share_bps)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct PoolApr {
    pub last_updated: [u8; 8],
    pub fee_apr_bps: [u8; 8],
    pub realized_fee_usd: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<PoolApr>() == 24);
const _: () = assert!(core::mem::align_of::<PoolApr>() == 1);

impl PoolApr {
    #[inline(always)]
    pub const fn last_updated(&self) -> i64 {
        i64::from_le_bytes(self.last_updated)
    }
    #[inline(always)]
    pub const fn fee_apr_bps(&self) -> u64 {
        u64::from_le_bytes(self.fee_apr_bps)
    }
    #[inline(always)]
    pub const fn realized_fee_usd(&self) -> u64 {
        u64::from_le_bytes(self.realized_fee_usd)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Secp256k1Pubkey {
    pub prefix: u8,
    pub key: [u8; 32],
}

const _: () = assert!(core::mem::size_of::<Secp256k1Pubkey>() == 33);
const _: () = assert!(core::mem::align_of::<Secp256k1Pubkey>() == 1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct OracleParams {
    pub oracle_account: Pubkey,
    pub oracle_type: u8,
    pub buffer: [u8; 8],
    pub max_price_age_sec: [u8; 4],
}

const _: () = assert!(core::mem::size_of::<OracleParams>() == 45);
const _: () = assert!(core::mem::align_of::<OracleParams>() == 1);

impl OracleParams {
    #[inline(always)]
    pub const fn oracle_account(&self) -> &Pubkey {
        &self.oracle_account
    }
    #[inline(always)]
    pub const fn oracle_type(&self) -> Result<OracleType, PerpsError> {
        OracleType::from_u8(self.oracle_type)
    }
    #[inline(always)]
    pub const fn buffer(&self) -> u64 {
        u64::from_le_bytes(self.buffer)
    }
    #[inline(always)]
    pub const fn max_price_age_sec(&self) -> u32 {
        u32::from_le_bytes(self.max_price_age_sec)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct PricingParams {
    pub trade_impact_fee_scalar: [u8; 8],
    pub buffer: [u8; 8],
    pub swap_spread: [u8; 8],
    pub max_leverage: [u8; 8],
    pub max_global_long_sizes: [u8; 8],
    pub max_global_short_sizes: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<PricingParams>() == 48);
const _: () = assert!(core::mem::align_of::<PricingParams>() == 1);

impl PricingParams {
    #[inline(always)]
    pub const fn trade_impact_fee_scalar(&self) -> u64 {
        u64::from_le_bytes(self.trade_impact_fee_scalar)
    }
    #[inline(always)]
    pub const fn buffer(&self) -> u64 {
        u64::from_le_bytes(self.buffer)
    }
    #[inline(always)]
    pub const fn swap_spread(&self) -> u64 {
        u64::from_le_bytes(self.swap_spread)
    }
    #[inline(always)]
    pub const fn max_leverage(&self) -> u64 {
        u64::from_le_bytes(self.max_leverage)
    }
    #[inline(always)]
    pub const fn max_global_long_sizes(&self) -> u64 {
        u64::from_le_bytes(self.max_global_long_sizes)
    }
    #[inline(always)]
    pub const fn max_global_short_sizes(&self) -> u64 {
        u64::from_le_bytes(self.max_global_short_sizes)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Permissions {
    pub allow_swap: u8,
    pub allow_add_liquidity: u8,
    pub allow_remove_liquidity: u8,
    pub allow_increase_position: u8,
    pub allow_decrease_position: u8,
    pub allow_collateral_withdrawal: u8,
    pub allow_liquidate_position: u8,
}

const _: () = assert!(core::mem::size_of::<Permissions>() == 7);
const _: () = assert!(core::mem::align_of::<Permissions>() == 1);

impl Permissions {
    #[inline(always)]
    pub const fn allow_swap(&self) -> bool {
        self.allow_swap != 0
    }
    #[inline(always)]
    pub const fn allow_add_liquidity(&self) -> bool {
        self.allow_add_liquidity != 0
    }
    #[inline(always)]
    pub const fn allow_remove_liquidity(&self) -> bool {
        self.allow_remove_liquidity != 0
    }
    #[inline(always)]
    pub const fn allow_increase_position(&self) -> bool {
        self.allow_increase_position != 0
    }
    #[inline(always)]
    pub const fn allow_decrease_position(&self) -> bool {
        self.allow_decrease_position != 0
    }
    #[inline(always)]
    pub const fn allow_collateral_withdrawal(&self) -> bool {
        self.allow_collateral_withdrawal != 0
    }
    #[inline(always)]
    pub const fn allow_liquidate_position(&self) -> bool {
        self.allow_liquidate_position != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Assets {
    pub fees_reserves: [u8; 8],
    pub owned: [u8; 8],
    pub locked: [u8; 8],
    pub guaranteed_usd: [u8; 8],
    pub global_short_sizes: [u8; 8],
    pub global_short_average_prices: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<Assets>() == 48);
const _: () = assert!(core::mem::align_of::<Assets>() == 1);

impl Assets {
    #[inline(always)]
    pub const fn fees_reserves(&self) -> u64 {
        u64::from_le_bytes(self.fees_reserves)
    }
    #[inline(always)]
    pub const fn owned(&self) -> u64 {
        u64::from_le_bytes(self.owned)
    }
    #[inline(always)]
    pub const fn locked(&self) -> u64 {
        u64::from_le_bytes(self.locked)
    }
    #[inline(always)]
    pub const fn guaranteed_usd(&self) -> u64 {
        u64::from_le_bytes(self.guaranteed_usd)
    }
    #[inline(always)]
    pub const fn global_short_sizes(&self) -> u64 {
        u64::from_le_bytes(self.global_short_sizes)
    }
    #[inline(always)]
    pub const fn global_short_average_prices(&self) -> u64 {
        u64::from_le_bytes(self.global_short_average_prices)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct FundingRateState {
    pub cumulative_interest_rate: [u8; 16],
    pub last_update: [u8; 8],
    pub hourly_funding_dbps: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<FundingRateState>() == 32);
const _: () = assert!(core::mem::align_of::<FundingRateState>() == 1);

impl FundingRateState {
    #[inline(always)]
    pub const fn cumulative_interest_rate(&self) -> u128 {
        u128::from_le_bytes(self.cumulative_interest_rate)
    }
    #[inline(always)]
    pub const fn last_update(&self) -> i64 {
        i64::from_le_bytes(self.last_update)
    }
    #[inline(always)]
    pub const fn hourly_funding_dbps(&self) -> u64 {
        u64::from_le_bytes(self.hourly_funding_dbps)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct JumpRateState {
    pub min_rate_bps: [u8; 8],
    pub max_rate_bps: [u8; 8],
    pub target_rate_bps: [u8; 8],
    pub target_utilization_rate: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<JumpRateState>() == 32);
const _: () = assert!(core::mem::align_of::<JumpRateState>() == 1);

impl JumpRateState {
    #[inline(always)]
    pub const fn min_rate_bps(&self) -> u64 {
        u64::from_le_bytes(self.min_rate_bps)
    }
    #[inline(always)]
    pub const fn max_rate_bps(&self) -> u64 {
        u64::from_le_bytes(self.max_rate_bps)
    }
    #[inline(always)]
    pub const fn target_rate_bps(&self) -> u64 {
        u64::from_le_bytes(self.target_rate_bps)
    }
    #[inline(always)]
    pub const fn target_utilization_rate(&self) -> u64 {
        u64::from_le_bytes(self.target_utilization_rate)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct PriceImpactBuffer {
    pub open_interest: [[u8; 8]; 60],
    pub last_updated: [u8; 8],
    pub fee_factor: [u8; 8],
    pub exponent: [u8; 4],
    pub delta_imbalance_threshold_decimal: [u8; 8],
    pub max_fee_bps: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<PriceImpactBuffer>() == 516);
const _: () = assert!(core::mem::align_of::<PriceImpactBuffer>() == 1);

impl PriceImpactBuffer {
    #[inline(always)]
    pub const fn open_interest_at(&self, index: usize) -> i64 {
        i64::from_le_bytes(self.open_interest[index])
    }
    #[inline(always)]
    pub const fn last_updated(&self) -> i64 {
        i64::from_le_bytes(self.last_updated)
    }
    #[inline(always)]
    pub const fn fee_factor(&self) -> u64 {
        u64::from_le_bytes(self.fee_factor)
    }
    #[inline(always)]
    pub const fn exponent(&self) -> f32 {
        f32::from_le_bytes(self.exponent)
    }
    #[inline(always)]
    pub const fn delta_imbalance_threshold_decimal(&self) -> u64 {
        u64::from_le_bytes(self.delta_imbalance_threshold_decimal)
    }
    #[inline(always)]
    pub const fn max_fee_bps(&self) -> u64 {
        u64::from_le_bytes(self.max_fee_bps)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct BorrowLendParams {
    pub borrows_limit_in_bps: [u8; 8],
    pub maintainance_margin_bps: [u8; 8],
    pub protocol_fee_bps: [u8; 8],
    pub liquidation_margin: [u8; 8],
    pub liquidation_fee_bps: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<BorrowLendParams>() == 40);
const _: () = assert!(core::mem::align_of::<BorrowLendParams>() == 1);

impl BorrowLendParams {
    #[inline(always)]
    pub const fn borrows_limit_in_bps(&self) -> u64 {
        u64::from_le_bytes(self.borrows_limit_in_bps)
    }
    #[inline(always)]
    pub const fn maintainance_margin_bps(&self) -> u64 {
        u64::from_le_bytes(self.maintainance_margin_bps)
    }
    #[inline(always)]
    pub const fn protocol_fee_bps(&self) -> u64 {
        u64::from_le_bytes(self.protocol_fee_bps)
    }
    #[inline(always)]
    pub const fn liquidation_margin(&self) -> u64 {
        u64::from_le_bytes(self.liquidation_margin)
    }
    #[inline(always)]
    pub const fn liquidation_fee_bps(&self) -> u64 {
        u64::from_le_bytes(self.liquidation_fee_bps)
    }
}
