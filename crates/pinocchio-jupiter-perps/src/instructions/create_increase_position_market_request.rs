use pinocchio::{
    account_info::AccountInfo,
    cpi::invoke_signed,
    instruction::{AccountMeta, Instruction, Signer},
    ProgramResult,
};

use crate::{instructions::StackWriter, types::Side, ID};

/// Parameters for `create_increase_position_market_request`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreateIncreasePositionMarketRequestParams {
    pub size_usd_delta: u64,
    pub collateral_token_delta: u64,
    pub side: Side,
    pub price_slippage: u64,
    pub jupiter_minimum_out: Option<u64>,
    pub counter: u64,
}

impl CreateIncreasePositionMarketRequestParams {
    /// Anchor discriminator: `sha256("global:create_increase_position_market_request")[..8]`.
    pub const DISCRIMINATOR: [u8; 8] = [184, 85, 199, 24, 105, 171, 156, 56];

    /// Maximum Borsh-encoded instruction data size (with `jupiter_minimum_out = Some(_)`).
    pub const MAX_DATA_LEN: usize = 8 + 8 + 8 + 1 + 8 + 9 + 8;

    /// Encodes discriminator + Borsh parameters into `buf`, returning the exact byte length.
    #[inline]
    pub fn encode(&self, buf: &mut [u8; Self::MAX_DATA_LEN]) -> usize {
        let mut w = StackWriter::new(buf);
        w.write_bytes(&Self::DISCRIMINATOR);
        w.write_u64(self.size_usd_delta);
        w.write_u64(self.collateral_token_delta);
        w.write_u8(self.side as u8);
        w.write_u64(self.price_slippage);
        w.write_opt_u64(self.jupiter_minimum_out);
        w.write_u64(self.counter);
        w.len()
    }
}

/// Raw Pinocchio CPI builder for Jupiter Perpetuals `create_increase_position_market_request`.
pub struct CreateIncreasePositionMarketRequest<'a> {
    pub owner: &'a AccountInfo,
    pub funding_account: &'a AccountInfo,
    pub perpetuals: &'a AccountInfo,
    pub pool: &'a AccountInfo,
    pub position: &'a AccountInfo,
    pub position_request: &'a AccountInfo,
    pub position_request_ata: &'a AccountInfo,
    pub custody: &'a AccountInfo,
    pub collateral_custody: &'a AccountInfo,
    pub input_mint: &'a AccountInfo,
    pub referral: Option<&'a AccountInfo>,
    pub token_program: &'a AccountInfo,
    pub associated_token_program: &'a AccountInfo,
    pub system_program: &'a AccountInfo,
    pub event_authority: &'a AccountInfo,
    pub program: &'a AccountInfo,
    pub params: CreateIncreasePositionMarketRequestParams,
}

impl<'a> CreateIncreasePositionMarketRequest<'a> {
    pub const ACCOUNT_COUNT: usize = 16;

    #[inline(always)]
    pub fn invoke(&self) -> ProgramResult {
        self.invoke_signed(&[])
    }

    #[inline]
    pub fn invoke_signed(&self, signers: &[Signer]) -> ProgramResult {
        let referral = self.referral.unwrap_or(self.program);

        let account_metas: [AccountMeta; 16] = [
            AccountMeta::writable_signer(self.owner.key()),
            AccountMeta::writable(self.funding_account.key()),
            AccountMeta::readonly(self.perpetuals.key()),
            AccountMeta::readonly(self.pool.key()),
            AccountMeta::writable(self.position.key()),
            AccountMeta::writable(self.position_request.key()),
            AccountMeta::writable(self.position_request_ata.key()),
            AccountMeta::readonly(self.custody.key()),
            AccountMeta::readonly(self.collateral_custody.key()),
            AccountMeta::readonly(self.input_mint.key()),
            AccountMeta::readonly(referral.key()),
            AccountMeta::readonly(self.token_program.key()),
            AccountMeta::readonly(self.associated_token_program.key()),
            AccountMeta::readonly(self.system_program.key()),
            AccountMeta::readonly(self.event_authority.key()),
            AccountMeta::readonly(self.program.key()),
        ];

        let mut data = [0u8; CreateIncreasePositionMarketRequestParams::MAX_DATA_LEN];
        let len = self.params.encode(&mut data);

        let instruction = Instruction {
            program_id: &ID,
            accounts: &account_metas,
            data: &data[..len],
        };

        invoke_signed(
            &instruction,
            &[
                self.owner,
                self.funding_account,
                self.perpetuals,
                self.pool,
                self.position,
                self.position_request,
                self.position_request_ata,
                self.custody,
                self.collateral_custody,
                self.input_mint,
                referral,
                self.token_program,
                self.associated_token_program,
                self.system_program,
                self.event_authority,
                self.program,
            ],
            signers,
        )
    }
}
