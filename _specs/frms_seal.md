# frms SEAL — Security Enhancement & Assurance Layer

> Hardening spec for frms to meet enterprise-grade security expectations
> before broader adoption.

---

## Current State (Audit Baseline)

### What's already solid
- Subprocess spawning uses `.arg()` chaining — no shell interpolation, no
  command injection vectors
- Clipboard passes data through stdin pipes, not shell arguments
- SSH passwords use `SSHPASS` env var, never argv (not `/proc`-visible)
- Telemetry data is scrubbed (`scrub()` + `redact_tokens()`) — no PII, no
  secrets leaked
- No hardcoded secrets in source

### What needs work
- All secrets stored as plaintext JSON on disk
- File permissions inconsistent — only `receivers.json` gets 0600
- Database connections use `NoTls`
- Secrets live as plain `String` in memory (recoverable from core dumps)
- No audit logging
- Binaries unsigned
- Telemetry is opt-out (enterprise expects opt-in or env kill-switch)

---

## SEAL-1: Encrypt Secrets at Rest (Priority 1)

### Problem
`prefs.json` contains BookStack API tokens (`bookstack_token_id`,
`bookstack_token_secret`) and a cloud SQL credential path in world-readable
plaintext. `receivers.json` has SSH passwords (0600, but still plaintext).

### Solution
Integrate OS-native credential storage for all secrets.

#### Approach: OS Keyring via `keyring` crate

| Platform | Backend                        |
|----------|--------------------------------|
| Linux    | Secret Service (D-Bus)         |
| macOS    | Security.framework (Keychain)  |
| Windows  | Credential Manager             |

The `keyring` crate wraps all three with a single API:

```rust
use keyring::Entry;

// Store
let entry = Entry::new("frms", "bookstack_token_secret")?;
entry.set_password(&token)?;

// Retrieve
let token = entry.get_password()?;

// Delete
entry.delete_credential()?;
```

#### What moves to the keyring
| Secret                    | Current location     | Keyring key                  |
|---------------------------|----------------------|------------------------------|
| BookStack token ID        | `prefs.json`         | `frms:bookstack_token_id`    |
| BookStack token secret    | `prefs.json`         | `frms:bookstack_token_secret`|
| Cloud SQL credential path | `prefs.json`         | `frms:cloud_sql_cred_path`   |
| SSH passwords (per host)  | `receivers.json`     | `frms:ssh:<host>:<user>`     |

#### Fallback (no D-Bus / headless)
If the OS keyring is unavailable (SSH session, minimal container), fall back
to an encrypted file: `~/.frms/vault.enc`.

- Derive key: `HKDF-SHA256(machine-id || uid || "frms-vault")`
- Cipher: AES-256-GCM
- The file stores a JSON map of key→secret, encrypted as a single blob

This is weaker than OS keyring (key material is derivable by any process
running as the same user) but still prevents casual `cat` exposure and
survives disk theft without the matching machine.

#### Migration
On first launch after upgrade, detect plaintext secrets in `prefs.json` /
`receivers.json`, migrate them to the keyring, and remove the plaintext
fields. Write a `"secrets_migrated": true` flag to `prefs.json` to prevent
re-migration.

#### Files touched
- `src/prefs.rs` — remove secret fields, add keyring get/set helpers
- `src/receivers.rs` — move password storage to keyring
- New: `src/vault.rs` — keyring abstraction + encrypted-file fallback
- `Cargo.toml` — add `keyring` crate (+ `aes-gcm`, `hkdf`, `sha2` for
  fallback)

---

## SEAL-2: Restrict File Permissions (Priority 2)

### Problem
`prefs.json`, `notes.json`, `sessions.json`, `persisted.json`,
`db_history.json`, and the telemetry ID file are all written with
`std::fs::write` — inheriting umask (typically 0644 = world-readable).
Only `receivers.json` calls `restrict_to_owner()`.

### Solution
1. Set `~/.frms/` directory permissions to `0700` at creation time
2. Call `restrict_to_owner()` on every file written under `~/.frms/`
3. On Windows, set ACL to owner-only via `SetNamedSecurityInfoW`

