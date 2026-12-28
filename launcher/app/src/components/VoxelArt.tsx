import { useEffect, useRef } from "react";

// Original procedural block-world scenes, one look per profile (picked from the
// profile name), drawn once per resize — no animation loop, so idle cost is zero.

type Biome = { sky: [string, string, string]; sun: string; top: string; side: string; deep: string; accent: string; tree?: [string, string]; snow?: boolean };
const BIOMES: Biome[] = [
  { sky: ["#2a1240", "#c4562b", "#f2b25c"], sun: "#ffd98a", top: "#d9a65c", side: "#a8713a", deep: "#3a2216", accent: "#e0883c" },            // desert sunset
  { sky: ["#06122c", "#123a73", "#3f8fd1"], sun: "#bfe9ff", top: "#e8f4ff", side: "#7fb3dd", deep: "#0c1e3c", accent: "#5ce1ff", snow: true }, // ice
  { sky: ["#140406", "#4a0d10", "#b83a1a"], sun: "#ff9a3c", top: "#7a2420", side: "#4e1716", deep: "#1a0606", accent: "#ff6a2c" },             // nether
  { sky: ["#1d2a5c", "#7a5ab8", "#f4a6c8"], sun: "#fff0f6", top: "#7fcf6a", side: "#8a5a3a", deep: "#2a1a24", accent: "#ff8fc8", tree: ["#5a3a2a", "#ffb3d6"] }, // cherry
  { sky: ["#0a2a2a", "#1f6b5a", "#9ad9a0"], sun: "#f8ffd6", top: "#4fbf3f", side: "#7a5230", deep: "#10241a", accent: "#3ddc97", tree: ["#5a3b22", "#2f8f3a"] },   // jungle
];

function hash(s: string) {
  let h = 2166136261;
  for (const c of s) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  return h >>> 0;
}

function shade(hex: string, f: number) {
  const n = parseInt(hex.slice(1), 16);
  const c = [n >> 16, (n >> 8) & 255, n & 255].map((v) => Math.max(0, Math.min(255, Math.round(v * f))));
  return `rgb(${c.join(",")})`;
}

export function biomeFor(seed: string) {
  return BIOMES[hash(seed) % BIOMES.length];
}

