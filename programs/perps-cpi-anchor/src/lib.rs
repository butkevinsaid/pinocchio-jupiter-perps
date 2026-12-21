//! Standard Anchor CPI wrapper program for Jupiter Perpetuals, used as the direct
//! apples-to-apples baseline against `perps-cpi-pinocchio` for CU and binary-size benchmarks.

use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    instruction::{AccountMeta, Instruction},
    program::invoke,
};
use core::hint::black_box;

pub mod state;
use state::*;

declare_id!("Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS");

#[inline(never)]
fn load_external_account<T: AccountDeserialize + Owner>(info: &AccountInfo) -> Result<T> {
    require_keys_eq!(*info.owner, T::owner());
    let data = info.try_borrow_data()?;
    let mut slice: &[u8] = &data;
    T::try_deserialize(&mut slice)
}

#[program]
pub mod perps_cpi_anchor {
    use super::*;

    pub fn parse_all_accounts(ctx: Context<ParseAllAccounts>) -> Result<()> {
        let pool = &ctx.accounts.pool;
        let custody = &ctx.accounts.custody;
        let position = &ctx.accounts.position;
        let req = &ctx.accounts.position_request;

        let checksum = (pool.aum_usd as u64)
            .wrapping_add(pool.custodies.len() as u64)
            .wrapping_add(custody.assets.owned)
            .wrapping_add(custody.pricing.max_leverage)
            .wrapping_add(position.size_usd)
            .wrapping_add(position.price)
            .wrapping_add(req.size_usd_delta)
            .wrapping_add(req.counter);
        black_box(checksum);
        Ok(())
    }

    pub fn create_increase_position_market_request(
        ctx: Context<CpiCreateIncreaseMarketReq>,
        params: CreateIncreasePositionMarketRequestParams,
    ) -> Result<()> {
        black_box(ctx.accounts.pool.aum_usd);
        black_box(ctx.accounts.custody.assets.owned);

        let mut data = Vec::with_capacity(50);
        data.extend_from_slice(&[184, 85, 199, 24, 105, 171, 156, 56]);
        params.serialize(&mut data)?;

        let metas = vec![
            AccountMeta::new(ctx.accounts.owner.key(), true),
            AccountMeta::new(ctx.accounts.funding_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.perpetuals.key(), false),
            AccountMeta::new_readonly(ctx.accounts.pool.key(), false),
            AccountMeta::new(ctx.accounts.position.key(), false),
            AccountMeta::new(ctx.accounts.position_request.key(), false),
            AccountMeta::new(ctx.accounts.position_request_ata.key(), false),
            AccountMeta::new_readonly(ctx.accounts.custody.key(), false),
            AccountMeta::new_readonly(ctx.accounts.collateral_custody.key(), false),
            AccountMeta::new_readonly(ctx.accounts.input_mint.key(), false),
            AccountMeta::new_readonly(ctx.accounts.referral.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.associated_token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.system_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.event_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.program.key(), false),
        ];

        let ix = Instruction {
            program_id: PERPS_PROGRAM_ID,
            accounts: metas,
            data,
        };

        invoke(
            &ix,
            &[
                ctx.accounts.owner.to_account_info(),
                ctx.accounts.funding_account.to_account_info(),
                ctx.accounts.perpetuals.to_account_info(),
                ctx.accounts.pool.to_account_info(),
                ctx.accounts.position.to_account_info(),
                ctx.accounts.position_request.to_account_info(),
                ctx.accounts.position_request_ata.to_account_info(),
                ctx.accounts.custody.to_account_info(),
                ctx.accounts.collateral_custody.to_account_info(),
                ctx.accounts.input_mint.to_account_info(),
                ctx.accounts.referral.to_account_info(),
                ctx.accounts.token_program.to_account_info(),
                ctx.accounts.associated_token_program.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
                ctx.accounts.event_authority.to_account_info(),
                ctx.accounts.program.to_account_info(),
            ],
        )?;
        Ok(())
    }

