#!/usr/bin/env python3
"""Clone live Jupiter Perpetuals mainnet accounts into fixtures/mainnet/.

Fetches:
- Pool (5BUwFW4nRbftYTDMbgxykoFWqWHPzahFSNAaaaJtVKsq)
- SOL Custody (7xS2gz2bTp3fwCC7knJvUWTEU9Tycczu6VhJYKgi1wdz)
- USDC Custody (G18jKKXQwBbrHeiK3C9MRXhkHsLHf7XgCSisykV46EZa)
- One live Position and one live PositionRequest discovered from recent Pool transactions.
"""

import base64
import json
import os
import time
import urllib.error
import urllib.request

RPC = os.environ.get("SOLANA_RPC_URL", "https://api.mainnet-beta.solana.com")
PROGRAM = "PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu"
POOL = "5BUwFW4nRbftYTDMbgxykoFWqWHPzahFSNAaaaJtVKsq"
SOL_CUSTODY = "7xS2gz2bTp3fwCC7knJvUWTEU9Tycczu6VhJYKgi1wdz"
USDC_CUSTODY = "G18jKKXQwBbrHeiK3C9MRXhkHsLHf7XgCSisykV46EZa"
POS_DISC = bytes([170, 188, 143, 228, 122, 64, 247, 208])
REQ_DISC = bytes([12, 38, 250, 199, 46, 154, 32, 216])

OUT_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mainnet")
os.makedirs(OUT_DIR, exist_ok=True)


def rpc(method: str, params: list):
    payload = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    for attempt in range(5):
        try:
            req = urllib.request.Request(
                RPC, data=payload, headers={"Content-Type": "application/json"}
            )
            return json.loads(urllib.request.urlopen(req, timeout=20).read())
        except urllib.error.HTTPError as e:
            if e.code == 429:
                time.sleep(2 * (attempt + 1))
            else:
                raise
    raise RuntimeError("RPC rate-limited after retries")


def save_account(name: str, pubkey: str, acc: dict):
    raw = base64.b64decode(acc["data"][0])
    with open(os.path.join(OUT_DIR, f"{name}.bin"), "wb") as f:
        f.write(raw)
    meta = {
        "pubkey": pubkey,
        "owner": acc["owner"],
        "lamports": acc["lamports"],
        "executable": acc["executable"],
        "data_len": len(raw),
    }
    with open(os.path.join(OUT_DIR, f"{name}.json"), "w") as f:
        json.dump(meta, f, indent=2)
    print(f"Saved {name}: pubkey={pubkey} len={len(raw)}")


def main():
    for name, pk in [("pool", POOL), ("custody_sol", SOL_CUSTODY), ("custody_usdc", USDC_CUSTODY)]:
        v = rpc("getAccountInfo", [pk, {"encoding": "base64"}])["result"]["value"]
        save_account(name, pk, v)
        time.sleep(0.5)

    sigs = rpc("getSignaturesForAddress", [POOL, {"limit": 25}])["result"]
    candidates = set()
    for s in sigs[:10]:
        time.sleep(0.8)
        res = rpc(
            "getTransaction",
            [s["signature"], {"encoding": "json", "maxSupportedTransactionVersion": 0}],
        ).get("result")
        if not res:
            continue
        for k in res["transaction"]["message"].get("accountKeys", []):
            candidates.add(k)
        loaded = (res.get("meta") or {}).get("loadedAddresses") or {}
        for k in loaded.get("writable", []) + loaded.get("readonly", []):
            candidates.add(k)

    cands = list(candidates)
    found = set()
    for i in range(0, len(cands), 50):
        time.sleep(0.8)
        batch = cands[i : i + 50]
        vals = rpc("getMultipleAccounts", [batch, {"encoding": "base64"}])["result"]["value"]
        for pk, acc in zip(batch, vals):
            if not acc or acc["owner"] != PROGRAM:
                continue
            raw = base64.b64decode(acc["data"][0])
            if raw[:8] == POS_DISC and "position" not in found:
                save_account("position", pk, acc)
                found.add("position")
            elif raw[:8] == REQ_DISC and "position_request" not in found:
                save_account("position_request", pk, acc)
                found.add("position_request")
        if len(found) == 2:
            break


if __name__ == "__main__":
    main()
