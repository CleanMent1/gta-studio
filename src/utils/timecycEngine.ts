import * as THREE from "three";
import type {
  MapInstance,
  MapIplSource,
  TimecycData,
  TimecycEntry,
  TimecycWeather,
  TimecycZone,
} from "../types/map";

export type WeatherStyle = "sunny" | "extrasunny" | "cloudy" | "special";

export interface RegionBounds2D {
  zone: TimecycZone;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
  cx: number;
  cy: number;
}

export const TIMECYC_ZONE_LABELS: Record<TimecycZone, string> = {
  LA: "Los Santos (LA)",
  SF: "San Fierro (SF)",
  LV: "Las Venturas (LV)",
  Country: "Countryside",
  Desert: "Deserto",
};

/**
 * Exact GTA San Andreas `timecyc.dat` weather IDs per region and weather style.
 * Matches `gta_sa.exe` `WEATHER_*` enum (0..19).
 */
const SA_WEATHER_BY_ZONE: Record<TimecycZone, Record<WeatherStyle, number>> = {
  LA: {
    sunny: 1, // SUNNY_LA
    extrasunny: 0, // EXTRASUNNY_LA
    cloudy: 4, // CLOUDY_LA
    special: 3, // SUNNY_SMOG_LA
  },
  SF: {
    sunny: 5, // SUNNY_SF
    extrasunny: 6, // EXTRASUNNY_SF
    cloudy: 7, // CLOUDY_SF
    special: 9, // FOGGY_SF
  },
  LV: {
    sunny: 10, // SUNNY_VEGAS
    extrasunny: 11, // EXTRASUNNY_VEGAS
    cloudy: 12, // CLOUDY_VEGAS
    special: 12, // CLOUDY_VEGAS
  },
  Country: {
    sunny: 14, // SUNNY_COUNTRYSIDE
    extrasunny: 13, // EXTRASUNNY_COUNTRYSIDE
    cloudy: 15, // CLOUDY_COUNTRYSIDE
    special: 16, // RAINY_COUNTRYSIDE
  },
  Desert: {
    sunny: 18, // SUNNY_DESERT
    extrasunny: 17, // EXTRASUNNY_DESERT
    cloudy: 18, // SUNNY_DESERT
    special: 19, // SANDSTORM_DESERT
  },
};

/** Classify an IPL/IDE region name or macro zone into a GTA SA TimeCyc zone. */
export function classifyRegionToTimecycZone(
  region: string,
  label = "",
  macroZone = "",
): TimecycZone | null {
  const r = region.toLowerCase();
  const l = label.toLowerCase();
  const m = macroZone.toLowerCase();

  // Desert: Bone County (countN2) & Tierra Robada (countryN)
  if (
    r.startsWith("countn2") ||
    r.startsWith("countryn") ||
    l.includes("countn2") ||
    l.includes("countryn") ||
    r.includes("desert")
  ) {
    return "Desert";
  }

  // San Fierro
  if (
    r.startsWith("sf") ||
    l.includes("/sf/") ||
    m.includes("san fierro") ||
    m.includes("(sf)")
  ) {
    return "SF";
  }

  // Las Venturas
  if (
    r.startsWith("vegas") ||
    r.startsWith("lv") ||
    l.includes("/vegas/") ||
    m.includes("las venturas") ||
    m.includes("(vegas)")
  ) {
    return "LV";
  }

  // Los Santos
  if (
    r.startsWith("la") ||
    l.includes("/la/") ||
    m.includes("los santos") ||
    m.includes("(la)")
  ) {
    return "LA";
  }

  // Countryside (Red County, Flint County, Whetstone)
  if (
    r.startsWith("country") ||
    r.startsWith("coun") ||
    l.includes("/country/") ||
    m.includes("country")
  ) {
    return "Country";
  }

  return null;
}

/**
 * Detect GTA San Andreas TimeCyc geographic zone from GTA world `(x, y)` coordinates.
 * Derived from GTA SA's `map.zon` / `CTheZones` world layout (`[-3000..3000]`).
 */
