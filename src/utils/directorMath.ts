import * as THREE from "three";
import type {
  ActorTransformKeyframe,
  CameraKeyframe,
  DirectorActor,
  DirectorEasing,
  DirectorIfpRef,
  DirectorSubtitle,
  GtaSubtitleSpan,
} from "../types/director";
import { WEAPON_MUZZLE_TEXTURE } from "../types/director";

export interface DirectorEasingMeta {
  id: DirectorEasing;
  label: string;
  shortLabel: string;
  description: string;
}

export const DIRECTOR_EASING_CATALOG: DirectorEasingMeta[] = [
  {
    id: "smooth",
    label: "Suave (Ease In-Out)",
    shortLabel: "Suave",
    description: "Acelera e desacelera suavemente — ideal para travellings e movimentos naturais.",
  },
  {
    id: "linear",
    label: "Linear (Constante)",
    shortLabel: "Linear",
    description: "Velocidade constante do início ao fim, sem aceleração.",
  },
  {
    id: "ease_in",
    label: "Ease-In (Acelerar)",
    shortLabel: "Ease-In",
    description: "Começa devagar e ganha velocidade até o próximo keyframe (arrancadas).",
  },
  {
    id: "ease_out",
    label: "Ease-Out (Desacelerar)",
    shortLabel: "Ease-Out",
    description: "Começa rápido e freia suavemente ao chegar (freadas e paradas precisas).",
  },
  {
    id: "ease_in_out_expo",
    label: "Dramático (Exponencial)",
    shortLabel: "Expo",
    description: "Início muito lento, pico veloz no meio e freada cinematográfica.",
  },
  {
    id: "ease_out_back",
    label: "Overshoot (Passa e Volta)",
    shortLabel: "Overshoot",
    description: "Passa levemente do alvo e assenta de volta — efeito dinâmico de impacto.",
  },
  {
    id: "ease_out_bounce",
    label: "Quique (Bounce)",
    shortLabel: "Quique",
    description: "Quica ao chegar no destino — ótimo para objetos caindo ou batidas.",
  },
  {
    id: "ease_out_elastic",
    label: "Mola (Elastic)",
    shortLabel: "Mola",
    description: "Oscila como mola ao assentar no ponto final.",
  },
  {
    id: "cut",
    label: "Corte Seco (Hold / Cut)",
    shortLabel: "Corte",
    description: "Mantém a posição fixa e pula instantaneamente no próximo keyframe.",
  },
];

export function getEasingMeta(easing?: DirectorEasing): DirectorEasingMeta {
  const norm = easing === "step" ? "cut" : easing ?? "smooth";
  return DIRECTOR_EASING_CATALOG.find((e) => e.id === norm) ?? DIRECTOR_EASING_CATALOG[0]!;
}

/** Shortest-angle interpolation in degrees. */
export function lerpAngleDeg(a: number, b: number, t: number): number {
  let diff = ((b - a + 540) % 360) - 180;
  if (diff < -180) diff += 360;
  return a + diff * t;
}

/** Smoothstep easing (cubic Hermite). */
export function smoothstep(t: number): number {
  const c = Math.max(0, Math.min(1, t));
  return c * c * (3 - 2 * c);
}

/** Apply any DirectorEasing curve to normalized progress `t` in [0, 1]. */
export function applyEasing(t: number, easing?: DirectorEasing): number {
  const c = Math.max(0, Math.min(1, t));
  switch (easing ?? "smooth") {
    case "linear":
      return c;
    case "ease_in":
      return c * c * c;
    case "ease_out": {
      const inv = 1 - c;
      return 1 - inv * inv * inv;
    }
    case "ease_in_out_expo":
      if (c === 0) return 0;
      if (c === 1) return 1;
      return c < 0.5 ? Math.pow(2, 20 * c - 10) / 2 : (2 - Math.pow(2, -20 * c + 10)) / 2;
    case "ease_out_back": {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(c - 1, 3) + c1 * Math.pow(c - 1, 2);
    }
    case "ease_out_bounce": {
      const n1 = 7.5625;
      const d1 = 2.75;
      if (c < 1 / d1) return n1 * c * c;
      if (c < 2 / d1) {
        const x = c - 1.5 / d1;
        return n1 * x * x + 0.75;
      }
      if (c < 2.5 / d1) {
        const x = c - 2.25 / d1;
        return n1 * x * x + 0.9375;
      }
      const x = c - 2.625 / d1;
      return n1 * x * x + 0.984375;
    }
    case "ease_out_elastic": {
      if (c === 0) return 0;
      if (c === 1) return 1;
      const c4 = (2 * Math.PI) / 3;
      return Math.pow(2, -10 * c) * Math.sin((c * 10 - 0.75) * c4) + 1;
    }
    case "cut":
    case "step":
      return c >= 1 ? 1 : 0;
    case "smooth":
    default:
      return smoothstep(c);
  }
}