    pub fn instant_increase_position(
        ctx: Context<CpiInstantIncreasePosition>,
        params: InstantIncreasePositionParams,
    ) -> Result<()> {
        {
            let pool: Pool = load_external_account(&ctx.accounts.pool.to_account_info())?;
            let position: Position =
                load_external_account(&ctx.accounts.position.to_account_info())?;
            let custody: Custody =
                load_external_account(&ctx.accounts.custody.to_account_info())?;
            black_box(pool.aum_usd);
            black_box(position.size_usd);
            black_box(custody.assets.owned);
        }

        let mut data = Vec::with_capacity(42);
        data.extend_from_slice(&[164, 126, 68, 182, 223, 166, 64, 183]);
        params.serialize(&mut data)?;

        let metas = vec![
            AccountMeta::new_readonly(ctx.accounts.keeper.key(), true),
            AccountMeta::new_readonly(ctx.accounts.api_keeper.key(), true),
            AccountMeta::new(ctx.accounts.owner.key(), true),
            AccountMeta::new(ctx.accounts.funding_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.perpetuals.key(), false),
            AccountMeta::new(ctx.accounts.pool.key(), false),
            AccountMeta::new(ctx.accounts.position.key(), false),
            AccountMeta::new(ctx.accounts.custody.key(), false),
            AccountMeta::new_readonly(ctx.accounts.custody_doves_price_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.custody_pythnet_price_account.key(), false),
            AccountMeta::new(ctx.accounts.collateral_custody.key(), false),
            AccountMeta::new_readonly(
                ctx.accounts.collateral_custody_doves_price_account.key(),
                false,
            ),
            AccountMeta::new_readonly(
                ctx.accounts.collateral_custody_pythnet_price_account.key(),
                false,
            ),
            AccountMeta::new(ctx.accounts.collateral_custody_token_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_ledger.key(), false),
            AccountMeta::new_readonly(ctx.accounts.referral.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.system_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.event_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.program.key(), false),
        ];

        let ix = Instruction {
            program_id: PERPS_PROGRAM_ID,
            accounts: metas,
            data,
        };

        invoke(
            &ix,
            &[
                ctx.accounts.keeper.to_account_info(),
                ctx.accounts.api_keeper.to_account_info(),
                ctx.accounts.owner.to_account_info(),
                ctx.accounts.funding_account.to_account_info(),
                ctx.accounts.perpetuals.to_account_info(),
                ctx.accounts.pool.to_account_info(),
                ctx.accounts.position.to_account_info(),
                ctx.accounts.custody.to_account_info(),
                ctx.accounts.custody_doves_price_account.to_account_info(),
                ctx.accounts.custody_pythnet_price_account.to_account_info(),
                ctx.accounts.collateral_custody.to_account_info(),
                ctx.accounts.collateral_custody_doves_price_account.to_account_info(),
                ctx.accounts.collateral_custody_pythnet_price_account.to_account_info(),
                ctx.accounts.collateral_custody_token_account.to_account_info(),
                ctx.accounts.token_ledger.to_account_info(),
                ctx.accounts.referral.to_account_info(),
                ctx.accounts.token_program.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
                ctx.accounts.event_authority.to_account_info(),
                ctx.accounts.program.to_account_info(),
            ],
        )?;
        Ok(())
    }

    pub fn add_liquidity2(
        ctx: Context<CpiAddLiquidity2>,
        params: AddLiquidity2Params,
    ) -> Result<()> {
        {
            let pool: Pool = load_external_account(&ctx.accounts.pool.to_account_info())?;
            let custody: Custody =
                load_external_account(&ctx.accounts.custody.to_account_info())?;
            black_box(pool.aum_usd);
            black_box(custody.assets.owned);
        }

        let mut data = Vec::with_capacity(33);
        data.extend_from_slice(&[228, 162, 78, 28, 70, 219, 116, 115]);
        params.serialize(&mut data)?;

        let metas = vec![
            AccountMeta::new_readonly(ctx.accounts.owner.key(), true),
            AccountMeta::new(ctx.accounts.funding_account.key(), false),
            AccountMeta::new(ctx.accounts.lp_token_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.transfer_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.perpetuals.key(), false),
            AccountMeta::new(ctx.accounts.pool.key(), false),
            AccountMeta::new(ctx.accounts.custody.key(), false),
            AccountMeta::new_readonly(ctx.accounts.custody_doves_price_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.custody_pythnet_price_account.key(), false),
            AccountMeta::new(ctx.accounts.custody_token_account.key(), false),
            AccountMeta::new(ctx.accounts.lp_token_mint.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.event_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.program.key(), false),
        ];

        let ix = Instruction {
            program_id: PERPS_PROGRAM_ID,
            accounts: metas,
            data,
        };

        invoke(
            &ix,
            &[
                ctx.accounts.owner.to_account_info(),
                ctx.accounts.funding_account.to_account_info(),
                ctx.accounts.lp_token_account.to_account_info(),
                ctx.accounts.transfer_authority.to_account_info(),
                ctx.accounts.perpetuals.to_account_info(),
                ctx.accounts.pool.to_account_info(),
                ctx.accounts.custody.to_account_info(),
                ctx.accounts.custody_doves_price_account.to_account_info(),
                ctx.accounts.custody_pythnet_price_account.to_account_info(),
                ctx.accounts.custody_token_account.to_account_info(),
                ctx.accounts.lp_token_mint.to_account_info(),
                ctx.accounts.token_program.to_account_info(),
                ctx.accounts.event_authority.to_account_info(),
                ctx.accounts.program.to_account_info(),
            ],
        )?;
        Ok(())
    }

