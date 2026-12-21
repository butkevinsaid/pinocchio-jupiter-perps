//! Mollusk SVM integration tests & CU measurements for `perps-guard` against cloned mainnet
//! Jupiter Perpetuals Pool, Custody (SOL & USDC), and Position accounts.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use mollusk_svm::result::ProgramResult;
use mollusk_svm::Mollusk;
use pinocchio_jupiter_perps::{Custody, Position, Side, ID as PERPS_ID_BYTES};
use solana_sdk::{
    account::Account,
    instruction::{AccountMeta, Instruction},
    program_error::ProgramError,
    pubkey::Pubkey,
};

const VAULT_SEED: &[u8] = b"vault";
const VAULT_SIZE: usize = 243;

const IX_INITIALIZE_VAULT: u8 = 0;
const IX_OWNER_WITHDRAW: u8 = 1;
const IX_GUARDED_SWAP2: u8 = 2;
const IX_GUARDED_INSTANT_INCREASE: u8 = 3;

const ERR_UNAUTHORIZED: u32 = 7002;
const ERR_COOLDOWN_ACTIVE: u32 = 7004;
const ERR_MINT_NOT_WHITELISTED: u32 = 7005;
const ERR_MAX_SWAP_IN_EXCEEDED: u32 = 7006;
const ERR_MAX_NOTIONAL_EXCEEDED: u32 = 7007;
const ERR_MAX_LEVERAGE_EXCEEDED: u32 = 7008;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn load_fixture(name: &str) -> (Pubkey, Account) {
    let dir = repo_root().join("fixtures").join("mainnet");
    let raw = fs::read(dir.join(format!("{name}.bin"))).unwrap();
    let meta: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join(format!("{name}.json"))).unwrap())
            .unwrap();
    let pubkey = Pubkey::from_str(meta["pubkey"].as_str().unwrap()).unwrap();
    let owner = Pubkey::from_str(meta["owner"].as_str().unwrap()).unwrap();
    let lamports = meta["lamports"].as_u64().unwrap();
    (
        pubkey,
        Account {
            lamports,
            data: raw,
            owner,
            executable: false,
            rent_epoch: 0,
        },
    )
}

fn dummy_account() -> Account {
    Account {
        lamports: 10_000_000,
        data: vec![],
        owner: solana_sdk::system_program::ID,
        executable: false,
        rent_epoch: 0,
    }
}

fn program_account() -> Account {
    Account {
        lamports: 1_000_000,
        data: vec![],
        owner: solana_sdk::bpf_loader_upgradeable::ID,
        executable: true,
        rent_epoch: 0,
    }
}

fn build_init_data(
    operator: &Pubkey,
    max_leverage_bps: u64,
    max_notional_usd: u64,
    max_swap_in: u64,
    cooldown_slots: u64,
    bump: u8,
    allowed_mints: &[Pubkey],
) -> Vec<u8> {
    let mut data = Vec::new();
    data.push(IX_INITIALIZE_VAULT);
    data.extend_from_slice(operator.as_ref());
    data.extend_from_slice(&max_leverage_bps.to_le_bytes());
    data.extend_from_slice(&max_notional_usd.to_le_bytes());
    data.extend_from_slice(&max_swap_in.to_le_bytes());
    data.extend_from_slice(&cooldown_slots.to_le_bytes());
    data.push(bump);
    data.push(allowed_mints.len() as u8);
    for m in allowed_mints {
        data.extend_from_slice(m.as_ref());
    }
    data
}

