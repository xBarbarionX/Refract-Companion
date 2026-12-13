# Release security

Report suspected key or credential exposure through GitHub private vulnerability reporting if enabled. Otherwise ask for a private contact route without posting the sensitive details. Never attach raw settings, crash dumps, diagnostic exports or unredacted paths to issues.

The embedded public key authenticates in-app updates. It does not authenticate a first download through Windows. Keep SmartScreen and antivirus enabled. Verify the repository and release digest. If a signing key leaks, stop publishing, revoke any affected credentials, review access and rebuild trust through an independently verified channel. Removing files from Git cannot revoke secrets.

## Maintainers

Keep signing material, private archives and experiments outside this checkout. Use a standard user account and a dedicated build folder. Never log matched secret values. Review dependency licences, contributor attribution, workflow permissions, screenshots and all staged changes. Run the staged scan before committing.

    git diff --cached --check
    python .github/privacy.py

The scan covers common credential patterns, generated files and paths. It is not a guarantee. Check both ASCII and UTF-16 strings in final assets separately. Require the Windows build check on main and block branch deletion and force pushes. Keep PR workflows read-only. Review changes to the release workflow separately. Do not run contributor scripts with a publication token. Maintain normal history from this baseline and avoid routine rewrites.

The baseline retains original Companion development under MIT and preserves the patched eframe attribution and other third-party terms. See CHANGELOG.md for development history and docs/UPDATES.md for the release procedure.
