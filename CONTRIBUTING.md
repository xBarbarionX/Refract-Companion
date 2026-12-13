# Contribute to Refract Companion

[Report a problem or suggest a feature](https://github.com/xBarbarionX/Refract-Companion/issues/new/choose). Describe the result you want and how to reproduce the current behaviour. Please remove identifying details from diagnostics.

## Build on Windows x64

Install stable Rust with the MSVC toolchain, Visual Studio Build Tools with Desktop development with C++, and a Windows SDK. The build uses the Windows .NET Framework 4 compiler at `%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe` for both helper programs. Use a normal Windows account. You do not need a headset, signing key or driver to compile the app.

Fork the repository, clone your fork, then open a terminal in its folder.

```powershell
pwsh -NoProfile -File Build-Release.ps1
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