    pub fn remove_liquidity2(
        ctx: Context<CpiRemoveLiquidity2>,
        params: RemoveLiquidity2Params,
    ) -> Result<()> {
        {
            let pool: Pool = load_external_account(&ctx.accounts.pool.to_account_info())?;
            let custody: Custody =
                load_external_account(&ctx.accounts.custody.to_account_info())?;
            black_box(pool.aum_usd);
            black_box(custody.assets.owned);
        }

        let mut data = Vec::with_capacity(24);
        data.extend_from_slice(&[230, 215, 82, 127, 241, 101, 227, 146]);
        params.serialize(&mut data)?;

        let metas = vec![
            AccountMeta::new_readonly(ctx.accounts.owner.key(), true),
            AccountMeta::new(ctx.accounts.receiving_account.key(), false),
            AccountMeta::new(ctx.accounts.lp_token_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.transfer_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.perpetuals.key(), false),
            AccountMeta::new(ctx.accounts.pool.key(), false),
            AccountMeta::new(ctx.accounts.custody.key(), false),
            AccountMeta::new_readonly(ctx.accounts.custody_doves_price_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.custody_pythnet_price_account.key(), false),
            AccountMeta::new(ctx.accounts.custody_token_account.key(), false),
            AccountMeta::new(ctx.accounts.lp_token_mint.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.event_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.program.key(), false),
        ];

        let ix = Instruction {
            program_id: PERPS_PROGRAM_ID,
            accounts: metas,
            data,
        };

        invoke(
            &ix,
            &[
                ctx.accounts.owner.to_account_info(),
                ctx.accounts.receiving_account.to_account_info(),
                ctx.accounts.lp_token_account.to_account_info(),
                ctx.accounts.transfer_authority.to_account_info(),
                ctx.accounts.perpetuals.to_account_info(),
                ctx.accounts.pool.to_account_info(),
                ctx.accounts.custody.to_account_info(),
                ctx.accounts.custody_doves_price_account.to_account_info(),
                ctx.accounts.custody_pythnet_price_account.to_account_info(),
                ctx.accounts.custody_token_account.to_account_info(),
                ctx.accounts.lp_token_mint.to_account_info(),
                ctx.accounts.token_program.to_account_info(),
                ctx.accounts.event_authority.to_account_info(),
                ctx.accounts.program.to_account_info(),
            ],
        )?;
        Ok(())
    }

