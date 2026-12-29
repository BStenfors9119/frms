#!/usr/bin/env bash
# Check the status of a winget-pkgs pull request.
# Usage: ./check-winget-pr.sh [PR_NUMBER]   (default: 452453 — SodaPopSystems.frms)
set -euo pipefail

PR="${1:-452453}"
REPO="microsoft/winget-pkgs"
API="https://api.github.com/repos/${REPO}"

# Optional: set GITHUB_TOKEN to raise the rate limit (unauthenticated = 60 req/hr).
AUTH=()
if [[ -n "${GITHUB_TOKEN:-}" ]]; then
  AUTH=(-H "Authorization: Bearer ${GITHUB_TOKEN}")
fi

pr_json="$(curl -fsSL "${AUTH[@]}" "${API}/pulls/${PR}")"
comments_json="$(curl -fsSL "${AUTH[@]}" "${API}/issues/${PR}/comments")"

PR_JSON="$pr_json" COMMENTS_JSON="$comments_json" python3 -I - <<'PY'
import json, os

pr = json.loads(os.environ["PR_JSON"])
comments = json.loads(os.environ["COMMENTS_JSON"])

merged = pr.get("merged")
state  = pr.get("state")
labels = [l["name"] for l in pr.get("labels", [])]

print(f"Title:   {pr.get('title')}")
print(f"URL:     {pr.get('html_url')}")
print(f"State:   {state}" + ("  (MERGED)" if merged else ""))
print(f"Labels:  {', '.join(labels) if labels else '(none)'}")
print(f"Updated: {pr.get('updated_at')}")
print(f"Comments: {len(comments)}")

if comments:
    last = comments[-1]
    body = " ".join(last.get("body", "").split())
    print(f"\nLast comment by {last['user']['login']} at {last['created_at']}:")
    print(f"  {body[:300]}")

print()
if merged:
    print("==> MERGED \U0001F389")
elif state == "closed":
    print("==> CLOSED without merge.")
else:
    print("==> Still open — not yet merged.")
PY