export function drawScene(g: CanvasRenderingContext2D, w: number, h: number, seedStr: string, detail = 1) {
  const b = biomeFor(seedStr);
  let seed = hash(seedStr) || 1;
  const rnd = () => ((seed = Math.imul(seed, 48271) % 2147483647) >>> 0) / 2147483647;

  const sky = g.createLinearGradient(0, 0, 0, h);
  sky.addColorStop(0, b.sky[0]); sky.addColorStop(0.55, b.sky[1]); sky.addColorStop(1, b.sky[2]);
  g.fillStyle = sky; g.fillRect(0, 0, w, h);

  // sun + glow
  const sx = w * (0.55 + rnd() * 0.3), sy = h * (0.28 + rnd() * 0.12), sr = Math.max(18, h * 0.09);
  const glow = g.createRadialGradient(sx, sy, 0, sx, sy, h * 0.75);
  glow.addColorStop(0, b.sun + "aa"); glow.addColorStop(0.35, b.sun + "33"); glow.addColorStop(1, "transparent");
  g.fillStyle = glow; g.fillRect(0, 0, w, h);
  g.fillStyle = b.sun; g.fillRect(sx - sr / 2, sy - sr / 2, sr, sr);

  // blocky clouds
  const u = Math.max(6, Math.round(h / 34)); // block unit
  for (let i = 0; i < 6 * detail; i++) {
    const cx = rnd() * w, cy = rnd() * h * 0.35, cw = (3 + Math.floor(rnd() * 6)) * u * 2;
    g.fillStyle = "rgba(255,255,255,0.10)";
    g.fillRect(cx, cy, cw, u * 1.4);
    g.fillRect(cx + u * 2, cy - u, cw - u * 4, u);
  }

  // layered voxel terrain, far to near; every block gets its own slight shade
  const layers = 4;
  for (let L = 0; L < layers; L++) {
    const t = L / (layers - 1);
    const bs = Math.max(4, Math.round(u * (0.7 + t * 0.75)));
    const base = h * (0.5 + t * 0.15);
    const amp = h * (0.14 + (1 - t) * 0.06);
    const light = 0.42 + t * 0.6;
    const ph = rnd() * 10, fr = 0.5 + rnd() * 0.7;
    const cols = Math.ceil(w / bs) + 1;
    for (let i = 0; i < cols; i++) {
      const x = i * bs;
      const n = Math.sin(i * 0.19 * fr + ph) * 0.55 + Math.sin(i * 0.061 + ph * 2) * 0.85 + Math.sin(i * 0.47 + L * 3) * 0.18
        + (rnd() < 0.04 ? 0.6 : 0);
      const top = Math.round((base - n * amp) / bs) * bs;
      for (let y = top, k = 0; y < h; y += bs, k++) {
        const j = 0.9 + rnd() * 0.2;
        const col = k === 0 ? b.top : k < 3 ? b.side : b.deep;
        const depthDark = k < 3 ? 1 : Math.max(0.45, 1 - (k - 3) * 0.06);
        g.fillStyle = shade(col, light * j * depthDark);
        g.fillRect(x, y, bs, bs);
        if (k === 0) {
          g.fillStyle = b.snow && rnd() < 0.7 ? "rgba(255,255,255,.8)" : shade(b.top, light * 1.25);
          g.fillRect(x, y, bs, Math.max(1, Math.round(bs * 0.22)));
        } else if (k > 3 && rnd() < 0.035 * detail) {
          g.fillStyle = shade(b.accent, 0.7 + t * 0.5);
          const o = Math.round(bs * 0.25);
          g.fillRect(x + o, y + o, bs - 2 * o, bs - 2 * o);
        }
      }
      // shadow edge on the side facing away from the sun
      g.fillStyle = "rgba(0,0,0,0.12)";
      g.fillRect(x + bs - Math.max(1, bs * 0.12), top, Math.max(1, bs * 0.12), h - top);
      if (b.tree && L >= 1 && rnd() < 0.06) {
        const th = 3 + Math.floor(rnd() * 3);
        g.fillStyle = shade(b.tree[0], light);
        g.fillRect(x, top - th * bs, bs, th * bs);
        for (let r = 0; r < 3; r++) {
          const wdt = r === 2 ? 3 : 5;
          for (let c = 0; c < wdt; c++) {
            g.fillStyle = shade(b.tree[1], light * (0.85 + rnd() * 0.3));
            g.fillRect(x + (c - (wdt - 1) / 2) * bs, top - (th + 1 + r) * bs + bs, bs, bs);
          }
        }
      }
    }
    // atmospheric haze: far layers fade into the sky
    g.fillStyle = b.sky[2];
    g.globalAlpha = 0.22 * (1 - t);
    g.fillRect(0, 0, w, h);
    g.globalAlpha = 1;
  }
  // floating particles / embers
  for (let i = 0; i < 40 * detail; i++) {
    g.fillStyle = shade(b.accent, 1.2);
    g.globalAlpha = rnd() * 0.6;
    const s = 1 + rnd() * 2.5;
    g.fillRect(rnd() * w, rnd() * h * 0.8, s, s);
  }
  g.globalAlpha = 1;
}

export function VoxelArt({ seed, detail = 1, className }: { seed: string; detail?: number; className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current!;
    const draw = () => {
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      const w = c.clientWidth, h = c.clientHeight;
      if (!w || !h) return;
      c.width = w * dpr; c.height = h * dpr;
      const g = c.getContext("2d")!;
      g.setTransform(dpr, 0, 0, dpr, 0, 0);
      drawScene(g, w, h, seed, detail);
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(c);
    return () => ro.disconnect();
  }, [seed, detail]);
  return <canvas ref={ref} className={className} style={{ width: "100%", height: "100%", display: "block" }} />;
}
