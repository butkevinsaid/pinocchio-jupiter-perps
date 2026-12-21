//! `perps-guard`: Zero-allocation `#![no_std]` Pinocchio PDA risk-guardrail vault for
//! autonomous agents routing trades to Jupiter Perpetuals (`PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu`).
//!
//! Security model:
//! - Cold `owner` initializes the vault, updates risk caps, and can withdraw funds.
//! - Hot `operator` (AI agent / trading bot key) can ONLY execute `guarded_swap2` or
//!   `guarded_instant_increase_position` — never withdraw or mutate risk limits.
//! - Every trade enforces hard zero-copy invariants on-chain before forwarding the PDA-signed CPI:
//!   1. Vault not paused & caller is authorized (`operator` or `owner`)
//!   2. Slot cooldown (`clock.slot >= last_trade_slot + cooldown_slots`)
//!   3. Custody mint whitelist & Jupiter `Permissions` check (via `Custody::from_account_info`)
//!   4. Notional size cap (`position.size_usd + size_usd_delta <= max_notional_usd`)
//!   5. Leverage cap (`new_size_usd * 10_000 / collateral_usd <= max_leverage_bps`)

#![no_std]

use core::mem::{align_of, size_of};
use pinocchio::{
    account_info::AccountInfo,
    instruction::{Seed, Signer},
    no_allocator, nostd_panic_handler, program_entrypoint,
    program_error::ProgramError,
    pubkey::Pubkey,
    sysvars::{clock::Clock, Sysvar},
    ProgramResult,
};
use pinocchio_jupiter_perps::{
    Custody, InstantIncreasePosition, InstantIncreasePositionParams, Position, Side, Swap2,
    Swap2Params,
};

program_entrypoint!(process_instruction);
no_allocator!();
nostd_panic_handler!();

pub const VAULT_SEED: &[u8] = b"vault";
pub const VAULT_DISCRIMINATOR: [u8; 8] = *b"PGRDVLT1";
pub const MAX_ALLOWED_MINTS: usize = 4;

pub const IX_INITIALIZE_VAULT: u8 = 0;
pub const IX_OWNER_WITHDRAW: u8 = 1;
pub const IX_GUARDED_SWAP2: u8 = 2;
pub const IX_GUARDED_INSTANT_INCREASE: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum GuardError {
    InvalidVaultAccount = 7000,
    VaultAlreadyInitialized = 7001,
    Unauthorized = 7002,
    VaultPaused = 7003,
    CooldownActive = 7004,
    MintNotWhitelisted = 7005,
    MaxSwapInExceeded = 7006,
    MaxNotionalExceeded = 7007,
    MaxLeverageExceeded = 7008,
    CustodyActionDisabled = 7009,
    MathOverflow = 7010,
}

impl From<GuardError> for ProgramError {
    #[inline(always)]
    fn from(e: GuardError) -> Self {
        ProgramError::Custom(e as u32)
    }
}

/// Zero-copy `#[repr(C)]` PDA vault configuration (`align_of == 1`, zero padding).
#[derive(Clone, Copy)]
#[repr(C)]
pub struct VaultConfig {
    pub discriminator: [u8; 8],
    pub owner: Pubkey,
    pub operator: Pubkey,
    pub max_leverage_bps: [u8; 8],
    pub max_notional_usd: [u8; 8],
    pub max_swap_in: [u8; 8],
    pub cooldown_slots: [u8; 8],
    pub last_trade_slot: [u8; 8],
    pub allowed_mint_count: u8,
    pub allowed_mints: [Pubkey; MAX_ALLOWED_MINTS],
    pub paused: u8,
    pub bump: u8,
}

const _: () = assert!(size_of::<VaultConfig>() == 243);
const _: () = assert!(align_of::<VaultConfig>() == 1);

impl VaultConfig {
    #[inline(always)]
    pub fn from_bytes_mut(data: &mut [u8]) -> Result<&mut Self, ProgramError> {
        if data.len() < size_of::<Self>() {
            return Err(GuardError::InvalidVaultAccount.into());
        }
        // SAFETY: `align_of::<VaultConfig>() == 1`, all fields are `u8` / byte arrays.
        Ok(unsafe { &mut *(data.as_mut_ptr() as *mut Self) })
    }

    #[inline(always)]
    pub fn is_initialized(&self) -> bool {
        self.discriminator == VAULT_DISCRIMINATOR
    }

