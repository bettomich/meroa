# MEROA 0.5.0

- Source tag v0.5.0, Windows x64, NSIS (English and Italian)
- Installer MEROA_0.5.0_x64-setup.exe, 2,527,038 bytes
- SHA-256 4436356BCCE6794CDC34AFC103ADC149214C227B9DC5A9EFEBFCDADA4506A714
- Authenticode unsigned
- 26 frontend tests, 35 standard Rust tests including update discovery from 0.3.0 and 0.4.0, Edge UI checks with fixture data, TypeScript, Vite and Tauri release bundle passed.
- Microsoft Defender custom scan returned no threats on the installer at build time.
- The package uses com.meroa.desktop. No in-place installation or manual multi-monitor DPI test was performed.
- Build with the checked-in lockfiles and scripts/With-PrivateRustPaths.ps1 as described in the [build guide](../docs/RELEASE_CANDIDATE_0.4.0.md). Use the 0.5.0 tag and artifact name above.
