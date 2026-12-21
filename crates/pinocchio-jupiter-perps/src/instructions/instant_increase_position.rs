use pinocchio::{
    account_info::AccountInfo,
    cpi::invoke_signed,
    instruction::{AccountMeta, Instruction, Signer},
    ProgramResult,
};

use crate::{instructions::StackWriter, types::Side, ID};

/// Parameters for `instant_increase_position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstantIncreasePositionParams {
    pub size_usd_delta: u64,
    pub collateral_token_delta: Option<u64>,
    pub side: Side,
    pub price_slippage: u64,
    pub request_time: i64,
}

impl InstantIncreasePositionParams {
    /// Anchor discriminator: `sha256("global:instant_increase_position")[..8]`.
    pub const DISCRIMINATOR: [u8; 8] = [164, 126, 68, 182, 223, 166, 64, 183];

    /// Maximum Borsh-encoded instruction data size (with `collateral_token_delta = Some(_)`).
    pub const MAX_DATA_LEN: usize = 8 + 8 + 9 + 1 + 8 + 8;

    /// Encodes discriminator + Borsh parameters into `buf`, returning the exact byte length.
    #[inline]
    pub fn encode(&self, buf: &mut [u8; Self::MAX_DATA_LEN]) -> usize {
        let mut w = StackWriter::new(buf);
        w.write_bytes(&Self::DISCRIMINATOR);
        w.write_u64(self.size_usd_delta);
        w.write_opt_u64(self.collateral_token_delta);
        w.write_u8(self.side as u8);
        w.write_u64(self.price_slippage);
        w.write_i64(self.request_time);
        w.len()
    }
}

/// Raw Pinocchio CPI builder for Jupiter Perpetuals `instant_increase_position`.
pub struct InstantIncreasePosition<'a> {
    pub keeper: &'a AccountInfo,
    pub api_keeper: &'a AccountInfo,
    pub owner: &'a AccountInfo,
    pub funding_account: &'a AccountInfo,
    pub perpetuals: &'a AccountInfo,
    pub pool: &'a AccountInfo,
    pub position: &'a AccountInfo,
    pub custody: &'a AccountInfo,
    pub custody_doves_price_account: &'a AccountInfo,
    pub custody_pythnet_price_account: &'a AccountInfo,
    pub collateral_custody: &'a AccountInfo,
    pub collateral_custody_doves_price_account: &'a AccountInfo,
    pub collateral_custody_pythnet_price_account: &'a AccountInfo,
    pub collateral_custody_token_account: &'a AccountInfo,
    pub token_ledger: Option<&'a AccountInfo>,
    pub referral: Option<&'a AccountInfo>,
    pub token_program: &'a AccountInfo,
    pub system_program: &'a AccountInfo,
    pub event_authority: &'a AccountInfo,
    pub program: &'a AccountInfo,
    pub params: InstantIncreasePositionParams,
}

impl<'a> InstantIncreasePosition<'a> {
    pub const ACCOUNT_COUNT: usize = 20;

    #[inline(always)]
    pub fn invoke(&self) -> ProgramResult {
        self.invoke_signed(&[])
    }

    #[inline]
    pub fn invoke_signed(&self, signers: &[Signer]) -> ProgramResult {
        let token_ledger = self.token_ledger.unwrap_or(self.program);
        let referral = self.referral.unwrap_or(self.program);

        let account_metas: [AccountMeta; 20] = [
            AccountMeta::readonly_signer(self.keeper.key()),
            AccountMeta::readonly_signer(self.api_keeper.key()),
            AccountMeta::writable_signer(self.owner.key()),
            AccountMeta::writable(self.funding_account.key()),
            AccountMeta::readonly(self.perpetuals.key()),
            AccountMeta::writable(self.pool.key()),
            AccountMeta::writable(self.position.key()),
            AccountMeta::writable(self.custody.key()),
            AccountMeta::readonly(self.custody_doves_price_account.key()),
            AccountMeta::readonly(self.custody_pythnet_price_account.key()),
            AccountMeta::writable(self.collateral_custody.key()),
            AccountMeta::readonly(self.collateral_custody_doves_price_account.key()),
            AccountMeta::readonly(self.collateral_custody_pythnet_price_account.key()),
            AccountMeta::writable(self.collateral_custody_token_account.key()),
            AccountMeta::readonly(token_ledger.key()),
            AccountMeta::readonly(referral.key()),
            AccountMeta::readonly(self.token_program.key()),
            AccountMeta::readonly(self.system_program.key()),
            AccountMeta::readonly(self.event_authority.key()),
            AccountMeta::readonly(self.program.key()),
        ];

        let mut data = [0u8; InstantIncreasePositionParams::MAX_DATA_LEN];
        let len = self.params.encode(&mut data);

        let instruction = Instruction {
            program_id: &ID,
            accounts: &account_metas,
            data: &data[..len],
        };

        invoke_signed(
            &instruction,
            &[
                self.keeper,
                self.api_keeper,
                self.owner,
                self.funding_account,
                self.perpetuals,
                self.pool,
                self.position,
                self.custody,
                self.custody_doves_price_account,
                self.custody_pythnet_price_account,
                self.collateral_custody,
                self.collateral_custody_doves_price_account,
                self.collateral_custody_pythnet_price_account,
                self.collateral_custody_token_account,
                token_ledger,
                referral,
                self.token_program,
                self.system_program,
                self.event_authority,
                self.program,
            ],
            signers,
        )
    }
}