    #[inline(always)]
    pub fn max_leverage_bps(&self) -> u64 {
        u64::from_le_bytes(self.max_leverage_bps)
    }

    #[inline(always)]
    pub fn max_notional_usd(&self) -> u64 {
        u64::from_le_bytes(self.max_notional_usd)
    }

    #[inline(always)]
    pub fn max_swap_in(&self) -> u64 {
        u64::from_le_bytes(self.max_swap_in)
    }

    #[inline(always)]
    pub fn cooldown_slots(&self) -> u64 {
        u64::from_le_bytes(self.cooldown_slots)
    }

    #[inline(always)]
    pub fn last_trade_slot(&self) -> u64 {
        u64::from_le_bytes(self.last_trade_slot)
    }

    #[inline(always)]
    pub fn is_mint_allowed(&self, mint: &Pubkey) -> bool {
        let count = (self.allowed_mint_count as usize).min(MAX_ALLOWED_MINTS);
        let mut i = 0;
        while i < count {
            if &self.allowed_mints[i] == mint {
                return true;
            }
            i += 1;
        }
        false
    }
}

#[inline(always)]
fn read_u64(data: &[u8], off: &mut usize) -> Result<u64, ProgramError> {
    if *off + 8 > data.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    let v = u64::from_le_bytes([
        data[*off],
        data[*off + 1],
        data[*off + 2],
        data[*off + 3],
        data[*off + 4],
        data[*off + 5],
        data[*off + 6],
        data[*off + 7],
    ]);
    *off += 8;
    Ok(v)
}