export function detectTimecycZoneFromGtaCoords(x: number, y: number): TimecycZone {
  // Las Venturas (North-East quadrant)
  if (x >= 780 && y >= 550) {
    return "LV";
  }
  // Desert: Bone County & Tierra Robada (North-Center & North-West)
  if (y >= 550 && x < 780) {
    // San Fierro northern peninsula (Bayside / Gant Bridge southern side) stays SF
    if (x <= -1180 && y < 1520) {
      return "SF";
    }
    return "Desert";
  }
  // San Fierro (West peninsula)
  if (x <= -1100 && y > -1300 && y < 1550) {
    return "SF";
  }
  // Los Santos (South-East quadrant + LS Hills / Vinewood / Santa Maria Beach)
  if (x >= -150 && y <= -220) {
    return "LA";
  }
  // Countryside (Red County, Flint County, Whetstone / Angel Pine / Mt Chiliad)
  return "Country";
}

/** Build 2D bounding boxes per TimeCyc zone from the currently loaded map instances. */
export function buildLoadedZoneBounds(
  sources: MapIplSource[],
  instances: MapInstance[],
): { zones: TimecycZone[]; bounds: RegionBounds2D[] } {
  const sourceZone = new Map<string, TimecycZone>();
  const zoneSet = new Set<TimecycZone>();

  for (const src of sources) {
    const z = classifyRegionToTimecycZone(src.region, src.label, src.macro_zone);
    if (z) {
      sourceZone.set(src.key, z);
      zoneSet.add(z);
    }
  }

  const acc = new Map<
    TimecycZone,
    { minX: number; maxX: number; minY: number; maxY: number; sx: number; sy: number; count: number }
  >();

  for (const inst of instances) {
    const z =
      sourceZone.get(inst.source_key) ??
      detectTimecycZoneFromGtaCoords(inst.pos[0], inst.pos[1]);
    zoneSet.add(z);
    let b = acc.get(z);
    if (!b) {
      b = {
        minX: inst.pos[0],
        maxX: inst.pos[0],
        minY: inst.pos[1],
        maxY: inst.pos[1],
        sx: inst.pos[0],
        sy: inst.pos[1],
        count: 1,
      };
      acc.set(z, b);
    } else {
      if (inst.pos[0] < b.minX) b.minX = inst.pos[0];
      if (inst.pos[0] > b.maxX) b.maxX = inst.pos[0];
      if (inst.pos[1] < b.minY) b.minY = inst.pos[1];
      if (inst.pos[1] > b.maxY) b.maxY = inst.pos[1];
      b.sx += inst.pos[0];
      b.sy += inst.pos[1];
      b.count += 1;
    }
  }

  const bounds: RegionBounds2D[] = [];
  for (const [zone, b] of acc.entries()) {
    bounds.push({
      zone,
      minX: b.minX,
      maxX: b.maxX,
      minY: b.minY,
      maxY: b.maxY,
      cx: b.sx / b.count,
      cy: b.sy / b.count,
    });
  }

  return { zones: Array.from(zoneSet), bounds };
}

/**
 * Determine which TimeCyc zone applies for the current camera position `(camGtaX, camGtaY)`.
 * - If a single zone is loaded (e.g. only SF or only LA), locks cleanly to that zone.
 * - If multiple zones are loaded (e.g. LA + SF + Country + Desert + LV), dynamically follows
 *   the region underneath the camera!
 */
