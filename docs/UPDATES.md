# Windows release procedure

Use a clean Windows x64 checkout with Rust MSVC, Visual Studio C++ build tools, Windows SDK, .NET Framework 4.8, Python 3 and PowerShell 7. Use the lockfile and record compiler versions. Run scripts/Build-Release.ps1 from the root. It disables incremental compilation, remaps the build and user directories and requests deterministic linking. This reduces variation without guaranteeing identical builds across toolchains. Check the actual executable even when these flags are set. Preserve embedded dependencies unmodified, including their upstream CI symbol records.

Run the release tests, tests/windows/RedirectTests.cs and scripts/Test-Recovery.ps1. Use an isolated profile to test settings, restart, startup acknowledgement and rollback. Do not sign a failed build. If Authenticode is added, apply it before computing the update digest.

After green Windows CI on main, use Publish.ps1 -Exe <reviewed build> -Key <private DPAPI file> -Output <new private folder>. Scan both outputs with python .github/privacy.py followed by their paths. The maintainer signs the local release independently of CI. CI builds from the same source, but the pipeline does not assert bit-for-bit equality.

Create a temporary publish/vX.Y.Z branch at that exact main commit. Stage Refract-Companion.exe and signature in one child commit for a local build. For a reviewed Windows CI build, stage only its signature. In that case the publisher retrieves the one-day artifact from successful Windows push CI on the exact main parent, then applies the same independent signature, hash, privacy and version checks. Never sign a pull request artifact. Never merge that branch. The workflow checks the source, CI result, version, signature and digest. It publishes the executable, downloads and compares the assets, then removes its temporary branch. The public Windows check independently exercises the actual downloader. Stop on any failed check and retain recovery files for investigation.

## Migration

The 2.1.34 reader requests Refract-Companion-x64.zip from the latest tag. Both 2.1.35 and 2.1.36 build this bridge with a single Refract Companion.exe byte-identical to the direct download. Do not delete it. Keep the bridge until migration testing passes. Before promoting an EXE-only release, validate a genuine upgrade from 2.1.35 and notify users who might miss the bridge. Through 2.1.33 or after missing the bridge, exit from the tray and replace the executable manually.

The new reader selects one exact executable name, constructs a fixed tagged GitHub URL and checks the hidden RSA signature in the release body. Preserve that comment when editing notes. It verifies SHA-256, product, version and upgrade direction before replacing the running app. Custom feeds retain the previous signed folder protocol. Never weaken checks for a format change.

An acknowledged restart clears transaction files and the unique backup. An early startup failure restores the old executable. A locked file, timeout or abrupt power loss may leave a recovery copy. Check the installed version and exit the app before restoring a verified copy manually. Never glob-delete backups or change settings and benchmark data as part of an update.
