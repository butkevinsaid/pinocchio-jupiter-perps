use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anchor_lang::{AccountDeserialize, AnchorSerialize};
use mollusk_svm::result::ProgramResult;
use mollusk_svm::Mollusk;
use pinocchio_jupiter_perps::{
    AddLiquidity2Params, CreateIncreasePositionMarketRequestParams, Custody,
    InstantIncreasePositionParams, PerpsError, Pool, Position, PositionRequest,
    RemoveLiquidity2Params, Side, Swap2Params, ID as PERPS_ID_BYTES,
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
    let raw = fs::read(dir.join(format!("{name}.bin")))
        .unwrap_or_else(|e| panic!("failed to read {name}.bin: {e}"));
    let meta: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.join(format!("{name}.json")))
            .unwrap_or_else(|e| panic!("failed to read {name}.json: {e}")),
    )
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

// ---------------------------------------------------------------------------
// 1. Mainnet Zero-Copy Parser Equivalence Tests (Pinocchio vs Anchor)
// ---------------------------------------------------------------------------

#[test]
fn test_mainnet_pool_zero_copy_matches_anchor() {
    let (_pk, acc) = load_fixture("pool");

    let pino = Pool::from_bytes(&acc.data).expect("pinocchio Pool parse failed");
    let mut slice: &[u8] = &acc.data;
    let anchor =
        perps_cpi_anchor::state::Pool::try_deserialize(&mut slice).expect("anchor Pool failed");

    assert_eq!(pino.name, anchor.name);
    assert_eq!(pino.custodies.len(), anchor.custodies.len());
    for (p, a) in pino.custodies.iter().zip(anchor.custodies.iter()) {
        assert_eq!(p, a.as_ref());
    }
    assert_eq!(pino.aum_usd(), anchor.aum_usd);
    assert_eq!(pino.tail.limit.max_aum_usd(), anchor.limit.max_aum_usd);
    assert_eq!(
        pino.tail.limit.token_weightage_buffer_bps(),
        anchor.limit.token_weightage_buffer_bps
    );
    assert_eq!(pino.tail.limit.buffer(), anchor.limit.buffer);
    assert_eq!(pino.tail.fees.swap_bps(), anchor.fees.swap_bps);
    assert_eq!(pino.tail.fees.tax_bps(), anchor.fees.tax_bps);
    assert_eq!(
        pino.tail.fees.add_remove_liquidity_bps(),
        anchor.fees.add_remove_liquidity_bps
    );
    assert_eq!(pino.tail.fees.protocol_share_bps(), anchor.fees.protocol_share_bps);
    assert_eq!(pino.tail.pool_apr.last_updated(), anchor.pool_apr.last_updated);
    assert_eq!(pino.tail.pool_apr.fee_apr_bps(), anchor.pool_apr.fee_apr_bps);
    assert_eq!(
        pino.tail.pool_apr.realized_fee_usd(),
        anchor.pool_apr.realized_fee_usd
    );
    assert_eq!(
        pino.tail.max_request_execution_sec(),
        anchor.max_request_execution_sec
    );
    assert_eq!(pino.bump(), anchor.bump);
    assert_eq!(pino.lp_token_bump(), anchor.lp_token_bump);
    assert_eq!(pino.tail.inception_time(), anchor.inception_time);
    assert_eq!(
        pino.tail.parameter_update_oracle.prefix,
        anchor.parameter_update_oracle.prefix
    );
    assert_eq!(
        pino.tail.parameter_update_oracle.key,
        anchor.parameter_update_oracle.key
    );
    assert_eq!(pino.tail.aum_usd_updated_at(), anchor.aum_usd_updated_at);
}

