//! Auto-generates a Markdown CU comparison table (`benches/compute_units.md`) via
//! `mollusk-svm-bencher` against the committed cloned mainnet Jupiter Perps accounts.
//!
//! Run: `cargo bench`

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use mollusk_svm::Mollusk;
use mollusk_svm_bencher::MolluskComputeUnitBencher;
use pinocchio_jupiter_perps::{
    AddLiquidity2Params, CreateIncreasePositionMarketRequestParams,
    InstantIncreasePositionParams, RemoveLiquidity2Params, Side, Swap2Params, ID as PERPS_ID_BYTES,
};
use solana_sdk::{
    account::Account,
    instruction::{AccountMeta, Instruction},
    pubkey::Pubkey,
};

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

fn main() {
    let deploy_dir = repo_root().join("target").join("deploy");
    std::env::set_var("SBF_OUT_DIR", &deploy_dir);

    let perps_id = Pubkey::new_from_array(PERPS_ID_BYTES);
    let pino_id = Pubkey::new_unique();
    let anchor_id = perps_cpi_anchor::ID;

    let mut mollusk = Mollusk::default();
    mollusk.add_program(
        &perps_id,
        "perps_callee_verifier",
        &mollusk_svm::program::loader_keys::LOADER_V3,
    );
    mollusk.add_program(
        &pino_id,
        "perps_cpi_pinocchio",
        &mollusk_svm::program::loader_keys::LOADER_V3,
    );
    mollusk.add_program(
        &anchor_id,
        "perps_cpi_anchor",
        &mollusk_svm::program::loader_keys::LOADER_V3,
    );

    let (pool_pk, pool_acc) = load_fixture("pool");
    let (sol_pk, sol_acc) = load_fixture("custody_sol");
    let (usdc_pk, usdc_acc) = load_fixture("custody_usdc");
    let (pos_pk, pos_acc) = load_fixture("position");
    let (req_pk, req_acc) = load_fixture("position_request");

    // 1. parse_all_accounts
    let parse_disc = [121u8, 189, 113, 235, 187, 22, 50, 202].to_vec();
    let parse_metas = vec![
        AccountMeta::new_readonly(pool_pk, false),
        AccountMeta::new_readonly(sol_pk, false),
        AccountMeta::new_readonly(pos_pk, false),
        AccountMeta::new_readonly(req_pk, false),
    ];
    let parse_accs = vec![
        (pool_pk, pool_acc.clone()),
        (sol_pk, sol_acc.clone()),
        (pos_pk, pos_acc.clone()),
        (req_pk, req_acc.clone()),
    ];
    let parse_pino = Instruction { program_id: pino_id, accounts: parse_metas.clone(), data: parse_disc.clone() };
    let parse_anchor = Instruction { program_id: anchor_id, accounts: parse_metas, data: parse_disc };

    // Shared dummy accounts
    let owner = Pubkey::new_unique();
    let keeper = Pubkey::new_unique();
    let api_keeper = Pubkey::new_unique();
    let funding = Pubkey::new_unique();
    let receiving = Pubkey::new_unique();
    let lp_ata = Pubkey::new_unique();
    let transfer_auth = Pubkey::new_unique();
    let perpetuals = Pubkey::new_unique();
    let pos_req_ata = Pubkey::new_unique();
    let input_mint = Pubkey::new_unique();
    let d1 = Pubkey::new_unique();
    let p1 = Pubkey::new_unique();
    let d2 = Pubkey::new_unique();
    let p2 = Pubkey::new_unique();
    let ta1 = Pubkey::new_unique();
    let ta2 = Pubkey::new_unique();
    let lp_mint = Pubkey::new_unique();
    let token_prog = Pubkey::new_unique();
    let ata_prog = Pubkey::new_unique();
    let sys_prog = solana_sdk::system_program::ID;
    let event_auth = Pubkey::new_unique();

    // 2. create_increase_position_market_request
    let mut b_req = [0u8; CreateIncreasePositionMarketRequestParams::MAX_DATA_LEN];
    let l_req = CreateIncreasePositionMarketRequestParams {
        size_usd_delta: 500_000_000,
        collateral_token_delta: 100_000_000,
        side: Side::Long,
        price_slippage: 185_000_000,
        jupiter_minimum_out: Some(99_000_000),
        counter: 7,
    }
    .encode(&mut b_req);
    let m_req = vec![
        AccountMeta::new(owner, true),
        AccountMeta::new(funding, false),
        AccountMeta::new_readonly(perpetuals, false),
        AccountMeta::new_readonly(pool_pk, false),
        AccountMeta::new(pos_pk, false),
        AccountMeta::new(req_pk, false),
        AccountMeta::new(pos_req_ata, false),
        AccountMeta::new_readonly(sol_pk, false),
        AccountMeta::new_readonly(usdc_pk, false),
        AccountMeta::new_readonly(input_mint, false),
        AccountMeta::new_readonly(perps_id, false),
        AccountMeta::new_readonly(token_prog, false),
        AccountMeta::new_readonly(ata_prog, false),
        AccountMeta::new_readonly(sys_prog, false),
        AccountMeta::new_readonly(event_auth, false),
        AccountMeta::new_readonly(perps_id, false),
    ];
    let a_req = vec![
        (owner, dummy_account()),
        (funding, dummy_account()),
        (perpetuals, dummy_account()),
        (pool_pk, pool_acc.clone()),
        (pos_pk, pos_acc.clone()),
        (req_pk, req_acc.clone()),
        (pos_req_ata, dummy_account()),
        (sol_pk, sol_acc.clone()),
        (usdc_pk, usdc_acc.clone()),
        (input_mint, dummy_account()),
        (token_prog, dummy_account()),
        (ata_prog, dummy_account()),
        (sys_prog, dummy_account()),
        (event_auth, dummy_account()),
        (perps_id, program_account()),
    ];
    let req_pino = Instruction { program_id: pino_id, accounts: m_req.clone(), data: b_req[..l_req].to_vec() };
    let req_anchor = Instruction { program_id: anchor_id, accounts: m_req, data: b_req[..l_req].to_vec() };

    // 3. instant_increase_position
    let mut b_inc = [0u8; InstantIncreasePositionParams::MAX_DATA_LEN];
    let l_inc = InstantIncreasePositionParams {
        size_usd_delta: 250_000_000,
        collateral_token_delta: Some(50_000_000),
        side: Side::Long,
        price_slippage: 185_000_000,
        request_time: 1_797_875_700,
    }
    .encode(&mut b_inc);
    let m_inc = vec![
        AccountMeta::new_readonly(keeper, true),
        AccountMeta::new_readonly(api_keeper, true),
        AccountMeta::new(owner, true),
        AccountMeta::new(funding, false),
        AccountMeta::new_readonly(perpetuals, false),
        AccountMeta::new(pool_pk, false),
        AccountMeta::new(pos_pk, false),
        AccountMeta::new(sol_pk, false),
        AccountMeta::new_readonly(d1, false),
        AccountMeta::new_readonly(p1, false),
        AccountMeta::new(usdc_pk, false),
        AccountMeta::new_readonly(d2, false),
        AccountMeta::new_readonly(p2, false),
        AccountMeta::new(ta2, false),
        AccountMeta::new_readonly(perps_id, false),
        AccountMeta::new_readonly(perps_id, false),
        AccountMeta::new_readonly(token_prog, false),
        AccountMeta::new_readonly(sys_prog, false),
        AccountMeta::new_readonly(event_auth, false),
        AccountMeta::new_readonly(perps_id, false),
    ];
    let a_inc = vec![
        (keeper, dummy_account()),
        (api_keeper, dummy_account()),
        (owner, dummy_account()),
        (funding, dummy_account()),
        (perpetuals, dummy_account()),
        (pool_pk, pool_acc.clone()),
        (pos_pk, pos_acc.clone()),
        (sol_pk, sol_acc.clone()),
        (d1, dummy_account()),
        (p1, dummy_account()),
        (usdc_pk, usdc_acc.clone()),
        (d2, dummy_account()),
        (p2, dummy_account()),
        (ta2, dummy_account()),
        (token_prog, dummy_account()),
        (sys_prog, dummy_account()),
        (event_auth, dummy_account()),
        (perps_id, program_account()),
    ];
    let inc_pino = Instruction { program_id: pino_id, accounts: m_inc.clone(), data: b_inc[..l_inc].to_vec() };
    let inc_anchor = Instruction { program_id: anchor_id, accounts: m_inc, data: b_inc[..l_inc].to_vec() };

    // 4. add_liquidity2 & 5. remove_liquidity2
    let mut b_add = [0u8; AddLiquidity2Params::MAX_DATA_LEN];
    let l_add = AddLiquidity2Params {
        token_amount_in: 1_000_000_000,
        min_lp_amount_out: 250_000_000,
        token_amount_pre_swap: Some(0),
    }
    .encode(&mut b_add);
    let mut b_rem = [0u8; RemoveLiquidity2Params::MAX_DATA_LEN];
    let l_rem = RemoveLiquidity2Params {
        lp_amount_in: 500_000_000,
        min_amount_out: 1_800_000_000,
    }
    .encode(&mut b_rem);
    let m_liq = vec![
        AccountMeta::new_readonly(owner, true),
        AccountMeta::new(funding, false),
        AccountMeta::new(lp_ata, false),
        AccountMeta::new_readonly(transfer_auth, false),
        AccountMeta::new_readonly(perpetuals, false),
        AccountMeta::new(pool_pk, false),
        AccountMeta::new(sol_pk, false),
        AccountMeta::new_readonly(d1, false),
        AccountMeta::new_readonly(p1, false),
        AccountMeta::new(ta1, false),
        AccountMeta::new(lp_mint, false),
        AccountMeta::new_readonly(token_prog, false),
        AccountMeta::new_readonly(event_auth, false),
        AccountMeta::new_readonly(perps_id, false),
    ];
    let a_liq = vec![
        (owner, dummy_account()),
        (funding, dummy_account()),
        (lp_ata, dummy_account()),
        (transfer_auth, dummy_account()),
        (perpetuals, dummy_account()),
        (pool_pk, pool_acc.clone()),
        (sol_pk, sol_acc.clone()),
        (d1, dummy_account()),
        (p1, dummy_account()),
        (ta1, dummy_account()),
        (lp_mint, dummy_account()),
        (token_prog, dummy_account()),
        (event_auth, dummy_account()),
        (perps_id, program_account()),
    ];
    let add_pino = Instruction { program_id: pino_id, accounts: m_liq.clone(), data: b_add[..l_add].to_vec() };
    let add_anchor = Instruction { program_id: anchor_id, accounts: m_liq.clone(), data: b_add[..l_add].to_vec() };
    let rem_pino = Instruction { program_id: pino_id, accounts: m_liq.clone(), data: b_rem[..l_rem].to_vec() };
    let rem_anchor = Instruction { program_id: anchor_id, accounts: m_liq, data: b_rem[..l_rem].to_vec() };

    // 6. swap2
    let mut b_swap = [0u8; Swap2Params::MAX_DATA_LEN];
    let l_swap = Swap2Params {
        amount_in: 1_000_000_000,
        min_amount_out: 180_000_000,
    }
    .encode(&mut b_swap);
    let m_swap = vec![
        AccountMeta::new_readonly(owner, true),
        AccountMeta::new(funding, false),
        AccountMeta::new(receiving, false),
        AccountMeta::new_readonly(transfer_auth, false),
        AccountMeta::new_readonly(perpetuals, false),
        AccountMeta::new(pool_pk, false),
        AccountMeta::new(sol_pk, false),
        AccountMeta::new_readonly(d1, false),
        AccountMeta::new_readonly(p1, false),
        AccountMeta::new(ta1, false),
        AccountMeta::new(usdc_pk, false),
        AccountMeta::new_readonly(d2, false),
        AccountMeta::new_readonly(p2, false),
        AccountMeta::new(ta2, false),
        AccountMeta::new_readonly(token_prog, false),
        AccountMeta::new_readonly(event_auth, false),
        AccountMeta::new_readonly(perps_id, false),
    ];
    let a_swap = vec![
        (owner, dummy_account()),
        (funding, dummy_account()),
        (receiving, dummy_account()),
        (transfer_auth, dummy_account()),
        (perpetuals, dummy_account()),
        (pool_pk, pool_acc),
        (sol_pk, sol_acc),
        (d1, dummy_account()),
        (p1, dummy_account()),
        (ta1, dummy_account()),
        (usdc_pk, usdc_acc),
        (d2, dummy_account()),
        (p2, dummy_account()),
        (ta2, dummy_account()),
        (token_prog, dummy_account()),
        (event_auth, dummy_account()),
        (perps_id, program_account()),
    ];
    let swap_pino = Instruction { program_id: pino_id, accounts: m_swap.clone(), data: b_swap[..l_swap].to_vec() };
    let swap_anchor = Instruction { program_id: anchor_id, accounts: m_swap, data: b_swap[..l_swap].to_vec() };

    let out_dir = repo_root().join("benches").join("out");
    fs::create_dir_all(&out_dir).unwrap();

    MolluskComputeUnitBencher::new(mollusk)
        .bench(("pinocchio::parse_all_accounts", &parse_pino, &parse_accs))
        .bench(("anchor::parse_all_accounts", &parse_anchor, &parse_accs))
        .bench(("pinocchio::create_increase_position_market_request", &req_pino, &a_req))
        .bench(("anchor::create_increase_position_market_request", &req_anchor, &a_req))
        .bench(("pinocchio::instant_increase_position", &inc_pino, &a_inc))
        .bench(("anchor::instant_increase_position", &inc_anchor, &a_inc))
        .bench(("pinocchio::add_liquidity2", &add_pino, &a_liq))
        .bench(("anchor::add_liquidity2", &add_anchor, &a_liq))
        .bench(("pinocchio::remove_liquidity2", &rem_pino, &a_liq))
        .bench(("anchor::remove_liquidity2", &rem_anchor, &a_liq))
        .bench(("pinocchio::swap2", &swap_pino, &a_swap))
        .bench(("anchor::swap2", &swap_anchor, &a_swap))
        .must_pass(true)
        .out_dir(out_dir.to_str().unwrap())
        .execute();
}
