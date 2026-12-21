//! Negative-Test Safety-Parity Matrix:
//! Runs identical adversarial & malformed inputs against BOTH `perps_cpi_pinocchio.so` and
//! `perps_cpi_anchor.so` in Mollusk SVM, proving our 10x-15x CU reduction does NOT skip checks.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use mollusk_svm::result::ProgramResult;
use mollusk_svm::Mollusk;
use pinocchio_jupiter_perps::{Swap2Params, ID as PERPS_ID_BYTES};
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

#[test]
fn test_safety_parity_matrix_pinocchio_vs_anchor() {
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

    let parse_disc = [121u8, 189, 113, 235, 187, 22, 50, 202].to_vec();
    let parse_metas = vec![
        AccountMeta::new_readonly(pool_pk, false),
        AccountMeta::new_readonly(sol_pk, false),
        AccountMeta::new_readonly(pos_pk, false),
        AccountMeta::new_readonly(req_pk, false),
    ];

    let mut rows: Vec<(String, String, String)> = Vec::new();

    let mut assert_both_fail =
        |case: &str, metas: Vec<AccountMeta>, data: Vec<u8>, accounts: Vec<(Pubkey, Account)>| {
            let rp = mollusk.process_instruction(
                &Instruction {
                    program_id: pino_id,
                    accounts: metas.clone(),
                    data: data.clone(),
                },
                &accounts,
            );
            let ra = mollusk.process_instruction(
                &Instruction {
                    program_id: anchor_id,
                    accounts: metas,
                    data,
                },
                &accounts,
            );
            assert!(
                matches!(rp.program_result, ProgramResult::Failure(_)),
                "Pinocchio unexpectedly succeeded on negative case '{case}'"
            );
            assert!(
                matches!(ra.program_result, ProgramResult::Failure(_)),
                "Anchor unexpectedly succeeded on negative case '{case}'"
            );
            rows.push((
                case.to_string(),
                format!("{:?}", rp.program_result),
                format!("{:?}", ra.program_result),
            ));
        };

    // 1. Wrong program owner on each of the 4 accounts
    for (idx, name) in [
        (0usize, "Pool"),
        (1, "Custody"),
        (2, "Position"),
        (3, "PositionRequest"),
    ] {
        let mut accs = vec![
            (pool_pk, pool_acc.clone()),
            (sol_pk, sol_acc.clone()),
            (pos_pk, pos_acc.clone()),
            (req_pk, req_acc.clone()),
        ];
        accs[idx].1.owner = solana_sdk::system_program::ID;
        assert_both_fail(
            &format!("Wrong owner: {name}"),
            parse_metas.clone(),
            parse_disc.clone(),
            accs,
        );
    }

    // 2. Corrupted 8-byte Anchor discriminator on each of the 4 accounts
    for (idx, name) in [
        (0usize, "Pool"),
        (1, "Custody"),
        (2, "Position"),
        (3, "PositionRequest"),
    ] {
        let mut accs = vec![
            (pool_pk, pool_acc.clone()),
            (sol_pk, sol_acc.clone()),
            (pos_pk, pos_acc.clone()),
            (req_pk, req_acc.clone()),
        ];
        accs[idx].1.data[0] ^= 0xFF;
        assert_both_fail(
            &format!("Corrupted discriminator: {name}"),
            parse_metas.clone(),
            parse_disc.clone(),
            accs,
        );
    }

    // 3. Truncated account data on each of the 4 accounts
    for (idx, name) in [
        (0usize, "Pool"),
        (1, "Custody"),
        (2, "Position"),
        (3, "PositionRequest"),
    ] {
        let mut accs = vec![
            (pool_pk, pool_acc.clone()),
            (sol_pk, sol_acc.clone()),
            (pos_pk, pos_acc.clone()),
            (req_pk, req_acc.clone()),
        ];
        accs[idx].1.data.truncate(32);
        assert_both_fail(
            &format!("Truncated data (32B): {name}"),
            parse_metas.clone(),
            parse_disc.clone(),
            accs,
        );
    }

    // 4. Missing required owner signer on swap2 CPI
    {
        let owner = Pubkey::new_unique();
        let funding = Pubkey::new_unique();
        let receiving = Pubkey::new_unique();
        let transfer_auth = Pubkey::new_unique();
        let perpetuals = Pubkey::new_unique();
        let d1 = Pubkey::new_unique();
        let p1 = Pubkey::new_unique();
        let d2 = Pubkey::new_unique();
        let p2 = Pubkey::new_unique();
        let ta1 = Pubkey::new_unique();
        let ta2 = Pubkey::new_unique();
        let token_prog = Pubkey::new_unique();
        let event_auth = Pubkey::new_unique();

        let mut buf = [0u8; Swap2Params::MAX_DATA_LEN];
        let len = Swap2Params {
            amount_in: 1_000_000,
            min_amount_out: 900_000,
        }
        .encode(&mut buf);

        let metas = vec![
            AccountMeta::new_readonly(owner, false), // <-- MISSING SIGNER!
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
        let accs = vec![
            (owner, dummy_account()),
            (funding, dummy_account()),
            (receiving, dummy_account()),
            (transfer_auth, dummy_account()),
            (perpetuals, dummy_account()),
            (pool_pk, pool_acc.clone()),
            (sol_pk, sol_acc.clone()),
            (d1, dummy_account()),
            (p1, dummy_account()),
            (ta1, dummy_account()),
            (usdc_pk, usdc_acc.clone()),
            (d2, dummy_account()),
            (p2, dummy_account()),
            (ta2, dummy_account()),
            (token_prog, dummy_account()),
            (event_auth, dummy_account()),
            (perps_id, program_account()),
        ];
        assert_both_fail("Missing signer: swap2 owner", metas.clone(), buf[..len].to_vec(), accs.clone());

        // 5. Truncated instruction payload on swap2
        let mut metas_signed = metas;
        metas_signed[0].is_signer = true;
        assert_both_fail("Truncated ix data: swap2", metas_signed, buf[..12].to_vec(), accs);
    }

    // 6. Unknown instruction discriminator
    assert_both_fail(
        "Unknown 8-byte ix discriminator",
        parse_metas,
        vec![0xDE, 0xAD, 0xBE, 0xEF, 0, 0, 0, 0],
        vec![
            (pool_pk, pool_acc),
            (sol_pk, sol_acc),
            (pos_pk, pos_acc),
            (req_pk, req_acc),
        ],
    );

    println!("\n=== Safety-Parity Matrix (Pinocchio vs Anchor) ===");
    println!("| Negative Test Case | Pinocchio | Anchor | Parity |");
    println!("|---|---|---|---|");
    for (case, pino_err, anchor_err) in &rows {
        println!("| {case} | `{pino_err}` | `{anchor_err}` | PASS |");
    }
    println!("Total negative safety-parity cases verified: {}", rows.len());
}
