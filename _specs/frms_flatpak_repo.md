# frms Flatpak Repo — install frms from COSMIC Store via a SodaPop repo

> Ship frms as a Flatpak from a SodaPop-hosted Flatpak repository, so that on
> Fedora Atomic desktops (Silverblue, COSMIC Atomic) a user adds the SodaPop
> repo once and frms then shows up in COSMIC Store / GNOME Software, installs
> like any other app, appears in the app list, and updates through the store.
>
> Written 2026-12-26. Status: proposed.

---

## Why (Current State)

### How frms ships today
| Channel | Where | Notes |
|---|---|---|
| RPM / dnf | `http://10.24.3.9:8090/frms/` (nginx container `dnf-repo` on Fraiser) | `package.sh rpm --deploy`. Versions 0.0.5, 0.1.2, 0.1.5, 0.2.0 |
| deb / apt | `https://apt.sodapopsystems.com/apt-repo` component `frms` | `_package/_release.sh`, signed with SodaPop key `…C31F 3FFF 06A0 04EB` |
| Windows | GitHub Release zip + winget | `package.sh exe --publish` |

### Why dnf doesn't work on Atomic desktops
Checked on cosmic ranch (`172.16.16.3`, Fedora 44 COSMIC Atomic):

- **COSMIC Store installs Flatpaks only.** It reaches RPM repos only through
  PackageKit, and PackageKit isn't installed, which is normal on Atomic. Its
  sources are the Flatpak remotes `fedora`, `flathub` and `cosmic`.
- An RPM from a dnf repo can only reach the host through `rpm-ostree install`,
  which layers it into the system image. The user doesn't want that for apps.
- An RPM installed inside a toolbox (cosmic ranch's `apps` toolbox has frms 0.1.1
  from a local RPM, 2026-06-28) never shows in the app list. Its `.desktop` file
  stays inside the container.

**Conclusion:** the only way to get "add a repo, then frms is a normal store app"
on Atomic is a Flatpak repo.

---

## Goals / Non-goals

**Goals**
1. `com.sodapopsystems.frms` installable from COSMIC Store after adding the SodaPop
   Flatpak remote, with its name, icon, description and version in the store.
2. Updates appear in COSMIC Store when a new version is published.
3. frms keeps working as an IDE: terminals, Claude panes, SSH receivers, scp,
   Cloud SQL proxy, web preview. All of these act on the **host**, not a sandbox.
4. One command publishes a new version: `./package.sh flatpak --deploy`.
5. Prefs and history are shared with the RPM/toolbox installs (no migration).

**Non-goals**
- Flathub submission. Flathub would reject the `org.freedesktop.Flatpak`
  host-escape permission this needs, and frms is proprietary.
- Replacing the dnf/apt/winget channels. Those stay.
- Real sandboxing. An IDE that runs shells, `ssh` and `claude` on the user's
  machine is a host tool. Flatpak is used here for **distribution**.

---

## FP-1: Run child processes on the host (code change, prerequisite)

### Problem
Inside a Flatpak, `Command::new("x")` runs `x` from the Flatpak runtime, not the
host. The runtime has none of `claude`, `ssh`, `sshpass`, `scp`,
`cloud-sql-proxy`, `node`, `ffmpeg`, `yt-dlp` or the browsers, and the user's
`$SHELL` and toolchains aren't there either. `ps` would only see sandbox
processes.

### Spawn sites (unix)
| File | Spawns | In Flatpak |
|---|---|---|
| `terminal/mod.rs:334` (`spawn_args`), called from `terminals.rs:144,179`, `session.rs:60,80`, `app.rs:7946` | login shell, `claude` and other agent tools, `sshpass ssh` receivers | **host** |
| `port/unix/shell.rs` | `$SHELL` / `/bin/sh` | **host**: resolve the *host* user's shell |
| `chat_api.rs:197` | `claude` | **host** |
| `scp.rs:36` | `sshpass` + `scp` | **host** |
| `cloud_sql.rs:303` | `cloud-sql-proxy` | **host** |
| `port/unix/proc.rs:12` | `ps` | **host** |
| `splash_video.rs` | `which`, `curl`, `chmod`, `yt-dlp`, `ffmpeg`, `node` | **host** |
| `cdp.rs`, `app.rs:9507-9690` | chromium / chrome / firefox (already has a `flatpak-spawn --host` fallback for toolbox) | **host** (make it the first choice when in a Flatpak) |
| `bookstack.rs:645`, `stats.rs:185`, `models.rs:45`, `telemetry.rs:217` | `curl` | sandbox (the runtime has curl) |
| `port/unix/clipboard.rs` | `wl-copy` / `wl-paste` (`xclip` fallback) | sandbox: bundle `wl-clipboard` in the manifest |
| `port/unix/notify.rs:27` | `notify-send` | sandbox: bundle `libnotify` (talks to `org.freedesktop.Notifications`) |

