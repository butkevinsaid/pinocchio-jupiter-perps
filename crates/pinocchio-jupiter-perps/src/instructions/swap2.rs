use pinocchio::{
    account_info::AccountInfo,
    cpi::invoke_signed,
    instruction::{AccountMeta, Instruction, Signer},
    ProgramResult,
};

use crate::{instructions::StackWriter, ID};

/// Parameters for `swap2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swap2Params {
    pub amount_in: u64,
    pub min_amount_out: u64,
}

impl Swap2Params {
    /// Anchor discriminator: `sha256("global:swap2")[..8]`.
    pub const DISCRIMINATOR: [u8; 8] = [65, 75, 63, 76, 235, 91, 91, 136];

    /// Fixed Borsh-encoded instruction data size (`8 + 8 + 8 = 24`).
    pub const MAX_DATA_LEN: usize = 8 + 8 + 8;

    /// Encodes discriminator + Borsh parameters into `buf`, returning the exact byte length.
    #[inline]
    pub fn encode(&self, buf: &mut [u8; Self::MAX_DATA_LEN]) -> usize {
        let mut w = StackWriter::new(buf);
        w.write_bytes(&Self::DISCRIMINATOR);
        w.write_u64(self.amount_in);
        w.write_u64(self.min_amount_out);
        w.len()
    }
}

/// Raw Pinocchio CPI builder for Jupiter Perpetuals `swap2`.
pub struct Swap2<'a> {
    pub owner: &'a AccountInfo,
    pub funding_account: &'a AccountInfo,
    pub receiving_account: &'a AccountInfo,
    pub transfer_authority: &'a AccountInfo,
    pub perpetuals: &'a AccountInfo,
    pub pool: &'a AccountInfo,
    pub receiving_custody: &'a AccountInfo,
    pub receiving_custody_doves_price_account: &'a AccountInfo,
    pub receiving_custody_pythnet_price_account: &'a AccountInfo,
    pub receiving_custody_token_account: &'a AccountInfo,
    pub dispensing_custody: &'a AccountInfo,
    pub dispensing_custody_doves_price_account: &'a AccountInfo,
    pub dispensing_custody_pythnet_price_account: &'a AccountInfo,
    pub dispensing_custody_token_account: &'a AccountInfo,
    pub token_program: &'a AccountInfo,
    pub event_authority: &'a AccountInfo,
    pub program: &'a AccountInfo,
    pub params: Swap2Params,
}

impl<'a> Swap2<'a> {
    pub const ACCOUNT_COUNT: usize = 17;

    #[inline(always)]
    pub fn invoke(&self) -> ProgramResult {
        self.invoke_signed(&[])
    }

    #[inline]
    pub fn invoke_signed(&self, signers: &[Signer]) -> ProgramResult {
        let account_metas: [AccountMeta; 17] = [
            AccountMeta::readonly_signer(self.owner.key()),
            AccountMeta::writable(self.funding_account.key()),
            AccountMeta::writable(self.receiving_account.key()),
            AccountMeta::readonly(self.transfer_authority.key()),
            AccountMeta::readonly(self.perpetuals.key()),
            AccountMeta::writable(self.pool.key()),
            AccountMeta::writable(self.receiving_custody.key()),
            AccountMeta::readonly(self.receiving_custody_doves_price_account.key()),
            AccountMeta::readonly(self.receiving_custody_pythnet_price_account.key()),
            AccountMeta::writable(self.receiving_custody_token_account.key()),
            AccountMeta::writable(self.dispensing_custody.key()),
            AccountMeta::readonly(self.dispensing_custody_doves_price_account.key()),
            AccountMeta::readonly(self.dispensing_custody_pythnet_price_account.key()),
            AccountMeta::writable(self.dispensing_custody_token_account.key()),
            AccountMeta::readonly(self.token_program.key()),
            AccountMeta::readonly(self.event_authority.key()),
            AccountMeta::readonly(self.program.key()),
        ];

        let mut data = [0u8; Swap2Params::MAX_DATA_LEN];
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
                self.receiving_account,
                self.transfer_authority,
                self.perpetuals,
                self.pool,
                self.receiving_custody,
                self.receiving_custody_doves_price_account,
                self.receiving_custody_pythnet_price_account,
                self.receiving_custody_token_account,
                self.dispensing_custody,
                self.dispensing_custody_doves_price_account,
                self.dispensing_custody_pythnet_price_account,
                self.dispensing_custody_token_account,
                self.token_program,
                self.event_authority,
                self.program,
            ],
            signers,
        )
    }
}
