#!/usr/bin/env python3
"""Saves Pyth's on-chain BTC, ETH and SOL price accounts from mainnet, for the tests. Reads only."""
import json, pathlib, urllib.request

ACCOUNTS = {
    "btc": "APgzQGGdv2qCgBkX6aHVkrGePtBVDDg68GiqaM7rmtf5",
    "eth": "7odryi4WfoMFHtv2eubdMgP1pqQMmdiXSK1N2tqZ2nRH",
    "sol": "7AviUf9nL62mcxNbQGKm4nKDQnPjswo6c5MX4D57HmyE",
}
body = {"jsonrpc": "2.0", "id": 1, "method": "getMultipleAccounts",
        "params": [list(ACCOUNTS.values()), {"encoding": "base64"}]}
request = urllib.request.Request("https://api.mainnet-beta.solana.com", json.dumps(body).encode(),
                                 {"content-type": "application/json"})
result = json.load(urllib.request.urlopen(request, timeout=30))["result"]
rows = [{"asset": name, "key": key, "owner": a["owner"], "data": a["data"][0]}
        for (name, key), a in zip(ACCOUNTS.items(), result["value"])]
out = pathlib.Path(__file__).parent.parent / "fixtures/pyth.json"
out.write_text(json.dumps({"slot": result["context"]["slot"], "accounts": rows}, indent=2) + "\n")
print(f"saved {len(rows)} accounts from slot {result['context']['slot']}")
