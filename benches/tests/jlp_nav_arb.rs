//! Mollusk SVM verification & CU benchmark for `jlp-nav-arb`:
//! Atomic JLP NAV vs secondary-DEX (Orca/Meteora) arbitrage executor against cloned mainnet
//! Jupiter Perpetuals Pool & USDC Custody accounts.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use mollusk_svm::result::ProgramResult;
use mollusk_svm::Mollusk;
use pinocchio_jupiter_perps::{Pool, ID as PERPS_ID_BYTES};
use solana_sdk::{
    account::Account,
    instruction::{AccountMeta, Instruction},
    program_error::ProgramError,
    pubkey::Pubkey,
};

const IX_ARB_MINT_AND_SELL: u8 = 0;
const IX_ARB_BUY_AND_BURN: u8 = 1;

const ERR_UNPROFITABLE_ARB: u32 = 8001;
const ERR_CUSTODY_DISABLED: u32 = 8002;
const ERR_NAV_BOUND_VIOLATED: u32 = 8003;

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

fn spl_token_account(owner: Pubkey, amount: u64) -> Account {
    let mut data = vec![0u8; 165];
    data[64..72].copy_from_slice(&amount.to_le_bytes());
    Account {
        lamports: 2_039_280,
        data,
        owner,
        executable: false,
        rent_epoch: 0,
    }
}

fn spl_mint_account(supply: u64, decimals: u8) -> Account {
    let mut data = vec![0u8; 82];
    data[36..44].copy_from_slice(&supply.to_le_bytes());
    data[44] = decimals;
    Account {
        lamports: 1_461_600,
        data,
        owner: solana_sdk::system_program::ID,
        executable: false,
        rent_epoch: 0,
    }
}

fn dex_sim_ix_data(usdc_delta: i64) -> Vec<u8> {
    let mut d = Vec::with_capacity(16);
    d.extend_from_slice(b"SIMDEX01");
    d.extend_from_slice(&usdc_delta.to_le_bytes());
    d
}