#[test]
fn test_mainnet_custodies_zero_copy_matches_anchor() {
    for fixture in ["custody_sol", "custody_usdc"] {
        let (_pk, acc) = load_fixture(fixture);

        let pino = Custody::from_bytes(&acc.data).expect("pinocchio Custody parse failed");
        let mut slice: &[u8] = &acc.data;
        let anchor = perps_cpi_anchor::state::Custody::try_deserialize(&mut slice)
            .expect("anchor Custody failed");

        assert_eq!(&pino.pool, anchor.pool.as_ref());
        assert_eq!(&pino.mint, anchor.mint.as_ref());
        assert_eq!(&pino.token_account, anchor.token_account.as_ref());
        assert_eq!(pino.decimals, anchor.decimals);
        assert_eq!(pino.is_stable(), anchor.is_stable);
        assert_eq!(pino.oracle.oracle_account(), anchor.oracle.oracle_account.as_ref());
        assert_eq!(pino.oracle.buffer(), anchor.oracle.buffer);
        assert_eq!(pino.oracle.max_price_age_sec(), anchor.oracle.max_price_age_sec);
        assert_eq!(
            pino.pricing.trade_impact_fee_scalar(),
            anchor.pricing.trade_impact_fee_scalar
        );
        assert_eq!(pino.pricing.max_leverage(), anchor.pricing.max_leverage);
        assert_eq!(
            pino.permissions.allow_swap(),
            anchor.permissions.allow_swap
        );
        assert_eq!(
            pino.permissions.allow_increase_position(),
            anchor.permissions.allow_increase_position
        );
        assert_eq!(pino.target_ratio_bps(), anchor.target_ratio_bps);
        assert_eq!(pino.assets.fees_reserves(), anchor.assets.fees_reserves);
        assert_eq!(pino.assets.owned(), anchor.assets.owned);
        assert_eq!(pino.assets.locked(), anchor.assets.locked);
        assert_eq!(pino.assets.guaranteed_usd(), anchor.assets.guaranteed_usd);
        assert_eq!(
            pino.funding_rate_state.cumulative_interest_rate(),
            anchor.funding_rate_state.cumulative_interest_rate
        );
        assert_eq!(pino.bump, anchor.bump);
        assert_eq!(pino.token_account_bump, anchor.token_account_bump);
        assert_eq!(pino.increase_position_bps(), anchor.increase_position_bps);
        assert_eq!(pino.decrease_position_bps(), anchor.decrease_position_bps);
        assert_eq!(pino.max_position_size_usd(), anchor.max_position_size_usd);
        assert_eq!(&pino.doves_oracle, anchor.doves_oracle.as_ref());
        assert_eq!(&pino.doves_ag_oracle, anchor.doves_ag_oracle.as_ref());
        assert_eq!(
            pino.price_impact_buffer.open_interest_at(0),
            anchor.price_impact_buffer.open_interest[0]
        );
        assert_eq!(
            pino.price_impact_buffer.open_interest_at(59),
            anchor.price_impact_buffer.open_interest[59]
        );
        assert_eq!(
            pino.price_impact_buffer.exponent().to_bits(),
            anchor.price_impact_buffer.exponent.to_bits()
        );
        assert_eq!(
            pino.borrow_lend_parameters.borrows_limit_in_bps(),
            anchor.borrow_lend_parameters.borrows_limit_in_bps
        );
        assert_eq!(pino.debt(), anchor.debt);
        assert_eq!(
            pino.borrow_lend_interests_accured(),
            anchor.borrow_lend_interests_accured
        );
        assert_eq!(
            pino.borrow_limit_in_token_amount(),
            anchor.borrow_limit_in_token_amount
        );
        assert_eq!(pino.min_interest_fee_bps(), anchor.min_interest_fee_bps);
        assert_eq!(
            pino.min_interest_fee_grace_period_seconds(),
            anchor.min_interest_fee_grace_period_seconds
        );
    }
}

