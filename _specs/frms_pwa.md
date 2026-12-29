# frms PWA

**Status:** Spec draft, 2026-12-28. Nothing built yet.
**Replaces:** the "frms PWA" note in the Ideas category
**Related:** `~/dev/sp/_specs/sp_ai_home_lab.md` (section 4, labs 3 to 5)

---

## 1. What it is

An installable phone app for your AI agents on **Niles**. From anywhere, you can:

- **Watch** what each agent is doing, step by step
- **Answer** its questions and approve or reject risky steps
- **Start, stop and restart** agents, and read their logs
- **Talk** to it: chat, take notes, or hand it work by voice

The agents run on a server, not in the app. Closing the app or losing signal
never stops the work.

---

## 2. Rules

1. **Rust everywhere,** front and back.
2. **Allowed file types only.** Source files are `.rs`, `.css` and `.html`.
   Config and assets are `.toml`, `.json`, `.md`, `.svg`, `.png` and `.woff2`,
   plus the `Containerfile`, lock file and git files.
3. **One exception:** a single small JavaScript file, `service-worker.js`. The
   browser needs it for installing, notifications and opening offline. No app
   logic goes in it.
4. **No npm and no `node_modules`.** Cargo and Trunk do the building.
5. **Every domain object owns its files.** See section 4.
6. **The build fails** if a file breaks rules 2 or 3, in the source or in the
   finished app.

---

## 3. Stack

| Part | Choice | Why |
|---|---|---|
| App | **Leptos** (Rust compiled to WebAssembly) | Components and live updates, all in Rust |
| App build | **Trunk** | Builds and bundles without npm |
| Server | **Axum** | Already used in your other projects |
| Live updates | WebSocket | Agents push steps as they happen |
| Database | SQLite through `sp::db` | Small, and needs no extra server |
| Login | `sp::auth`, plus passkeys through `webauthn-rs` | Passkeys are new; the rest is reused |
| Notifications | `sp::push` | Already built |
| Messages between machines | NATS on Frasier | Already running |

On 2026-12-28 the current versions were Leptos 0.8.23 and `webauthn-rs` 0.6.3.
Check again before starting. Trunk and Rust's WebAssembly target still need
installing on coastal.

### Rust or JavaScript?

**Rust**, decided 2026-12-28.

- **Gains:** one language, and the app and server share the same data
  definitions, so they can't disagree about what a message looks like.
- **It's still a full PWA.** Installing, notifications and opening offline come from
  the manifest and service worker, which work the same with a Rust app.
- **Costs:** a bigger first download, slower builds, and fewer ready-made
  components than JavaScript.

`tsr/pwa` uses plain JavaScript with Lit, so **its code can't be copied over.**
Its ideas can: the domain folders, the split between logic and display, the
bottom toolbar, and the install prompt.

---

## 4. Project structure

**One domain per folder, each a `mod.rs`:** `src/[domain object]/mod.rs`. This is
the same layout as `tsr/backend-v2` and `barbies-lab`.

Everything about an object lives in its folder: data, screens, styles, API calls,
server code and tests. To change how users work, you open `src/user/` and nothing
else.

```
~/dev/frms/pwa/
├── Cargo.toml              # separate from the frms desktop app
├── Trunk.toml
├── Containerfile
├── index.html
├── public/
│   ├── service-worker.js   # the only JavaScript file
│   ├── manifest.json
│   └── icons/
└── src/
    ├── bin/
    │   ├── app.rs          # starts the phone app
    │   └── server.rs       # starts the server
    ├── lib.rs              # lists the domain folders
    ├── user/mod.rs
    ├── agent/mod.rs
    ├── job/mod.rs
    ├── approval/mod.rs
    ├── chat/mod.rs
    ├── note/mod.rs
    ├── voice/mod.rs
    ├── notification/mod.rs
    ├── layout/mod.rs       # page frame, toolbar, routes
    └── shared/mod.rs
```

### Inside a domain folder

`src/user/`:

| File | Holds | Used by |
|---|---|---|
| `mod.rs` | The object's data, and what other folders may use | Both |
| `api.rs` | Calls to the server | App |
| `store.rs` | State | App |
| `container.rs` | Logic: connects state to the screen | App |
| `pres.rs` | What's on screen, with no logic | App |
| `user.css` | Styles used only by user screens | App |
| `routes.rs` | Web addresses the app calls | Server |
| `service.rs` | The rules | Server |
| `db.rs` | Database calls | Server |
| `queries.json` | The SQL, following the `sp` rule of no SQL in Rust code | Server |
| `tests.rs` | Tests | Both |

