# Installers

| File | Built by | Contents |
| --- | --- | --- |
| `OrbitEngine-Windows-Setup.exe` | `build.sh` (cross-compiled, NSIS) | Per-user install, shortcuts, `.dsl` association, uninstaller. Spanish and English |
| `OrbitEngine-Linux.deb` | `build.sh` | Ubuntu 22.04+ / Debian 12+ |
| `OrbitEngine-Linux.AppImage` | `build.sh` | Any distribution with glibc 2.35+ |
| `OrbitEngine-macOS.dmg` | `macos/build.sh`, only on a Mac | Universal app (Apple Silicon + Intel) |

All of them ship Studio, `motor-cli`, the players of exported games for the three systems
(`players/`, prepared by `player.sh`), the examples, the Studio guide and the licence notices of
every dependency (`licenses.py`, which fails if a new dependency has a licence nobody reviewed).
File names carry no version, so `releases/latest/download/<file>` always serves the newest one.

```bash
packaging/build.sh                    # Linux and Windows, into dist/. Needs only Docker
MEMORY=4g JOBS=2 packaging/build.sh   # use less of the machine
```

The macOS player can only be made on a Mac: `packaging/macos/build.sh --player` leaves it in
`target/players/macos`; copy it there before `build.sh`. Without it the installers work, but Studio
says that it cannot export for macOS. `release.yml` does all of this in order.

## Publishing a version

1. Raise `version` in the root `Cargo.toml` and promote it to `main`.
2. `git tag v0.1.0 && git push origin v0.1.0`. `.github/workflows/release.yml` builds everything and
   leaves a **draft** release with the installers and `SHA256SUMS.txt`.
3. Try the installers, then press **Publish release**. The download links start serving it.

Without GitHub Actions, build Linux and Windows here and upload them with
`gh release create v0.1.0 dist/* --draft --verify-tag`.

## Signing

- **macOS:** needs an Apple Developer account. Set the secrets `MACOS_CERTIFICATE` (`.p12`, base64),
  `MACOS_CERTIFICATE_PASSWORD`, `MACOS_SIGN_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID` and
  `APPLE_APP_PASSWORD`, and the `.dmg` comes out signed and notarized. Without them it is signed
  ad hoc and macOS asks for confirmation. The player of exported games always stays signed ad hoc,
  because exporting changes it; check that Apple's notary accepts it inside the `.dmg` before the
  first signed version.
- **Windows:** not signed yet, so SmartScreen warns until the file earns reputation.