#[test]
fn test_mainnet_position_zero_copy_matches_anchor() {
    let (_pk, acc) = load_fixture("position");

    let pino = Position::from_bytes(&acc.data).expect("pinocchio Position parse failed");
    let mut slice: &[u8] = &acc.data;
    let anchor = perps_cpi_anchor::state::Position::try_deserialize(&mut slice)
        .expect("anchor Position failed");

    assert_eq!(&pino.owner, anchor.owner.as_ref());
    assert_eq!(&pino.pool, anchor.pool.as_ref());
    assert_eq!(&pino.custody, anchor.custody.as_ref());
    assert_eq!(&pino.collateral_custody, anchor.collateral_custody.as_ref());
    assert_eq!(pino.open_time(), anchor.open_time);
    assert_eq!(pino.update_time(), anchor.update_time);
    assert_eq!(pino.side().unwrap() as u8, anchor.side as u8);
    assert_eq!(pino.price(), anchor.price);
    assert_eq!(pino.size_usd(), anchor.size_usd);
    assert_eq!(pino.collateral_usd(), anchor.collateral_usd);
    assert_eq!(pino.realised_pnl_usd(), anchor.realised_pnl_usd);
    assert_eq!(
        pino.cumulative_interest_snapshot(),
        anchor.cumulative_interest_snapshot
    );
    assert_eq!(pino.locked_amount(), anchor.locked_amount);
    assert_eq!(pino.bump, anchor.bump);
}

#[test]
fn test_mainnet_position_request_zero_copy_matches_anchor() {
    let (_pk, acc) = load_fixture("position_request");

    let pino =
        PositionRequest::from_bytes(&acc.data).expect("pinocchio PositionRequest parse failed");
    let mut slice: &[u8] = &acc.data;
    let anchor = perps_cpi_anchor::state::PositionRequest::try_deserialize(&mut slice)
        .expect("anchor PositionRequest failed");

    assert_eq!(&pino.header.owner, anchor.owner.as_ref());
    assert_eq!(&pino.header.pool, anchor.pool.as_ref());
    assert_eq!(&pino.header.custody, anchor.custody.as_ref());
    assert_eq!(&pino.header.position, anchor.position.as_ref());
    assert_eq!(&pino.header.mint, anchor.mint.as_ref());
    assert_eq!(pino.header.open_time(), anchor.open_time);
    assert_eq!(pino.header.update_time(), anchor.update_time);
    assert_eq!(pino.header.size_usd_delta(), anchor.size_usd_delta);
    assert_eq!(pino.header.collateral_delta(), anchor.collateral_delta);
    assert_eq!(
        pino.header.request_change().unwrap() as u8,
        anchor.request_change as u8
    );
    assert_eq!(
        pino.header.request_type().unwrap() as u8,
        anchor.request_type as u8
    );
    assert_eq!(pino.header.side().unwrap() as u8, anchor.side as u8);
    assert_eq!(pino.price_slippage, anchor.price_slippage);
    assert_eq!(pino.jupiter_minimum_out, anchor.jupiter_minimum_out);
    assert_eq!(pino.pre_swap_amount, anchor.pre_swap_amount);
    assert_eq!(pino.trigger_price, anchor.trigger_price);
    assert_eq!(pino.trigger_above_threshold, anchor.trigger_above_threshold);
    assert_eq!(pino.entire_position, anchor.entire_position);
    assert_eq!(pino.executed, anchor.executed);
    assert_eq!(pino.counter, anchor.counter);
    assert_eq!(pino.bump, anchor.bump);
    assert_eq!(
        pino.referral.map(|r| *r),
        anchor.referral.map(|p| p.to_bytes())
    );
}

#[test]
fn test_parser_rejects_corrupted_accounts() {
    assert_eq!(Custody::from_bytes(&[0u8; 16]), Err(PerpsError::AccountDataTooSmall));
    assert_eq!(Position::from_bytes(&[0u8; 210]), Err(PerpsError::InvalidDiscriminator));
    assert_eq!(Pool::from_bytes(&[0u8; 300]), Err(PerpsError::InvalidDiscriminator));
    assert_eq!(
        PositionRequest::from_bytes(&[0u8; 300]),
        Err(PerpsError::InvalidDiscriminator)
    );
}

// ---------------------------------------------------------------------------
// 2. Instruction Encoding Wire-Compatibility Tests
// ---------------------------------------------------------------------------