**Start with just `mod.rs`.** Add the other files as the object needs them.

Files don't repeat the folder's name, because Rust already includes it:
`user::api`, `user::store`.

### One project, two programs

The app and server are built from the same `src/`, using two Cargo features:
`app` and `server`. Each `mod.rs` marks which files belong to which:

```rust
// src/user/mod.rs
#[cfg(feature = "app")]
pub mod api;
#[cfg(feature = "server")]
pub mod routes;

pub struct User {
    pub id: i64,
    pub name: String,
}
```

- **Server code, SQL and secrets never go into the phone app.** The build checks
  this.
- **Libraries are switched on per feature,** so the app doesn't include the
  database or server libraries.
- **Prove this works first,** in phase 1, with only `user/`: build both programs
  before adding more folders.

`sp::db` loads one query file per program, so the server joins the `queries.json`
files at build time. Confirm that works before relying on it.

### Structure rules

- **No shared dumping grounds.** No top-level `components/`, `styles/`, `api/` or
  `utils/` folders.
- **Folders talk through `mod.rs`.** `agent/` never reaches into `user/`'s other
  files.
- **`shared/` is only for things three or more objects use,** such as buttons,
  colors and the WebSocket connection. Anything other apps could use belongs in
  `sp`.
- **CSS names start with the object:** `.user-card`, `.agent-status`. Colors and
  spacing come from variables in `shared/theme.css`.

---

## 5. Domain objects

| Object | What it covers |
|---|---|
| **user** | Login, passkeys, devices, sessions |
| **agent** | Which agents exist, their status and limits |
| **job** | Work handed to an agent: steps, cost, result |
| **approval** | Questions and risky steps waiting on you |
| **chat** | Conversations with a model |
| **note** | Notes, shared with frms |
| **voice** | Recording, and turning speech into text |
| **notification** | Phone alerts and settings |

An **agent** is the worker, and a **job** is one piece of work it does.

---

## 6. Screens

Phone first, with a toolbar at the bottom:

| Screen | Shows |
|---|---|
| **Now** (home) | Anything waiting on you, then running jobs |
| **Jobs** | Running and finished jobs. Open one to see live steps, cost and result, or stop it |
| **Agents** | Every agent and its status. Open one for controls and logs |
| **Talk** | Chat, notes and jobs, by voice or typing |
| **Notes** | Your notes, with search |
| **Settings** | Devices, notifications, limits, and **Stop all agents** |

With several agents on one job, show the lead agent with its helpers indented
below it.

### Agent controls and logs

Open an agent to see its status, current job, health and settings, with these
controls:

| Control | What it does |
|---|---|
| **Start** | Starts the agent so it can take jobs |
| **Stop** | Stops it after saving its place |
| **Restart** | Stops and starts it, then picks up from the last saved step |

- Each one asks you to confirm, then shows whether it worked.
- **A step that was cut off partway is never repeated on its own.** It may have
  already done something, so the agent asks you first.

**Logs** show the agent's recent output, newest at the bottom:
- live updates, with a pause button
- search, and a filter for errors only
- older lines load as you scroll up
- passwords and keys are hidden by the server before anything is sent

Steps show what the agent *did*. Logs help you work out why it *broke*.

Every screen needs a loading, empty, error and offline version.

---

## 7. Answering an agent

1. The agent reaches a question or a step that needs approval.
2. The server saves its state and pauses it.
3. Your phone gets a notification.
4. You see **exactly what will run**, then approve, reject or type an answer.
5. The agent carries on from where it stopped.

**Rules**
- No answer never counts as a yes. It expires, and the job stops safely.
- The first answer wins. The server ignores a second one from another device.
- An approval covers that exact step. If the step changes, it asks again.
- Notifications say an agent needs you, without showing private details.

---

## 8. Voice

Tap or hold one mic button, in one of three modes:

| Mode | You say | What happens |
|---|---|---|
| **Chat** | "Why did receiver 4 drop off last night?" | Answers in text, and out loud if you like |
| **Note** | "Note: Poway needs a new HDMI cable" | Saves a cleaned-up note and keeps your original words |
| **Job** | "Port the locations endpoint and run the tests" | Shows the job as text. You tap **Start** |

- **Speech to text runs on Niles** with a small Whisper model in Rust (Candle).
  Test its speed and accuracy before building the screens.
- **Reading aloud** uses the phone's own voice.
- **Your words always show as text** before a job starts.
- **Risky steps can't be approved by voice.**
- **With bad signal,** the recording stays on the phone and sends later.
- **A word list** covers names like Knotty Barrel, Prism, Frasier and Niles.
- **Audio is deleted** once the text is saved.
- **Not possible in a web app:** listening for a wake word, or reliably recording
  with the screen locked.