#[inline(always)]
fn read_opt_u64(data: &[u8], off: &mut usize) -> Result<Option<u64>, ProgramError> {
    if *off >= data.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    let tag = data[*off];
    *off += 1;
    match tag {
        0 => Ok(None),
        1 => Ok(Some(read_u64(data, off)?)),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}

#[inline(always)]
fn read_pubkey(data: &[u8], off: &mut usize) -> Result<Pubkey, ProgramError> {
    if *off + 32 > data.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    let mut pk = [0u8; 32];
    pk.copy_from_slice(&data[*off..*off + 32]);
    *off += 32;
    Ok(pk)
}

#[inline(always)]
fn check_operator_and_cooldown(
    vault: &mut VaultConfig,
    caller: &AccountInfo,
) -> Result<(), ProgramError> {
    if !vault.is_initialized() {
        return Err(GuardError::InvalidVaultAccount.into());
    }
    if vault.paused != 0 {
        return Err(GuardError::VaultPaused.into());
    }
    if !caller.is_signer() || (caller.key() != &vault.operator && caller.key() != &vault.owner) {
        return Err(GuardError::Unauthorized.into());
    }
    let slot = Clock::get()?.slot;
    let next_allowed = vault
        .last_trade_slot()
        .checked_add(vault.cooldown_slots())
        .ok_or(GuardError::MathOverflow)?;
    if vault.last_trade_slot() != 0 && slot < next_allowed {
        return Err(GuardError::CooldownActive.into());
    }
    vault.last_trade_slot = slot.to_le_bytes();
    Ok(())
}

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    data: &[u8],
) -> ProgramResult {
    let (&tag, rest) = data
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;
    let mut off = 0usize;

    match tag {
        IX_INITIALIZE_VAULT => {
            if accounts.len() < 2 {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            let owner = &accounts[0];
            let vault_acc = &accounts[1];
            if !owner.is_signer() {
                return Err(ProgramError::MissingRequiredSignature);
            }
            if vault_acc.owner() != program_id {
                return Err(GuardError::InvalidVaultAccount.into());
            }

            let operator = read_pubkey(rest, &mut off)?;
            let max_leverage_bps = read_u64(rest, &mut off)?;
            let max_notional_usd = read_u64(rest, &mut off)?;
            let max_swap_in = read_u64(rest, &mut off)?;
            let cooldown_slots = read_u64(rest, &mut off)?;
            if off + 2 > rest.len() {
                return Err(ProgramError::InvalidInstructionData);
            }
            let bump = rest[off];
            let mint_count = rest[off + 1];
            off += 2;
            if (mint_count as usize) > MAX_ALLOWED_MINTS {
                return Err(ProgramError::InvalidInstructionData);
            }
            let mut allowed_mints = [[0u8; 32]; MAX_ALLOWED_MINTS];
            for slot in allowed_mints.iter_mut().take(mint_count as usize) {
                *slot = read_pubkey(rest, &mut off)?;
            }

            let mut vault_data = vault_acc.try_borrow_mut_data()?;
            let vault = VaultConfig::from_bytes_mut(&mut vault_data)?;
            if vault.is_initialized() {
                return Err(GuardError::VaultAlreadyInitialized.into());
            }
            vault.discriminator = VAULT_DISCRIMINATOR;
            vault.owner = *owner.key();
            vault.operator = operator;
            vault.max_leverage_bps = max_leverage_bps.to_le_bytes();
            vault.max_notional_usd = max_notional_usd.to_le_bytes();
            vault.max_swap_in = max_swap_in.to_le_bytes();
            vault.cooldown_slots = cooldown_slots.to_le_bytes();
            vault.last_trade_slot = 0u64.to_le_bytes();
            vault.allowed_mint_count = mint_count;
            vault.allowed_mints = allowed_mints;
            vault.paused = 0;
            vault.bump = bump;
            Ok(())
        }

        IX_OWNER_WITHDRAW => {
            if accounts.len() < 3 {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            let owner = &accounts[0];
            let vault_acc = &accounts[1];
            let destination = &accounts[2];
            let lamports = read_u64(rest, &mut off)?;

            if !owner.is_signer() || vault_acc.owner() != program_id {
                return Err(GuardError::Unauthorized.into());
            }
            {
                let mut vault_data = vault_acc.try_borrow_mut_data()?;
                let vault = VaultConfig::from_bytes_mut(&mut vault_data)?;
                if !vault.is_initialized() || owner.key() != &vault.owner {
                    return Err(GuardError::Unauthorized.into());
                }
            }
            let mut vault_lamports = vault_acc.try_borrow_mut_lamports()?;
            let mut dest_lamports = destination.try_borrow_mut_lamports()?;
            *vault_lamports = vault_lamports
                .checked_sub(lamports)
                .ok_or(ProgramError::InsufficientFunds)?;
            *dest_lamports = dest_lamports
                .checked_add(lamports)
                .ok_or(GuardError::MathOverflow)?;
            Ok(())
        }

        IX_GUARDED_SWAP2 => {
            // accounts[0] = caller (operator or owner, signer)
            // accounts[1..18] = Swap2 CPI accounts where accounts[1] is the vault PDA (owner in Swap2)
            if accounts.len() < 18 {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            let caller = &accounts[0];
            let vault_acc = &accounts[1];
            if vault_acc.owner() != program_id {
                return Err(GuardError::InvalidVaultAccount.into());
            }

            let amount_in = read_u64(rest, &mut off)?;
            let min_amount_out = read_u64(rest, &mut off)?;

            let (vault_owner, bump) = {
                let mut vault_data = vault_acc.try_borrow_mut_data()?;
                let vault = VaultConfig::from_bytes_mut(&mut vault_data)?;
                check_operator_and_cooldown(vault, caller)?;
                if amount_in > vault.max_swap_in() {
                    return Err(GuardError::MaxSwapInExceeded.into());
                }

                // Zero-copy Custody checks: both mints whitelisted & swap enabled.
                let recv = Custody::from_account_info(&accounts[7])?;
                let disp = Custody::from_account_info(&accounts[11])?;
                if !vault.is_mint_allowed(&recv.mint) || !vault.is_mint_allowed(&disp.mint) {
                    return Err(GuardError::MintNotWhitelisted.into());
                }
                if !recv.permissions.allow_swap() || !disp.permissions.allow_swap() {
                    return Err(GuardError::CustodyActionDisabled.into());
                }
                (vault.owner, vault.bump)
            };

            let bump_slice = [bump];
            let seeds = [
                Seed::from(VAULT_SEED),
                Seed::from(vault_owner.as_ref()),
                Seed::from(&bump_slice),
            ];
            let signer = [Signer::from(&seeds)];

            Swap2 {
                owner: &accounts[1],
                funding_account: &accounts[2],
                receiving_account: &accounts[3],
                transfer_authority: &accounts[4],
                perpetuals: &accounts[5],
                pool: &accounts[6],
                receiving_custody: &accounts[7],
                receiving_custody_doves_price_account: &accounts[8],
                receiving_custody_pythnet_price_account: &accounts[9],
                receiving_custody_token_account: &accounts[10],
                dispensing_custody: &accounts[11],
                dispensing_custody_doves_price_account: &accounts[12],
                dispensing_custody_pythnet_price_account: &accounts[13],
                dispensing_custody_token_account: &accounts[14],
                token_program: &accounts[15],
                event_authority: &accounts[16],
                program: &accounts[17],
                params: Swap2Params {
                    amount_in,
                    min_amount_out,
                },
            }
            .invoke_signed(&signer)
        }

        IX_GUARDED_INSTANT_INCREASE => {
            // accounts[0] = caller (operator or owner, signer)
            // accounts[1..21] = InstantIncreasePosition CPI accounts where accounts[3] is vault PDA
            if accounts.len() < 21 {
                return Err(ProgramError::NotEnoughAccountKeys);
            }
            let caller = &accounts[0];
            let vault_acc = &accounts[3];
            if vault_acc.owner() != program_id {
                return Err(GuardError::InvalidVaultAccount.into());
            }

            let size_usd_delta = read_u64(rest, &mut off)?;
            let collateral_token_delta = read_opt_u64(rest, &mut off)?;
            if off >= rest.len() {
                return Err(ProgramError::InvalidInstructionData);
            }
            let side = Side::from_u8(rest[off])?;
            off += 1;
            let price_slippage = read_u64(rest, &mut off)?;
            let request_time = read_u64(rest, &mut off)? as i64;

            let (vault_owner, bump) = {
                let mut vault_data = vault_acc.try_borrow_mut_data()?;
                let vault = VaultConfig::from_bytes_mut(&mut vault_data)?;
                check_operator_and_cooldown(vault, caller)?;

                // Zero-copy Custody & Position invariants.
                let position = Position::from_account_info(&accounts[7])?;
                let custody = Custody::from_account_info(&accounts[8])?;
                let coll_custody = Custody::from_account_info(&accounts[11])?;

                if !vault.is_mint_allowed(&custody.mint)
                    || !vault.is_mint_allowed(&coll_custody.mint)
                {
                    return Err(GuardError::MintNotWhitelisted.into());
                }
                if !custody.permissions.allow_increase_position() {
                    return Err(GuardError::CustodyActionDisabled.into());
                }

                let new_size_usd = position
                    .size_usd()
                    .checked_add(size_usd_delta)
                    .ok_or(GuardError::MathOverflow)?;
                if new_size_usd > vault.max_notional_usd() {
                    return Err(GuardError::MaxNotionalExceeded.into());
                }

                let collateral_usd = position.collateral_usd();
                if collateral_usd == 0 {
                    return Err(GuardError::MaxLeverageExceeded.into());
                }
                let leverage_bps = (new_size_usd as u128)
                    .checked_mul(10_000)
                    .ok_or(GuardError::MathOverflow)?
                    / (collateral_usd as u128);
                if leverage_bps > (vault.max_leverage_bps() as u128) {
                    return Err(GuardError::MaxLeverageExceeded.into());
                }

                (vault.owner, vault.bump)
            };

            let bump_slice = [bump];
            let seeds = [
                Seed::from(VAULT_SEED),
                Seed::from(vault_owner.as_ref()),
                Seed::from(&bump_slice),
            ];
            let signer = [Signer::from(&seeds)];

            InstantIncreasePosition {
                keeper: &accounts[1],
                api_keeper: &accounts[2],
                owner: &accounts[3],
                funding_account: &accounts[4],
                perpetuals: &accounts[5],
                pool: &accounts[6],
                position: &accounts[7],
                custody: &accounts[8],
                custody_doves_price_account: &accounts[9],
                custody_pythnet_price_account: &accounts[10],
                collateral_custody: &accounts[11],
                collateral_custody_doves_price_account: &accounts[12],
                collateral_custody_pythnet_price_account: &accounts[13],
                collateral_custody_token_account: &accounts[14],
                token_ledger: if accounts[15].key() == accounts[20].key() {
                    None
                } else {
                    Some(&accounts[15])
                },
                referral: if accounts[16].key() == accounts[20].key() {
                    None
                } else {
                    Some(&accounts[16])
                },
                token_program: &accounts[17],
                system_program: &accounts[18],
                event_authority: &accounts[19],
                program: &accounts[20],
                params: InstantIncreasePositionParams {
                    size_usd_delta,
                    collateral_token_delta,
                    side,
                    price_slippage,
                    request_time,
                },
            }
            .invoke_signed(&signer)
        }

        _ => Err(ProgramError::InvalidInstructionData),
    }
}