#[test]
fn test_cpi_instruction_serialization_matches_anchor() {
    // 1. create_increase_position_market_request
    for jup_min in [None, Some(1_234_567u64)] {
        let p = CreateIncreasePositionMarketRequestParams {
            size_usd_delta: 500_000_000,
            collateral_token_delta: 100_000_000,
            side: Side::Long,
            price_slippage: 185_000_000,
            jupiter_minimum_out: jup_min,
            counter: 42,
        };
        let mut buf = [0u8; CreateIncreasePositionMarketRequestParams::MAX_DATA_LEN];
        let len = p.encode(&mut buf);

        let ap = perps_cpi_anchor::state::CreateIncreasePositionMarketRequestParams {
            size_usd_delta: 500_000_000,
            collateral_token_delta: 100_000_000,
            side: perps_cpi_anchor::state::Side::Long,
            price_slippage: 185_000_000,
            jupiter_minimum_out: jup_min,
            counter: 42,
        };
        let mut expected = CreateIncreasePositionMarketRequestParams::DISCRIMINATOR.to_vec();
        ap.serialize(&mut expected).unwrap();
        assert_eq!(&buf[..len], expected.as_slice());
    }

    // 2. instant_increase_position
    for coll in [None, Some(9_999_999u64)] {
        let p = InstantIncreasePositionParams {
            size_usd_delta: 250_000_000,
            collateral_token_delta: coll,
            side: Side::Short,
            price_slippage: 180_000_000,
            request_time: 1_797_875_000,
        };
        let mut buf = [0u8; InstantIncreasePositionParams::MAX_DATA_LEN];
        let len = p.encode(&mut buf);

        let ap = perps_cpi_anchor::state::InstantIncreasePositionParams {
            size_usd_delta: 250_000_000,
            collateral_token_delta: coll,
            side: perps_cpi_anchor::state::Side::Short,
            price_slippage: 180_000_000,
            request_time: 1_797_875_000,
        };
        let mut expected = InstantIncreasePositionParams::DISCRIMINATOR.to_vec();
        ap.serialize(&mut expected).unwrap();
        assert_eq!(&buf[..len], expected.as_slice());
    }

    // 3. add_liquidity2
    for pre in [None, Some(50_000u64)] {
        let p = AddLiquidity2Params {
            token_amount_in: 1_000_000_000,
            min_lp_amount_out: 250_000_000,
            token_amount_pre_swap: pre,
        };
        let mut buf = [0u8; AddLiquidity2Params::MAX_DATA_LEN];
        let len = p.encode(&mut buf);

        let ap = perps_cpi_anchor::state::AddLiquidity2Params {
            token_amount_in: 1_000_000_000,
            min_lp_amount_out: 250_000_000,
            token_amount_pre_swap: pre,
        };
        let mut expected = AddLiquidity2Params::DISCRIMINATOR.to_vec();
        ap.serialize(&mut expected).unwrap();
        assert_eq!(&buf[..len], expected.as_slice());
    }

    // 4. remove_liquidity2
    {
        let p = RemoveLiquidity2Params {
            lp_amount_in: 500_000_000,
            min_amount_out: 1_900_000_000,
        };
        let mut buf = [0u8; RemoveLiquidity2Params::MAX_DATA_LEN];
        let len = p.encode(&mut buf);

        let ap = perps_cpi_anchor::state::RemoveLiquidity2Params {
            lp_amount_in: 500_000_000,
            min_amount_out: 1_900_000_000,
        };
        let mut expected = RemoveLiquidity2Params::DISCRIMINATOR.to_vec();
        ap.serialize(&mut expected).unwrap();
        assert_eq!(&buf[..len], expected.as_slice());
    }

    // 5. swap2
    {
        let p = Swap2Params {
            amount_in: 1_000_000_000,
            min_amount_out: 180_000_000,
        };
        let mut buf = [0u8; Swap2Params::MAX_DATA_LEN];
        let len = p.encode(&mut buf);

        let ap = perps_cpi_anchor::state::Swap2Params {
            amount_in: 1_000_000_000,
            min_amount_out: 180_000_000,
        };
        let mut expected = Swap2Params::DISCRIMINATOR.to_vec();
        ap.serialize(&mut expected).unwrap();
        assert_eq!(&buf[..len], expected.as_slice());
    }
}