/** Generate an SVG polyline `points` string visualizing an easing curve inside width x height. */
export function buildEasingSvgPolyline(
  easing: DirectorEasing | undefined,
  width = 180,
  height = 48,
  pad = 6,
  samples = 36
): string {
  const pts: string[] = [];
  const innerW = width - pad * 2;
  const innerH = height - pad * 2;
  for (let i = 0; i <= samples; i++) {
    const raw = i / samples;
    const val = easing === "cut" || easing === "step" ? (i === samples ? 1 : 0) : applyEasing(raw, easing);
    // Clamp slightly to fit overshoot/elastic inside viewBox nicely
    const clamped = Math.max(-0.22, Math.min(1.22, val));
    const x = pad + raw * innerW;
    const y = pad + (1 - (clamped + 0.22) / 1.44) * innerH;
    pts.push(`${x.toFixed(1)},${y.toFixed(1)}`);
  }
  return pts.join(" ");
}

/** Convert GTA SA (x, y, z) Z-up coordinates to Three.js (x, z, -y) Y-up world coordinates. */
export function gtaToThreePos(pos: [number, number, number]): THREE.Vector3 {
  return new THREE.Vector3(pos[0], pos[2], -pos[1]);
}

/** Convert Three.js Y-up position back to GTA SA Z-up `[x, y, z]`. */
export function threeToGtaPos(v: THREE.Vector3): [number, number, number] {
  return [v.x, -v.z, v.y];
}

/** Evaluate an actor's interpolated transform at timeline time `t`. */
export function evaluateActorTransform(
  actor: DirectorActor,
  t: number
): {
  pos: [number, number, number];
  rotX: number;
  rotY: number;
  rotZ: number;
  scale: number;
} {
  const kfs = actor.keyframes;
  if (!kfs || kfs.length === 0) {
    return {
      pos: actor.pos,
      rotX: actor.rotX,
      rotY: actor.rotY,
      rotZ: actor.rotZ,
      scale: actor.scale,
    };
  }
  const sorted: ActorTransformKeyframe[] = [...kfs].sort((a, b) => a.time - b.time);
  if (t <= sorted[0]!.time) {
    const k = sorted[0]!;
    return { pos: k.pos, rotX: k.rotX, rotY: k.rotY, rotZ: k.rotZ, scale: k.scale };
  }
  const last = sorted[sorted.length - 1]!;
  if (t >= last.time) {
    return { pos: last.pos, rotX: last.rotX, rotY: last.rotY, rotZ: last.rotZ, scale: last.scale };
  }

  let idx = 0;
  for (let i = 0; i < sorted.length - 1; i++) {
    if (t >= sorted[i]!.time && t <= sorted[i + 1]!.time) {
      idx = i;
      break;
    }
  }
  const k0 = sorted[idx]!;
  const k1 = sorted[idx + 1]!;
  if (k0.easing === "cut" || k0.easing === "step") {
    return { pos: k0.pos, rotX: k0.rotX, rotY: k0.rotY, rotZ: k0.rotZ, scale: k0.scale };
  }
  const span = Math.max(0.0001, k1.time - k0.time);
  const rawU = Math.max(0, Math.min(1, (t - k0.time) / span));
  const u = applyEasing(rawU, k0.easing ?? "smooth");

  return {
    pos: [
      k0.pos[0] + (k1.pos[0] - k0.pos[0]) * u,
      k0.pos[1] + (k1.pos[1] - k0.pos[1]) * u,
      k0.pos[2] + (k1.pos[2] - k0.pos[2]) * u,
    ],
    rotX: lerpAngleDeg(k0.rotX, k1.rotX, u),
    rotY: lerpAngleDeg(k0.rotY, k1.rotY, u),
    rotZ: lerpAngleDeg(k0.rotZ, k1.rotZ, u),
    scale: Math.max(0.05, k0.scale + (k1.scale - k0.scale) * u),
  };
}

