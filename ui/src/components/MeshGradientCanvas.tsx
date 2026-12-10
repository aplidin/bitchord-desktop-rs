import { useEffect, useRef } from "react";

interface MeshGradientCanvasProps {
  colors: string[];
  animate?: boolean;
  className?: string;
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace("#", "");
  if (clean.length !== 6) return [40, 24, 36];
  return [
    parseInt(clean.slice(0, 2), 16) || 0,
    parseInt(clean.slice(2, 4), 16) || 0,
    parseInt(clean.slice(4, 6), 16) || 0,
  ];
}

const DEFAULT_COLORS: Array<[number, number, number]> = [
  [54, 24, 38],
  [92, 34, 52],
  [26, 36, 58],
  [64, 30, 48],
  [30, 26, 46],
  [78, 34, 50],
];

/**
 * Fluid Apple Music / BitChord Visual Astra dynamic mesh gradient.
 * Smoothly interpolates between artwork color palettes on track switches and
 * animates 6 overlapping organic radial light fields on a low-res GPU-scaled canvas.
 */
export function MeshGradientCanvas({
  colors,
  animate = true,
  className = "mesh-canvas",
}: MeshGradientCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const targetRef = useRef<Array<[number, number, number]>>(DEFAULT_COLORS);
  const currentRef = useRef<Array<[number, number, number]>>(
    DEFAULT_COLORS.map((c) => [...c] as [number, number, number]),
  );

  useEffect(() => {
    const parsed =
      colors.length >= 6
        ? colors.slice(0, 6).map(hexToRgb)
        : colors.length > 0
          ? Array.from({ length: 6 }, (_, i) => hexToRgb(colors[i % colors.length]))
          : DEFAULT_COLORS;
    targetRef.current = parsed;
  }, [colors]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let raf = 0;
    let phase = 0;

    // Low internal resolution scaled smoothly by CSS gives authentic silky mesh interpolation at tiny GPU cost
    canvas.width = 256;
    canvas.height = 160;

    const orbits = [
      { cx: 0.22, cy: 0.28, rx: 0.16, ry: 0.14, speed: 0.32, offset: 0.0, radius: 0.72 },
      { cx: 0.78, cy: 0.24, rx: 0.18, ry: 0.16, speed: -0.26, offset: 1.4, radius: 0.76 },
      { cx: 0.52, cy: 0.56, rx: 0.2, ry: 0.15, speed: 0.22, offset: 2.6, radius: 0.78 },
      { cx: 0.18, cy: 0.82, rx: 0.15, ry: 0.14, speed: -0.29, offset: 3.9, radius: 0.74 },
      { cx: 0.84, cy: 0.78, rx: 0.17, ry: 0.13, speed: 0.24, offset: 5.1, radius: 0.75 },
      { cx: 0.48, cy: 0.18, rx: 0.18, ry: 0.14, speed: -0.2, offset: 0.8, radius: 0.68 },
    ];

    const render = () => {
      if (animate) phase += 0.008;

      const cur = currentRef.current;
      const tgt = targetRef.current;
      for (let i = 0; i < 6; i++) {
        cur[i][0] += (tgt[i][0] - cur[i][0]) * 0.045;
        cur[i][1] += (tgt[i][1] - cur[i][1]) * 0.045;
        cur[i][2] += (tgt[i][2] - cur[i][2]) * 0.045;
      }

      const w = canvas.width;
      const h = canvas.height;

      // Deep tinted base from first anchor color
      ctx.globalCompositeOperation = "source-over";
      ctx.fillStyle = `rgb(${Math.round(cur[0][0] * 0.35)}, ${Math.round(cur[0][1] * 0.35)}, ${Math.round(cur[0][2] * 0.35)})`;
      ctx.fillRect(0, 0, w, h);

      ctx.globalCompositeOperation = "lighter";
      for (let i = 0; i < 6; i++) {
        const o = orbits[i];
        const x = (o.cx + Math.cos(phase * o.speed + o.offset) * o.rx) * w;
        const y = (o.cy + Math.sin(phase * o.speed * 1.15 + o.offset) * o.ry) * h;
        const r = Math.max(w, h) * o.radius;
        const [cr, cg, cb] = cur[i];
        const grad = ctx.createRadialGradient(x, y, 0, x, y, r);
        grad.addColorStop(0, `rgba(${Math.round(cr)}, ${Math.round(cg)}, ${Math.round(cb)}, 0.78)`);
        grad.addColorStop(0.55, `rgba(${Math.round(cr)}, ${Math.round(cg)}, ${Math.round(cb)}, 0.28)`);
        grad.addColorStop(1, `rgba(${Math.round(cr)}, ${Math.round(cg)}, ${Math.round(cb)}, 0)`);
        ctx.fillStyle = grad;
        ctx.fillRect(0, 0, w, h);
      }

      // Subtle dark vignette for crisp Apple Music white-on-mesh readability
      ctx.globalCompositeOperation = "source-over";
      const vig = ctx.createRadialGradient(w * 0.5, h * 0.45, w * 0.15, w * 0.5, h * 0.5, w * 0.85);
      vig.addColorStop(0, "rgba(0, 0, 0, 0.12)");
      vig.addColorStop(1, "rgba(0, 0, 0, 0.52)");
      ctx.fillStyle = vig;
      ctx.fillRect(0, 0, w, h);

      if (animate) {
        raf = requestAnimationFrame(render);
      }
    };

    render();
    return () => cancelAnimationFrame(raf);
  }, [animate]);

  return <canvas ref={canvasRef} className={className} aria-hidden="true" />;
}