#### Implementation
Extract a helper that wraps write + permission set:

```rust
/// Write `data` to `path` and restrict to owner-only (0600 unix, ACL windows).
pub fn write_restricted(path: &Path, data: &[u8]) -> io::Result<()> {
    std::fs::write(path, data)?;
    restrict_to_owner(path)?;
    Ok(())
}
```

Replace every `std::fs::write` call under `~/.frms/` with `write_restricted`.

#### Files touched
- `src/prefs.rs` — use `write_restricted`
- `src/notes.rs` — use `write_restricted`
- `src/persisted.rs` — use `write_restricted`
- `src/session.rs` — use `write_restricted`
- `src/db_history.rs` — use `write_restricted`
- `src/telemetry.rs` — use `write_restricted` for install ID
- Shared helper in `src/port/api.rs` or a new `src/fs_util.rs`

#### Effort
Small — mechanical find-and-replace. Can ship independently of SEAL-1.

---

## SEAL-3: TLS for Database Connections (Priority 3)

### Problem
`tokio_postgres` and `mysql_async` connections use `NoTls`. Credentials and
query results travel in plaintext on the wire.

### Solution
Make TLS configurable per saved database connection.

#### Constraint
frms avoids C dependencies (zig-clang rejects `ring`). Options:

1. **`rustls` with `aws-lc-rs` backend** — pure Rust, no OpenSSL, compiles
   with zig-clang (needs testing)
2. **`native-tls`** — links system OpenSSL/Schannel; works but adds C dep
3. **Proxy approach** — tunnel through `cloud-sql-proxy` or `ssh -L` (already
   used for Cloud SQL); document as the recommended path

#### Recommended path
- Add a `tls_mode` field to saved DB connections: `None | Preferred | Required`
- Default new connections to `Preferred`
- For the Rust TLS backend, try `rustls` + `aws-lc-rs` first; if it fails
  the zig-clang build, fall back to documenting the proxy approach
- Display TLS status in the DB connection panel (lock icon)

#### Files touched
- `src/db.rs` — TLS negotiation
- `src/cloud_sql.rs` — already uses proxy; document as TLS path
- `src/ui/db_panel.rs` — TLS mode picker + status indicator
- `Cargo.toml` — conditional TLS deps

---

## SEAL-4: Zeroize Secrets in Memory (Priority 4)

### Problem
Passwords, API tokens, and the Claude CLI OAuth token are held as plain
`String` in memory. If the process core-dumps or is swapped to disk,
secrets are recoverable.

### Solution
Use the `zeroize` crate. Wrap secret-holding fields in `Zeroizing<String>`:

```rust
use zeroize::Zeroizing;

struct Prefs {
    bookstack_token: Zeroizing<String>,
    // ...
}
```

`Zeroizing<T>` overwrites the memory on `Drop`. It implements `Deref<Target=T>`
so existing code that reads the value doesn't change.

#### Scope
All fields that hold credentials, tokens, or passwords:
- `src/prefs.rs` — BookStack tokens, cloud SQL path
- `src/receivers.rs` — SSH passwords
- `src/chat_api.rs` — OAuth token read from `~/.claude/.credentials.json`
- `src/scp.rs` — password parameter
- `src/vault.rs` (new) — decrypted secrets in transit

#### Effort
Moderate — type changes propagate through serde boundaries. May need a
custom `Deserialize` impl or a wrapper that deserializes into `Zeroizing`.

#### Cargo.toml
```toml
zeroize = { version = "1", features = ["derive"] }
```

---

## SEAL-5: Audit Logging (Priority 5)

### Problem
No record of security-relevant events. Enterprise security teams expect an
audit trail for compliance reviews.

### Solution
Add a local append-only audit log at `~/.frms/audit.log` (0600).

#### Events to log
| Event                     | Data logged                              |
|---------------------------|------------------------------------------|
| App launch                | Version, timestamp                       |
| Config modified           | Which field changed (not the value)      |
| Remote connection opened  | Type (SSH/DB/BookStack), host, user      |
| Remote connection failed  | Type, host, error class (not full trace) |
| Agent session started     | Tool, model (not conversation content)   |
| Agent session ended       | Duration, exit reason                    |
| Secret accessed           | Which keyring key was read               |
| Telemetry toggled         | On/off                                   |