/** Whether the actor is visible at `t`, applying `visibilityTrack` steps on top of `visible`. */
export function evaluateActorVisibility(actor: DirectorActor, t: number): boolean {
  let visible = actor.visible;
  const track = actor.visibilityTrack;
  if (!track || track.length === 0) return visible;
  let bestTime = -Infinity;
  for (const k of track) {
    if (k.time <= t + 1e-6 && k.time >= bestTime) {
      bestTime = k.time;
      visible = k.visible;
    }
  }
  return visible;
}

/**
 * Lower-cased textures hidden on the actor at `t`: `hiddenTextures` plus the weapon muzzle flash,
 * then `textureTrack` keys at or before `t` applied in time order.
 */
export function evaluateHiddenTextures(actor: DirectorActor, t: number): Set<string> {
  const hidden = new Set<string>([WEAPON_MUZZLE_TEXTURE]);
  for (const tex of actor.hiddenTextures ?? []) hidden.add(tex.trim().toLowerCase());
  const keys = (actor.textureTrack ?? [])
    .filter((k) => k.time <= t + 1e-6)
    .sort((a, b) => a.time - b.time);
  for (const k of keys) {
    const tex = k.texture.trim().toLowerCase();
    if (k.visible) hidden.delete(tex);
    else hidden.add(tex);
  }
  return hidden;
}

/** Animation clip active at `t`: the actor's own clip, or the last `animTrack` key at or before `t`. */
export interface ActiveActorAnim {
  ifpRef: DirectorIfpRef | null;
  animName: string | null;
  /** Timeline second the clip started (local clip time = (t - startTime) * speed). */
  startTime: number;
  loop: boolean;
  speed: number;
}

export function evaluateActorAnim(actor: DirectorActor, t: number): ActiveActorAnim {
  let active: ActiveActorAnim = {
    ifpRef: actor.ifpRef ?? null,
    animName: actor.animName ?? null,
    startTime: actor.animStartTime ?? 0,
    loop: actor.animLoop ?? true,
    speed: actor.animSpeed ?? 1,
  };
  const track = actor.animTrack;
  if (!track || track.length === 0) return active;
  const sorted = [...track].sort((a, b) => a.time - b.time);
  for (const k of sorted) {
    if (k.time > t + 1e-6) break;
    active = {
      ifpRef: k.ifpRef ?? active.ifpRef,
      animName: k.animName,
      startTime: k.time,
      loop: k.animLoop ?? actor.animLoop ?? true,
      speed: k.animSpeed ?? actor.animSpeed ?? 1,
    };
  }
  return active;
}

/** Every (ifpRef, animName) pair an actor may play, for prefetching clip data. */
export function actorAnimClips(actor: DirectorActor): { ifpRef: DirectorIfpRef; animName: string }[] {
  const out: { ifpRef: DirectorIfpRef; animName: string }[] = [];
  let ref = actor.ifpRef ?? null;
  if (ref && actor.animName) out.push({ ifpRef: ref, animName: actor.animName });
  for (const k of [...(actor.animTrack ?? [])].sort((a, b) => a.time - b.time)) {
    ref = k.ifpRef ?? ref;
    if (ref && k.animName) out.push({ ifpRef: ref, animName: k.animName });
  }
  return out;
}

/** Catmull-Rom interpolation between four 3D points at parameter `u` in [0, 1]. */
function catmullRom3(
  p0: [number, number, number],
  p1: [number, number, number],
  p2: [number, number, number],
  p3: [number, number, number],
  u: number
): [number, number, number] {
  const u2 = u * u;
  const u3 = u2 * u;
  const eval1 = (v0: number, v1: number, v2: number, v3: number) =>
    0.5 *
    (2 * v1 +
      (-v0 + v2) * u +
      (2 * v0 - 5 * v1 + 4 * v2 - v3) * u2 +
      (-v0 + 3 * v1 - 3 * v2 + v3) * u3);
  return [
    eval1(p0[0], p1[0], p2[0], p3[0]),
    eval1(p0[1], p1[1], p2[1], p3[1]),
    eval1(p0[2], p1[2], p2[2], p3[2]),
  ];
}

