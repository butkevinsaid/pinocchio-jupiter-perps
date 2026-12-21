pub mod custody;
pub mod pool;
pub mod position;
pub mod position_request;

pub use custody::Custody;
pub use pool::{Pool, PoolRef, PoolTail};
pub use position::Position;
pub use position_request::{PositionRequest, PositionRequestHeader, PositionRequestRef};

/// Checks the 8-byte Anchor account discriminator at the start of `data`.
#[inline(always)]
pub(crate) fn check_discriminator(data: &[u8], expected: &[u8; 8]) -> bool {
    data.len() >= 8
        && data[0] == expected[0]
        && data[1] == expected[1]
        && data[2] == expected[2]
        && data[3] == expected[3]
        && data[4] == expected[4]
        && data[5] == expected[5]
        && data[6] == expected[6]
        && data[7] == expected[7]
}
