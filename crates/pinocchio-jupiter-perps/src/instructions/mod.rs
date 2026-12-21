pub mod add_liquidity2;
pub mod create_increase_position_market_request;
pub mod instant_increase_position;
pub mod remove_liquidity2;
pub mod swap2;

pub use add_liquidity2::{AddLiquidity2, AddLiquidity2Params};
pub use create_increase_position_market_request::{
    CreateIncreasePositionMarketRequest, CreateIncreasePositionMarketRequestParams,
};
pub use instant_increase_position::{InstantIncreasePosition, InstantIncreasePositionParams};
pub use remove_liquidity2::{RemoveLiquidity2, RemoveLiquidity2Params};
pub use swap2::{Swap2, Swap2Params};

/// Minimal zero-allocation stack writer for Borsh-encoded instruction payloads.
pub(crate) struct StackWriter<'a> {
    buf: &'a mut [u8],
    offset: usize,
}

impl<'a> StackWriter<'a> {
    #[inline(always)]
    pub const fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, offset: 0 }
    }

    #[inline(always)]
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        let end = self.offset + bytes.len();
        self.buf[self.offset..end].copy_from_slice(bytes);
        self.offset = end;
    }

    #[inline(always)]
    pub fn write_u8(&mut self, v: u8) {
        self.buf[self.offset] = v;
        self.offset += 1;
    }

    #[inline(always)]
    pub fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    #[inline(always)]
    pub fn write_i64(&mut self, v: i64) {
        self.write_bytes(&v.to_le_bytes());
    }

    #[inline(always)]
    pub fn write_opt_u64(&mut self, v: Option<u64>) {
        match v {
            None => self.write_u8(0),
            Some(x) => {
                self.write_u8(1);
                self.write_u64(x);
            }
        }
    }

    #[inline(always)]
    pub const fn len(&self) -> usize {
        self.offset
    }
}