/** Evaluate animated cinematic camera pose (Catmull-Rom spline / linear / cut + optional actor tracking). */
export function evaluateCameraAtTime(
  keyframes: CameraKeyframe[],
  t: number,
  actors: DirectorActor[]
): { pos: THREE.Vector3; target: THREE.Vector3; fov: number } | null {
  if (keyframes.length === 0) return null;
  const sorted = [...keyframes].sort((a, b) => a.time - b.time);

  const resolveTrackTarget = (
    kf: CameraKeyframe,
    fallbackTarget: [number, number, number]
  ): THREE.Vector3 => {
    if (kf.trackActorId) {
      const act = actors.find((a) => a.id === kf.trackActorId);
      if (act) {
        const tf = evaluateActorTransform(act, t);
        const p = gtaToThreePos(tf.pos);
        p.y += act.kind === "ped" ? 1.15 : 0.8;
        return p;
      }
    }
    return new THREE.Vector3(fallbackTarget[0], fallbackTarget[1], fallbackTarget[2]);
  };

  if (sorted.length === 1 || t <= sorted[0]!.time) {
    const k = sorted[0]!;
    return {
      pos: new THREE.Vector3(k.pos[0], k.pos[1], k.pos[2]),
      target: resolveTrackTarget(k, k.target),
      fov: k.fov,
    };
  }
  const last = sorted[sorted.length - 1]!;
  if (t >= last.time) {
    return {
      pos: new THREE.Vector3(last.pos[0], last.pos[1], last.pos[2]),
      target: resolveTrackTarget(last, last.target),
      fov: last.fov,
    };
  }

  let idx = 0;
  for (let i = 0; i < sorted.length - 1; i++) {
    if (t >= sorted[i]!.time && t <= sorted[i + 1]!.time) {
      idx = i;
      break;
    }
  }
  const k1 = sorted[idx]!;
  const k2 = sorted[idx + 1]!;

  // Hard cut holds k1 until k2's exact timestamp
  if (k1.easing === "cut" || k1.easing === "step") {
    return {
      pos: new THREE.Vector3(k1.pos[0], k1.pos[1], k1.pos[2]),
      target: resolveTrackTarget(k1, k1.target),
      fov: k1.fov,
    };
  }

  const span = Math.max(0.0001, k2.time - k1.time);
  const rawU = Math.max(0, Math.min(1, (t - k1.time) / span));
  const u = applyEasing(rawU, k1.easing ?? "smooth");

  let posTuple: [number, number, number];
  let tgtTuple: [number, number, number];
  let fov: number;

  const useSpline =
    sorted.length >= 2 &&
    (k1.easing === "smooth" ||
      k1.easing === "ease_in" ||
      k1.easing === "ease_out" ||
      k1.easing === "ease_in_out_expo");

  if (useSpline) {
    // The spline only uses neighbours from the same shot: a keyframe before a cut, or after the
    // cut that ends this segment, belongs to another shot and must not bend this movement.
    const isCut = (k: CameraKeyframe) => k.easing === "cut" || k.easing === "step";
    const prev = idx > 0 ? sorted[idx - 1]! : null;
    const next = idx + 2 < sorted.length ? sorted[idx + 2]! : null;
    const k0 = prev && !isCut(prev) ? prev : k1;
    const k3 = next && !isCut(k2) ? next : k2;
    posTuple = catmullRom3(k0.pos, k1.pos, k2.pos, k3.pos, u);
    tgtTuple = catmullRom3(k0.target, k1.target, k2.target, k3.target, u);
    fov = k1.fov + (k2.fov - k1.fov) * u;
  } else {
    posTuple = [
      k1.pos[0] + (k2.pos[0] - k1.pos[0]) * u,
      k1.pos[1] + (k2.pos[1] - k1.pos[1]) * u,
      k1.pos[2] + (k2.pos[2] - k1.pos[2]) * u,
    ];
    tgtTuple = [
      k1.target[0] + (k2.target[0] - k1.target[0]) * u,
      k1.target[1] + (k2.target[1] - k1.target[1]) * u,
      k1.target[2] + (k2.target[2] - k1.target[2]) * u,
    ];
    fov = k1.fov + (k2.fov - k1.fov) * u;
  }

  const target = k1.trackActorId
    ? resolveTrackTarget(k1, tgtTuple)
    : new THREE.Vector3(tgtTuple[0], tgtTuple[1], tgtTuple[2]);

  return {
    pos: new THREE.Vector3(posTuple[0], posTuple[1], posTuple[2]),
    target,
    fov,
  };
}

