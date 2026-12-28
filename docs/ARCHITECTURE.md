# Architecture

## What the reference projects do (public information)

**Modrinth App ("Theseus").** A Tauri app: a Rust library (`theseus`, in `packages/app-lib`) holds all launcher logic — instances, installs, Modrinth integration, launching — and a thin Tauri crate exposes it to a Vue frontend through commands and progress events. Each instance is self-contained (own game version, loader, mods). Metadata for Minecraft and loaders comes from a separate crate (`daedalus`).

**OneClient / OneLauncher (Polyfrost).** Also a Rust core library + Tauri desktop app + CLI in one monorepo. In game, OneConfig is a *unified* settings/HUD layer that other mods plug into, rendered with Polyfrost's own lightweight UI framework (PolyUI) rather than a browser engine. OneClient's approach is to curate and auto-update existing community mods (performance mods included) instead of rewriting them.

**Dawn (formerly Feather Client).** A launcher + client with toggleable built-in modules, an FPS-boost bundle, HUD customization, profiles, and slots for your own Fabric/Forge mods.

## Decisions for Zmtq

| Area | Choice | Why |
|---|---|---|
| Launcher logic | Rust library `zmtq-core` | Same split as Modrinth/OneLauncher: one tested core, shared by GUI and CLI |
| Desktop shell | Tauri 2 + React/TypeScript | System WebView instead of Electron's bundled Chromium: small installer, low RAM |
| In-game UI | Drawn directly with Minecraft's `DrawContext` | No browser engine in the game; a handful of quads per frame |
| Client logic | `minecraft-client/core`, no Minecraft imports | Unit-testable, and reusable for a future 1.8.9 Forge port |
| Performance | Install Sodium, Lithium, FerriteCore, ModernFix, ImmediatelyFast, EntityCulling, MoreCulling, Dynamic FPS from Modrinth | These are the proven optimizers; rewriting them would be slower and buggier |

## Launcher data layout

```
ZmtqLauncher/            (%APPDATA% on Windows)
  settings.json
  meta/versions|libraries|assets|natives|java   shared, verified by SHA-1
  profiles/<id>/         a complete, separate .minecraft per profile
    profile.json  zmtq-mods.json  mods/ config/ saves/ resourcepacks/ shaderpacks/ logs/ crash-reports/
```

Shared files are content-addressed and verified, so they are safe to share. Anything a player changes lives only in that profile's folder, so profiles never overwrite each other.

## Launch flow

1. Refresh the Microsoft sign-in (refresh token from Windows Credential Manager → Xbox Live → XSTS → Minecraft services → ownership check).
2. Install/verify: version JSON (merged with the Fabric profile via `inheritsFrom`), client jar, libraries, assets, natives. Up-to-date files are skipped by hash; downloads go to `.part` files and are only kept if the SHA-1 matches.
3. Pick Java: the profile's, else an installed one with the right major version, else Mojang's own runtime is downloaded.
4. Build the command: memory, GC flags from the preset, the version's JVM/game arguments with rules evaluated, legacy arguments for 1.8.9.
5. Run and stream the log; wait for exit with an OS event (no polling). On a crash, read the log + newest crash report and explain it. Logs and mods are never deleted.

## Performance approach

- **Rendering/CPU/memory:** the optimizer mods above, installed only when Modrinth lists a build for the exact game version and loader. If one isn't out yet it's skipped and reported, never forced.
- **Video options:** presets change only the `options.txt` keys they own; the old file is backed up.
- **GC (frame-time spikes):** Java 21 with ≥ 6 GB gets generational ZGC (sub-millisecond pauses); otherwise G1 tuned like Mojang's own launcher. `-XX:+DisableExplicitGC` stops mods from forcing collections. Nothing forces GC during play.
- **Measuring:** the in-game benchmark (docs/BENCHMARKING.md) reports average FPS, 1 % and 0.1 % lows, frame-time σ and spikes, so changes are judged by numbers, not claims.

## Client features

Every feature extends `Feature` (id, name, description, category, enabled, settings, toggle key, incompatible mods) and is registered once in `ZmtqCore`. Settings declared on a feature are saved, reset, imported and exported automatically. HUD elements extend `HudFeature`: implement `size` and `draw`, and the HUD editor, snapping, scaling and saving work with no other changes. Features subscribe to events only while enabled, so disabled features cost nothing per frame.

Fair play: everything is client-side display or comfort. Nothing reveals hidden information or automates input.

Sources: docs.modrinth.com/contributing/theseus, github.com/modrinth/code, github.com/Polyfrost/OneLauncher, polyfrost.org/blog/oneclient-announcement, github.com/Polyfrost/OneConfig, dawn.gg.