---

## 9. Login and safety

This app can approve commands on your machines, and it's **public**, like photos
and drive.

- **Sign in with a passkey,** or a password plus a second step
- **Fresh fingerprint or second step** before approving anything risky
- **Limited login attempts,** and an alert for each new device
- **Short sessions,** kept in a secure cookie that page code can't read
- **One tap** to sign out every device and stop all agents
- **A permanent record** of every job, answer and approval
- **The server checks every request.** Hiding a button isn't protection
- **Agent output is shown as plain text,** so it can't run code in the app
- **Private data isn't saved for offline use.** Only the app itself is, plus
  recordings and notes waiting to send

You're the only user at first. Every record still stores who it belongs to, so
adding people later doesn't mean starting over.

---

## 10. How it connects

```
   phone
     |
     v
   Cloudflare -> pfSense HAProxy
     |
     v
   frms PWA server                <--- frms desktop uses it too
     |
     v
   NATS on Frasier
     |
     v
   sp-agent on Niles  -> agents in containers
```

**The server runs on Frasier** in a Podman Quadlet, like your other apps
(decided 2026-12-28). It also serves the app's files, so there's one container to
run. Niles stays private, and never takes connections from the internet.

- `frms-pwa.container` starts it on boot and restarts it if it fails
- The database lives in a volume outside the container, and gets backed up
- Passwords and keys come from Podman secrets or an env file, never the image
- HAProxy handles HTTPS, which installing and notifications both need
- HAProxy must allow long-lived WebSocket connections

Starting, stopping, restarting and reading logs all go through `sp-agent` on
Niles. It only accepts those named actions for agents it knows, never free-form
commands.

NATS needs logins before it carries jobs, if it doesn't have them yet.

### Main server addresses

| Address | Does |
|---|---|
| `POST /api/user/login` | Sign in |
| `GET /api/agent` | List agents |
| `POST /api/agent/{id}/start`, `/stop`, `/restart` | Control one agent |
| `GET /api/agent/{id}/log` | Recent logs. Live lines come through `/api/live` |
| `GET /api/job`, `POST /api/job` | List or start jobs |
| `POST /api/job/{id}/stop` | Stop a job |
| `POST /api/approval/{id}` | Answer or approve |
| `GET /api/note`, `POST /api/note` | List or add notes |
| `POST /api/voice` | Send a recording, get text back |
| `POST /api/agent/stop-all` | Stop everything |
| `GET /api/live` | WebSocket for live updates |

Each step has a number. When the app reconnects, it asks for everything after the
last one it saw, so nothing is missed.

---

## 11. Build order

| Phase | Build | Done when |
|---|---|---|
| **1. Shell** | Structure, login, install, and the file type check | It installs on your phone, and nobody gets in without signing in |
| **2. Notes** | Type a note, then voice notes | A spoken note shows up in frms |
| **3. Watch** | Live jobs, logs, and start, stop and restart (with lab 3) | You watch a job from your phone, lose signal, catch up, and restart an agent |
| **4. Answer** | Approvals and notifications (with lab 4) | You answer a question away from your desk and the job finishes |
| **5. Talk** | Chat and voice jobs | You start a job by voice and get the result |
| **6. Teams** | Lead agent and helpers (with lab 5) | You can follow each helper |

Keep it off the public internet until phase 1's login has been tested.

---

## 12. Testing

- **Each domain folder has its own tests,** covering its app and server code
- **Must be tested:**
  - every address refuses someone who isn't signed in
  - two answers at once only count once
  - an expired approval never runs
  - a changed step needs a new approval
  - reconnecting misses nothing
  - stop all really stops everything
  - restarting never repeats a cut-off step without asking
  - logs never show passwords or keys
- **On a real phone:** install, notifications, recording, bad signal, and signing
  out a lost device
- **Every change runs:** `cargo fmt --check`, `cargo clippy` and `cargo test` for both features, the
  file type check and a release build

---

## 13. Still to decide

1. ~~Address~~ **Decided:** `frms.sodapopsystems.com`.
2. **Sharing notes with frms.** frms keeps notes in memory and rewrites
   `~/.frms/notes.json` when it saves, so another program can't safely edit that
   file. **Suggested:** the server holds the shared notes, and frms syncs with
   it, much like its BookStack sync.
3. **Which model chat uses:** Claude, a local model on Niles, or a choice.
4. **Default limits** for time and cost per job.
5. **How long to keep** finished jobs and their steps.