### Solution
Add `port::unix::host` with one function that every host-bound spawn site uses:

```rust
/// True when running inside a Flatpak sandbox.
pub fn in_flatpak() -> bool { std::path::Path::new("/.flatpak-info").exists() }

/// (program, args) to run `prog args…` on the host.
/// Outside a Flatpak this returns them unchanged.
pub fn host_argv(prog: &str, args: &[String]) -> (String, Vec<String>) {
    if !in_flatpak() { return (prog.into(), args.to_vec()); }
    let mut a = vec!["--host".into(), "--watch-bus".into(), prog.into()];
    a.extend_from_slice(args);
    ("flatpak-spawn".into(), a)
}
```

Both `std`/`tokio` `Command` sites and the PTY `CommandBuilder` go through it.

### Details to get right
- **Environment.** `flatpak-spawn --host` does **not** pass the sandbox's
  environment through. It passes only what's given as `--env=K=V`. Terminals need
  `TERM`, `COLORTERM`, and `cwd` via `--directory=`.
- **SSHPASS must not go into argv.** `--env=SSHPASS=…` would put the password in
  the sandbox's `/proc/<pid>/cmdline`, which reverses the SEAL guarantee
  ("SSH passwords use `SSHPASS` env var, never argv"). Instead, write the password
  to a pipe, pass the read end with `--forward-fd=N`, and run `sshpass -d N`.
- **Login shell.** Inside the sandbox `$SHELL` may not match the host. Resolve it on
  the host once (`flatpak-spawn --host getent passwd $USER`, field 7) and cache it.
- **`which`** (`splash_video.rs`) has to check the host:
  `flatpak-spawn --host which x`.
- **Killing children** (`cloud_sql.rs` `child.kill()`). Killing `flatpak-spawn`
  forwards the signal to the host process. Verify this in FP-0.

### FP-0 spike: PTY behavior through `flatpak-spawn` (do first)
The main technical risk is the embedded terminals. Before building anything else,
check inside a throwaway Flatpak (or `flatpak run --command=sh` on any app with
`--talk-name=org.freedesktop.Flatpak`):

1. A host login shell in a PTY: prompt, colors, job control (`Ctrl-C`, `Ctrl-Z`).
2. **Window resize** reaches the host process (`SIGWINCH` / `stty size`),
   including during the Claude TUI.
3. `claude` runs, and its TUI lays out at the right size at spawn.
4. Exit / EOF is detected when the host shell exits (the pane closes).

