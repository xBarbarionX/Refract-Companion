"""Query OSV using only the names and versions of public crates in Cargo.lock."""
import json
from pathlib import Path
import tomllib
from urllib.request import Request, urlopen

packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
queries = [
    {"package": {"ecosystem": "crates.io", "name": p["name"]}, "version": p["version"]}
    for p in packages if p.get("source") == "registry+https://github.com/rust-lang/crates.io-index"
]
assert queries and not any(q["package"]["name"] == "glib" and q["version"] == "0.18.5" for q in queries)
request = Request("https://api.osv.dev/v1/querybatch", json.dumps({"queries": queries}).encode(),
                  {"Content-Type": "application/json"})
with urlopen(request, timeout=60) as response:
    results = json.load(response)["results"]
findings = 0
for query, result in zip(queries, results, strict=True):
    for advisory in result.get("vulns", []):
        print(query["package"]["name"], query["version"], advisory["id"])
        findings += 1
print(f"Checked {len(queries)} packages, {findings} advisory matches. Review target reachability for every match.")
