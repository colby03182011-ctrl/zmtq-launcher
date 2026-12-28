# Zmtq Launcher + Zmtq Client

A Minecraft: Java Edition launcher and in-game client:

- **Zmtq Launcher** — native desktop app (Rust + Tauri + React). Isolated profiles, Fabric install, Modrinth mods with dependency checks, `.mrpack` import, FPS presets, Microsoft sign-in, crash explanations.
- **Zmtq Client** — Fabric 1.21.11 mod. Right Shift menu, HUD editor, PvP HUDs (FPS, CPS, keystrokes, armor, potions, ping…), zoom, custom crosshair, performance monitor and a repeatable FPS benchmark.

```
launcher/
  core/          Rust library: everything the launcher does (tested)
  cli/           `zmtq` command line, drives the same core
  app/           React UI  +  src-tauri/ desktop shell (Tauri 2)
minecraft-client/
  core/          Java: features, config, HUD, benchmark — no Minecraft classes (tested)
  fabric/        Fabric 1.21.11 layer: entrypoint, screens, mixins
docs/            architecture, sign-in setup, benchmarking, roadmap
.github/workflows/build.yml   tests + Windows installer + mod jar
```

## Build it

You need Rust (stable), Node 22, and JDK 21.

```bash
# launcher tests + CLI
cargo test --workspace
cargo run -p zmtq-cli -- help

# desktop app (dev, hot reload)
cd launcher/app && npm install && npx tauri dev
# Windows installer (run on Windows): .exe + .msi in src-tauri/target/release/bundle/
npx tauri build

# client mod jar -> minecraft-client/fabric/build/libs/Zmtq-Client-1.21.11-0.1.0.jar
cd minecraft-client && ./gradlew build
```

Easiest route to a downloadable release: push to GitHub and tag `v0.1.0`. The workflow builds the installer and the jar on GitHub's machines and attaches them to a release.

**Before Microsoft sign-in works** you must register an Azure app and get Mojang's approval — see [docs/AUTH.md](docs/AUTH.md).

## What has been tested (and what hasn't)

| Part | Status |
|---|---|
| Launcher core (profiles, version JSON + rules, Fabric merge, launch args for 1.21.11 and 1.8.9, verified downloads, Modrinth resolver, `.mrpack` safety, presets, crash analysis, a real JVM launch + crash capture) | 27 automated tests pass |
| CLI | run against a real data folder |
| Desktop app | compiled on Linux, opened, and a profile created through the UI (written to disk by the backend) |
| Client core (registry, config save/load/migrate/import/export, HUD layout + snapping, HUD rendering, frame stats, benchmark, CPS, zoom, presets) | 16 automated tests pass |
| Real game downloads, Microsoft sign-in, launching Minecraft | **not yet tested** — the build machine couldn't reach Mojang/Microsoft/Modrinth |
| Fabric layer (screens, mixins, HUD hook) | **not yet compiled** — needs Minecraft's files; the GitHub workflow compiles it |
| Windows installer | built by the GitHub workflow (not built yet) |

No compatibility is claimed until it has been run in the game. See [docs/ROADMAP.md](docs/ROADMAP.md) for what's missing.