If resize or job control doesn't work through `flatpak-spawn`, bundle
[`host-spawn`](https://github.com/1player/host-spawn) (MIT, made for exactly
this PTY case; VS Code's Flatpak documents it) and use it in `host_argv`
instead. The rest of the spec doesn't change.

### Files touched
`src/port/unix/host.rs` (new), `port/unix/mod.rs`, `port/unix/shell.rs`,
`port/unix/proc.rs`, `terminal/mod.rs`, `terminals.rs`, `session.rs`,
`chat_api.rs`, `scp.rs`, `cloud_sql.rs`, `splash_video.rs`, `cdp.rs`, `app.rs`.

---

## FP-2: App identity

- **App ID:** `com.sodapopsystems.frms`.
- `port/unix/window.rs:13` sets the Wayland `app_id` to `"frms"`, which has to match
  the `.desktop` file name. In a Flatpak the desktop file is
  `com.sodapopsystems.frms.desktop`, so use
  `std::env::var("FLATPAK_ID").unwrap_or("frms")`. RPM/deb installs keep `frms`.
- **Config and data paths need no change.** `port/unix/dirs.rs` builds
  `~/.frms` and `~/.cache/frms` from `$HOME`, and Flatpak keeps `$HOME` = the real
  home. With `--filesystem=home` the Flatpak shares prefs and history with the
  RPM/toolbox installs. (It doesn't use `XDG_CONFIG_HOME`, which Flatpak redirects
  to `~/.var/app/…`.)

---

## FP-3: Flatpak packaging

### New files (`_package/flatpak/`)
| File | Purpose |
|---|---|
| `com.sodapopsystems.frms.yml` | flatpak-builder manifest |
| `com.sodapopsystems.frms.desktop` | `Exec=frms`, `Icon=com.sodapopsystems.frms`, `StartupWMClass=com.sodapopsystems.frms`, `Categories=Development;IDE;` |
| `com.sodapopsystems.frms.metainfo.xml` | AppStream: what COSMIC Store displays |
| `sodapop.flatpakrepo` | one-file "add the SodaPop remote" descriptor |
| `com.sodapopsystems.frms.flatpakref` | optional one-click install file |

### Manifest outline
```yaml
id: com.sodapopsystems.frms
runtime: org.freedesktop.Platform
runtime-version: '25.08'          # newest stable branch at build time
sdk: org.freedesktop.Sdk
sdk-extensions: [org.freedesktop.Sdk.Extension.rust-stable]
command: frms
finish-args:
  - --share=network
  - --share=ipc
  - --socket=wayland
  - --socket=fallback-x11
  - --device=dri
  - --filesystem=home
  - --socket=ssh-auth
  - --talk-name=org.freedesktop.Flatpak         # FP-1 host spawning
  - --talk-name=org.freedesktop.Notifications
  - --talk-name=org.freedesktop.secrets         # SEAL-1 keyring, when it lands
modules:
  - name: wl-clipboard        # meson, from upstream tarball
  - name: libnotify           # for notify-send (or switch notify.rs to D-Bus)
  - name: frms
    buildsystem: simple
    build-options:
      append-path: /usr/lib/sdk/rust-stable/bin
      build-args: [--share=network]   # v1: let cargo fetch; see note below
    build-commands:
      - cargo build --release --locked
      - install -Dm755 target/release/frms /app/bin/frms
      - install -Dm755 scripts/setup-claude.sh /app/bin/frms-setup-claude
      - install -Dm755 scripts/setup-cloud-sql-proxy.sh /app/bin/frms-setup-cloud-sql-proxy
      - ./target/release/frms --export-icon /app/share/icons/hicolor/256x256/apps/com.sodapopsystems.frms.png
      - install -Dm644 _package/flatpak/com.sodapopsystems.frms.desktop -t /app/share/applications
      - install -Dm644 _package/flatpak/com.sodapopsystems.frms.metainfo.xml -t /app/share/metainfo
    sources:
      - type: dir
        path: ../..
```

- **Build inside the SDK, not from the host binary.** The host is Fedora 44, and
  its glibc is newer than the Freedesktop runtime's, so a host-built
  `target/release/frms` may refuse to start in the runtime. The RPM's prebuilt-binary
  shortcut doesn't carry over.
- **Network during the build** is fine for a private repo. If reproducible
  offline builds become important, generate `cargo-sources.json` with
  `flatpak-cargo-generator.py` from `Cargo.lock` and drop `--share=network`.
- **`frms-setup-claude` / `frms-setup-cloud-sql-proxy`** install things on the
  host. In the Flatpak they have to run through `host_argv` (or be documented as
  "run on the host"). Decide during FP-1.
- **`--talk-name=org.freedesktop.Flatpak` is a full sandbox escape.** That's
  intended (see Non-goals), and it's why this is a private repo.

### AppStream metainfo (COSMIC Store needs it to list the app)
Required: `<id>`, `<name>`, `<summary>`, `<description>`, `<developer id="com.sodapopsystems"><name>SodaPop Systems</name></developer>`,
`<project_license>LicenseRef-proprietary</project_license>`, `<launchable type="desktop-id">com.sodapopsystems.frms.desktop</launchable>`,
`<content_rating type="oars-1.1"/>`, `<url type="homepage">`, and `<releases>`. Screenshots are optional but
make the store page look finished. Check it with `appstreamcli validate`.
`package.sh` writes the `<release version=… date=…>` entry from `Cargo.toml` on
each build, so the store shows the correct version.

### `package.sh flatpak`
A new format next to `rpm` / `exe`:

```
./package.sh flatpak             # flatpak-builder → local repo _package/flatpak/repo
./package.sh flatpak --deploy    # + sign, update summary/appstream, push to the server
./package.sh flatpak --bump=patch
```

Steps:
1. Stamp the metainfo `<release>` from `Cargo.toml`.
2. `flatpak-builder --force-clean --repo=_package/flatpak/repo --gpg-sign=$KEY --default-branch=stable build-dir com.sodapopsystems.frms.yml`.
3. `flatpak build-update-repo --generate-static-deltas --gpg-sign=$KEY --prune --prune-depth=3 _package/flatpak/repo`.
4. `--deploy`: push to the server (FP-4).

`flatpak-builder` and the SDK can live in a toolbox like `bottle` (which already
packages the RPM), or run on the host via `flatpak install org.flatpak.Builder`.
`_package/flatpak/repo` and `build-dir` go in `.gitignore`.

---

## FP-4: The SodaPop Flatpak repo (server)

### Hosting
Use the existing nginx container on Fraiser (`10.24.3.9`), which already serves the
dnf repo:

- Quadlet: `~spuser/.config/containers/systemd/dnf-repo.container` (nginx:alpine,
  pod `dnf-repo`, `PublishPort=8090:80`).
- It mounts `/home/spuser/containers/dnf-repo/data` read-only as the web root,
  which already holds `frms/` and `barbies-lab-ingest/`.
- **Add `data/flatpak/repo/`**, which nginx serves at `http://10.24.3.9:8090/flatpak/repo/`.
  No container change is needed. Optionally add an nginx `location` for
  `Cache-Control: no-cache` on `summary*` and `refs/`, so clients see updates
  quickly.

### Publishing (from the build machine)
The OSTree repo is built and signed locally, then mirrored. Order matters, so
clients never see refs pointing at objects that aren't uploaded yet:

```
rsync -a --ignore-existing  repo/objects/        server:data/flatpak/repo/objects/
rsync -a --ignore-existing  repo/deltas/         server:data/flatpak/repo/deltas/
rsync -a --delete           repo/refs/ repo/config repo/appstream* \
                             server:data/flatpak/repo/
rsync -a                    repo/summary repo/summary.sig repo/summary.idx* \
                             server:data/flatpak/repo/      # last
```

Use the same creds and approach as `deploy_dnf` (`FRAISER_UNAME`/`FRAISER_PWD`
from `~/dev/sp/.env`), but **send the sudo password on stdin**, not with
`echo '${pass}' | sudo -S` inside the remote command string. That form puts it
in the remote process list. Better: give `spadmin` write access to
`data/flatpak` once, so publishing needs no sudo.

### Signing
Flatpak clients verify GPG signatures on commits and the summary.
- **Option A (simplest trust story):** reuse the SodaPop archive key
  (`FEB39634DA6FC2F6A7976B56C31F3FFF06A004EB`), so one key covers apt and Flatpak.
  This needs the private key on the build machine (where is it today?).
- **Option B:** a dedicated "SodaPop Flatpak" key. That limits the damage if it leaks.
  Store the public key in `_package/keyring/`.

### Public URL
- `https://dnf.sodapopsystems.com/flatpak/repo/` via HAProxy (`10.24.3.11`,
  frontend `SPWeb`, wildcard `*.sodapopsystems.com` cert, renewed 2026-12-26,
  expires 2027-03-26).
- **Prerequisite:** as of 2026-12-26, `https://dnf.sodapopsystems.com/frms/repodata/repomd.xml`
  returns **404**: TLS works, but HAProxy isn't routing that host to
  `10.24.3.9:8090`. Fix the HAProxy backend first. Then check what off-VPN
  clients get (Cloudflare DNS + proxy, or direct).
- A Flatpak remote has **one URL**. Machines that reach HQ only over WireGuard
  (cosmic ranch routes `10.24.3.0/24` via `sphq`) need a URL that works both
  on and off VPN. That's the public hostname. Plain `http://10.24.3.9:8090` is a
  fallback and still safe, because GPG signatures protect content integrity.

### `sodapop.flatpakrepo`
```ini
[Flatpak Repo]
Title=SodaPop Systems
Url=https://dnf.sodapopsystems.com/flatpak/repo/
Homepage=https://sodapopsystems.com
Comment=Apps from SodaPop Systems
Icon=https://dnf.sodapopsystems.com/flatpak/sodapop-128.png
GPGKey=<base64 of the public key>
```
Serve it at `https://dnf.sodapopsystems.com/flatpak/sodapop.flatpakrepo`.

### Client setup (`_tooling/add-sp-frms-flatpak-repo.sh`)
```bash
flatpak remote-add --if-not-exists sodapop \
  https://dnf.sodapopsystems.com/flatpak/sodapop.flatpakrepo
# then: COSMIC Store → search "frms" → Install
#   or: flatpak install sodapop com.sodapopsystems.frms
```
This installs system-wide, like the existing `fedora`/`flathub` remotes, so
every user on the machine sees it. It costs one admin (polkit) prompt.
Opening the `.flatpakrepo` URL in a browser also works on desktops that hand
it to the store.

---

## FP-5: Rollout on cosmic ranch (acceptance test)

1. Add the remote (`add-sp-frms-flatpak-repo.sh`).
2. Install frms from **COSMIC Store**: it appears with its icon, description and
   version, and installs without a terminal.
3. frms appears in the COSMIC app list and launches. Its window groups with its
   launcher (app_id matches, see FP-2).
4. Inside frms: a terminal pane opens a host login shell (resize works), a Claude
   pane runs `claude`, an SSH receiver connects (password not visible in any
   `cmdline`), scp works, web preview opens a host browser, clipboard copy and
   paste work, notifications appear.
5. Publish a bumped version, and the update appears in COSMIC Store and installs.
6. Clean up the stopgaps from 2026-12-26:
   - remove `/etc/yum.repos.d/sp-frms.repo` on the host. It's unused, because
     COSMIC Store can't read dnf repos.
   - decide whether to keep or remove frms 0.1.1 in the `apps` toolbox.

---

## Phases

| Phase | Work | Blocks |
|---|---|---|
| FP-0 | PTY spike through `flatpak-spawn --host` (and `host-spawn` if needed) | everything |
| FP-1 | `port::unix::host` + move all host spawn sites; SSHPASS via `--forward-fd` | FP-3 test |
| FP-2 | app_id from `FLATPAK_ID` | FP-3 |
| FP-3 | manifest, desktop, metainfo, `package.sh flatpak` | FP-4 |
| FP-4 | signing key, server dir, publish, HAProxy route, `.flatpakrepo` | FP-5 |
| FP-5 | cosmic ranch acceptance + cleanup | — |

FP-4's HAProxy fix and key decision don't depend on code, so they can go in parallel
with FP-0/1.

---

## Open Questions

1. **Signing key:** reuse the SodaPop archive key (A) or a dedicated Flatpak key (B)?
   Where does the archive key's private half live?
2. **Hostname:** keep `dnf.sodapopsystems.com/flatpak/`, or add a neutral
   `repo.`/`flatpak.sodapopsystems.com` (another HAProxy route, same cert)?
3. **Off-VPN reach:** should the public hostname be reachable from the internet
   (through Cloudflare), or only on the HQ network / WireGuard?
4. **Setup helpers:** should `frms-setup-claude` / `frms-setup-cloud-sql-proxy`
   in the Flatpak install onto the host automatically, or just tell the user
   what to run?
5. **Barbie's Lab ingest:** the same nginx serves `barbies-lab-ingest`. Should the
   repo be named for SodaPop as a whole (remote `sodapop`) so other apps can be
   added later? This spec assumes yes.