#[test]
fn test_perps_guard_happy_paths_and_hard_reverts() {
    let deploy_dir = repo_root().join("target").join("deploy");
    std::env::set_var("SBF_OUT_DIR", &deploy_dir);

    let perps_id = Pubkey::new_from_array(PERPS_ID_BYTES);
    let guard_id = Pubkey::new_unique();

    let mut mollusk = Mollusk::default();
    mollusk.sysvars.clock.slot = 1_000;
    mollusk.add_program(
        &perps_id,
        "perps_callee_verifier",
        &mollusk_svm::program::loader_keys::LOADER_V3,
    );
    mollusk.add_program(
        &guard_id,
        "perps_guard",
        &mollusk_svm::program::loader_keys::LOADER_V3,
    );

    let (pool_pk, pool_acc) = load_fixture("pool");
    let (sol_custody_pk, sol_custody_acc) = load_fixture("custody_sol");
    let (usdc_custody_pk, usdc_custody_acc) = load_fixture("custody_usdc");
    let (pos_pk, pos_acc) = load_fixture("position");

    let sol_mint = Pubkey::new_from_array(Custody::from_bytes(&sol_custody_acc.data).unwrap().mint);
    let usdc_mint =
        Pubkey::new_from_array(Custody::from_bytes(&usdc_custody_acc.data).unwrap().mint);
    let pos = Position::from_bytes(&pos_acc.data).unwrap();
    let existing_size_usd = pos.size_usd();
    let existing_coll_usd = pos.collateral_usd();
    let current_lev_bps = if existing_coll_usd > 0 {
        ((existing_size_usd as u128 * 10_000) / existing_coll_usd as u128) as u64
    } else {
        10_000
    };

    let owner = Pubkey::new_unique();
    let operator = Pubkey::new_unique();
    let (vault_pda, bump) = Pubkey::find_program_address(&[VAULT_SEED, owner.as_ref()], &guard_id);

    let uninit_vault = Account {
        lamports: 50_000_000,
        data: vec![0u8; VAULT_SIZE],
        owner: guard_id,
        executable: false,
        rent_epoch: 0,
    };

    // Allow headroom above current mainnet position size & leverage for happy path,
    // while keeping tight caps so we can trigger MaxNotionalExceeded & MaxLeverageExceeded.
    let max_notional_usd = existing_size_usd.saturating_add(50_000_000);
    let max_leverage_bps = current_lev_bps.saturating_add(5_000);
    let max_swap_in = 1_000_000_000u64;
    let cooldown_slots = 10u64;

    // 1. InitializeVault
    let init_ix = Instruction {
        program_id: guard_id,
        accounts: vec![
            AccountMeta::new_readonly(owner, true),
            AccountMeta::new(vault_pda, false),
        ],
        data: build_init_data(
            &operator,
            max_leverage_bps,
            max_notional_usd,
            max_swap_in,
            cooldown_slots,
            bump,
            &[sol_mint, usdc_mint],
        ),
    };
    let init_res = mollusk.process_instruction(
        &init_ix,
        &[(owner, dummy_account()), (vault_pda, uninit_vault)],
    );
    assert_eq!(init_res.program_result, ProgramResult::Success);
    let vault_acc = init_res.get_account(&vault_pda).unwrap().clone();

    // 2. Delegated operator CANNOT withdraw (hard-revert Unauthorized)
    let dest = Pubkey::new_unique();
    let mut withdraw_data = vec![IX_OWNER_WITHDRAW];
    withdraw_data.extend_from_slice(&1_000_000u64.to_le_bytes());

    let bad_withdraw_ix = Instruction {
        program_id: guard_id,
        accounts: vec![
            AccountMeta::new_readonly(operator, true),
            AccountMeta::new(vault_pda, false),
            AccountMeta::new(dest, false),
        ],
        data: withdraw_data.clone(),
    };
    let bad_withdraw_res = mollusk.process_instruction(
        &bad_withdraw_ix,
        &[
            (operator, dummy_account()),
            (vault_pda, vault_acc.clone()),
            (dest, dummy_account()),
        ],
    );
    assert_eq!(
        bad_withdraw_res.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_UNAUTHORIZED))
    );

    // 3. Cold owner CAN withdraw
    let good_withdraw_ix = Instruction {
        program_id: guard_id,
        accounts: vec![
            AccountMeta::new_readonly(owner, true),
            AccountMeta::new(vault_pda, false),
            AccountMeta::new(dest, false),
        ],
        data: withdraw_data,
    };
    let good_withdraw_res = mollusk.process_instruction(
        &good_withdraw_ix,
        &[
            (owner, dummy_account()),
            (vault_pda, vault_acc.clone()),
            (dest, dummy_account()),
        ],
    );
    assert_eq!(good_withdraw_res.program_result, ProgramResult::Success);

    // 4. GuardedSwap2 happy path (operator routes through PDA vault -> Jupiter Perps CPI)
    let funding = Pubkey::new_unique();
    let receiving = Pubkey::new_unique();
    let transfer_auth = Pubkey::new_unique();
    let perpetuals = Pubkey::new_unique();
    let doves1 = Pubkey::new_unique();
    let pyth1 = Pubkey::new_unique();
    let doves2 = Pubkey::new_unique();
    let pyth2 = Pubkey::new_unique();
    let ta1 = Pubkey::new_unique();
    let ta2 = Pubkey::new_unique();
    let token_prog = Pubkey::new_unique();
    let event_auth = Pubkey::new_unique();

    let make_swap_ix = |amount_in: u64| {
        let mut data = vec![IX_GUARDED_SWAP2];
        data.extend_from_slice(&amount_in.to_le_bytes());
        data.extend_from_slice(&100_000_000u64.to_le_bytes());
        Instruction {
            program_id: guard_id,
            accounts: vec![
                AccountMeta::new_readonly(operator, true),
                AccountMeta::new(vault_pda, false),
                AccountMeta::new(funding, false),
                AccountMeta::new(receiving, false),
                AccountMeta::new_readonly(transfer_auth, false),
                AccountMeta::new_readonly(perpetuals, false),
                AccountMeta::new(pool_pk, false),
                AccountMeta::new(sol_custody_pk, false),
                AccountMeta::new_readonly(doves1, false),
                AccountMeta::new_readonly(pyth1, false),
                AccountMeta::new(ta1, false),
                AccountMeta::new(usdc_custody_pk, false),
                AccountMeta::new_readonly(doves2, false),
                AccountMeta::new_readonly(pyth2, false),
                AccountMeta::new(ta2, false),
                AccountMeta::new_readonly(token_prog, false),
                AccountMeta::new_readonly(event_auth, false),
                AccountMeta::new_readonly(perps_id, false),
            ],
            data,
        }
    };

    let swap_accounts = |v: Account, disp_custody: Account| {
        vec![
            (operator, dummy_account()),
            (vault_pda, v),
            (funding, dummy_account()),
            (receiving, dummy_account()),
            (transfer_auth, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (sol_custody_pk, sol_custody_acc.clone()),
            (doves1, dummy_account()),
            (pyth1, dummy_account()),
            (ta1, dummy_account()),
            (usdc_custody_pk, disp_custody),
            (doves2, dummy_account()),
            (pyth2, dummy_account()),
            (ta2, dummy_account()),
            (token_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account()),
        ]
    };

    let swap_ok = mollusk.process_instruction(
        &make_swap_ix(500_000_000),
        &swap_accounts(vault_acc.clone(), usdc_custody_acc.clone()),
    );
    assert_eq!(swap_ok.program_result, ProgramResult::Success);
    let vault_after_swap = swap_ok.get_account(&vault_pda).unwrap().clone();

    // 5. Slot cooldown violation (same slot 1_000 < 1_000 + 10) -> CooldownActive
    let swap_cooldown = mollusk.process_instruction(
        &make_swap_ix(500_000_000),
        &swap_accounts(vault_after_swap.clone(), usdc_custody_acc.clone()),
    );
    assert_eq!(
        swap_cooldown.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_COOLDOWN_ACTIVE))
    );

    // Advance slot past cooldown
    mollusk.sysvars.clock.slot = 1_015;

    // 6. MaxSwapInExceeded
    let swap_too_big = mollusk.process_instruction(
        &make_swap_ix(max_swap_in + 1),
        &swap_accounts(vault_after_swap.clone(), usdc_custody_acc.clone()),
    );
    assert_eq!(
        swap_too_big.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_MAX_SWAP_IN_EXCEEDED))
    );

    // 7. Non-whitelisted custody mint -> MintNotWhitelisted
    let mut rogue_custody = usdc_custody_acc.clone();
    rogue_custody.data[40..72].fill(0xAB); // overwrite mint field in Custody
    let swap_bad_mint = mollusk.process_instruction(
        &make_swap_ix(500_000_000),
        &swap_accounts(vault_after_swap.clone(), rogue_custody),
    );
    assert_eq!(
        swap_bad_mint.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_MINT_NOT_WHITELISTED))
    );

    // 8. GuardedInstantIncreasePosition happy path + MaxNotionalExceeded + MaxLeverageExceeded
    let keeper = Pubkey::new_unique();
    let api_keeper = Pubkey::new_unique();
    let sys_prog = solana_sdk::system_program::ID;

    let make_inc_ix = |size_delta: u64| {
        let mut data = vec![IX_GUARDED_INSTANT_INCREASE];
        data.extend_from_slice(&size_delta.to_le_bytes());
        data.push(1); // Some(collateral_token_delta)
        data.extend_from_slice(&10_000_000u64.to_le_bytes());
        data.push(Side::Long as u8);
        data.extend_from_slice(&185_000_000u64.to_le_bytes());
        data.extend_from_slice(&1_797_875_700i64.to_le_bytes());
        Instruction {
            program_id: guard_id,
            accounts: vec![
                AccountMeta::new_readonly(operator, true),
                AccountMeta::new_readonly(keeper, true),
                AccountMeta::new_readonly(api_keeper, true),
                AccountMeta::new(vault_pda, false),
                AccountMeta::new(funding, false),
                AccountMeta::new_readonly(perpetuals, false),
                AccountMeta::new(pool_pk, false),
                AccountMeta::new(pos_pk, false),
                AccountMeta::new(sol_custody_pk, false),
                AccountMeta::new_readonly(doves1, false),
                AccountMeta::new_readonly(pyth1, false),
                AccountMeta::new(usdc_custody_pk, false),
                AccountMeta::new_readonly(doves2, false),
                AccountMeta::new_readonly(pyth2, false),
                AccountMeta::new(ta2, false),
                AccountMeta::new_readonly(perps_id, false),
                AccountMeta::new_readonly(perps_id, false),
                AccountMeta::new_readonly(token_prog, false),
                AccountMeta::new_readonly(sys_prog, false),
                AccountMeta::new_readonly(event_auth, false),
                AccountMeta::new_readonly(perps_id, false),
            ],
            data,
        }
    };

    let inc_accounts = |v: Account, p: Account| {
        vec![
            (operator, dummy_account()),
            (keeper, dummy_account()),
            (api_keeper, dummy_account()),
            (vault_pda, v),
            (funding, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (pos_pk, p),
            (sol_custody_pk, sol_custody_acc.clone()),
            (doves1, dummy_account()),
            (pyth1, dummy_account()),
            (usdc_custody_pk, usdc_custody_acc.clone()),
            (doves2, dummy_account()),
            (pyth2, dummy_account()),
            (ta2, dummy_account()),
            (token_prog, dummy_account()),
            (sys_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account()),
        ]
    };

    // Happy path: small delta within both notional and leverage caps
    let inc_ok = mollusk.process_instruction(
        &make_inc_ix(1_000_000),
        &inc_accounts(vault_after_swap.clone(), pos_acc.clone()),
    );
    assert_eq!(inc_ok.program_result, ProgramResult::Success);

    // MaxNotionalExceeded
    let inc_notional = mollusk.process_instruction(
        &make_inc_ix(100_000_000),
        &inc_accounts(vault_after_swap.clone(), pos_acc.clone()),
    );
    assert_eq!(
        inc_notional.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_MAX_NOTIONAL_EXCEEDED))
    );

    // MaxLeverageExceeded (reduce collateral_usd in cloned Position to 1_000 so leverage blows cap)
    let mut low_coll_pos = pos_acc.clone();
    // collateral_usd is at offset 8 (disc) + 128 (4 pubkeys) + 16 (times) + 1 (side) + 8 (price) + 8 (size_usd) = 169
    low_coll_pos.data[169..177].copy_from_slice(&1_000u64.to_le_bytes());
    let inc_lev = mollusk.process_instruction(
        &make_inc_ix(1_000_000),
        &inc_accounts(vault_after_swap, low_coll_pos),
    );
    assert_eq!(
        inc_lev.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_MAX_LEVERAGE_EXCEEDED))
    );

    let guard_size = fs::metadata(deploy_dir.join("perps_guard.so")).unwrap().len();
    println!("\n=== perps-guard PDA Vault Summary ===");
    println!("  Binary size:                      {} bytes ({:.2} KB)", guard_size, guard_size as f64 / 1024.0);
    println!("  initialize_vault:                 {} CU", init_res.compute_units_consumed);
    println!("  owner_withdraw:                   {} CU", good_withdraw_res.compute_units_consumed);
    println!("  guarded_swap2 (18 accs + CPI):    {} CU", swap_ok.compute_units_consumed);
    println!("  guarded_instant_increase (21 accs): {} CU", inc_ok.compute_units_consumed);
}