#[test]
fn test_jlp_nav_arb_atomic_legs_and_profit_revert() {
    let deploy_dir = repo_root().join("target").join("deploy");
    std::env::set_var("SBF_OUT_DIR", &deploy_dir);

    let perps_id = Pubkey::new_from_array(PERPS_ID_BYTES);
    let dex_id = Pubkey::new_unique();
    let arb_id = Pubkey::new_unique();

    let mut mollusk = Mollusk::default();
    mollusk.add_program(
        &perps_id,
        "perps_callee_verifier",
        &mollusk_svm::program::loader_keys::LOADER_V3,
    );
    // Load the same lightweight verifier/sim ELF at `dex_id` for the mock Orca/Meteora leg.
    mollusk.add_program(
        &dex_id,
        "perps_callee_verifier",
        &mollusk_svm::program::loader_keys::LOADER_V3,
    );
    mollusk.add_program(
        &arb_id,
        "jlp_nav_arb",
        &mollusk_svm::program::loader_keys::LOADER_V3,
    );

    let (pool_pk, pool_acc) = load_fixture("pool");
    let (usdc_custody_pk, usdc_custody_acc) = load_fixture("custody_usdc");
    let pool = Pool::from_bytes(&pool_acc.data).unwrap();

    // Realistic JLP supply (~150M JLP -> ~$3.90 NAV against $586M live mainnet AUM)
    let jlp_supply_e6 = 150_000_000_000_000u64;
    let expected_nav_e6 = ((pool.aum_usd() * 1_000_000) / jlp_supply_e6 as u128) as u64;

    let owner = Pubkey::new_unique();
    let usdc_ata = Pubkey::new_unique();
    let lp_ata = Pubkey::new_unique();
    let transfer_auth = Pubkey::new_unique();
    let perpetuals = Pubkey::new_unique();
    let doves = Pubkey::new_unique();
    let pyth = Pubkey::new_unique();
    let custody_ta = Pubkey::new_unique();
    let lp_mint = Pubkey::new_unique();
    let token_prog = Pubkey::new_unique();
    let event_auth = Pubkey::new_unique();

    let build_arb = |tag: u8, amount: u64, min_out: u64, nav_bound: u64, min_profit: u64, dex_delta: i64| {
        let mut data = vec![tag];
        data.extend_from_slice(&amount.to_le_bytes());
        data.extend_from_slice(&min_out.to_le_bytes());
        data.extend_from_slice(&nav_bound.to_le_bytes());
        data.extend_from_slice(&min_profit.to_le_bytes());
        data.extend_from_slice(&dex_sim_ix_data(dex_delta));

        Instruction {
            program_id: arb_id,
            accounts: vec![
                // 0..14: Jupiter Perps add_liquidity2 / remove_liquidity2 accounts
                AccountMeta::new_readonly(owner, true),
                AccountMeta::new(usdc_ata, false),
                AccountMeta::new(lp_ata, false),
                AccountMeta::new_readonly(transfer_auth, false),
                AccountMeta::new_readonly(perpetuals, false),
                AccountMeta::new(pool_pk, false),
                AccountMeta::new(usdc_custody_pk, false),
                AccountMeta::new_readonly(doves, false),
                AccountMeta::new_readonly(pyth, false),
                AccountMeta::new(custody_ta, false),
                AccountMeta::new(lp_mint, false),
                AccountMeta::new_readonly(token_prog, false),
                AccountMeta::new_readonly(event_auth, false),
                AccountMeta::new_readonly(perps_id, false),
                // 14..: Secondary DEX leg [dex_program, usdc_ata]
                AccountMeta::new_readonly(dex_id, false),
                AccountMeta::new(usdc_ata, false),
            ],
            data,
        }
    };

    let build_accounts = |start_usdc: u64, custody: Account| {
        vec![
            (owner, dummy_account()),
            // Owned by `dex_id` in this Mollusk test so the mock DEX leg can mutate SPL balance.
            (usdc_ata, spl_token_account(dex_id, start_usdc)),
            (lp_ata, dummy_account()),
            (transfer_auth, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (usdc_custody_pk, custody),
            (doves, dummy_account()),
            (pyth, dummy_account()),
            (custody_ta, dummy_account()),
            (lp_mint, spl_mint_account(jlp_supply_e6, 6)),
            (token_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account()),
            (dex_id, program_account()),
        ]
    };

    // 1. Profitable Mint-JLP -> Sell-DEX (+15.00 USDC net > 5.00 USDC min_profit)
    let mint_sell_ok = mollusk.process_instruction(
        &build_arb(
            IX_ARB_MINT_AND_SELL,
            100_000_000_000, // 100k USDC flash-borrowed notional
            25_000_000_000,
            expected_nav_e6 + 50_000, // max_nav_e6
            5_000_000,                // min_profit = $5.00
            15_000_000,               // +$15.00 net profit after fees
        ),
        &build_accounts(100_000_000_000, usdc_custody_acc.clone()),
    );
    assert_eq!(mint_sell_ok.program_result, ProgramResult::Success);

    // 2. Profitable Buy-DEX -> Burn-JLP (+12.50 USDC net > 5.00 USDC min_profit)
    let buy_burn_ok = mollusk.process_instruction(
        &build_arb(
            IX_ARB_BUY_AND_BURN,
            25_000_000_000,
            99_000_000_000,
            expected_nav_e6 - 50_000, // min_nav_e6
            5_000_000,
            12_500_000,
        ),
        &build_accounts(100_000_000_000, usdc_custody_acc.clone()),
    );
    assert_eq!(buy_burn_ok.program_result, ProgramResult::Success);

    // 3. Raced / Unprofitable arb (+$0.50 < $5.00 min_profit) -> atomic revert!
    let raced_revert = mollusk.process_instruction(
        &build_arb(
            IX_ARB_MINT_AND_SELL,
            100_000_000_000,
            25_000_000_000,
            expected_nav_e6 + 50_000,
            5_000_000,
            500_000, // only +$0.50 -> below min_profit
        ),
        &build_accounts(100_000_000_000, usdc_custody_acc.clone()),
    );
    assert_eq!(
        raced_revert.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_UNPROFITABLE_ARB))
    );

    // 4. Negative slippage (-$2.00) -> atomic revert!
    let loss_revert = mollusk.process_instruction(
        &build_arb(
            IX_ARB_BUY_AND_BURN,
            25_000_000_000,
            99_000_000_000,
            expected_nav_e6 - 50_000,
            1_000_000,
            -2_000_000,
        ),
        &build_accounts(100_000_000_000, usdc_custody_acc.clone()),
    );
    assert_eq!(
        loss_revert.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_UNPROFITABLE_ARB))
    );

    // 5. Pre-flight NAV bound violated -> reverts BEFORE executing any CPI!
    let nav_revert = mollusk.process_instruction(
        &build_arb(
            IX_ARB_MINT_AND_SELL,
            100_000_000_000,
            25_000_000_000,
            expected_nav_e6 - 10_000, // tighter than live NAV -> fail fast!
            5_000_000,
            15_000_000,
        ),
        &build_accounts(100_000_000_000, usdc_custody_acc.clone()),
    );
    assert_eq!(
        nav_revert.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_NAV_BOUND_VIOLATED))
    );

    // 6. Custody add_liquidity disabled -> reverts pre-flight!
    let mut paused_custody = usdc_custody_acc.clone();
    // Permissions::allow_add_liquidity is at offset 8 + 96 + 2 + 45 + 48 + 1 = 200
    paused_custody.data[200] = 0;
    let paused_revert = mollusk.process_instruction(
        &build_arb(
            IX_ARB_MINT_AND_SELL,
            100_000_000_000,
            25_000_000_000,
            expected_nav_e6 + 50_000,
            5_000_000,
            15_000_000,
        ),
        &build_accounts(100_000_000_000, paused_custody),
    );
    assert_eq!(
        paused_revert.program_result,
        ProgramResult::Failure(ProgramError::Custom(ERR_CUSTODY_DISABLED))
    );

    let arb_size = fs::metadata(deploy_dir.join("jlp_nav_arb.so")).unwrap().len();
    println!("\n=== jlp-nav-arb Atomic Executor Summary ===");
    println!("  Live mainnet Pool AUM:              ${:.2}M", pool.aum_usd() as f64 / 1e12);
    println!("  Implied JLP NAV (@150M supply):     ${:.6}", expected_nav_e6 as f64 / 1e6);
    println!("  Binary size (jlp_nav_arb.so):       {} bytes ({:.2} KB)", arb_size, arb_size as f64 / 1024.0);
    println!("  arb_mint_and_sell (2 CPIs + guard): {} CU", mint_sell_ok.compute_units_consumed);
    println!("  arb_buy_and_burn  (2 CPIs + guard): {} CU", buy_burn_ok.compute_units_consumed);
    println!("  pre-flight NAV bound fast-revert:   {} CU", nav_revert.compute_units_consumed);
}
