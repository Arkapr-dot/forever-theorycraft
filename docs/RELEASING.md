# Desktop releases

ROADMAP.md records development acceptance. A formal desktop release has a version tag at the qualified source commit and two persistent GitHub Release assets, a Windows x64 installer and its SHA-256 checksum. The first planned publication is **Forever Theorycraft v0.2.0**. [Releases and downloads](https://github.com/Arkapr-dot/forever-theorycraft/releases) · [v0.2.0 notes](releases/v0.2.0.md)

## Qualify a candidate

1. Review and merge the candidate changes to `main`. Keep the Tauri, Cargo and npm versions, the displayed desktop version and `docs/releases/vX.Y.Z.md` in agreement. Write notes covering supported functionality and known limitations.
2. In **Actions → Desktop Character Builder → Run workflow**, select **main** and **qualify**. The Linux job checks the manifests, formatting and locked Rust tests. Windows builds the x64 NSIS installer and checks its product version. A separate Windows runner verifies the checksum, installs the same artifact, checks the displayed version and offline behavior, then uninstalls and checks data retention.
3. Wait for all three jobs to succeed. Review the installed job’s summary and the `Qualified-desktop-vX.Y.Z-attempt-N` artifact. Record the **artifact ID**, full source SHA, installer SHA-256 and run URL with the Product Owner’s approval. The candidate includes the installer, checksum and release notes from the tested revision. It expires after 14 days. An expired or incomplete candidate needs a new full qualification and approval of its resulting bytes. A feature-branch rehearsal can exercise packaging before merge.

## Stage and publish after approval

1. The Product Owner runs **Actions → Stage desktop release** on **main**, entering the approved tag (first release `v0.2.0`) and **qualified artifact ID**. This dispatch authorizes creation of the Git tag and draft. Its personal-repository owner check also applies to reruns.
2. Open the verified draft linked from the job summary. The workflow checks the originating main run, all three jobs, source SHA, archive and installer checksums. It tags that commit, attaches the tested installer and `SHA256SUMS.txt`, and checks GitHub’s digest for each uploaded asset. A retry can finish the same draft and reuse the matching tag. A different target, conflicting draft or existing publication stops staging.
3. Check the title, tag, source SHA, notes and both assets. The Product Owner selects **Publish release** in GitHub Releases. Verify the download from the published release and record the URL in the tracking issue. For the first release, keep #9 open through technical review, approval and this verification. Earlier accepted milestones remain development history.

Users with repository access download from GitHub Releases. For v0.2.0, compare `Get-FileHash .\Forever-Theorycraft-v0.2.0-windows-x64-setup.exe -Algorithm SHA256` with the downloaded `SHA256SUMS.txt`. Compare the full source SHA in the notes to `git ls-remote origin refs/tags/v0.2.0`. Published assets remain downloadable after the Actions artifacts expire. [Windows requirements and installation](DESKTOP_CHARACTER_BUILDER.md#install-the-windows-build)

## CI frequency

| Event | Jobs |
| --- | --- |
| Desktop code or build-input PR to main | Existing Linux Rust, Windows build and installed-app smoke checks. New commits supersede earlier PR checks. |
| Relevant push or merge to main | Linux checks only, using the existing Cargo cache. Documentation-only changes skip desktop CI. |
| Manual Desktop Character Builder | `checks` runs Linux only. `installer` adds the Windows build. `qualify` adds the installed-app smoke test and candidate archive. |
| Approved release staging | One short Linux job verifies and uploads the existing bytes. Release staging uses the repository token and requires Contents write and Actions read. |