// ---------------------------------------------------------------------------
// 3. Mollusk SVM CU & Binary Size Benchmark Suite (Pinocchio vs Anchor)
// ---------------------------------------------------------------------------

fn dummy_account() -> Account {
    Account {
        lamports: 10_000_000,
        data: vec![],
        owner: solana_sdk::system_program::ID,
        executable: false,
        rent_epoch: 0,
    }
}

fn program_account(_program_id: Pubkey) -> Account {
    Account {
        lamports: 1_000_000,
        data: vec![],
        owner: solana_sdk::bpf_loader_upgradeable::ID,
        executable: true,
        rent_epoch: 0,
    }
}

#[test]
fn benchmark_pinocchio_vs_anchor_cu_and_binary_size() {
    let deploy_dir = repo_root().join("target").join("deploy");
    std::env::set_var("SBF_OUT_DIR", &deploy_dir);

    let perps_id = Pubkey::new_from_array(PERPS_ID_BYTES);
    let pino_id = Pubkey::new_unique();
    let anchor_id = perps_cpi_anchor::ID;

    let pino_elf = deploy_dir.join("perps_cpi_pinocchio.so");
    let anchor_elf = deploy_dir.join("perps_cpi_anchor.so");
    let callee_elf = deploy_dir.join("perps_callee_verifier.so");

    let pino_size = fs::metadata(&pino_elf)
        .expect("missing perps_cpi_pinocchio.so - run scripts/build_sbf.sh first")
        .len();
    let anchor_size = fs::metadata(&anchor_elf)
        .expect("missing perps_cpi_anchor.so - run scripts/build_sbf.sh first")
        .len();
    assert!(callee_elf.exists(), "missing perps_callee_verifier.so");

    // Set up Mollusk with both wrapper programs + the verifier callee at PERPHjGB...
    let mut mollusk = Mollusk::default();
    mollusk.add_program(&perps_id, "perps_callee_verifier", &mollusk_svm::program::loader_keys::LOADER_V3);
    mollusk.add_program(&pino_id, "perps_cpi_pinocchio", &mollusk_svm::program::loader_keys::LOADER_V3);
    mollusk.add_program(&anchor_id, "perps_cpi_anchor", &mollusk_svm::program::loader_keys::LOADER_V3);

    // Load real cloned mainnet accounts!
    let (pool_pk, pool_acc) = load_fixture("pool");
    let (sol_custody_pk, sol_custody_acc) = load_fixture("custody_sol");
    let (usdc_custody_pk, usdc_custody_acc) = load_fixture("custody_usdc");
    let (pos_pk, pos_acc) = load_fixture("position");
    let (req_pk, req_acc) = load_fixture("position_request");

    let mut rows: Vec<(&'static str, u64, u64)> = Vec::new();

    // Helper to execute identical ix against Pinocchio & Anchor and record CUs.
    let mut bench_case = |label: &'static str,
                          metas: Vec<AccountMeta>,
                          data: Vec<u8>,
                          accounts: Vec<(Pubkey, Account)>| {
        let ix_pino = Instruction {
            program_id: pino_id,
            accounts: metas.clone(),
            data: data.clone(),
        };
        let res_pino = mollusk.process_instruction(&ix_pino, &accounts);
        assert_eq!(
            res_pino.program_result,
            ProgramResult::Success,
            "Pinocchio failed on {label}: {:?}",
            res_pino.program_result
        );

        let ix_anchor = Instruction {
            program_id: anchor_id,
            accounts: metas,
            data,
        };
        let res_anchor = mollusk.process_instruction(&ix_anchor, &accounts);
        assert_eq!(
            res_anchor.program_result,
            ProgramResult::Success,
            "Anchor failed on {label}: {:?}",
            res_anchor.program_result
        );

        rows.push((
            label,
            res_pino.compute_units_consumed,
            res_anchor.compute_units_consumed,
        ));
    };

    // Case 1: parse_all_accounts (Pool + Custody + Position + PositionRequest)
    {
        let disc = [121u8, 189, 113, 235, 187, 22, 50, 202].to_vec();
        let metas = vec![
            AccountMeta::new_readonly(pool_pk, false),
            AccountMeta::new_readonly(sol_custody_pk, false),
            AccountMeta::new_readonly(pos_pk, false),
            AccountMeta::new_readonly(req_pk, false),
        ];
        let accounts = vec![
            (pool_pk, pool_acc.clone()),
            (sol_custody_pk, sol_custody_acc.clone()),
            (pos_pk, pos_acc.clone()),
            (req_pk, req_acc.clone()),
        ];
        bench_case("parse_all_accounts (4 mainnet accs)", metas, disc, accounts);
    }

    // Common dummy keys for CPI cases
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
    let doves1 = Pubkey::new_unique();
    let pyth1 = Pubkey::new_unique();
    let doves2 = Pubkey::new_unique();
    let pyth2 = Pubkey::new_unique();
    let custody_ta1 = Pubkey::new_unique();
    let custody_ta2 = Pubkey::new_unique();
    let lp_mint = Pubkey::new_unique();
    let token_prog = Pubkey::new_unique();
    let ata_prog = Pubkey::new_unique();
    let sys_prog = solana_sdk::system_program::ID;
    let event_auth = Pubkey::new_unique();

    // Case 2: create_increase_position_market_request (16 accounts)
    {
        let mut buf = [0u8; CreateIncreasePositionMarketRequestParams::MAX_DATA_LEN];
        let len = CreateIncreasePositionMarketRequestParams {
            size_usd_delta: 500_000_000,
            collateral_token_delta: 100_000_000,
            side: Side::Long,
            price_slippage: 185_000_000,
            jupiter_minimum_out: Some(99_000_000),
            counter: 7,
        }
        .encode(&mut buf);

        let metas = vec![
            AccountMeta::new(owner, true),
            AccountMeta::new(funding, false),
            AccountMeta::new_readonly(perpetuals, false),
            AccountMeta::new_readonly(pool_pk, false),
            AccountMeta::new(pos_pk, false),
            AccountMeta::new(req_pk, false),
            AccountMeta::new(pos_req_ata, false),
            AccountMeta::new_readonly(sol_custody_pk, false),
            AccountMeta::new_readonly(usdc_custody_pk, false),
            AccountMeta::new_readonly(input_mint, false),
            AccountMeta::new_readonly(perps_id, false), // referral = None
            AccountMeta::new_readonly(token_prog, false),
            AccountMeta::new_readonly(ata_prog, false),
            AccountMeta::new_readonly(sys_prog, false),
            AccountMeta::new_readonly(event_auth, false),
            AccountMeta::new_readonly(perps_id, false),
        ];
        let accounts = vec![
            (owner, dummy_account()),
            (funding, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (pos_pk, pos_acc.clone()),
            (req_pk, req_acc.clone()),
            (pos_req_ata, dummy_account()),
            (sol_custody_pk, sol_custody_acc.clone()),
            (usdc_custody_pk, usdc_custody_acc.clone()),
            (input_mint, dummy_account()),
            (token_prog, dummy_account()),
            (ata_prog, dummy_account()),
            (sys_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account(perps_id)),
        ];
        bench_case(
            "create_increase_position_market_request (16 accs)",
            metas,
            buf[..len].to_vec(),
            accounts,
        );
    }

    // Case 3: instant_increase_position (20 accounts)
    {
        let mut buf = [0u8; InstantIncreasePositionParams::MAX_DATA_LEN];
        let len = InstantIncreasePositionParams {
            size_usd_delta: 250_000_000,
            collateral_token_delta: Some(50_000_000),
            side: Side::Long,
            price_slippage: 185_000_000,
            request_time: 1_797_875_700,
        }
        .encode(&mut buf);

        let metas = vec![
            AccountMeta::new_readonly(keeper, true),
            AccountMeta::new_readonly(api_keeper, true),
            AccountMeta::new(owner, true),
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
            AccountMeta::new(custody_ta2, false),
            AccountMeta::new_readonly(perps_id, false), // token_ledger = None
            AccountMeta::new_readonly(perps_id, false), // referral = None
            AccountMeta::new_readonly(token_prog, false),
            AccountMeta::new_readonly(sys_prog, false),
            AccountMeta::new_readonly(event_auth, false),
            AccountMeta::new_readonly(perps_id, false),
        ];
        let accounts = vec![
            (keeper, dummy_account()),
            (api_keeper, dummy_account()),
            (owner, dummy_account()),
            (funding, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (pos_pk, pos_acc.clone()),
            (sol_custody_pk, sol_custody_acc.clone()),
            (doves1, dummy_account()),
            (pyth1, dummy_account()),
            (usdc_custody_pk, usdc_custody_acc.clone()),
            (doves2, dummy_account()),
            (pyth2, dummy_account()),
            (custody_ta2, dummy_account()),
            (token_prog, dummy_account()),
            (sys_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account(perps_id)),
        ];
        bench_case(
            "instant_increase_position (20 accs)",
            metas,
            buf[..len].to_vec(),
            accounts,
        );
    }

    // Case 4: add_liquidity2 (14 accounts)
    {
        let mut buf = [0u8; AddLiquidity2Params::MAX_DATA_LEN];
        let len = AddLiquidity2Params {
            token_amount_in: 1_000_000_000,
            min_lp_amount_out: 250_000_000,
            token_amount_pre_swap: Some(0),
        }
        .encode(&mut buf);

        let metas = vec![
            AccountMeta::new_readonly(owner, true),
            AccountMeta::new(funding, false),
            AccountMeta::new(lp_ata, false),
            AccountMeta::new_readonly(transfer_auth, false),
            AccountMeta::new_readonly(perpetuals, false),
            AccountMeta::new(pool_pk, false),
            AccountMeta::new(sol_custody_pk, false),
            AccountMeta::new_readonly(doves1, false),
            AccountMeta::new_readonly(pyth1, false),
            AccountMeta::new(custody_ta1, false),
            AccountMeta::new(lp_mint, false),
            AccountMeta::new_readonly(token_prog, false),
            AccountMeta::new_readonly(event_auth, false),
            AccountMeta::new_readonly(perps_id, false),
        ];
        let accounts = vec![
            (owner, dummy_account()),
            (funding, dummy_account()),
            (lp_ata, dummy_account()),
            (transfer_auth, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (sol_custody_pk, sol_custody_acc.clone()),
            (doves1, dummy_account()),
            (pyth1, dummy_account()),
            (custody_ta1, dummy_account()),
            (lp_mint, dummy_account()),
            (token_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account(perps_id)),
        ];
        bench_case(
            "add_liquidity2 (14 accs)",
            metas,
            buf[..len].to_vec(),
            accounts,
        );
    }

    // Case 5: remove_liquidity2 (14 accounts)
    {
        let mut buf = [0u8; RemoveLiquidity2Params::MAX_DATA_LEN];
        let len = RemoveLiquidity2Params {
            lp_amount_in: 500_000_000,
            min_amount_out: 1_800_000_000,
        }
        .encode(&mut buf);

        let metas = vec![
            AccountMeta::new_readonly(owner, true),
            AccountMeta::new(receiving, false),
            AccountMeta::new(lp_ata, false),
            AccountMeta::new_readonly(transfer_auth, false),
            AccountMeta::new_readonly(perpetuals, false),
            AccountMeta::new(pool_pk, false),
            AccountMeta::new(sol_custody_pk, false),
            AccountMeta::new_readonly(doves1, false),
            AccountMeta::new_readonly(pyth1, false),
            AccountMeta::new(custody_ta1, false),
            AccountMeta::new(lp_mint, false),
            AccountMeta::new_readonly(token_prog, false),
            AccountMeta::new_readonly(event_auth, false),
            AccountMeta::new_readonly(perps_id, false),
        ];
        let accounts = vec![
            (owner, dummy_account()),
            (receiving, dummy_account()),
            (lp_ata, dummy_account()),
            (transfer_auth, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (sol_custody_pk, sol_custody_acc.clone()),
            (doves1, dummy_account()),
            (pyth1, dummy_account()),
            (custody_ta1, dummy_account()),
            (lp_mint, dummy_account()),
            (token_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account(perps_id)),
        ];
        bench_case(
            "remove_liquidity2 (14 accs)",
            metas,
            buf[..len].to_vec(),
            accounts,
        );
    }

    // Case 6: swap2 (17 accounts)
    {
        let mut buf = [0u8; Swap2Params::MAX_DATA_LEN];
        let len = Swap2Params {
            amount_in: 1_000_000_000,
            min_amount_out: 180_000_000,
        }
        .encode(&mut buf);

        let metas = vec![
            AccountMeta::new_readonly(owner, true),
            AccountMeta::new(funding, false),
            AccountMeta::new(receiving, false),
            AccountMeta::new_readonly(transfer_auth, false),
            AccountMeta::new_readonly(perpetuals, false),
            AccountMeta::new(pool_pk, false),
            AccountMeta::new(sol_custody_pk, false),
            AccountMeta::new_readonly(doves1, false),
            AccountMeta::new_readonly(pyth1, false),
            AccountMeta::new(custody_ta1, false),
            AccountMeta::new(usdc_custody_pk, false),
            AccountMeta::new_readonly(doves2, false),
            AccountMeta::new_readonly(pyth2, false),
            AccountMeta::new(custody_ta2, false),
            AccountMeta::new_readonly(token_prog, false),
            AccountMeta::new_readonly(event_auth, false),
            AccountMeta::new_readonly(perps_id, false),
        ];
        let accounts = vec![
            (owner, dummy_account()),
            (funding, dummy_account()),
            (receiving, dummy_account()),
            (transfer_auth, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (sol_custody_pk, sol_custody_acc.clone()),
            (doves1, dummy_account()),
            (pyth1, dummy_account()),
            (custody_ta1, dummy_account()),
            (usdc_custody_pk, usdc_custody_acc.clone()),
            (doves2, dummy_account()),
            (pyth2, dummy_account()),
            (custody_ta2, dummy_account()),
            (token_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account(perps_id)),
        ];
        bench_case("swap2 (17 accs)", metas, buf[..len].to_vec(), accounts);
    }

    // Print Markdown benchmark table
    println!("\n=== Mollusk SVM Compute Unit Benchmark (Cloned Mainnet Accounts) ===");
    println!("| Instruction | Pinocchio (CU) | Anchor (CU) | Saved (CU) | Reduction | Speedup |");
    println!("|---|---:|---:|---:|---:|---:|");
    for (name, pino_cu, anchor_cu) in &rows {
        let saved = anchor_cu.saturating_sub(*pino_cu);
        let pct = (saved as f64 / *anchor_cu as f64) * 100.0;
        let mult = *anchor_cu as f64 / *pino_cu as f64;
        println!(
            "| {name} | {pino_cu} | {anchor_cu} | {saved} | -{pct:.1}% | {mult:.2}x |"
        );
        assert!(
            pino_cu < anchor_cu,
            "Expected Pinocchio ({pino_cu}) < Anchor ({anchor_cu}) for {name}"
        );
    }

    let size_saved = anchor_size.saturating_sub(pino_size);
    let size_pct = (size_saved as f64 / anchor_size as f64) * 100.0;
    let size_ratio = anchor_size as f64 / pino_size as f64;
    println!("\n=== Compiled SBF ELF Binary Size ===");
    println!("| Program | Binary Size (bytes) | Size (KB) |");
    println!("|---|---:|---:|");
    println!(
        "| perps_cpi_pinocchio.so | {pino_size} | {:.2} KB |",
        pino_size as f64 / 1024.0
    );
    println!(
        "| perps_cpi_anchor.so | {anchor_size} | {:.2} KB |",
        anchor_size as f64 / 1024.0
    );
    println!(
        "| Savings | -{size_saved} bytes (-{size_pct:.1}%) | {size_ratio:.1}x smaller |"
    );
    assert!(pino_size < anchor_size);
}