export function resolveActiveTimecycZone(
  camGtaX: number,
  camGtaY: number,
  loadedZones: TimecycZone[],
  zoneBounds: RegionBounds2D[],
): TimecycZone {
  if (loadedZones.length === 0) {
    return "LA";
  }
  if (loadedZones.length === 1) {
    return loadedZones[0];
  }

  // 1. Check if camera is directly inside a loaded zone's 2D bounding box (padded by 80m)
  const pad = 80;
  let insideBest: { zone: TimecycZone; distSq: number } | null = null;
  for (const b of zoneBounds) {
    if (
      camGtaX >= b.minX - pad &&
      camGtaX <= b.maxX + pad &&
      camGtaY >= b.minY - pad &&
      camGtaY <= b.maxY + pad
    ) {
      const dx = camGtaX - b.cx;
      const dy = camGtaY - b.cy;
      const distSq = dx * dx + dy * dy;
      if (!insideBest || distSq < insideBest.distSq) {
        insideBest = { zone: b.zone, distSq };
      }
    }
  }

  // 2. Also check exact GTA SA geographic zone — if camera is clearly inside a loaded zone geographically, prefer it
  const geoZone = detectTimecycZoneFromGtaCoords(camGtaX, camGtaY);
  if (loadedZones.includes(geoZone)) {
    return geoZone;
  }

  if (insideBest) {
    return insideBest.zone;
  }

  // 3. Fallback to nearest loaded zone centroid
  let nearest: { zone: TimecycZone; distSq: number } | null = null;
  for (const b of zoneBounds) {
    const dx = camGtaX - b.cx;
    const dy = camGtaY - b.cy;
    const distSq = dx * dx + dy * dy;
    if (!nearest || distSq < nearest.distSq) {
      nearest = { zone: b.zone, distSq };
    }
  }
  return nearest?.zone ?? geoZone;
}

/** Pick the matching weather object from `TimecycData` for a given zone & style. */
export function pickTimecycWeather(
  data: TimecycData,
  zone: TimecycZone,
  style: WeatherStyle,
  manualWeatherId: number | null,
): TimecycWeather {
  if (
    manualWeatherId !== null &&
    manualWeatherId >= 0 &&
    manualWeatherId < data.weathers.length
  ) {
    return data.weathers[manualWeatherId];
  }

  const targetId = SA_WEATHER_BY_ZONE[zone][style];
  if (targetId < data.weathers.length) {
    return data.weathers[targetId];
  }
  const byZone = data.weathers.find((w) => w.zone === zone);
  return byZone ?? data.weathers[0];
}

