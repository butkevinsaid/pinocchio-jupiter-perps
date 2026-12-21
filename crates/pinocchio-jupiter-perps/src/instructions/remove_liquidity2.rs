use pinocchio::{
    account_info::AccountInfo,
    cpi::invoke_signed,
    instruction::{AccountMeta, Instruction, Signer},
    ProgramResult,
};

use crate::{instructions::StackWriter, ID};

/// Parameters for `remove_liquidity2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoveLiquidity2Params {
    pub lp_amount_in: u64,
    pub min_amount_out: u64,
}

impl RemoveLiquidity2Params {
    /// Anchor discriminator: `sha256("global:remove_liquidity2")[..8]`.
    pub const DISCRIMINATOR: [u8; 8] = [230, 215, 82, 127, 241, 101, 227, 146];

    /// Fixed Borsh-encoded instruction data size (`8 + 8 + 8 = 24`).
    pub const MAX_DATA_LEN: usize = 8 + 8 + 8;

    /// Encodes discriminator + Borsh parameters into `buf`, returning the exact byte length.
    #[inline]
    pub fn encode(&self, buf: &mut [u8; Self::MAX_DATA_LEN]) -> usize {
        let mut w = StackWriter::new(buf);
        w.write_bytes(&Self::DISCRIMINATOR);
        w.write_u64(self.lp_amount_in);
        w.write_u64(self.min_amount_out);
        w.len()
    }
}

/// Raw Pinocchio CPI builder for Jupiter Perpetuals `remove_liquidity2`.
pub struct RemoveLiquidity2<'a> {
    pub owner: &'a AccountInfo,
    pub receiving_account: &'a AccountInfo,
    pub lp_token_account: &'a AccountInfo,
    pub transfer_authority: &'a AccountInfo,
    pub perpetuals: &'a AccountInfo,
    pub pool: &'a AccountInfo,
    pub custody: &'a AccountInfo,
    pub custody_doves_price_account: &'a AccountInfo,
    pub custody_pythnet_price_account: &'a AccountInfo,
    pub custody_token_account: &'a AccountInfo,
    pub lp_token_mint: &'a AccountInfo,
    pub token_program: &'a AccountInfo,
    pub event_authority: &'a AccountInfo,
    pub program: &'a AccountInfo,
    pub params: RemoveLiquidity2Params,
}

impl<'a> RemoveLiquidity2<'a> {
    pub const ACCOUNT_COUNT: usize = 14;

    #[inline(always)]
    pub fn invoke(&self) -> ProgramResult {
        self.invoke_signed(&[])
    }

    #[inline]
    pub fn invoke_signed(&self, signers: &[Signer]) -> ProgramResult {
        let account_metas: [AccountMeta; 14] = [
            AccountMeta::readonly_signer(self.owner.key()),
            AccountMeta::writable(self.receiving_account.key()),
            AccountMeta::writable(self.lp_token_account.key()),
            AccountMeta::readonly(self.transfer_authority.key()),
            AccountMeta::readonly(self.perpetuals.key()),
            AccountMeta::writable(self.pool.key()),
            AccountMeta::writable(self.custody.key()),
            AccountMeta::readonly(self.custody_doves_price_account.key()),
            AccountMeta::readonly(self.custody_pythnet_price_account.key()),
            AccountMeta::writable(self.custody_token_account.key()),
            AccountMeta::writable(self.lp_token_mint.key()),
            AccountMeta::readonly(self.token_program.key()),
            AccountMeta::readonly(self.event_authority.key()),
            AccountMeta::readonly(self.program.key()),
        ];

        let mut data = [0u8; RemoveLiquidity2Params::MAX_DATA_LEN];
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
                self.receiving_account,
                self.lp_token_account,
                self.transfer_authority,
                self.perpetuals,
                self.pool,
                self.custody,
                self.custody_doves_price_account,
                self.custody_pythnet_price_account,
                self.custody_token_account,
                self.lp_token_mint,
                self.token_program,
                self.event_authority,
                self.program,
            ],
            signers,
        )
    }
}
