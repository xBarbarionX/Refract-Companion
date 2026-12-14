# Contribute to Refract Companion

[Report a problem or suggest a feature](https://github.com/xBarbarionX/Refract-Companion/issues/new/choose). Describe the result you want and how to reproduce the current behaviour. Please remove identifying details from diagnostics.

## Build on Windows x64

Install stable Rust with the MSVC toolchain, Visual Studio Build Tools with Desktop development with C++, and a Windows SDK. The build uses the Windows .NET Framework 4 compiler at `%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe` for both helper programs. Use a normal Windows account. You do not need a headset, signing key or driver to compile the app.

Fork the repository, clone your fork, then open a terminal in its folder.

```powershell
pwsh -NoProfile -File scripts/Build-Release.ps1
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
```

Run `target\release\refract-companion.exe` after exiting any other copy. Build.cmd also builds and launches a copy with the portable filename. Development and official builds share settings by default. Use an isolated test profile if needed. Disable official updates in About when testing a fork.

## Where to make changes

- src/main.rs and src/surface.rs handle application state, scheduling and the dashboard.
- src/guide.rs and src/overlay.rs draw onboarding and the local notification preview.
- src/battery.rs and src/notifications.rs handle VR battery alerts and delivery.
- src/hardware.rs, src/libre.rs and src/libre/CpuReader.cs handle sensor sources.
- src/bench.rs and src/desktop.rs cover diagnostics, the tray and window state.
- src/updates.rs and src/ReleaseReader.cs handle release checks and verification.
- vendor/eframe includes a Windows scheduling patch. Preserve it when upgrading.

## Send a pull request

Create a focused branch in your fork. Include a test for fixes where practical and describe any hardware or visual checks that remain. For UI changes include before and after screenshots with sample data. Open a pull request against main. Checks run with read access and do not publish releases. By contributing original code you agree to share it under this project's MIT licence. Preserve third-party notices.

## Notification history and dependency review

The journal in src/journal.rs stores messages separately from preferences and benchmark exports. It records attempts at dispatch, then correlates replies using a process-local pointer to the persisted entry ID. Only an explicit Update Last can reuse a manual entry. Original socket and acknowledgement validation stay in notifications.rs. Local rotations, deletion and export require no background timer. Saves replace a staged file and pause on unreadable data. Do not log message bodies, upload histories or add them to diagnostics. Test with a temporary LOCALAPPDATA profile. File permissions follow the Windows profile. DPAPI would require recovery and migration handling across accounts, so history remains clearly labelled plaintext.

For releases, run cargo test --release --locked and inspect the CodeQL and dependency workflow results. Exercise simulation and Update Last, disable recording, restart, filter by edit date and verify deletion and export independently. Test the tray menu, double-click restore, hidden benchmark, a real headset and migration on an interactive Windows desktop. Acknowledgement alone cannot demonstrate on-screen delivery.

The v2.1.35 lockfile included glib 0.18.5 through tray-icon 0.19.3 → libappindicator and muda → GTK. The Windows target tree excluded GTK and glib. GHSA-wrw7-89jp-8q8g concerns VariantStrIter and had no Rust dependency path into that Windows target. Version 2.1.36 selects Windows-only tray-icon 0.28 without Linux defaults. Cargo removes the GTK chain instead of forcing incompatible glib versions. Enabling a Linux backend in future requires a fresh review. Preserve the patched eframe scheduler.

The OSV job checks the full public Cargo lockfile. Review every result, including informational notices. RUSTSEC-2024-0436 (paste) and RUSTSEC-2026-0192 (ttf-parser) describe unmaintained dependencies with no patched releases. Track replacement through upstream dependencies and retest rendering, fonts and platform integration before changing those stacks. Keep CodeQL enabled for Rust, C#, Python and Actions on pull requests, main pushes and weekly scans.