function lerpNum(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function lerpRgb(
  a: [number, number, number],
  b: [number, number, number],
  t: number,
): THREE.Color {
  return new THREE.Color().setRGB(
    lerpNum(a[0], b[0], t) / 255,
    lerpNum(a[1], b[1], t) / 255,
    lerpNum(a[2], b[2], t) / 255,
    THREE.SRGBColorSpace,
  );
}

export interface EvaluatedTimecyc {
  skyTop: THREE.Color;
  skyBottom: THREE.Color;
  ambient: THREE.Color;
  directLight: THREE.Color;
  sunCore: THREE.Color;
  sunCorona: THREE.Color;
  lowClouds: THREE.Color;
  fogNear: number;
  fogFar: number;
  sunDirection: THREE.Vector3;
  sunVisibility: number;
  dirMult: number;
}

/**
 * Evaluate GTA TimeCyc colors & sun position at continuous `hours` (`0.0 .. 23.999`)
 * using `CTimeCycle::Update`'s exact piecewise-linear slot interpolation.
 */
export function evaluateTimecyc(
  data: TimecycData,
  weather: TimecycWeather,
  hoursRaw: number,
): EvaluatedTimecyc {
  const hours = ((hoursRaw % 24) + 24) % 24;
  const slots = data.hour_slots;
  const n = Math.min(slots.length, weather.hours.length);

  let idxA = 0;
  let idxB = 0;
  let t = 0;

  if (n > 1) {
    // Find bracket [slots[idxA], slots[idxB]] with wrap at 24.0
    let found = false;
    for (let i = 0; i < n; i++) {
      const hA = slots[i];
      const hB = i + 1 < n ? slots[i + 1] : 24.0;
      if (hours >= hA && hours < hB) {
        idxA = i;
        idxB = (i + 1) % n;
        t = (hours - hA) / Math.max(1e-4, hB - hA);
        found = true;
        break;
      }
    }
    if (!found) {
      idxA = n - 1;
      idxB = 0;
      t = 0;
    }
  }

  const a: TimecycEntry = weather.hours[idxA];
  const b: TimecycEntry = weather.hours[idxB];

  // GTA solar arc: rises in East (+X) around 06:00, zenith at 12:30, sets in West (-X) around 19:30
  const sunAngle = ((hours - 6.0) / 13.5) * Math.PI;
  const sunElev = Math.sin(sunAngle);
  const sunHoriz = Math.cos(sunAngle);
  const sunDirection = new THREE.Vector3(
    sunHoriz * 0.92,
    sunElev,
    -0.38,
  ).normalize();
  const sunVisibility = THREE.MathUtils.clamp((sunElev + 0.12) / 0.25, 0, 1);

  const farClip = lerpNum(a.far_clip, b.far_clip, t);
  const fogStart = lerpNum(a.fog_start, b.fog_start, t);

  return {
    skyTop: lerpRgb(a.sky_top, b.sky_top, t),
    skyBottom: lerpRgb(a.sky_bottom, b.sky_bottom, t),
    ambient: lerpRgb(a.ambient, b.ambient, t),
    directLight: lerpRgb(a.direct_light, b.direct_light, t),
    sunCore: lerpRgb(a.sun_core, b.sun_core, t),
    sunCorona: lerpRgb(a.sun_corona, b.sun_corona, t),
    lowClouds: lerpRgb(a.low_clouds, b.low_clouds, t),
    // Keep editor visibility generous while respecting relative TimeCyc fog density
    fogNear: Math.max(180, fogStart * 1.8),
    fogFar: Math.max(950, farClip * 1.45),
    sunDirection,
    sunVisibility,
    dirMult: lerpNum(a.dir_mult, b.dir_mult, t),
  };
}

/** Format decimal hours (e.g. `6.0` or `18.5`) as `"06:00"` / `"18:30"`. */
export function formatGtaTime(hours: number): string {
  const totalMins = Math.round((((hours % 24) + 24) % 24) * 60) % (24 * 60);
  const hh = Math.floor(totalMins / 60);
  const mm = totalMins % 60;
  return `${String(hh).padStart(2, "0")}:${String(mm).padStart(2, "0")}`;
}

export interface GtaSkyDome {
  mesh: THREE.Mesh;
  uniforms: {
    uSkyTop: { value: THREE.Color };
    uSkyBottom: { value: THREE.Color };
    uSunCore: { value: THREE.Color };
    uSunCorona: { value: THREE.Color };
    uSunDir: { value: THREE.Vector3 };
    uSunVis: { value: number };
  };
  dispose: () => void;
}

/**
 * Create an authentic GTA San Andreas vertical-gradient Sky Dome (SkyTop -> SkyBottom + Sun Core & Corona).
 * Follows the camera position every frame and never shows a black void.
 */
export function createGtaSkyDome(): GtaSkyDome {
  const uniforms = {
    uSkyTop: { value: new THREE.Color(0x346cc0) },
    uSkyBottom: { value: new THREE.Color(0xc6b2a2) },
    uSunCore: { value: new THREE.Color(0xffe1a5) },
    uSunCorona: { value: new THREE.Color(0xffaa5f) },
    uSunDir: { value: new THREE.Vector3(0.8, 0.2, -0.35).normalize() },
    uSunVis: { value: 1.0 },
  };

  const geom = new THREE.SphereGeometry(2900, 32, 20);
  const mat = new THREE.ShaderMaterial({
    uniforms,
    side: THREE.BackSide,
    depthWrite: false,
    fog: false,
    vertexShader: `
      varying vec3 vWorldDir;
      void main() {
        vWorldDir = normalize(position);
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }
    `,
    fragmentShader: `
      uniform vec3 uSkyTop;
      uniform vec3 uSkyBottom;
      uniform vec3 uSunCore;
      uniform vec3 uSunCorona;
      uniform vec3 uSunDir;
      uniform float uSunVis;
      varying vec3 vWorldDir;

      void main() {
        vec3 dir = normalize(vWorldDir);
        float h = dir.y;

        // Upper sky: GTA smooth horizon-to-zenith gradient
        vec3 col;
        if (h >= 0.0) {
          float t = pow(clamp(h, 0.0, 1.0), 0.58);
          col = mix(uSkyBottom, uSkyTop, t);
        } else {
          // Below horizon: softly darken horizon haze instead of harsh black void
          float below = clamp(-h * 2.2, 0.0, 1.0);
          col = mix(uSkyBottom, uSkyBottom * 0.62, below);
        }

        // GTA Sun Corona + Sun Core disc
        if (uSunVis > 0.01) {
          float sunDot = max(dot(dir, normalize(uSunDir)), 0.0);
          float corona = pow(sunDot, 22.0) * 0.45 * uSunVis;
          float core = smoothstep(0.9985, 0.9996, sunDot) * uSunVis;
          col += uSunCorona * corona + uSunCore * core;
        }

        gl_FragColor = vec4(col, 1.0);
        #include <colorspace_fragment>
      }
    `,
  });

  const mesh = new THREE.Mesh(geom, mat);
  mesh.name = "gta_timecyc_skydome";
  mesh.frustumCulled = false;
  mesh.renderOrder = -1000;

  return {
    mesh,
    uniforms,
    dispose: () => {
      geom.dispose();
      mat.dispose();
    },
  };
}

export interface GtaOcean {
  mesh: THREE.Mesh;
  uniforms: {
    uTime: { value: number };
    uSkyTop: { value: THREE.Color };
    uSkyBottom: { value: THREE.Color };
    uSunCore: { value: THREE.Color };
    uSunCorona: { value: THREE.Color };
    uSunDir: { value: THREE.Vector3 };
    uSunVis: { value: number };
    uFogNear: { value: number };
    uFogFar: { value: number };
    uWaterLevel: { value: number };
  };
  dispose: () => void;
}

/**
 * Create an animated GTA San Andreas Ocean surface at official sea level (`GTA Z = 0.0` / `Three.js Y = 0.0`).
 * Follows camera XZ so the sea extends seamlessly to the horizon while waves stay world-locked.
 */
export function createGtaOcean(): GtaOcean {
  const uniforms = {
    uTime: { value: 0 },
    uSkyTop: { value: new THREE.Color(0x346cc0) },
    uSkyBottom: { value: new THREE.Color(0xc6b2a2) },
    uSunCore: { value: new THREE.Color(0xffe1a5) },
    uSunCorona: { value: new THREE.Color(0xffaa5f) },
    uSunDir: { value: new THREE.Vector3(0.8, 0.2, -0.35).normalize() },
    uSunVis: { value: 1.0 },
    uFogNear: { value: 260.0 },
    uFogFar: { value: 1850.0 },
    uWaterLevel: { value: 0.0 },
  };

  // Large circular ocean disc centered around camera XZ; fits cleanly inside SkyDome (2900m) in all directions
  const geom = new THREE.CircleGeometry(2800, 64);
  geom.rotateX(-Math.PI / 2);

  const mat = new THREE.ShaderMaterial({
    uniforms,
    transparent: true,
    depthWrite: true,
    side: THREE.DoubleSide,
    fog: false,
    vertexShader: `
      varying vec3 vWorldPos;
      void main() {
        vec4 wp = modelMatrix * vec4(position, 1.0);
        vWorldPos = wp.xyz;
        gl_Position = projectionMatrix * viewMatrix * wp;
      }
    `,
    fragmentShader: `
      uniform float uTime;
      uniform vec3 uSkyTop;
      uniform vec3 uSkyBottom;
      uniform vec3 uSunCore;
      uniform vec3 uSunCorona;
      uniform vec3 uSunDir;
      uniform float uSunVis;
      uniform float uFogNear;
      uniform float uFogFar;
      varying vec3 vWorldPos;

      float waveHeight(vec2 p, float t) {
        float w = 0.0;
        w += sin(dot(p, vec2(0.14, 0.09)) + t * 1.15) * 0.42;
        w += sin(dot(p, vec2(-0.11, 0.17)) + t * 1.45) * 0.32;
        w += sin(dot(p, vec2(0.31, -0.24)) + t * 2.10) * 0.16;
        w += sin(dot(p, vec2(-0.47, -0.35)) + t * 2.65) * 0.09;
        w += sin(dot(p, vec2(0.82, 0.61)) - t * 3.10) * 0.05;
        return w;
      }

      void main() {
        vec3 toCam = cameraPosition - vWorldPos;
        float dist = length(toCam);
        vec3 V = toCam / max(dist, 0.001);

        // Fade fine ripples cleanly with distance to avoid horizon aliasing
        float detailFade = 1.0 - smoothstep(120.0, 950.0, dist);
        vec2 p = vWorldPos.xz;
        float eps = 0.35;
        float hC = waveHeight(p, uTime);
        float hX = waveHeight(p + vec2(eps, 0.0), uTime);
        float hZ = waveHeight(p + vec2(0.0, eps), uTime);

        vec3 N = normalize(vec3((hC - hX) * 0.28 * detailFade, 1.0, (hC - hZ) * 0.28 * detailFade));
        if (!gl_FrontFacing) N = -N;

        // Fresnel sky reflection + San Andreas Pacific Ocean turquoise-blue tint
        float ndv = clamp(dot(N, V), 0.0, 1.0);
        float fresnel = pow(1.0 - ndv, 3.4);

        float dayFactor = mix(0.22, 1.0, uSunVis);
        vec3 deepWater = vec3(0.03, 0.18, 0.31) * dayFactor + uSkyTop * 0.14;
        vec3 shallowWater = vec3(0.06, 0.38, 0.48) * dayFactor + uSkyBottom * 0.10;
        float crest = smoothstep(-0.45, 0.75, hC);
        vec3 waterBody = mix(deepWater, shallowWater, crest * 0.65);

        vec3 skyRefl = mix(uSkyTop, uSkyBottom, clamp(pow(1.0 - ndv, 1.6), 0.0, 1.0));
        vec3 col = mix(waterBody, skyRefl, clamp(0.18 + fresnel * 0.68, 0.0, 0.88));

        // Subtle sunlit wave-crest foam shimmer
        float foam = smoothstep(0.62, 0.96, hC) * 0.20 * detailFade * dayFactor;
        col = mix(col, mix(vec3(0.82, 0.92, 0.96), uSkyBottom, 0.35), foam);

        // Sun specular glitter path across the ocean
        vec3 L = normalize(vec3(uSunDir.x, max(0.08, uSunDir.y), uSunDir.z));
        vec3 H = normalize(L + V);
        float specBroad = pow(max(dot(N, H), 0.0), 36.0) * 0.35 * uSunVis;
        float specTight = pow(max(dot(N, H), 0.0), 220.0) * 1.15 * uSunVis;
        col += uSunCorona * specBroad + uSunCore * specTight;

        // Blend smoothly into TimeCyc horizon haze (and guarantee seamless fade before the 2800m ocean disc edge)
        float fogFactor = smoothstep(uFogNear * 0.85, max(uFogNear + 120.0, uFogFar * 1.15), dist);
        float edgeFade = smoothstep(1850.0, 2750.0, dist);
        fogFactor = clamp(max(fogFactor, edgeFade), 0.0, 1.0);
        col = mix(col, uSkyBottom, fogFactor);

        // Slightly translucent near shore / looking straight down, opaque toward horizon
        float alpha = mix(0.84, 1.0, clamp(fresnel * 0.75 + fogFactor, 0.0, 1.0));

        gl_FragColor = vec4(col, alpha);
        #include <colorspace_fragment>
      }
    `,
  });

  const mesh = new THREE.Mesh(geom, mat);
  mesh.name = "gta_ocean_plane";
  mesh.position.set(0, 0, 0);
  mesh.frustumCulled = false;
  mesh.renderOrder = -10;

  return {
    mesh,
    uniforms,
    dispose: () => {
      geom.dispose();
      mat.dispose();
    },
  };
}