    pub fn swap2(ctx: Context<CpiSwap2>, params: Swap2Params) -> Result<()> {
        {
            let pool: Pool = load_external_account(&ctx.accounts.pool.to_account_info())?;
            let recv_custody: Custody =
                load_external_account(&ctx.accounts.receiving_custody.to_account_info())?;
            let disp_custody: Custody =
                load_external_account(&ctx.accounts.dispensing_custody.to_account_info())?;
            black_box(pool.aum_usd);
            black_box(recv_custody.assets.owned);
            black_box(disp_custody.assets.owned);
        }

        let mut data = Vec::with_capacity(24);
        data.extend_from_slice(&[65, 75, 63, 76, 235, 91, 91, 136]);
        params.serialize(&mut data)?;

        let metas = vec![
            AccountMeta::new_readonly(ctx.accounts.owner.key(), true),
            AccountMeta::new(ctx.accounts.funding_account.key(), false),
            AccountMeta::new(ctx.accounts.receiving_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.transfer_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.perpetuals.key(), false),
            AccountMeta::new(ctx.accounts.pool.key(), false),
            AccountMeta::new(ctx.accounts.receiving_custody.key(), false),
            AccountMeta::new_readonly(
                ctx.accounts.receiving_custody_doves_price_account.key(),
                false,
            ),
            AccountMeta::new_readonly(
                ctx.accounts.receiving_custody_pythnet_price_account.key(),
                false,
            ),
            AccountMeta::new(ctx.accounts.receiving_custody_token_account.key(), false),
            AccountMeta::new(ctx.accounts.dispensing_custody.key(), false),
            AccountMeta::new_readonly(
                ctx.accounts.dispensing_custody_doves_price_account.key(),
                false,
            ),
            AccountMeta::new_readonly(
                ctx.accounts.dispensing_custody_pythnet_price_account.key(),
                false,
            ),
            AccountMeta::new(ctx.accounts.dispensing_custody_token_account.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.event_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.program.key(), false),
        ];

        let ix = Instruction {
            program_id: PERPS_PROGRAM_ID,
            accounts: metas,
            data,
        };

        invoke(
            &ix,
            &[
                ctx.accounts.owner.to_account_info(),
                ctx.accounts.funding_account.to_account_info(),
                ctx.accounts.receiving_account.to_account_info(),
                ctx.accounts.transfer_authority.to_account_info(),
                ctx.accounts.perpetuals.to_account_info(),
                ctx.accounts.pool.to_account_info(),
                ctx.accounts.receiving_custody.to_account_info(),
                ctx.accounts.receiving_custody_doves_price_account.to_account_info(),
                ctx.accounts.receiving_custody_pythnet_price_account.to_account_info(),
                ctx.accounts.receiving_custody_token_account.to_account_info(),
                ctx.accounts.dispensing_custody.to_account_info(),
                ctx.accounts.dispensing_custody_doves_price_account.to_account_info(),
                ctx.accounts.dispensing_custody_pythnet_price_account.to_account_info(),
                ctx.accounts.dispensing_custody_token_account.to_account_info(),
                ctx.accounts.token_program.to_account_info(),
                ctx.accounts.event_authority.to_account_info(),
                ctx.accounts.program.to_account_info(),
            ],
        )?;
        Ok(())
    }
}

#[derive(Accounts)]
pub struct ParseAllAccounts<'info> {
    pub pool: Box<Account<'info, Pool>>,
    pub custody: Box<Account<'info, Custody>>,
    pub position: Box<Account<'info, Position>>,
    pub position_request: Box<Account<'info, PositionRequest>>,
}