#### Format
Structured JSON lines (one JSON object per line) for easy parsing:

```json
{"ts":"2026-11-05T14:32:01Z","event":"remote_connect","kind":"ssh","host":"prod-1","user":"deploy","ok":true}
```

#### Rotation
Rotate at 10 MB — rename to `audit.log.1`, keep one generation. Configurable
via prefs.

#### Sensitive data rules
- Never log secret values, passwords, tokens, or conversation content
- Log the *name* of the secret accessed, not its value
- Log hostnames and usernames (these are operational, not secrets)
- Scrub paths that might contain username components

#### Files touched
- New: `src/audit.rs` — logger, rotation, event types
- Touch points in `src/prefs.rs`, `src/receivers.rs`, `src/db.rs`,
  `src/chat_api.rs`, `src/scp.rs`, `src/agent.rs` — emit events

---

## SEAL-6: Binary Signing (Priority 6)

### Problem
`.deb`/`.rpm` packages are GPG-signed at the package level, but the binary
itself is not independently verifiable.

### Solution

| Platform | Method             | Tool                        |
|----------|--------------------|-----------------------------|
| Linux    | GPG detached sig   | `gpg --detach-sign --armor` |
| Windows  | Authenticode       | `signtool` or `osslsigncode`|

Ship `frms.sig` alongside the binary in GitHub Releases. Document
verification:

```bash
gpg --verify frms.sig frms
```

#### Build pipeline change
Add a signing step to `_package/publish-github.sh` after the binary is
built. The signing key is the same GPG key used for apt repo signing
(FEB3...04EB).

#### Effort
Small — one script change + documentation.

---

## SEAL-7: Telemetry Hardening (Priority 7)

### Problem
Telemetry is opt-out by default. The install ID file has default permissions.
Enterprise deployments need a hard kill-switch.

### Solution
1. Apply `restrict_to_owner()` to the telemetry ID file (covered by SEAL-2)
2. Add environment variable override: `FRMS_TELEMETRY=off` disables telemetry
   regardless of the Profile toggle — for sysadmins deploying to fleets
3. On first launch, if no pref is set, check for `FRMS_TELEMETRY` env var
   before defaulting to enabled
4. Document the env var in the README and install guide

#### Files touched
- `src/telemetry.rs` — check env var, respect it as override

#### Effort
Tiny — one `std::env::var` check.

---

## Implementation Order

| Phase | Items   | Effort   | Ships independently |
|-------|---------|----------|---------------------|
| 1     | SEAL-2  | ~1 day   | Yes                 |
| 2     | SEAL-7  | ~1 hour  | Yes                 |
| 3     | SEAL-4  | ~2 days  | Yes                 |
| 4     | SEAL-1  | ~3 days  | Yes                 |
| 5     | SEAL-5  | ~2 days  | Yes                 |
| 6     | SEAL-3  | ~2 days  | Yes (behind config) |
| 7     | SEAL-6  | ~1 day   | Yes                 |

Total: ~12 days of focused work. Each SEAL item is independently shippable
and can go into its own release.

---

## Dependency Additions

```toml
# SEAL-1: Encrypted secrets
keyring = "3"
aes-gcm = "0.10"           # fallback vault
hkdf = "0.12"              # fallback vault
sha2 = "0.10"              # fallback vault

# SEAL-4: Memory zeroization
zeroize = { version = "1", features = ["derive"] }

# SEAL-3: TLS (if rustls works with zig-clang)
# rustls = "0.23"
# tokio-postgres-rustls = "0.12"
```

---

## Non-Goals (Out of Scope)

- FedRAMP authorization (requires Anthropic to authorize their cloud first)
- End-to-end encryption of agent conversations (Claude CLI owns that path)
- HSM/TPM integration (overkill for a desktop IDE)
- FIPS 140-3 validated crypto modules (unless a federal customer materializes)
- Network-level IDS/firewall rules (host OS responsibility)
