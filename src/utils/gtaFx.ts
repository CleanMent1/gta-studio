/**
 * Simulator for GTA San Andreas' own particle effects (`models/effects.fxp` + `models/effectsPC.txd`).
 *
 * Each FX system is a set of emitter prims driven by keyframed "infos" exactly as the game's FX
 * tool exported them. Formulas follow the reversed engine (gta-reversed `Fx/Blueprints`) where it is
 * readable: emission infos are sampled at system time (seconds); every other info at the particle's
 * normalized life (`TIMEMODEPRT: 1`) or at systemTime / LENGTH; friction is
 * `vel *= FRICTION^(dt*50)`; spawn speed/life use `value ± bias`. Parts the reversed code does not
 * expose (rotation-speed direction, size/colour bias, wind, heat haze) are close approximations.
 *
 * Coordinates are GTA's (Z up). Particles are born at the emitter (the effect actor) and then live in
 * the world, like the game's, so smoke trails stay behind a moving source. The simulation is deterministic: the same
 * timeline time always yields the same particles, so scrubbing and frame-exact recording agree.
 */
import * as THREE from "three";
import { invoke } from "@tauri-apps/api/core";

export interface FxKey {
  t: number;
  v: number;
}
export interface FxInterp {
  looped: boolean;
  keys: FxKey[];
}
export interface FxInfo {
  kind: string;
  time_mode_prt?: boolean;
  channels: Record<string, FxInterp>;
  /** Channel names in file order (the game reads them positionally). */
  channel_order?: string[];
  scalars?: Record<string, string>;
}
export interface FxPrim {
  name: string;
  matrix: number[];
  textures: string[];
  /** TEXTURE..TEXTURE4 as written ("NULL" = empty); saved to the file. */
  texture_slots?: string[];
  alpha_on: boolean;
  src_blend: number;
  dst_blend: number;
  lod_start: number;
  lod_end: number;
  infos: FxInfo[];
}
export interface FxSystemDef {
  version?: string;
  filename?: string;
  omit_textures?: boolean;
  txd_name?: string;
  bounding_sphere_text?: string;
  name: string;
  length: number;
  loop_interval_min: number;
  loop_length: number;
  /** 0 = one shot; otherwise the emission timeline repeats. */
  play_mode: number;
  cull_dist: number;
  bounding_sphere: number[];
  prims: FxPrim[];
  /** Portuguese label ("" when none) and category, added by the app. */
  label: string;
  category: string;
}

// ---------------------------------------------------------------------------------------------
// Game data loading (cached for the whole session)

let projectPromise: Promise<FxSystemDef[]> | null = null;

/** Forget the loaded effects and textures (after the Effects Manager saved new files). */
export function invalidateFxCaches(): void {
  projectPromise = null;
  textureCache.clear();
  catalogPromises.clear();
}

/** Which copy of the effects files to read: what the game loads (ModLoader winner) or `models/`. */
export type FxSourceVariant = "active" | "original";

/** One decoded `effectsPC.txd` texture. */
export interface FxTextureEntry {
  name: string;
  width: number;
  height: number;
  compression: string;
  has_alpha: boolean;
  texture: THREE.DataTexture;
  /** PNG data URL for thumbnails. */
  url: string;
}

const catalogPromises = new Map<FxSourceVariant, Promise<Map<string, FxTextureEntry>>>();