#[derive(Accounts)]
pub struct CpiCreateIncreaseMarketReq<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub funding_account: UncheckedAccount<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    pub perpetuals: UncheckedAccount<'info>,
    pub pool: Box<Account<'info, Pool>>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub position: UncheckedAccount<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub position_request: UncheckedAccount<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub position_request_ata: UncheckedAccount<'info>,
    pub custody: Box<Account<'info, Custody>>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    pub collateral_custody: UncheckedAccount<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    pub input_mint: UncheckedAccount<'info>,
    /// CHECK: Optional referral forwarded to Jupiter Perps CPI.
    pub referral: UncheckedAccount<'info>,
    /// CHECK: Token program.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: Associated token program.
    pub associated_token_program: UncheckedAccount<'info>,
    /// CHECK: System program.
    pub system_program: UncheckedAccount<'info>,
    /// CHECK: Event authority PDA.
    pub event_authority: UncheckedAccount<'info>,
    /// CHECK: Jupiter Perps program.
    pub program: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct CpiInstantIncreasePosition<'info> {
    pub keeper: Signer<'info>,
    pub api_keeper: Signer<'info>,
    #[account(mut)]
    pub owner: Signer<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub funding_account: UncheckedAccount<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    pub perpetuals: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Pool>`.
    #[account(mut)]
    pub pool: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Position>`.
    #[account(mut)]
    pub position: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Custody>`.
    #[account(mut)]
    pub custody: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub custody_doves_price_account: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub custody_pythnet_price_account: UncheckedAccount<'info>,
    /// CHECK: Collateral custody.
    #[account(mut)]
    pub collateral_custody: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub collateral_custody_doves_price_account: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub collateral_custody_pythnet_price_account: UncheckedAccount<'info>,
    /// CHECK: Collateral custody token account.
    #[account(mut)]
    pub collateral_custody_token_account: UncheckedAccount<'info>,
    /// CHECK: Optional token ledger.
    pub token_ledger: UncheckedAccount<'info>,
    /// CHECK: Optional referral.
    pub referral: UncheckedAccount<'info>,
    /// CHECK: Token program.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: System program.
    pub system_program: UncheckedAccount<'info>,
    /// CHECK: Event authority PDA.
    pub event_authority: UncheckedAccount<'info>,
    /// CHECK: Jupiter Perps program.
    pub program: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct CpiAddLiquidity2<'info> {
    pub owner: Signer<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub funding_account: UncheckedAccount<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub lp_token_account: UncheckedAccount<'info>,
    /// CHECK: Transfer authority PDA.
    pub transfer_authority: UncheckedAccount<'info>,
    /// CHECK: Perpetuals PDA.
    pub perpetuals: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Pool>`.
    #[account(mut)]
    pub pool: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Custody>`.
    #[account(mut)]
    pub custody: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub custody_doves_price_account: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub custody_pythnet_price_account: UncheckedAccount<'info>,
    /// CHECK: Custody token account.
    #[account(mut)]
    pub custody_token_account: UncheckedAccount<'info>,
    /// CHECK: LP token mint.
    #[account(mut)]
    pub lp_token_mint: UncheckedAccount<'info>,
    /// CHECK: Token program.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: Event authority PDA.
    pub event_authority: UncheckedAccount<'info>,
    /// CHECK: Jupiter Perps program.
    pub program: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct CpiRemoveLiquidity2<'info> {
    pub owner: Signer<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub receiving_account: UncheckedAccount<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub lp_token_account: UncheckedAccount<'info>,
    /// CHECK: Transfer authority PDA.
    pub transfer_authority: UncheckedAccount<'info>,
    /// CHECK: Perpetuals PDA.
    pub perpetuals: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Pool>`.
    #[account(mut)]
    pub pool: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Custody>`.
    #[account(mut)]
    pub custody: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub custody_doves_price_account: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub custody_pythnet_price_account: UncheckedAccount<'info>,
    /// CHECK: Custody token account.
    #[account(mut)]
    pub custody_token_account: UncheckedAccount<'info>,
    /// CHECK: LP token mint.
    #[account(mut)]
    pub lp_token_mint: UncheckedAccount<'info>,
    /// CHECK: Token program.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: Event authority PDA.
    pub event_authority: UncheckedAccount<'info>,
    /// CHECK: Jupiter Perps program.
    pub program: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct CpiSwap2<'info> {
    pub owner: Signer<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub funding_account: UncheckedAccount<'info>,
    /// CHECK: Forwarded to Jupiter Perps CPI.
    #[account(mut)]
    pub receiving_account: UncheckedAccount<'info>,
    /// CHECK: Transfer authority PDA.
    pub transfer_authority: UncheckedAccount<'info>,
    /// CHECK: Perpetuals PDA.
    pub perpetuals: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Pool>`.
    #[account(mut)]
    pub pool: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Custody>`.
    #[account(mut)]
    pub receiving_custody: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub receiving_custody_doves_price_account: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub receiving_custody_pythnet_price_account: UncheckedAccount<'info>,
    /// CHECK: Receiving custody token account.
    #[account(mut)]
    pub receiving_custody_token_account: UncheckedAccount<'info>,
    /// CHECK: Validated & deserialized in handler via `load_external_account::<Custody>`.
    #[account(mut)]
    pub dispensing_custody: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub dispensing_custody_doves_price_account: UncheckedAccount<'info>,
    /// CHECK: Oracle account.
    pub dispensing_custody_pythnet_price_account: UncheckedAccount<'info>,
    /// CHECK: Dispensing custody token account.
    #[account(mut)]
    pub dispensing_custody_token_account: UncheckedAccount<'info>,
    /// CHECK: Token program.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: Event authority PDA.
    pub event_authority: UncheckedAccount<'info>,
    /// CHECK: Jupiter Perps program.
    pub program: UncheckedAccount<'info>,
}
