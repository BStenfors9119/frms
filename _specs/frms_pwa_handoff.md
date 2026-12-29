# frms PWA: handoff

Written 2026-12-29 by the "sp-hq-infra" session, for the session working in
`~/dev/frms`. The spec is the "frms PWA" note (Ideas category, id 201), also in
`_specs/frms_pwa.md`. The note is the source of truth. The only difference is
the address, decided 2026-12-29 and not in the note yet:
**`frms.sodapopsystems.com`**.

## How the user wants this done

- **Git:** they do all git work by hand. Read-only commands (status, diff, log) are
  fine. Nothing that changes anything, and don't offer to commit.
- **Rust only.** No Python anywhere, including helper scripts. No TypeScript, and no
  mention of it.
- **Claude writes the code.** They want to understand the system design: what each
  part does, how it connects, why it's split that way, what can fail.
- **Keep replies short.** The frms session pane cuts off the top of long ones.
- **Reusable code goes in `~/dev/sp`** as a module, not in this app.
- **Domain folders:** `src/[domain object]/mod.rs`.
- Things on the internet are public with a strong login, not VPN-only.

## Start here: phase 1 of the spec

`~/dev/frms/pwa/`, its own Cargo project, separate from the desktop app. First prove
that one project with `app` and `server` features builds both programs, using only
`user/`. Then login, install, and the file type check.

Not installed yet when last checked (2026-12-28): Trunk and Rust's WebAssembly
target. `frms.sodapopsystems.com` has no DNS record yet. The user adds DNS and HAProxy
when it goes on Frasier.

## What already exists: `sp::agent`

In `~/dev/sp/agent`, with a README. It runs agents, saves every step, and has the
API the "Watch" and "Answer" phases need: agents, jobs, steps, approvals, logs, and
live numbered events over a WebSocket (`/api/live`). It listens on 127.0.0.1:8095
and takes a Bearer token.

- **Demo agent:** a pretend one, no AI, so the PWA can be built without Niles.
- **Support agent:** a real one, using `sp::mcp` tools and a local model on Niles.
  Turned on with `AGENT_MODEL`. `gemma4:e4b` did best.
- **Not done:** it isn't running on Niles, and doesn't use NATS yet. The spec's
  drawing shows both.
- One job at a time per agent. A job waiting for approval holds up the next one.
- 28 tests pass: `toolbox run -c conveyor bash -lc 'cd ~/dev/sp && CC=gcc cargo test -p agent'`
- The user hasn't committed the newest `sp` work yet.

## What the PWA's server must do itself

The phone talks only to the PWA's server, which holds the `sp::agent` token. It must
never reach the phone. Agent output is untrusted: show it as plain text. In testing,
notes hidden in a doc got a model to pass on harmful commands in its answers.

## Still to decide

Section 13 of the spec: sharing notes with frms, which model chat uses, default
limits, and how long to keep jobs. None of them blocks phase 1.
