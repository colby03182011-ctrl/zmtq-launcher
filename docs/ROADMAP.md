# What's done and what's next

## Not done yet (honest list)

- **Not run against live services yet:** Mojang downloads, Fabric meta, Modrinth, Microsoft sign-in, and launching the real game. The code follows the official formats and is unit-tested with fixtures and a local server, but needs a first real run.
- **Fabric layer not compiled yet** (needs Minecraft's files). It targets the 1.21.9+ input API (`Click`, `KeyInput`, `CharInput`) and the Fabric HUD API (`HudElementRegistry`). If a name differs in 1.21.11, the fix is confined to `ui/BaseScreen.java` and the two mixins.
- **Forge / 1.8.9:** profiles and launch arguments for 1.8.9 vanilla work (tested); installing Forge (installer processors) and a 1.8.9 port of the client are not built. The client core has no Minecraft imports so it can be reused.
- **CurseForge modpack import:** needs a CurseForge API key; not started.
- **Skin upload, capes, cosmetics backend:** launcher shows your current skin face only.
- **Launcher auto-update:** setting exists; Tauri updater plugin + signing not wired.
- **Fullbright, waypoints, screenshot manager, chat improvements, friends/presence, voice chat:** not started.
- **Custom fonts in game:** uses the vanilla font.
- **GPU name/usage in the benchmark:** not collected yet.
- **Languages:** English only.

## Next steps

1. Push to GitHub, let the workflow compile the Fabric mod and build the Windows installer; fix whatever the first compile reports.
2. Register the Azure app (docs/AUTH.md), sign in, launch 1.21.11 Fabric, apply the PvP preset.
3. Run the benchmark vanilla vs Zmtq at the same spot and record the real numbers.
