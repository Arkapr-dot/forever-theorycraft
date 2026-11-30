# ADR 0006 · Windows desktop technology stack

**Status** · Proposed implementation. Windows desktop, Rust engine and GitHub/Codex cloud-first development are accepted.

**Context.** The first milestone needs local editing, durable storage and a path to responsive calculations. Maintaining the engine independently of the UI matters more than a short initial setup.

**Proposal.** Use Tauri as the native host, React and TypeScript for the webview, SQLite for profiles and result history, and Windows Credential Manager for optional provider secrets. Evaluate OpenAI API at FantasyCraft's milestone. Use GitHub Actions for scoped checks when implementation exists.

**Alternatives and decision gate.** Electron bundles a browser, a native Windows UI uses a different skills/tooling stack, and plain files reduce initial storage setup. Validate the proposed combination with an offline save/reopen flow, runtime availability, accessible input, transaction recovery and a responsive long-running job when jobs exist. Record the outcome before treating these technical choices as adopted.

[Desktop evaluation and primary sources](../architecture/DESKTOP_ARCHITECTURE.md)