const GTA_TAG_COLORS: Record<string, string> = {
  r: "#ef4444",
  g: "#4ade80",
  b: "#60a5fa",
  y: "#facc15",
  p: "#c084fc",
  l: "#18181b",
  w: "#f4f4f5",
  s: "#f4f4f5",
  h: "#ffffff",
};

/** Parse GTA San Andreas `~r~`/`~g~`/`~b~`/`~y~`/`~w~` color tags into styled spans. */
export function parseGtaSubtitleSpans(raw: string): GtaSubtitleSpan[] {
  const out: GtaSubtitleSpan[] = [];
  let curColor = "#f4f4f5";
  const regex = /~([a-zA-Z])~/g;
  let lastIdx = 0;
  let match: RegExpExecArray | null;
  while ((match = regex.exec(raw)) !== null) {
    if (match.index > lastIdx) {
      out.push({ text: raw.slice(lastIdx, match.index), color: curColor });
    }
    const code = match[1]!.toLowerCase();
    curColor = GTA_TAG_COLORS[code] ?? "#f4f4f5";
    lastIdx = regex.lastIndex;
  }
  if (lastIdx < raw.length) {
    out.push({ text: raw.slice(lastIdx), color: curColor });
  }
  return out;
}

/** Find active subtitle at timeline time `t`. */
export function getActiveSubtitle(
  subtitles: DirectorSubtitle[],
  t: number
): DirectorSubtitle | null {
  return subtitles.find((s) => t >= s.startTime && t <= s.endTime) ?? null;
}

