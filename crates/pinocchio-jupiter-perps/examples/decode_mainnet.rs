//! Zero-dependency off-chain mainnet decoder using the exact same `#![no_std]` zero-copy
//! `#[repr(C)]` parsers (`Pool::from_bytes`, `Custody::from_bytes`) as on-chain SBF programs.
//!
//! Run: `cargo run --example decode_mainnet`

use std::process::Command;
use pinocchio_jupiter_perps::{Custody, Pool};

const RPC: &str = "https://api.mainnet-beta.solana.com";
const POOL: &str = "5BUwFW4nRbftYTDMbgxykoFWqWHPzahFSNAaaaJtVKsq";

fn fetch_account_data(pubkey: &str) -> Vec<u8> {
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"getAccountInfo","params":["{pubkey}",{{"encoding":"base64"}}]}}"#
    );
    let out = Command::new("curl")
        .args(["-sS", "-X", "POST", RPC, "-H", "Content-Type: application/json", "-d", &body])
        .output()
        .expect("failed to execute curl");
    let json = String::from_utf8(out.stdout).expect("invalid utf-8 from rpc");
    let marker = r#""data":[""#;
    let start = json.find(marker).expect("account not found in rpc response") + marker.len();
    let end = json[start..].find('"').expect("unterminated base64 field") + start;
    b64_decode(&json[start..end])
}

fn b64_decode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    out
}

fn b58_encode(bytes: &[u8; 32]) -> String {
    const ALPH: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let mut digits = vec![0u8];
    for &byte in bytes {
        let mut carry = byte as u32;
        for d in &mut digits {
            carry += (*d as u32) << 8;
            *d = (carry % 58) as u8;
            carry /= 58;
        }
        while carry > 0 {
            digits.push((carry % 58) as u8);
            carry /= 58;
        }
    }
    let zeros = bytes.iter().take_while(|&&b| b == 0).count();
    let mut s = String::with_capacity(zeros + digits.len());
    for _ in 0..zeros {
        s.push('1');
    }
    for &d in digits.iter().rev() {
        s.push(ALPH[d as usize] as char);
    }
    s
}

fn main() {
    let pool_bytes = fetch_account_data(POOL);
    let pool = Pool::from_bytes(&pool_bytes).expect("zero-copy Pool decode failed");
    let f = &pool.tail.fees;

    println!("Jupiter Perpetuals Pool ({POOL}) — {} bytes (zero-copy #[repr(C)])", pool_bytes.len());
    println!("  Name:       {}", pool.name);
    println!("  JLP AUM:    ${:.2}M ({} raw 1e6)", pool.aum_usd() as f64 / 1e12, pool.aum_usd());
    println!("  Fees (bps): swap={} tax={} stable_swap={} add_remove_liq={} liq_reward={}",
        f.swap_bps(), f.tax_bps(), f.stable_swap_bps(), f.add_remove_liquidity_bps(), f.liquidation_reward_bps());
    println!("  Custodies ({}):", pool.custodies.len());

    for (i, custody_pk) in pool.custodies.iter().enumerate() {
        let addr = b58_encode(custody_pk);
        let bytes = fetch_account_data(&addr);
        let c = Custody::from_bytes(&bytes).expect("zero-copy Custody decode failed");
        let scale = 10f64.powi(c.decimals as i32);
        println!(
            "    [{i}] {addr} | stable={:<5} | target={:>5.2}% | owned={:>13.2} | locked={:>13.2} | max_lev={:.0}x",
            c.is_stable(),
            c.target_ratio_bps() as f64 / 100.0,
            c.assets.owned() as f64 / scale,
            c.assets.locked() as f64 / scale,
            c.pricing.max_leverage() as f64 / 10_000.0,
        );
    }
}