function makeDataTexture(rgba: Uint8Array, width: number, height: number): THREE.DataTexture {
  const tex = new THREE.DataTexture(rgba, width, height, THREE.RGBAFormat);
  tex.magFilter = THREE.LinearFilter;
  tex.minFilter = THREE.LinearMipmapLinearFilter;
  tex.generateMipmaps = true;
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

/** Every texture of `effectsPC.txd`, decoded once per session and source (until invalidated). */
export function loadFxTextureCatalog(source: FxSourceVariant = "active"): Promise<Map<string, FxTextureEntry>> {
  let catalogPromise = catalogPromises.get(source);
  if (!catalogPromise) {
    catalogPromise = invoke<ArrayBuffer>("director_fx_textures", { names: [], source })
      .then((raw) => {
        const view = new DataView(raw);
        const jsonLen = view.getUint32(0, true);
        const metas = JSON.parse(new TextDecoder().decode(new Uint8Array(raw, 4, jsonLen))) as Array<{
          name: string;
          width: number;
          height: number;
          byte_len: number;
          compression: string;
          has_alpha: boolean;
        }>;
        const out = new Map<string, FxTextureEntry>();
        let off = 4 + jsonLen;
        const canvas = document.createElement("canvas");
        const ctx = canvas.getContext("2d");
        for (const m of metas) {
          const rgba = new Uint8Array(raw.slice(off, off + m.byte_len));
          off += m.byte_len;
          let url = "";
          if (ctx && m.width > 0 && m.height > 0) {
            canvas.width = m.width;
            canvas.height = m.height;
            ctx.putImageData(new ImageData(new Uint8ClampedArray(rgba), m.width, m.height), 0, 0);
            url = canvas.toDataURL("image/png");
          }
          out.set(m.name, { ...m, texture: makeDataTexture(rgba, m.width, m.height), url });
        }
        return out;
      })
      .catch((e) => {
        catalogPromises.delete(source);
        throw e;
      });
    catalogPromises.set(source, catalogPromise);
  }
  return catalogPromise;
}

/** Every FX system of the installed game, parsed from `models/effects.fxp`. */
export function loadFxSystems(): Promise<FxSystemDef[]> {
  if (!projectPromise) {
    projectPromise = invoke<{ systems: FxSystemDef[] }>("director_fx_project")
      .then((p) => p.systems)
      .catch((e) => {
        projectPromise = null;
        throw e;
      });
  }
  return projectPromise;
}

const textureCache = new Map<string, Promise<THREE.DataTexture | null>>();

/** A `effectsPC.txd` texture as a three.js texture (null when the dictionary lacks it). */
export function loadFxTexture(name: string): Promise<THREE.DataTexture | null> {
  const key = name.toLowerCase();
  let p = textureCache.get(key);
  if (!p) {
    p = invoke<ArrayBuffer>("director_fx_textures", { names: [key] }).then((raw) => {
      const view = new DataView(raw);
      const jsonLen = view.getUint32(0, true);
      const metas = JSON.parse(new TextDecoder().decode(new Uint8Array(raw, 4, jsonLen))) as Array<{
        name: string;
        width: number;
        height: number;
        byte_len: number;
      }>;
      const m = metas[0];
      if (!m) return null;
      const rgba = new Uint8Array(raw.slice(4 + jsonLen, 4 + jsonLen + m.byte_len));
      return makeDataTexture(rgba, m.width, m.height);
    });
    textureCache.set(key, p);
  }
  return p;
}

// ---------------------------------------------------------------------------------------------
// Curves

/** Value of a curve at `time` (linear between keys, clamped; looped curves wrap on the last key). */
export function evalCurve(c: FxInterp | undefined, time: number, fallback = 0): number {
  if (!c || c.keys.length === 0) return fallback;
  const keys = c.keys;
  const first = keys[0]!;
  if (keys.length === 1) return first.v;
  const last = keys[keys.length - 1]!;
  let t = time;
  if (c.looped && last.t > 0) t = ((t % last.t) + last.t) % last.t;
  if (t <= first.t) return first.v;
  if (t >= last.t) return last.v;
  for (let i = 1; i < keys.length; i++) {
    const b = keys[i]!;
    if (t <= b.t) {
      const a = keys[i - 1]!;
      const span = b.t - a.t;
      return span <= 0 ? b.v : a.v + ((t - a.t) / span) * (b.v - a.v);
    }
  }
  return last.v;
}

/** Deterministic PRNG (mulberry32). */
function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function hashString(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

// ---------------------------------------------------------------------------------------------
// Rendering

const BLEND_FACTORS: THREE.BlendingSrcFactor[] = [
  THREE.ZeroFactor,
  THREE.OneFactor,
  THREE.SrcColorFactor,
  THREE.OneMinusSrcColorFactor,
  THREE.SrcAlphaFactor,
  THREE.OneMinusSrcAlphaFactor,
  THREE.DstAlphaFactor,
  THREE.OneMinusDstAlphaFactor,
  THREE.DstColorFactor,
  THREE.OneMinusDstColorFactor,
  THREE.SrcAlphaSaturateFactor,
];

const VERT = /* glsl */ `
attribute vec2 corner;
attribute vec3 iPos;
attribute vec2 iSize;
attribute float iRot;
attribute vec4 iColor;
attribute vec4 iRect;
attribute vec3 iDir;
uniform int uMode;
uniform vec3 uFlatRight;
uniform vec3 uFlatUp;
varying vec2 vUv;
varying vec4 vColor;
void main() {
  // SPRITERECT: top, bottom, left, right in units of the particle size.
  float x = corner.x < 0.0 ? iRect.z : iRect.w;
  float y = corner.y < 0.0 ? iRect.y : iRect.x;
  vec2 c = vec2(x * iSize.x, y * iSize.y);
  float cs = cos(iRot);
  float sn = sin(iRot);
  vec2 r = vec2(c.x * cs - c.y * sn, c.x * sn + c.y * cs);
  vUv = vec2(corner.x * 0.5 + 0.5, 0.5 - corner.y * 0.5);
  // FX colours are sRGB bytes (like the textures); the fragment re-encodes to sRGB on output, so
  // decode here or every colour comes out washed (orange fire turns pale yellow).
  vec3 lo = iColor.rgb / 12.92;
  vec3 hi = pow((iColor.rgb + 0.055) / 1.055, vec3(2.4));
  vColor = vec4(mix(hi, lo, vec3(lessThanEqual(iColor.rgb, vec3(0.04045)))), iColor.a);
  if (uMode == 1) {
    vec3 p = iPos + uFlatRight * r.x + uFlatUp * r.y;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0);
  } else if (uMode == 2 || uMode == 3) {
    vec4 mv = modelViewMatrix * vec4(iPos, 1.0);
    vec3 d = (modelViewMatrix * vec4(iDir, 0.0)).xyz;
    float dl = length(d);
    d = dl > 1e-6 ? d / dl : vec3(0.0, 1.0, 0.0);
    vec3 side = cross(d, vec3(0.0, 0.0, 1.0));
    float sl = length(side);
    side = sl > 1e-6 ? side / sl : vec3(1.0, 0.0, 0.0);
    // DIR: SIZEY runs along the direction; TRAIL (3): a streak whose length (SIZEX) follows the velocity.
    mv.xyz += uMode == 3 ? d * c.x + side * c.y : side * c.x + d * c.y;
    gl_Position = projectionMatrix * mv;
  } else {
    vec4 mv = modelViewMatrix * vec4(iPos, 1.0);
    mv.xy += r;
    gl_Position = projectionMatrix * mv;
  }
}`;

const FRAG = /* glsl */ `
uniform sampler2D uMap;
uniform bool uHasMap;
varying vec2 vUv;
varying vec4 vColor;
void main() {
  vec4 tex = uHasMap ? texture2D(uMap, vUv) : vec4(1.0);
  vec4 col = tex * vColor;
  if (col.a < 0.003) discard;
  gl_FragColor = col;
  #include <colorspace_fragment>
}`;

const MAX_PARTICLES = 4000;

interface Particle {
  px: number;
  py: number;
  pz: number;
  vx: number;
  vy: number;
  vz: number;
  age: number;
  life: number;
  rot: number;
  /** Per-particle randoms: rotation speed pick, rotation direction, size bias, colour bias. */
  rRot: number;
  rotSign: number;
  rSize: number;
  rColour: number;
}

/** Infos of one prim indexed by kind. */
type InfoMap = Map<string, FxInfo>;

class PrimSim {
  readonly mesh: THREE.Mesh;
  private readonly geo: THREE.InstancedBufferGeometry;
  private readonly mat: THREE.ShaderMaterial;
  private readonly infos: InfoMap;
  private readonly m: number[];
  private particles: Particle[] = [];
  private emitAcc = 0;
  private readonly attrs: Record<
    "iPos" | "iSize" | "iRot" | "iColor" | "iRect" | "iDir",
    THREE.InstancedBufferAttribute
  >;
  private readonly mode: number;
  /**
   * `HEATHAZE` prims are not sprites in the game: they only feed the screen heat-distortion pass
   * (their texture/blend are placeholders). Drawing them paints big white spheres over every fire.
   */
  readonly heatHaze: boolean;

  constructor(
    readonly prim: FxPrim,
    texture: THREE.Texture | null,
  ) {
    this.m = prim.matrix.length === 12 ? prim.matrix : [1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
    this.infos = new Map(prim.infos.map((i) => [i.kind, i]));
    this.heatHaze = this.infos.has("HEATHAZE");
    const dirInfo = this.infos.get("DIR");
    this.mode = this.infos.has("FLAT") ? 1 : dirInfo ? 2 : this.infos.has("TRAIL") ? 3 : 0;

    this.geo = new THREE.InstancedBufferGeometry();
    this.geo.setAttribute(
      "corner",
      new THREE.Float32BufferAttribute([-1, -1, 1, -1, 1, 1, -1, 1], 2),
    );
    // three.js needs a position attribute to size the draw; the shader ignores it.
    this.geo.setAttribute("position", new THREE.Float32BufferAttribute(new Array(12).fill(0), 3));
    this.geo.setIndex([0, 1, 2, 0, 2, 3]);
    const mk = (n: number) =>
      new THREE.InstancedBufferAttribute(new Float32Array(MAX_PARTICLES * n), n).setUsage(
        THREE.DynamicDrawUsage,
      );
    this.attrs = {
      iPos: mk(3),
      iSize: mk(2),
      iRot: mk(1),
      iColor: mk(4),
      iRect: mk(4),
      iDir: mk(3),
    };
    for (const [k, a] of Object.entries(this.attrs)) this.geo.setAttribute(k, a);
    this.geo.instanceCount = 0;

    const on = prim.alpha_on;
    this.mat = new THREE.ShaderMaterial({
      vertexShader: VERT,
      fragmentShader: FRAG,
      uniforms: {
        uMap: { value: texture },
        uHasMap: { value: texture !== null },
        uMode: { value: this.mode },
        uFlatRight: { value: new THREE.Vector3(1, 0, 0) },
        uFlatUp: { value: new THREE.Vector3(0, 0, 1) },
      },
      transparent: true,
      depthWrite: false,
      blending: THREE.CustomBlending,
      blendSrc: BLEND_FACTORS[on ? prim.src_blend : 1] ?? THREE.SrcAlphaFactor,
      // SRCALPHASAT (10) is source-only in WebGL; it never appears as a destination in effects.fxp.
      blendDst: (on && prim.dst_blend !== 10 ? BLEND_FACTORS[prim.dst_blend] : THREE.ZeroFactor) as
        | THREE.BlendingDstFactor
        | undefined ?? THREE.OneMinusSrcAlphaFactor,
      side: THREE.DoubleSide,
    });
    this.mesh = new THREE.Mesh(this.geo, this.mat);
    this.mesh.frustumCulled = false;
    this.mesh.name = `fx_${prim.name}`;
    this.mesh.renderOrder = 10;
  }

  private ch(kind: string, name: string, time: number, fallback = 0): number {
    return evalCurve(this.infos.get(kind)?.channels[name], time, fallback);
  }

  /** Time at which a non-emission info is sampled for a particle. */
  private infoTime(kind: string, lifeN: number, sysN: number): number {
    return this.infos.get(kind)?.time_mode_prt === false ? sysN : lifeN;
  }

  reset(): void {
    this.particles = [];
    this.emitAcc = 0;
  }

  /**
   * Spawn particles for `dt` of emission at emission-clock `e` (seconds). `w` is the emitter's
   * matrix in the simulation (world) space: particles are born there and then live in the world.
   */
  emit(e: number, dt: number, rand: () => number, w: ArrayLike<number>): void {
    const rate = Math.max(0, this.ch("EMRATE", "RATE", e));
    this.emitAcc += rate * dt;
    let n = Math.floor(this.emitAcc);
    this.emitAcc -= n;
    while (n-- > 0 && this.particles.length < MAX_PARTICLES) {
      const p = this.spawn(e, rand, rand() * dt);
      // Emitter-local → world (column-major THREE.Matrix4 elements).
      const x = p.px;
      const y = p.py;
      const z = p.pz;
      p.px = w[0]! * x + w[4]! * y + w[8]! * z + w[12]!;
      p.py = w[1]! * x + w[5]! * y + w[9]! * z + w[13]!;
      p.pz = w[2]! * x + w[6]! * y + w[10]! * z + w[14]!;
      const vx = p.vx;
      const vy = p.vy;
      const vz = p.vz;
      p.vx = w[0]! * vx + w[4]! * vy + w[8]! * vz;
      p.vy = w[1]! * vx + w[5]! * vy + w[9]! * vz;
      p.vz = w[2]! * vx + w[6]! * vy + w[10]! * vz;
      this.particles.push(p);
    }
  }

  private spawn(e: number, rand: () => number, ageOffset: number): Particle {
    const m = this.m;
    // Position: EMSIZE sphere (RADIUS) or box, plus EMPOS, in the prim's matrix.
    let lx: number;
    let ly: number;
    let lz: number;
    const radius = this.ch("EMSIZE", "RADIUS", e);
    if (Math.abs(radius) < 0.001) {
      const box = (lo: string, hi: string) => {
        const a = this.ch("EMSIZE", lo, e);
        const b = this.ch("EMSIZE", hi, e);
        return rand() * (b - a) + a;
      };
      lx = box("SIZEMINX", "SIZEMAXX");
      ly = box("SIZEMINY", "SIZEMAXY");
      lz = box("SIZEMINZ", "SIZEMAXZ");
    } else {
      let vx = rand() * 2 - 1;
      let vy = rand() * 2 - 1;
      let vz = rand() * 2 - 1;
      const len = Math.hypot(vx, vy, vz) || 1;
      const s = radius < 0 ? -radius / len : (rand() * radius) / len;
      vx *= s;
      vy *= s;
      vz *= s;
      lx = vx;
      ly = vy;
      lz = vz;
    }
    lx += this.ch("EMPOS", "X", e);
    ly += this.ch("EMPOS", "Y", e);
    lz += this.ch("EMPOS", "Z", e);
    const px = lx * m[0]! + ly * m[3]! + lz * m[6]! + m[9]!;
    const py = lx * m[1]! + ly * m[4]! + lz * m[7]! + m[10]!;
    const pz = lx * m[2]! + ly * m[5]! + lz * m[8]! + m[11]!;

    // Direction: EMDIR (default +Z) inside an EMANGLE cone, in the prim's matrix.
    const hasDir = this.infos.has("EMDIR");
    let dx = hasDir ? this.ch("EMDIR", "DIRX", e) : 0;
    let dy = hasDir ? this.ch("EMDIR", "DIRY", e) : 0;
    let dz = hasDir ? this.ch("EMDIR", "DIRZ", e) : 1;
    {
      const wx = dx * m[0]! + dy * m[3]! + dz * m[6]!;
      const wy = dx * m[1]! + dy * m[4]! + dz * m[7]!;
      const wz = dx * m[2]! + dy * m[5]! + dz * m[8]!;
      const l = Math.hypot(wx, wy, wz) || 1;
      dx = wx / l;
      dy = wy / l;
      dz = wz / l;
    }
    const amin = THREE.MathUtils.degToRad(this.ch("EMANGLE", "MIN", e));
    const amax = THREE.MathUtils.degToRad(this.ch("EMANGLE", "MAX", e));
    const theta = amin + (amax - amin) * rand();
    const az = rand() * Math.PI * 2;
    // Orthonormal basis around d.
    const ax = Math.abs(dz) < 0.9 ? 0 : 1;
    const ay = 0;
    const azv = Math.abs(dz) < 0.9 ? 1 : 0;
    let ux = dy * azv - dz * ay;
    let uy = dz * ax - dx * azv;
    let uz = dx * ay - dy * ax;
    const ul = Math.hypot(ux, uy, uz) || 1;
    ux /= ul;
    uy /= ul;
    uz /= ul;
    const vx = dy * uz - dz * uy;
    const vy = dz * ux - dx * uz;
    const vz = dx * uy - dy * ux;
    const st = Math.sin(theta);
    const ct = Math.cos(theta);
    const cx = dx * ct + (ux * Math.cos(az) + vx * Math.sin(az)) * st;
    const cy = dy * ct + (uy * Math.cos(az) + vy * Math.sin(az)) * st;
    const cz = dz * ct + (uz * Math.cos(az) + vz * Math.sin(az)) * st;

    const speed =
      this.ch("EMSPEED", "SPEED", e) + (rand() * 2 - 1) * this.ch("EMSPEED", "BIAS", e);
    const life = Math.max(
      0.005,
      this.ch("EMLIFE", "LIFE", e, 1) + (rand() * 2 - 1) * this.ch("EMLIFE", "BIAS", e),
    );
    const rmin = this.ch("EMROTATION", "ANGLEMIN", e);
    const rmax = this.ch("EMROTATION", "ANGLEMAX", e);
    return {
      px: px + cx * speed * ageOffset,
      py: py + cy * speed * ageOffset,
      pz: pz + cz * speed * ageOffset,
      vx: cx * speed,
      vy: cy * speed,
      vz: cz * speed,
      age: ageOffset,
      life,
      rot: THREE.MathUtils.degToRad(rmin + rand() * (rmax - rmin)),
      rRot: rand(),
      rotSign: rand() < 0.5 ? -1 : 1,
      rSize: rand(),
      rColour: rand() * 2 - 1,
    };
  }

  /** Advance live particles by `dt`; `sysN` = emission clock / LENGTH. */
  advance(dt: number, sysN: number): void {
    const out: Particle[] = [];
    for (const p of this.particles) {
      p.age += dt;
      if (p.age >= p.life) continue;
      const lifeN = p.age / p.life;
      if (this.infos.has("FORCE")) {
        const ft = this.infoTime("FORCE", lifeN, sysN);
        p.vx += this.ch("FORCE", "FORCEX", ft) * dt;
        p.vy += this.ch("FORCE", "FORCEY", ft) * dt;
        p.vz += this.ch("FORCE", "FORCEZ", ft) * dt;
      }
      if (this.infos.has("FRICTION")) {
        const f = Math.max(0, this.ch("FRICTION", "FRICTION", this.infoTime("FRICTION", lifeN, sysN), 1));
        const k = Math.pow(f, dt * 50);
        p.vx *= k;
        p.vy *= k;
        p.vz *= k;
      }
      p.px += p.vx * dt;
      p.py += p.vy * dt;
      p.pz += p.vz * dt;
      if (this.infos.has("ROTSPEED")) {
        const rt = this.infoTime("ROTSPEED", lifeN, sysN);
        const [lo, hi] =
          p.rotSign > 0
            ? [this.ch("ROTSPEED", "MINCW", rt), this.ch("ROTSPEED", "MAXCW", rt)]
            : [this.ch("ROTSPEED", "MINCCW", rt), this.ch("ROTSPEED", "MAXCCW", rt)];
        p.rot += p.rotSign * THREE.MathUtils.degToRad(lo + (hi - lo) * p.rRot) * dt;
      }
      out.push(p);
    }
    this.particles = out;
  }

  /** Write instance attributes for the current particles. */
  upload(sysN: number): void {
    if (this.heatHaze) {
      this.geo.instanceCount = 0;
      return;
    }
    const { iPos, iSize, iRot, iColor, iRect, iDir } = this.attrs;
    const pos = iPos.array as Float32Array;
    const size = iSize.array as Float32Array;
    const rot = iRot.array as Float32Array;
    const col = iColor.array as Float32Array;
    const rect = iRect.array as Float32Array;
    const dir = iDir.array as Float32Array;
    const hasColour = this.infos.has("COLOUR");
    const colourKind = hasColour ? "COLOUR" : "COLOURBRIGHT";
    const hasAnyColour = hasColour || this.infos.has("COLOURBRIGHT");
    const hasRect = this.infos.has("SPRITERECT");
    const hasDirInfo = this.infos.has("DIR");

    let n = 0;
    for (const p of this.particles) {
      const lifeN = p.age / p.life;
      const st = this.infoTime("SIZE", lifeN, sysN);
      size[n * 2] = Math.max(0, this.ch("SIZE", "SIZEX", st, 0.5) + p.rSize * this.ch("SIZE", "SIZEXBIAS", st));
      size[n * 2 + 1] = Math.max(0, this.ch("SIZE", "SIZEY", st, 0.5) + p.rSize * this.ch("SIZE", "SIZEYBIAS", st));

      let r = 1;
      let g = 1;
      let b = 1;
      let a = 1;
      if (hasAnyColour) {
        const ct = this.infoTime(colourKind, lifeN, sysN);
        const bias = colourKind === "COLOURBRIGHT" ? (p.rColour * this.ch(colourKind, "BIAS", ct)) / 255 : 0;
        r = THREE.MathUtils.clamp(this.ch(colourKind, "RED", ct, 255) / 255 + bias, 0, 1);
        g = THREE.MathUtils.clamp(this.ch(colourKind, "GREEN", ct, 255) / 255 + bias, 0, 1);
        b = THREE.MathUtils.clamp(this.ch(colourKind, "BLUE", ct, 255) / 255 + bias, 0, 1);
        a = THREE.MathUtils.clamp(this.ch(colourKind, "ALPHA", ct, 255) / 255, 0, 1);
      }
      col[n * 4] = r;
      col[n * 4 + 1] = g;
      col[n * 4 + 2] = b;
      col[n * 4 + 3] = a;

      if (hasRect) {
        const rt = this.infoTime("SPRITERECT", lifeN, sysN);
        rect[n * 4] = this.ch("SPRITERECT", "TOP", rt, 1);
        rect[n * 4 + 1] = this.ch("SPRITERECT", "BOTTOM", rt, -1);
        rect[n * 4 + 2] = this.ch("SPRITERECT", "LEFT", rt, -1);
        rect[n * 4 + 3] = this.ch("SPRITERECT", "RIGHT", rt, 1);
      } else {
        rect[n * 4] = 1;
        rect[n * 4 + 1] = -1;
        rect[n * 4 + 2] = -1;
        rect[n * 4 + 3] = 1;
      }

      if (hasDirInfo) {
        const dt = this.infoTime("DIR", lifeN, sysN);
        let x = this.ch("DIR", "X", dt);
        let y = this.ch("DIR", "Y", dt);
        let z = this.ch("DIR", "Z", dt);
        if (Math.hypot(x, y, z) < 0.001) {
          x = p.vx;
          y = p.vy;
          z = p.vz;
        }
        dir[n * 3] = x;
        dir[n * 3 + 1] = y;
        dir[n * 3 + 2] = z;
      } else if (this.mode === 3) {
        dir[n * 3] = p.vx;
        dir[n * 3 + 1] = p.vy;
        dir[n * 3 + 2] = p.vz;
      }

      pos[n * 3] = p.px;
      pos[n * 3 + 1] = p.py;
      pos[n * 3 + 2] = p.pz;
      rot[n] = p.rot;
      n++;
    }

    if (this.mode === 1) {
      const ft = 0.5;
      this.mat.uniforms.uFlatRight!.value.set(
        this.ch("FLAT", "RX", ft, 1),
        this.ch("FLAT", "RY", ft),
        this.ch("FLAT", "RZ", ft),
      );
      this.mat.uniforms.uFlatUp!.value.set(
        this.ch("FLAT", "UX", ft),
        this.ch("FLAT", "UY", ft, 1),
        this.ch("FLAT", "UZ", ft),
      );
    }
    this.geo.instanceCount = n;
    for (const attr of Object.values(this.attrs)) attr.needsUpdate = true;
  }

  get count(): number {
    return this.particles.length;
  }

  /** Longest particle life this prim can produce (for warm-up windows). */
  maxLife(): number {
    const life = this.infos.get("EMLIFE");
    if (!life) return 1;
    const max = (c?: FxInterp) => Math.max(0, ...(c?.keys.map((k) => k.v) ?? [0]));
    return max(life.channels.LIFE) + max(life.channels.BIAS);
  }

  dispose(): void {
    this.geo.dispose();
    this.mat.dispose();
  }
}

/** When an effect actor plays: timeline window plus optional one-shot re-triggers. */
export interface FxSchedule {
  start: number;
  /** Emission stops here; live particles finish their life. */
  end: number;
  /** Extra timeline times that restart the emission clock (e.g. each gunshot). */
  triggers: number[];
  /** Re-trigger a one-shot system every LENGTH seconds. */
  loop: boolean;
}

const STEP = 1 / 60;

/** Deterministic runtime of one official FX system placed in the scene. */
export class GtaFxRuntime {
  readonly root = new THREE.Group();
  private readonly prims: PrimSim[];
  private readonly seed: number;
  private rand: () => number;
  /** Local simulated time (seconds since `schedule.start`), or -1 when idle. */
  private simTime = -1;
  private lastKey = "";

  constructor(
    readonly system: FxSystemDef,
    textures: Map<string, THREE.Texture | null>,
    seedKey: string,
  ) {
    this.root.name = `gta_fx_${system.name}`;
    this.seed = hashString(`${system.name}|${seedKey}`);
    this.rand = rng(this.seed);
    this.prims = system.prims.map((p) => {
      const tex = p.textures[0] ? textures.get(p.textures[0]) ?? null : null;
      const sim = new PrimSim(p, tex);
      this.root.add(sim.mesh);
      return sim;
    });
  }

  get oneShot(): boolean {
    return this.system.play_mode === 0;
  }

  /** Seconds a one-shot keeps visible particles after its trigger. */
  get tail(): number {
    return Math.max(this.system.length, 0) + Math.max(0, ...this.prims.map((p) => p.maxLife()));
  }

  /** Emission clock at local time `l`, or null when not emitting. */
  private emissionClock(l: number, s: FxSchedule): number | null {
    if (l < 0 || l > s.end - s.start) return null;
    const len = Math.max(this.system.length, 0.001);
    if (!this.oneShot) return l % len;
    const abs = s.start + l;
    let last = s.start;
    for (const t of s.triggers) if (t <= abs + 1e-9 && t > last) last = t;
    let e = abs - last;
    if (s.loop) e %= len;
    return e < len ? e : null;
  }

  private reset(): void {
    this.rand = rng(this.seed);
    for (const p of this.prims) p.reset();
    this.simTime = 0;
  }

  private stepTo(target: number, s: FxSchedule, emitter: ArrayLike<number>): void {
    const len = Math.max(this.system.length, 0.001);
    while (this.simTime < target - 1e-9) {
      const dt = Math.min(STEP, target - this.simTime);
      const e = this.emissionClock(this.simTime, s);
      for (const p of this.prims) {
        if (e !== null) p.emit(e, dt, this.rand, emitter);
        p.advance(dt, ((e ?? 0) % len) / len);
      }
      this.simTime += dt;
    }
  }

  /**
   * Show the effect as it looks at timeline time `t`. `emitter` is the effect actor's matrix in the
   * space `root` lives in (GTA world). Playing forward moves the emitter between frames; after a
   * jump the history is re-simulated from the current emitter position.
   */
  update(t: number, s: FxSchedule, emitter: THREE.Matrix4): void {
    const local = t - s.start;
    const key = `${s.start}|${s.end}|${s.loop}|${s.triggers.join(",")}`;
    if (local < 0) {
      this.root.visible = false;
      this.simTime = -1;
      return;
    }
    this.root.visible = true;
    const continuous =
      key === this.lastKey && this.simTime >= 0 && local >= this.simTime && local - this.simTime < 0.5;
    if (!continuous) {
      this.reset();
      // Looping systems reach a steady state after their longest particle life.
      const warm = this.oneShot ? local : Math.min(local, Math.max(2, this.tail * 1.2));
      this.simTime = local - warm;
    }
    this.lastKey = key;
    this.stepTo(local, s, emitter.elements);
    const e = this.emissionClock(local, s) ?? 0;
    const sysN = (e % Math.max(this.system.length, 0.001)) / Math.max(this.system.length, 0.001);
    for (const p of this.prims) p.upload(sysN);
  }

  /** Show or hide one emitter (prim) without changing the simulation. */
  setPrimVisible(index: number, visible: boolean): void {
    const p = this.prims[index];
    if (p) p.mesh.visible = visible;
  }

  /** Emitters that only drive the game's heat distortion (not drawn as sprites). */
  get primHeatHaze(): boolean[] {
    return this.prims.map((p) => p.heatHaze);
  }

  /** Live particle count per emitter. */
  get primCounts(): number[] {
    return this.prims.map((p) => p.count);
  }

  /** Live particle count (diagnostics). */
  get particleCount(): number {
    return this.prims.reduce((n, p) => n + p.count, 0);
  }

  dispose(): void {
    for (const p of this.prims) p.dispose();
  }
}

/** Longest particle life of a system (seconds). */
export function fxSystemMaxLife(sys: FxSystemDef): number {
  let max = 0;
  for (const p of sys.prims) {
    const life = p.infos.find((i) => i.kind === "EMLIFE");
    const peak = (c?: FxInterp) => Math.max(0, ...(c?.keys.map((k) => k.v) ?? [0]));
    max = Math.max(max, life ? peak(life.channels.LIFE) + peak(life.channels.BIAS) : 1);
  }
  return max;
}

/** Default timeline span when adding a system: one-shots run their LENGTH plus particle life. */
export function fxDefaultSpan(sys: FxSystemDef | undefined): number {
  if (!sys) return 6;
  if (sys.play_mode !== 0) return 6;
  return Math.max(0.5, Math.min(sys.length, 3) + fxSystemMaxLife(sys));
}

/** Display name: Portuguese label when known, plus the game name. */
export function fxDisplayName(sys: FxSystemDef | undefined, name: string): string {
  return sys?.label ? `${sys.label} (${sys.name})` : name;
}

const CATEGORY_STYLE: Record<string, { emoji: string; color: string }> = {
  "explosão": { emoji: "💥", color: "#dc2626" },
  fogo: { emoji: "🔥", color: "#ea580c" },
  "fumaça": { emoji: "💨", color: "#475569" },
  "água": { emoji: "💧", color: "#0284c7" },
  tiro: { emoji: "🔫", color: "#d97706" },
  sangue: { emoji: "🩸", color: "#991b1b" },
  "impacto/detritos": { emoji: "🪨", color: "#a16207" },
  outros: { emoji: "✨", color: "#7c3aed" },
};

/** Emoji and timeline colour of a system category. */
export function fxCategoryStyle(category: string | undefined): { emoji: string; color: string } {
  return CATEGORY_STYLE[category ?? "outros"] ?? { emoji: "✨", color: "#7c3aed" };
}

const CATEGORY_ORDER = ["explosão", "fogo", "fumaça", "tiro", "impacto/detritos", "sangue", "água", "outros"];

/** Systems matching `query` (name, PT label or category), grouped by category in a stable order. */
export function groupFxSystems(
  systems: readonly FxSystemDef[],
  query: string,
): [string, FxSystemDef[]][] {
  const q = query.trim().toLowerCase();
  const groups = new Map<string, FxSystemDef[]>();
  for (const s of systems) {
    const hay = `${s.name} ${s.label} ${s.category}`.toLowerCase();
    if (q && !q.split(/\s+/).every((w) => hay.includes(w))) continue;
    const list = groups.get(s.category) ?? [];
    list.push(s);
    groups.set(s.category, list);
  }
  const rank = (c: string) => {
    const i = CATEGORY_ORDER.indexOf(c);
    return i < 0 ? CATEGORY_ORDER.length : i;
  };
  return [...groups.entries()]
    .sort((a, b) => rank(a[0]) - rank(b[0]))
    .map(([c, list]) => [c, list.sort((a, b) => a.label.localeCompare(b.label))]);
}

/** Load a system and its textures, ready to add to the scene. */
export async function createGtaFxRuntime(name: string, seedKey: string): Promise<GtaFxRuntime | null> {
  const systems = await loadFxSystems();
  const sys = systems.find((s) => s.name.toLowerCase() === name.toLowerCase());
  if (!sys) return null;
  const names = [...new Set(sys.prims.flatMap((p) => p.textures.slice(0, 1)))];
  const textures = new Map<string, THREE.Texture | null>();
  await Promise.all(names.map(async (n) => textures.set(n, await loadFxTexture(n))));
  return new GtaFxRuntime(sys, textures, seedKey);
}