/** Parse hex `#rrggbb` into `[r, g, b]` tuple 0..255 for `buildDffSceneGraph` vehicleColors. */
export function hexToRgbTuple(hex?: string): [number, number, number] | undefined {
  if (!hex || !/^#[0-9a-fA-F]{6}$/.test(hex)) return undefined;
  return [
    parseInt(hex.slice(1, 3), 16),
    parseInt(hex.slice(3, 5), 16),
    parseInt(hex.slice(5, 7), 16),
  ];
}

export type DirectorExportResolution = "1080p" | "720p";

/** Native Full HD (1080p) or HD (720p) WebGL render dimensions independent of app window size. */
export function getDirectorExportSize(
  videoFormat: "horizontal" | "vertical" = "horizontal",
  resolution: DirectorExportResolution = "1080p"
): { width: number; height: number } {
  if (resolution === "720p") {
    return videoFormat === "vertical"
      ? { width: 720, height: 1280 }
      : { width: 1280, height: 720 };
  }
  return videoFormat === "vertical"
    ? { width: 1080, height: 1920 }
    : { width: 1920, height: 1080 };
}

/** Compute exact even pixel output dimensions for horizontal (native/16:9) or vertical (9:16 center crop) export. */
export function computeDirectorOutputSize(
  srcWidth: number,
  srcHeight: number,
  videoFormat: "horizontal" | "vertical" = "horizontal",
  maxLongEdge?: number
): { width: number; height: number } {
  const sw = Math.max(2, Math.round(srcWidth));
  const sh = Math.max(2, Math.round(srcHeight));
  let outW = sw;
  let outH = sh;

  if (videoFormat === "vertical") {
    const targetAspect = 9 / 16;
    if (sw / sh >= targetAspect) {
      outH = sh;
      outW = Math.round(sh * targetAspect);
    } else {
      outW = sw;
      outH = Math.round(sw / targetAspect);
    }
  }

  if (maxLongEdge && Math.max(outW, outH) > maxLongEdge) {
    const scale = maxLongEdge / Math.max(outW, outH);
    outW = Math.round(outW * scale);
    outH = Math.round(outH * scale);
  }

  // Ensure even dimensions for WebM/VP9/MP4 video encoders
  outW = Math.max(2, outW - (outW % 2));
  outH = Math.max(2, outH - (outH % 2));
  return { width: outW, height: outH };
}

/** Composite WebGL frame (supporting horizontal or 9:16 vertical center-crop) + letterbox + vignette + word-wrapped GTA subtitle onto a 2D canvas. */
export function compositeCinemaFrame(
  ctx: CanvasRenderingContext2D,
  webglCanvas: HTMLCanvasElement,
  opts: {
    letterbox: boolean;
    vignette: boolean;
    subtitle: DirectorSubtitle | null;
    videoFormat?: "horizontal" | "vertical";
  }
): void {
  const w = ctx.canvas.width;
  const h = ctx.canvas.height;
  const isVertical = opts.videoFormat === "vertical";
  ctx.clearRect(0, 0, w, h);

  // Source center-crop to match target canvas aspect ratio without stretching
  const srcW = Math.max(1, webglCanvas.width);
  const srcH = Math.max(1, webglCanvas.height);
  const srcAspect = srcW / srcH;
  const dstAspect = w / Math.max(1, h);

  let sx = 0;
  let sy = 0;
  let sw = srcW;
  let sh = srcH;
  if (Math.abs(srcAspect - dstAspect) > 0.005) {
    if (srcAspect > dstAspect) {
      sw = srcH * dstAspect;
      sx = (srcW - sw) * 0.5;
    } else {
      sh = srcW / dstAspect;
      sy = (srcH - sh) * 0.5;
    }
  }
  ctx.drawImage(webglCanvas, sx, sy, sw, sh, 0, 0, w, h);

  if (opts.vignette) {
    const grad = ctx.createRadialGradient(
      w / 2,
      h / 2,
      Math.min(w, h) * 0.28,
      w / 2,
      h / 2,
      Math.max(w, h) * 0.68
    );
    grad.addColorStop(0, "rgba(0,0,0,0)");
    grad.addColorStop(1, "rgba(0,0,0,0.52)");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);
  }

  // 21:9 Cinema letterbox applies only in horizontal mode (never chops vertical 9:16 Shorts/Reels)
  const applyLetterbox = opts.letterbox && !isVertical;
  const barH = applyLetterbox ? Math.round(h * 0.115) : 0;
  if (applyLetterbox) {
    ctx.fillStyle = "#000000";
    ctx.fillRect(0, 0, w, barH);
    ctx.fillRect(0, h - barH, w, barH);
  }

  if (opts.subtitle && opts.subtitle.text.trim()) {
    const spans = parseGtaSubtitleSpans(opts.subtitle.text);
    const fontSize = isVertical
      ? Math.max(16, Math.round(w * 0.048))
      : Math.max(18, Math.round(h * 0.036));
    ctx.font = `700 ${fontSize}px "Segoe UI", system-ui, sans-serif`;
    ctx.textBaseline = "middle";

    // Word-wrap colored spans cleanly within 88% of frame width (essential for 9:16 vertical videos!)
    const maxLineW = w * 0.88;
    const words: Array<{ text: string; color: string }> = [];
    for (const sp of spans) {
      const parts = sp.text.split(/(\s+)/);
      for (const part of parts) {
        if (part.length > 0) words.push({ text: part, color: sp.color });
      }
    }
    const lines: Array<Array<{ text: string; color: string }>> = [];
    let curLine: Array<{ text: string; color: string }> = [];
    let curW = 0;
    for (const tok of words) {
      const tw = ctx.measureText(tok.text).width;
      if (curLine.length > 0 && curW + tw > maxLineW && tok.text.trim().length > 0) {
        lines.push(curLine);
        curLine = [];
        curW = 0;
      }
      if (curLine.length === 0 && tok.text.trim().length === 0) continue;
      curLine.push(tok);
      curW += tw;
    }
    if (curLine.length > 0) lines.push(curLine);

    const lineHeight = Math.round(fontSize * 1.28);
    const bottomMargin = isVertical
      ? Math.round(h * 0.12)
      : barH + Math.round(fontSize * 0.9);
    const firstLineY = h - bottomMargin - (lines.length - 1) * lineHeight;

    ctx.lineWidth = Math.max(3, Math.round(fontSize * 0.14));
    ctx.strokeStyle = "rgba(0,0,0,0.92)";
    ctx.lineJoin = "round";

    for (let li = 0; li < lines.length; li++) {
      const line = lines[li]!;
      const totalW = line.reduce((acc, sp) => acc + ctx.measureText(sp.text).width, 0);
      let drawX = (w - totalW) / 2;
      const drawY = firstLineY + li * lineHeight;
      for (const sp of line) {
        ctx.strokeText(sp.text, drawX, drawY);
        ctx.fillStyle = sp.color;
        ctx.fillText(sp.text, drawX, drawY);
        drawX += ctx.measureText(sp.text).width;
      }
    }
  }
}

export function formatTimelineSec(sec: number): string {
  const clamped = Math.max(0, sec);
  const mins = Math.floor(clamped / 60);
  const rem = clamped - mins * 60;
  return `${String(mins).padStart(2, "0")}:${rem.toFixed(2).padStart(5, "0")}`;
}
