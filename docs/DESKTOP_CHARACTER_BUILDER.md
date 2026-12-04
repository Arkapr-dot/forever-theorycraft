# Character Builder · v0.1.0 development milestone

Forever Theorycraft stores manual character sheets on the current Windows account. You can enter an alias, race, class and level, record sheet readings and their conditions, and continue editing after closing the application. Only a name is required. Each saved edit creates a revision of the same character. A duplicate starts a new character with a copy of the selected revision.

## Install the Windows build

1. On a Windows x64 PC, check that **Microsoft Edge WebView2 Runtime** is installed. On a disconnected PC, provision the Microsoft Evergreen Standalone Installer for x64 beforehand if needed. The Forever Theorycraft installer skips runtime downloads. [Microsoft runtime downloads](https://developer.microsoft.com/microsoft-edge/webview2/)
2. Sign in to the repository. For a published version, download its Windows x64 installer and `SHA256SUMS.txt` from the release. For PR testing, extract the 14-day **Forever-Theorycraft-Windows-x64** Actions artifact. [Release downloads](https://github.com/Arkapr-dot/forever-theorycraft/releases) · [Workflow runs](https://github.com/Arkapr-dot/forever-theorycraft/actions/workflows/character-builder.yml)
3. Place the current-user NSIS setup executable and `SHA256SUMS.txt` in the same folder. Compare the listed digest with the output of `Get-FileHash .\*setup.exe -Algorithm SHA256` in PowerShell.
4. Launch the setup executable and follow the installer. The v0.2.0 installer is unsigned. SmartScreen may show **Windows protected your PC** or an unknown publisher. After confirming the file and digest from the intended release or CI run, **More info → Run anyway** may be available. A managed PC may require administrator authorization under its own policy.
5. Open **Forever Theorycraft** from Start. After installation, the entire Character Builder works with the internet disconnected.

A successful artifact upload means GitHub generated the installer. Check **Verify installed Windows application** for that same commit to see the checksum, installation, offline editing and uninstall results. The verification job runs on a separate Windows machine and provisions WebView2 if missing. Windows UI Automation operates the installed application through its accessibility controls. It enters a sheet, closes and relaunches the process, checks the persisted fields, exercises the dirty-window dialog, edits, duplicates and deletes. Temporary outbound firewall rules apply to the installed program and WebView2 during the smoke test. Display scaling, screen-reader behavior, SmartScreen policy and a physically disconnected owner machine require separate manual checks.

## First manual smoke test

Use a disposable test sheet. The values below are input strings to check persistence.

1. Disconnect from the internet after provisioning WebView2 and installing the app. Launch it. A fresh Windows account should show an empty character library. Confirm only Character Builder is available.
2. Select **Create character** or **New character**. Try saving a blank name, then enter an alias, free-text race and class, and a positive whole level. These fields accept manual identity without a game-data pack.
3. Enter `0.00` for **Critical strike** with unit `%`. Leave **Maximum mana** blank. Add a custom stat such as **Recorded reading**, set its value to `1.50` and enter a unit. Set **Buff state** to **Buffed**, enter a buff label, an observation date and a game-build label you can recognize.
4. Save the character. Close the window, start the app again and open the saved character. Verify its identity, the exact decimals and units, the empty mana field, buff, build and date. A recorded buff describes conditions already included in the observed total.
5. Change the name. Select **Cancel** or close the window and choose **Keep working**. Verify the draft survives. Save the edit, reopen it and confirm the revised name. Repeat with **Discard changes** and confirm the last saved revision survives.
6. In the library, use the row's **Duplicate** button. Edit the copy and confirm the original is unchanged. Choose **Delete** on the copy, back out once, then confirm **Delete character**. Restart and confirm that only the original remains.
7. For a conflict check, open two instances and open the same character in each before editing. Save from one, then try saving from the other. The stale editor must preserve its draft and offer **Keep draft as new character**. Save that draft to keep both versions.
8. Resize the window and navigate the form, confirmation dialog and actions using the keyboard. Check readability at your Windows display scale. Record the Actions run, Windows version, WebView2 version and any failed step when reporting an issue.

## Calculated statistics in the development build

1. From **Character Builder**, choose **Synthetic demo**. The isolated level-1 Gnome Mage works with an empty library. In **Calculated components**, Intellect shows an observed *17.00*, a calculated *16* and a difference of *−1*. Select **Intellect** to inspect the base, modifier order, intermediate fractions, rounding and field evidence. Under **Resources**, maximum mana is 76 and health regeneration has an explicit formula gap. Switch to **Observed final** to inspect the original readings. [Overview screenshot](images/desktop-statistics.png) · [Intellect trace](images/desktop-stat-trace.png)
2. For a saved character, preview and activate a Forever pack under **Game data**. Enter the observed version on the manual sheet. Under **Observed build details**, enter region, locale and hotfix only when known. A partial observation stays on the revision and the engine applies its existing compatibility rules. Desktop never takes an observed identity from the pack.
3. Under **Component inventories**, select a stat and record its inventory claim. Add the source-specific effect ID, layer, kind, value, unit and claim for each modifier. The control supplies the canonical flat or percentage unit. An explicitly claimed empty inventory and an unrecorded inventory have different meanings. Save, reopen the character and choose **Calculated stats**. Select a stat in any group to inspect the trace or the reason for a gap. The bundled Forever packs have no qualifying level-1 Gnome Mage calculation rules. [Supported expressions and fixture data](STAT_COMPOSITION.md)
4. Return to **Manual sheet** and confirm the original observations are intact. An edit must be saved before calculating another revision. Change the active pack to check that the previous result disappears. If another application instance edits the character or changes the pack, **Reload inputs** reads the new selection. The viewer checks on focus and every four seconds while visible.

Tauri loads the integrity-checked saved head and the validated active pack, verifies their identities again before returning the engine response, and discards superseded requests in the viewer. The demo reads only its bundled fixture. Older profiles and packs open without migration. Newly recorded build details and inventories are optional fields in the immutable profile document and require a compatible build to reopen. The view computes results on demand. [Shared calculation contract](STAT_CALCULATIONS.md)

## Local data and uninstall

The database is `%LOCALAPPDATA%\com.forevertheorycraft.desktop\characters.sqlite3`. Close every instance before backing up or restoring the application data directory. Keep backups private. The SQLite database contains readable character information. A restore replaces the selected local copy, so keep a separate copy of the current directory first.

Uninstall **Forever Theorycraft** through Windows **Settings → Apps → Installed apps**. By default the uninstaller retains character data for a reinstall. Selecting the option to delete app data also deletes the local characters and revision history. The CI uninstall check uses the default retention behavior. [NSIS template used by the pinned bundler](https://github.com/tauri-apps/tauri/blob/9379ff12ec0d87b969bb3e845acc5e34f19f5b31/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi)

## Development

| Boundary | Code and contract |
| --- | --- |
| Manual model | `crates/forever-engine` owns the versioned document, units, observed-final basis and structural validation. Its only runtime dependency is Serde. |
| Persistence | `crates/forever-storage` owns SQLite schema version 1. It atomically writes a revision, the profile head and a request receipt. An expected parent rejects stale writers. A repeated request ID with the same payload reuses its outcome. Deleting a profile removes its revisions and keeps opaque retry receipts. |
| Desktop | `src-tauri` locates app-local storage and exposes list, open and change commands on a blocking worker. The main window has event and close-handling permissions. Its assets, fonts and styles are packaged locally. |
| Editor | `src` owns one transient draft, validation feedback, dirty-change confirmation and library navigation. The production frontend always uses Tauri IPC for persistence. |
| Packaging | The Windows job produces an unsigned x64 NSIS installer and includes dependency notices from the lockfiles and Rust distribution. [Third-party notices](../notices/README.md) |

Use Node 24 (CI pins 24.22.3), the repository Rust toolchain, Microsoft C++ Build Tools with the Windows SDK, and WebView2 for native development. From the repository root, run `npm ci`, then `npm run tauri -- dev`. For the fast headless checks use `cargo fmt --all --check` and `cargo test --locked -p forever-data -p forever-engine -p forever-storage`. Use `npm run build` for strict TypeScript and the production frontend. On Windows, `npm run tauri -- build --ci --bundles nsis -- --locked` also assembles notices, compiles the native host and packages the installer.

The database version and the version inside each character document are independent. Initial migration runs inside a write transaction. An unknown database or document format produces a visible error. Opening a revision checks its stored SHA-256 digest. The storage suite exercises rollback after both a rejected write and an abruptly terminated writer process. The model preserves the displayed decimal and its unit, including trailing zeros. It exposes an observed-final basis for manual sheet values. Component layers and calculated outputs require a later schema and verified rules.

The x64 CI artifact targets owner testing. ARM64, installation on a machine without WebView2, signing, revision-history browsing and crash recovery for unsaved drafts are outside the current support scope. [v0.1.0 scope and acceptance criteria](../ROADMAP.md#v010--character-builder)

The Game data panel previews and activates a local pack without changing saved character revisions. Its separate database lives in the same application data directory. [Game data pack inspection and backup context](GAME_DATA_PACKS.md)
