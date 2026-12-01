# ADR 0006 · Windows desktop technology stack

**Status** · Adopted for the v0.1.0 Character Builder. The milestone explicitly selects Tauri, React, TypeScript, Rust, SQLite and GitHub Actions. Provider services, credentials and long-running jobs remain future decisions.

**Context.** The first milestone needs local editing, durable storage and a path to responsive calculations. Maintaining the engine independently of the UI matters more than a short initial setup.

**Decision.** Use Tauri as the native host, React and TypeScript for the webview, SQLite for local character revisions and GitHub Actions for scoped checks and installer artifacts. Evaluate result history when calculations exist and optional provider credentials at the FantasyCraft milestone.

**Consequences.** The x64 installer requires an installed WebView2 Runtime. Bundled fonts and assets support offline editing. Expected revisions and request receipts guard local saves. CI separates packaging, installation, the native save/reopen workflow and uninstall checks. Verify SmartScreen and accessibility on the owner's Windows installation. Revisit job responsiveness when jobs exist. [Installer and verification guide](../DESKTOP_CHARACTER_BUILDER.md)

[Desktop evaluation and primary sources](../architecture/DESKTOP_ARCHITECTURE.md)
