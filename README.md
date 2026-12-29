# frms

A cross-platform desktop IDE built with **Rust** and **[Iced](https://iced.rs)** — no Electron, no web runtime, no tmux. The file browser, editor, and AI agent panes are all first-class native Iced widgets.

> **Pre-release / internal-evaluation software.** frms is distributed under a
> Non-Disclosure & Evaluation Agreement and requires acceptance of that
> agreement on first launch. See [`_docs/NDA.md`](_docs/NDA.md).

## Features

- **Native UI** — the entire interface is drawn with Iced 0.13; no embedded browser.
- **File browser** — navigate your project and open files in the editor.
- **Editor** — monospace code editor with syntax highlighting.
- **AI agent panes** — embedded AI sessions for AI-assisted development, driven by a local AI CLI you choose: Claude Code (`claude`), Devin/Windsurf (`devin`), or the Gemini CLI (`gemini`). Optional — panes fall back to a shell when none is installed.
- **Session layouts** — switch between a file-browser + editor + dual-agent layout and an editor-focused layout via tabs under the header.

## Requirements

- A recent stable **Rust** toolchain (to build from source).
- An AI CLI for the agent panes (optional; panes fall back to a shell without one): [Claude Code](https://claude.ai/code) (`claude`), Devin/Windsurf (`devin`), or the Gemini CLI (`gemini`).

## Build & Run

```bash
cargo build            # compile
cargo run              # run the IDE
cargo build --release  # optimised binary → target/release/frms
```

Windows users can install the packaged release via the Windows Package Manager:

```powershell
winget install SodaPopSystems.frms
```

## Layout

The default session is a two-row layout: a file browser (top-left) and editor
(top-middle) over two AI agent panes (bottom), all in resizable Iced panes. A
second layout gives the editor the full top row over the two agent panes.
Layouts are selectable as tabs beneath the header.

## Privacy

frms sends anonymous install/open telemetry by default; this can be turned off
in **Settings → Privacy**. See the privacy policy linked from the application
and the package listing for details on what is collected and how it is handled.

## License

Proprietary. Use is governed by the Non-Disclosure & Evaluation Agreement in
[`_docs/NDA.md`](_docs/NDA.md).
