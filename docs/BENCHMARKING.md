# Benchmarking FPS

The client's benchmark makes runs comparable by rendering the same views each time: after a warm-up, the camera turns exactly 360° at a constant speed.

1. Pick a spot (same world, same coordinates, same time of day — `/time set noon`, `/gamerule doDaylightCycle false`).
2. Menu (Right Shift) → Performance → **FPS benchmark** → set *Run label* (e.g. `vanilla` or `zmtq-pvp`).
3. Press **BENCHMARK** at the top of the menu, let go of the mouse, wait.
4. The result appears in chat and is saved as JSON in `config/zmtq-client/benchmarks/` with: average FPS, 1 % low, 0.1 % low, frame-time σ, worst frame, spikes (frames > 2× median), average/peak memory, process CPU %, and the setup (render distance, mod count, Java, heap, cores).

To compare against plain Minecraft, create a second profile without mods (or disable the optimizer mods), stand at the same spot and run with label `vanilla`. `Benchmark.compare()` gives the % change of each number.

Definitions: average FPS = frames ÷ time; 1 % low = 1000 ÷ the 99th-percentile frame time in ms; 0.1 % low uses the 99.9th percentile.

No results are published here yet — they'll be added only after real runs.
