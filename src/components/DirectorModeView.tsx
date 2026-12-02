import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { TransformControls } from "three/examples/jsm/controls/TransformControls.js";
import { open, save } from "../i18n/dialog";
import {
  ArrowDownToLine,
  Box,
  Camera,
  Car,
  Clapperboard,
  Clock,
  CloudSun,
  Copy,
  Crosshair,
  Eye,
  EyeOff,
  Film,
  Flame,
  FolderOpen,
  FolderSearch,
  Grid,
  Lightbulb,
  Link2,
  Loader2,
  Map as MapIcon,
  MessageSquare,
  Monitor,
  MousePointerClick,
  Move,
  Pause,
  PersonStanding,
  Play,
  Plus,
  Repeat,
  RotateCw,
  Save,
  Search,
  Shirt,
  SkipBack,
  Smartphone,
  Sparkles,
  Square,
  Trash2,
  Video,
  Waves,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { ifpApi } from "../api/ifpApi";
import { mapApi } from "../api/mapApi";
import { regionApi, type ModLoaderModelOverride } from "../api/regionApi";
import type { CatalogModel, GameCatalog, GameIfpEntry } from "../types/catalog";
import type { ImgState } from "../types/img";
import { RegionCatalogView } from "./RegionCatalogView";
import {
  DirectorAnimPickerModal,
  DirectorCastPickerModal,
} from "./DirectorPickerModals";
import {
  DIRECTOR_CJ_OUTFIT_PRESETS,
  DirectorCjWardrobeModal,
} from "./DirectorCjWardrobeModal";
import {
  DEFAULT_CJ_OUTFIT,
  isCjActor,
  type ActorTransformKeyframe,
  type CameraEasing,
  type CameraKeyframe,
  type DirectorActor,
  type DirectorActorKind,
  type DirectorCjOutfit,
  type DirectorEasing,
  type DirectorEffectType,
  type DirectorIfpRef,
  type DirectorSceneProject,
  type DirectorSubtitle,
  type DirectorVideoFormat,
  type VehicleSeat,
  WEAPON_MUZZLE_TEXTURE,
} from "../types/director";
import {
  createGtaFxRuntime,
  fxCategoryStyle,
  fxDefaultSpan,
  groupFxSystems,
  loadFxSystems,
  type FxSystemDef,
  type GtaFxRuntime,
} from "../utils/gtaFx";
import type { IfpAnimation, IfpAnimSummary } from "../types/ifp";
import type {
  MapFilesCatalog,
  MapInstance,
  MapIplSource,
  TimecycData,
  TimecycZone,
} from "../types/map";
import {
  buildEasingSvgPolyline,
  compositeCinemaFrame,
  DIRECTOR_EASING_CATALOG,
  type DirectorExportResolution,
  actorAnimClips,
  evaluateActorAnim,
  evaluateActorTransform,
  evaluateActorVisibility,
  evaluateHiddenTextures,
  evaluateCameraAtTime,
  formatTimelineSec,
  getActiveSubtitle,
  getDirectorExportSize,
  getEasingMeta,
  gtaToThreePos,
  hexToRgbTuple,
  parseGtaSubtitleSpans,
  threeToGtaPos,
} from "../utils/directorMath";
import {
  applyIfpPose,
  buildCompositePedRig,
  buildPedRig,
  CJ_BASE_SKIN,
  type CjSkinPart,
  type CompositePedPartInput,
  pickCjBaseSkin,
  type PedRigInstance,
  resetRigPose,
} from "../utils/skinningEngine";
import { buildDffSceneGraph } from "../utils/threeBuilders";
import { canonicalRegions, normalizeDirectorActor, normalizeDirectorScene } from "../utils/directorSceneNormalize";
import {
  buildLoadedZoneBounds,
  createGtaOcean,
  createGtaSkyDome,
  evaluateTimecyc,
  formatGtaTime,
  pickTimecycWeather,
  type RegionBounds2D,
  resolveActiveTimecycZone,
} from "../utils/timecycEngine";

interface DirectorBridgeRequest {
  id: number;
  command: string;
  payload: Record<string, unknown>;
}

interface DirectorModeViewProps {
  isActive?: boolean;
  catalog: GameCatalog | null;
  img: ImgState | null;
  tolerantMode: boolean;
  loadingGtaFolder: boolean;
  onPickGlobalGtaFolder: () => void;
  bridgeQueue?: DirectorBridgeRequest[];
  onConsumeBridgeReq?: (id: number) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type LeftTab = "regions" | "cast" | "subtitles";
type GizmoMode = "translate" | "rotate";

interface LoadedActorRuntime {
  actorId: string;
  modelKey: string;
  wrapper: THREE.Group;
  rig: PedRigInstance | null;
  wheelNodes: THREE.Object3D[];
  headlights: THREE.SpotLight[];
  pointLight: THREE.PointLight | null;
  lightHelper: THREE.Mesh | null;
  /** Official GTA FX system of an effect actor (loaded async). */
  fxRuntime: GtaFxRuntime | null;
  /** FX system name `fxRuntime` was built for. */
  fxKey: string;
  weaponKey: string;
  weaponDisposables: Array<{ dispose: () => void }>;
  disposables: Array<{ dispose: () => void }>;
}

const PED_PRESETS: Array<{ label: string; model: string; txd: string }> = [
  { label: "⭐ CJ (Carl Johnson)", model: "cj", txd: "player_torso" },
  { label: "Big Smoke", model: "smoke", txd: "smoke" },
  { label: "Sweet", model: "sweet", txd: "sweet" },
  { label: "Ryder", model: "ryder", txd: "ryder" },
  { label: "Tenpenny", model: "tenpen", txd: "tenpen" },
  { label: "Cesar", model: "cesar", txd: "cesar" },
  { label: "Woozie", model: "wuzimu", txd: "wuzimu" },
  { label: "The Truth", model: "truth", txd: "truth" },
  { label: "OG Loc", model: "ogloc", txd: "ogloc" },
  { label: "Grove (Fam1)", model: "fam1", txd: "fam1" },
  { label: "Ballas (Ballas1)", model: "ballas1", txd: "ballas1" },
  { label: "Vagos (Lsv1)", model: "lsv1", txd: "lsv1" },
  { label: "Policial LSPD", model: "lapd1", txd: "lapd1" },
  { label: "SWAT", model: "swat", txd: "swat" },
  { label: "Exército", model: "army", txd: "army" },
];

/** Frames composited at t=0 before the encoder starts, so the take does not lose its opening. */
const RECORD_PRE_ROLL_MS = 300;
/** Time the last frame stays on the recording canvas before the encoder stops. */
const RECORD_POST_ROLL_MS = 120;

/** Start recording with a pre-roll; returns once the timeline clock is running. */
async function startRecordingClock(
  mr: MediaRecorder,
  refs: {
    recording: { current: boolean };
    playing: { current: boolean };
    time: { current: number };
    clockStart: { current: number | null };
    stopAt: { current: number | null };
    wallEnd: { current: number | null };
    frames: { current: number };
  },
  onStart: () => void
): Promise<void> {
  refs.time.current = 0;
  refs.playing.current = false;
  refs.clockStart.current = null;
  refs.stopAt.current = null;
  refs.wallEnd.current = null;
  refs.frames.current = 0;
  refs.recording.current = true; // composite frame 0 onto the recording canvas
  await new Promise((r) => setTimeout(r, RECORD_PRE_ROLL_MS));
  mr.start(250);
  refs.clockStart.current = performance.now();
  refs.playing.current = true;
  onStart();
}

const VEHICLE_PRESETS: Array<{ label: string; model: string; color1: string; color2: string }> = [
  { label: "Greenwood (Sweet)", model: "greenwoo", color1: "#2d6a3e", color2: "#d4d4d8" },
  { label: "Savanna (Lowrider)", model: "savanna", color1: "#dc2626", color2: "#facc15" },
  { label: "Infernus", model: "infernus", color1: "#f59e0b", color2: "#18181b" },
  { label: "Elegy", model: "elegy", color1: "#2563eb", color2: "#ffffff" },
  { label: "Sultan", model: "sultan", color1: "#16a34a", color2: "#111827" },
  { label: "NRG-500", model: "nrg500", color1: "#ef4444", color2: "#18181b" },
  { label: "Polícia LSPD", model: "copcarla", color1: "#111111", color2: "#f8fafc" },
  { label: "Hydra (Caça)", model: "hydra", color1: "#64748b", color2: "#334155" },
  { label: "Maverick (Heli)", model: "maverick", color1: "#1e3a8a", color2: "#f8fafc" },
  { label: "Patriot (Exército)", model: "patriot", color1: "#4b5d3b", color2: "#333f28" },
  { label: "Barracks (Exército)", model: "barracks", color1: "#4b5d3b", color2: "#333f28" },
  { label: "Rhino (Tanque)", model: "rhino", color1: "#4d5d43", color2: "#3f4a36" },
];

const WEAPON_HAND_PRESETS: Array<{ label: string; model: string; txd: string }> = [
  { label: "Nenhuma (Mão Vazia)", model: "", txd: "" },
  { label: "AK-47", model: "ak47", txd: "ak47" },
  { label: "M4", model: "m4", txd: "m4" },
  { label: "Desert Eagle", model: "desert_eagle", txd: "desert_eagle" },
  { label: "Pistola 9mm", model: "colt45", txd: "colt45" },
  { label: "Micro SMG (Uzi)", model: "micro_uzi", txd: "micro_uzi" },
  { label: "MP5", model: "mp5lng", txd: "mp5lng" },
  { label: "Escopeta", model: "chromegun", txd: "chromegun" },
  { label: "SPAS-12", model: "shotgspa", txd: "shotgspa" },
  { label: "Sniper Rifle", model: "sniper", txd: "sniper" },
  { label: "RPG (Lança-Foguetes)", model: "rocketla", txd: "rocketla" },
  { label: "Minigun", model: "minigun", txd: "minigun" },
  { label: "Katana", model: "katana", txd: "katana" },
  { label: "Taco de Beisebol", model: "bat", txd: "bat" },
];

const PROP_PRESETS: Array<{ label: string; model: string; txd?: string }> = [
  { label: "🌴 Palmeira", model: "veg_palm02" },
  { label: "💡 Poste de Luz", model: "lamppost1" },
  { label: "🪑 Banco", model: "parkbench1" },
  { label: "🚧 Cone", model: "trafficcone" },
  { label: "🧱 Barreira", model: "roadworkbarrier1" },
  { label: "🗑️ Lixeira", model: "binnt07_la" },
];

const ATTACH_BONE_OPTIONS: Array<{ id: number; label: string; short: string }> = [
  { id: 24, label: "✋ Mão Direita (R Hand)", short: "Mão Dir." },
  { id: 34, label: "🤚 Mão Esquerda (L Hand)", short: "Mão Esq." },
  { id: 5, label: "🎩 Cabeça (Head — Chapéu / Capacete)", short: "Cabeça" },
  { id: 4, label: "🧣 Pescoço (Neck)", short: "Pescoço" },
  { id: 3, label: "🎒 Costas / Peito (Spine1 — Mochila)", short: "Costas/Peito" },
  { id: 2, label: "🧍 Coluna (Spine)", short: "Coluna" },
  { id: 1, label: "👖 Quadril / Cintura (Pelvis)", short: "Quadril" },
  { id: 22, label: "💪 Braço Direito (R UpperArm)", short: "Braço Dir." },
  { id: 23, label: "💪 Antebraço Direito (R Forearm)", short: "Antebraço Dir." },
  { id: 32, label: "💪 Braço Esquerdo (L UpperArm)", short: "Braço Esq." },
  { id: 33, label: "💪 Antebraço Esquerdo (L Forearm)", short: "Antebraço Esq." },
  { id: 41, label: "🦵 Coxa Esquerda (L Thigh)", short: "Coxa Esq." },
  { id: 42, label: "🦵 Panturrilha Esq. (L Calf)", short: "Perna Esq." },
  { id: 43, label: "👟 Pé Esquerdo (L Foot)", short: "Pé Esq." },
  { id: 51, label: "🦵 Coxa Direita (R Thigh)", short: "Coxa Dir." },
  { id: 52, label: "🦵 Panturrilha Dir. (R Calf)", short: "Perna Dir." },
  { id: 53, label: "👟 Pé Direito (R Foot)", short: "Pé Dir." },
];

function iplQuatToThree(rot: [number, number, number, number]): THREE.Quaternion {
  return new THREE.Quaternion(-rot[0], -rot[1], -rot[2], rot[3]).normalize();
}

/**
 * Hide (truly invisible, not untextured) every mesh of `root` drawn with a texture in `hidden`.
 * Only meshes this function hid are shown again, so parts hidden for other reasons stay hidden.
 */
function applyHiddenTextures(root: THREE.Object3D, hidden: ReadonlySet<string>): void {
  root.traverse((o) => {
    const tex = o.userData.textureName as string | null | undefined;
    if (!tex) return;
    const hide = hidden.has(tex);
    if (hide && o.visible) {
      o.visible = false;
      o.userData.hiddenByTexture = true;
    } else if (!hide && o.userData.hiddenByTexture) {
      o.visible = true;
      o.userData.hiddenByTexture = false;
    }
  });
}

/** Distinct texture names used by the loaded meshes of an actor (for the texture visibility UI). */
function collectActorTextures(root: THREE.Object3D): string[] {
  const names = new Set<string>();
  root.traverse((o) => {
    const tex = o.userData.textureName as string | null | undefined;
    if (tex) names.add(tex);
  });
  return [...names].sort();
}

/**
 * Inspector section: show/hide the parts of the selected actor by texture, as timeline steps.
 * A hidden texture makes its parts invisible (not untextured). The weapon muzzle flash starts hidden.
 */
function TextureVisibilityPanel({
  actor,
  getRoot,
  currentTime,
  onChange,
}: {
  actor: DirectorActor;
  getRoot: () => THREE.Object3D | null;
  currentTime: number;
  onChange: (patch: Partial<DirectorActor>) => void;
}) {
  const [textures, setTextures] = useState<string[]>([]);
  useEffect(() => {
    const refresh = () => {
      const root = getRoot();
      const next = root ? collectActorTextures(root) : [];
      setTextures((prev) => (prev.join("|") === next.join("|") ? prev : next));
    };
    refresh();
    const id = window.setInterval(refresh, 1000);
    return () => window.clearInterval(id);
  }, [actor.id, actor.modelName, actor.weaponModel, getRoot]);

  const hiddenNow = evaluateHiddenTextures(actor, currentTime);
  const track = actor.textureTrack ?? [];
  const names = [...new Set([...textures, ...track.map((k) => k.texture.toLowerCase())])];
  if (names.length === 0) return null;

  const setKey = (texture: string, visible: boolean) => {
    const time = Math.round(currentTime * 100) / 100;
    const rest = track.filter(
      (k) => !(k.texture.toLowerCase() === texture && Math.abs(k.time - time) < 0.005),
    );
    onChange({
      textureTrack: [...rest, { time, texture, visible }].sort((a, b) => a.time - b.time),
    });
  };

  return (
    <div className="space-y-1.5 border-t border-zinc-800 pt-2.5">
      <div className="text-[11px] font-bold text-emerald-300 flex items-center gap-1.5">
        <Eye className="h-3.5 w-3.5" /> Texturas visíveis
      </div>
      <p className="text-[9px] text-zinc-500 leading-snug">
        Ocultar deixa a parte invisível a partir do instante atual ({formatTimelineSec(currentTime)}).
        O flash da arma começa oculto: mostre só durante os tiros.
      </p>
      {names.map((tex) => {
        const visible = !hiddenNow.has(tex);
        const keys = track.filter((k) => k.texture.toLowerCase() === tex);
        return (
          <div key={tex} className="rounded border border-zinc-800 bg-zinc-900/70 px-2 py-1">
            <div className="flex items-center justify-between gap-2">
              <span className="truncate text-[10px] text-zinc-300" title={tex}>
                {tex === WEAPON_MUZZLE_TEXTURE ? "🔥 Flash da arma" : tex}
              </span>
              <button
                onClick={() => setKey(tex, !visible)}
                title={visible ? "Ocultar a partir de agora" : "Mostrar a partir de agora"}
                className={`flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] ${
                  visible ? "bg-emerald-600/30 text-emerald-200" : "bg-zinc-800 text-zinc-500"
                }`}
              >
                {visible ? <Eye className="h-3 w-3" /> : <EyeOff className="h-3 w-3" />}
                {visible ? "visível" : "oculta"}
              </button>
            </div>
            {keys.length > 0 && (
              <div className="mt-1 flex flex-wrap gap-1">
                {keys.map((k) => (
                  <button
                    key={`${k.time}-${k.visible}`}
                    onClick={() => onChange({ textureTrack: track.filter((x) => x !== k) })}
                    title="Remover esta chave"
                    className="rounded bg-zinc-800 px-1 text-[9px] text-zinc-400 hover:text-rose-300"
                  >
                    {formatTimelineSec(k.time)} {k.visible ? "👁" : "🚫"} ✕
                  </button>
                ))}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}

const seatCache = new WeakMap<THREE.Object3D, Map<VehicleSeat, THREE.Vector3 | null>>();
const seatTmp = new THREE.Vector3();

/**
 * Seat point of a loaded vehicle in its wrapper's local space (x right, y forward, z up), from the
 * DFF dummies `ped_frontseat` (the passenger side, +x) and `ped_backseat`; the left seats mirror x.
 * Returns null while the model is still loading or when the DFF has no such dummy.
 */
function vehicleSeatLocalPosition(wrapper: THREE.Object3D, seat: VehicleSeat): THREE.Vector3 | null {
  let bySeat = seatCache.get(wrapper);
  if (bySeat?.has(seat)) return bySeat.get(seat) ?? null;
  const want = seat === "driver" || seat === "passenger" ? "ped_frontseat" : "ped_backseat";
  let dummy: THREE.Object3D | undefined;
  let hasModel = false;
  wrapper.traverse((o) => {
    if (o instanceof THREE.Mesh) hasModel = true;
    if (!dummy && o.name.toLowerCase() === want) dummy = o;
  });
  if (!hasModel) return null; // not loaded yet: do not cache
  let out: THREE.Vector3 | null = null;
  if (dummy) {
    wrapper.updateMatrixWorld(true);
    out = wrapper.worldToLocal(dummy.getWorldPosition(seatTmp)).clone();
    const left = seat === "driver" || seat === "rear_left";
    out.x = left ? -Math.abs(out.x) : Math.abs(out.x);
  }
  if (!bySeat) {
    bySeat = new Map();
    seatCache.set(wrapper, bySeat);
  }
  bySeat.set(seat, out);
  return out;
}

function makeUid(prefix: string): string {
  return `${prefix}_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 7)}`;
}

export function DirectorModeView({
  isActive = true,
  catalog,
  img,
  tolerantMode,
  loadingGtaFolder,
  onPickGlobalGtaFolder,
  bridgeQueue = [],
  onConsumeBridgeReq,
  notify,
}: DirectorModeViewProps) {
  // === Map Regions Stage State (Simplified: Regions only, no sub-IPL subcategories!) ===
  const [filesCatalog, setFilesCatalog] = useState<MapFilesCatalog | null>(null);
  const [regionQuery, setRegionQuery] = useState("");
  const [checkedRegions, setCheckedRegions] = useState<Set<string>>(new Set());
  const [loadedRegions, setLoadedRegions] = useState<string[]>([]);
  const [loadedSources, setLoadedSources] = useState<MapIplSource[]>([]);
  const [mapInstances, setMapInstances] = useState<MapInstance[]>([]);
  const [loadingRegion, setLoadingRegion] = useState(false);
  const [meshProgress, setMeshProgress] = useState({ loaded: 0, total: 0 });
  const [showStudioGrid, setShowStudioGrid] = useState(true);

  // === Atmosphere (TimeCyc) ===
  const [timecycData, setTimecycData] = useState<TimecycData | null>(null);
  const [timeHours, setTimeHours] = useState<number>(17.5); // Golden hour default!
  const [selectedWeatherId, setSelectedWeatherId] = useState<number | null>(null);
  const [lightingMode, setLightingMode] = useState<"timecyc" | "studio">("timecyc");

  // === Scene Project / Cast / Timeline / Camera / Subtitles ===
  const [sceneTitle, setSceneTitle] = useState("Cena Sem Título");
  const [actors, setActors] = useState<DirectorActor[]>([]);
  const [selectedActorId, setSelectedActorId] = useState<string | null>(null);
  const [selectedActorKfId, setSelectedActorKfId] = useState<string | null>(null);
  const [cameraKeyframes, setCameraKeyframes] = useState<CameraKeyframe[]>([]);
  const [selectedCamKfId, setSelectedCamKfId] = useState<string | null>(null);
  const [subtitles, setSubtitles] = useState<DirectorSubtitle[]>([]);
  const [duration, setDuration] = useState<number>(15);
  const [currentTime, setCurrentTime] = useState<number>(0);
  /** Official FX systems of the installed game (`models/effects.fxp`). */
  const [fxSystems, setFxSystems] = useState<FxSystemDef[]>([]);
  const fxSystemsRef = useRef<FxSystemDef[]>([]);
  fxSystemsRef.current = fxSystems;
  const [fxQuery, setFxQuery] = useState("");
  const [playing, setPlaying] = useState<boolean>(false);
  const [loop, setLoop] = useState<boolean>(true);

  // === Director Viewport Modes & Cinema Overlays ===
  const [leftTab, setLeftTab] = useState<LeftTab>("regions");
  const [gizmoMode, setGizmoMode] = useState<GizmoMode>("translate");
  const [movieCamMode, setMovieCamMode] = useState<boolean>(false);
  const [autoCamOnPlay, setAutoCamOnPlay] = useState<boolean>(true);
  const [moveToClickMode, setMoveToClickMode] = useState<boolean>(false);
  const [letterbox, setLetterbox] = useState<boolean>(true);
  const [vignette, setVignette] = useState<boolean>(true);
  const [showOcean, setShowOcean] = useState<boolean>(true);
  const [videoFormat, setVideoFormat] = useState<DirectorVideoFormat>("horizontal");
  const [exportResolution, setExportResolution] = useState<DirectorExportResolution>("1080p");
  const exportResolutionRef = useRef<DirectorExportResolution>(exportResolution);
  exportResolutionRef.current = exportResolution;
  const exportRenderActiveRef = useRef<boolean>(false);
  const [showRuleOfThirds, setShowRuleOfThirds] = useState<boolean>(false);
  const [liveFov, setLiveFov] = useState<number>(45);
  const [recording, setRecording] = useState<boolean>(false);
  const [timelineZoom, setTimelineZoom] = useState<number>(1);
  const timelineZoomRef = useRef<number>(1);
  timelineZoomRef.current = timelineZoom;
  const timelineScrollRef = useRef<HTMLDivElement | null>(null);
  const [timelineViewportW, setTimelineViewportW] = useState<number>(800);
  const pendingTimelineScrollRef = useRef<number | null>(null);
  const [aiDirectorBanner, setAiDirectorBanner] = useState<string | null>(null);
  const handledBridgeIdsRef = useRef<Set<number>>(new Set());
  const loadedRegionsRef = useRef<string[]>([]);
  const meshProgressRef = useRef({ loaded: 0, total: 0 });
  loadedRegionsRef.current = loadedRegions;
  meshProgressRef.current = meshProgress;

  // === Catalog Add-Actor Modal/Drawer State ===
  const [addKind, setAddKind] = useState<DirectorActorKind>("ped");
  const [catalogSearch, setCatalogSearch] = useState("");
  const [showObjectPicker, setShowObjectPicker] = useState(false);
  const [castPickerKind, setCastPickerKind] = useState<"ped" | "vehicle" | null>(null);
  const [showAnimPicker, setShowAnimPicker] = useState(false);
  const [showCjWardrobe, setShowCjWardrobe] = useState(false);
  const [ifpAnimLists, setIfpAnimLists] = useState<Record<string, IfpAnimSummary[]>>({});
  const [ifpAnimSearch, setIfpAnimSearch] = useState("");
  const [loadingIfpKey, setLoadingIfpKey] = useState<string | null>(null);
  const [selectedModOverrides, setSelectedModOverrides] = useState<ModLoaderModelOverride[]>([]);

  // === Subtitle Draft State ===
  const [subSpeaker, setSubSpeaker] = useState("CJ");
  const [subText, setSubText] = useState("Ah shit, ~y~here we go again~w~...");

  // === Three.js Scene & Runtime Refs ===
  const containerRef = useRef<HTMLDivElement | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const threeSceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const orbitRef = useRef<OrbitControls | null>(null);
  const transformRef = useRef<TransformControls | null>(null);
  const studioGridRef = useRef<THREE.GridHelper | null>(null);
  // Recording clock: wall-clock start of t=0, scheduled stop (post-roll) and composited frame count.
  const recordClockStartRef = useRef<number | null>(null);
  const recordStopAtRef = useRef<number | null>(null);
  const recordWallEndRef = useRef<number | null>(null);
  const recordFramesRef = useRef(0);
  const mapRootRef = useRef<THREE.Group | null>(null);
  const actorsRootRef = useRef<THREE.Group | null>(null);
  const cameraPathGroupRef = useRef<THREE.Group | null>(null);

  const mapProtoCacheRef = useRef<Map<string, THREE.Group>>(new Map());
  const mapProtoDisposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const mapInstObjectsRef = useRef<Map<number, THREE.Group>>(new Map());
  const actorRuntimesRef = useRef<Map<string, LoadedActorRuntime>>(new Map());
  const ifpAnimCacheRef = useRef<Map<string, IfpAnimation>>(new Map());
  const baseStanceAnimRef = useRef<IfpAnimation | null>(null);

  // Live animation loop refs (avoid stale closures in requestAnimationFrame)
  const isActiveRef = useRef(isActive);
  const actorsRef = useRef(actors);
  const selectedActorIdRef = useRef(selectedActorId);
  const cameraKeyframesRef = useRef(cameraKeyframes);
  const subtitlesRef = useRef(subtitles);
  const durationRef = useRef(duration);
  const timeRef = useRef(currentTime);
  const playingRef = useRef(playing);
  const loopRef = useRef(loop);
  const movieCamModeRef = useRef(movieCamMode);
  const autoCamOnPlayRef = useRef(autoCamOnPlay);
  const moveToClickRef = useRef(moveToClickMode);
  const letterboxRef = useRef(letterbox);
  const vignetteRef = useRef(vignette);
  const showOceanRef = useRef(showOcean);
  const videoFormatRef = useRef<DirectorVideoFormat>(videoFormat);
  const timecycDataRef = useRef(timecycData);
  const timeHoursRef = useRef(timeHours);
  const selectedWeatherIdRef = useRef(selectedWeatherId);
  const lightingModeRef = useRef(lightingMode);
  const timecycSnapRef = useRef(true);
  const loadedZonesRef = useRef<TimecycZone[]>([]);
  const zoneBoundsRef = useRef<RegionBounds2D[]>([]);
  const keysPressedRef = useRef<Set<string>>(new Set());
  const notifyRef = useRef(notify);

  // Video recording refs
  const mediaRecorderRef = useRef<MediaRecorder | null>(null);
  const recordChunksRef = useRef<Blob[]>([]);
  const recordCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const recordCtxRef = useRef<CanvasRenderingContext2D | null>(null);
  const recordingRef = useRef<boolean>(false);
  const recordClockRefs = {
    recording: recordingRef,
    playing: playingRef,
    time: timeRef,
    clockStart: recordClockStartRef,
    stopAt: recordStopAtRef,
    wallEnd: recordWallEndRef,
    frames: recordFramesRef,
  };

  // Catalog lookup maps
  const catalogByIdRef = useRef<Map<number, CatalogModel>>(new Map());
  const catalogByNameRef = useRef<Map<string, CatalogModel>>(new Map());

  isActiveRef.current = isActive;
  actorsRef.current = actors;
  selectedActorIdRef.current = selectedActorId;
  cameraKeyframesRef.current = cameraKeyframes;
  subtitlesRef.current = subtitles;
  durationRef.current = duration;
  playingRef.current = playing;
  loopRef.current = loop;
  movieCamModeRef.current = movieCamMode;
  autoCamOnPlayRef.current = autoCamOnPlay;
  moveToClickRef.current = moveToClickMode;
  letterboxRef.current = letterbox;
  vignetteRef.current = vignette;
  showOceanRef.current = showOcean;
  videoFormatRef.current = videoFormat;
  timecycDataRef.current = timecycData;
  timeHoursRef.current = timeHours;
  selectedWeatherIdRef.current = selectedWeatherId;
  lightingModeRef.current = lightingMode;
  notifyRef.current = notify;

  useEffect(() => {
    const byId = new Map<number, CatalogModel>();
    const byName = new Map<string, CatalogModel>();
    for (const m of catalog?.models ?? []) {
      byId.set(m.id, m);
      byName.set(m.model_name.toLowerCase(), m);
    }
    catalogByIdRef.current = byId;
    catalogByNameRef.current = byName;
  }, [catalog]);

  useEffect(() => {
    if (!isActive) {
      keysPressedRef.current.clear();
      setMoveToClickMode(false);
    }
  }, [isActive]);

  // Fetch map regions catalog + TimeCyc whenever GTA folder changes
  useEffect(() => {
    mapApi
      .listFiles()
      .then((res) => setFilesCatalog(res))
      .catch(() => setFilesCatalog(null));
    mapApi
      .getTimecyc()
      .then((tc) => {
        setTimecycData(tc);
        timecycSnapRef.current = true;
      })
      .catch(() => {});
  }, [catalog?.root_dir, catalog?.ide_files_loaded, catalog?.ipl_files_indexed]);

  // Official FX systems from the game's effects.fxp (for the effect picker and validation hints).
  useEffect(() => {
    if (!catalog?.root_dir) return;
    let cancelled = false;
    loadFxSystems()
      .then((systems) => {
        if (!cancelled) setFxSystems(systems);
      })
      .catch((e) => {
        if (!cancelled) notify("err", `Efeitos do jogo (effects.fxp) indisponíveis: ${String(e)}`);
      });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [catalog?.root_dir]);

  useEffect(() => {
    const { zones, bounds } = buildLoadedZoneBounds(loadedSources, mapInstances);
    loadedZonesRef.current = zones;
    zoneBoundsRef.current = bounds;
    timecycSnapRef.current = true;
  }, [loadedSources, mapInstances]);

  // Group IPL sources purely by Region (NO sub-IPL list — simplified 1-click Region loading!)
  const regionsList = useMemo(() => {
    if (!filesCatalog) return [];
    const byRegion = new Map<
      string,
      { region: string; macroZone: string; sources: MapIplSource[] }
    >();
    for (const src of filesCatalog.ipl_sources) {
      const entry = byRegion.get(src.region) ?? {
        region: src.region,
        macroZone: src.macro_zone,
        sources: [],
      };
      entry.sources.push(src);
      byRegion.set(src.region, entry);
    }
    const q = regionQuery.trim().toLowerCase();
    return Array.from(byRegion.values())
      .filter(
        (r) =>
          !q ||
          r.region.toLowerCase().includes(q) ||
          r.macroZone.toLowerCase().includes(q)
      )
      .sort((a, b) => {
        const mz = a.macroZone.localeCompare(b.macroZone);
        return mz !== 0 ? mz : a.region.localeCompare(b.region);
      });
  }, [filesCatalog, regionQuery]);

  // Catalog filtered lists for adding Peds / Vehicles / Props
  const catalogItemsForAdd = useMemo(() => {
    const q = catalogSearch.trim().toLowerCase();
    const models = catalog?.models ?? [];
    return models
      .filter((m) => {
        if (addKind === "ped") return m.category === "Ped";
        if (addKind === "vehicle") return m.category === "Vehicle";
        if (addKind === "prop") {
          return (
            m.category === "Object" ||
            m.category === "TimeObject" ||
            m.category === "Weapon" ||
            m.category === "AnimObject"
          );
        }
        return false;
      })
      .filter((m) => {
        if (!q) return true;
        return (
          m.model_name.toLowerCase().includes(q) ||
          (m.game_display_name ?? "").toLowerCase().includes(q) ||
          String(m.id).includes(q)
        );
      })
      .slice(0, 60);
  }, [catalog?.models, addKind, catalogSearch]);

  const cjMatchesAddSearch = useMemo(() => {
    if (addKind !== "ped") return false;
    const q = catalogSearch.trim().toLowerCase();
    if (!q) return false;
    return "cj carl johnson player protagonista".includes(q) || q === "0";
  }, [addKind, catalogSearch]);

  // Sorted IFP entries (prioritize ped.ifp, gangs.ifp, dancing.ifp, smoking.ifp, etc.)
  const ifpEntriesSorted = useMemo(() => {
    const raw = catalog?.ifp_entries ?? [];
    const priority = [
      "ped.ifp",
      "gangs.ifp",
      "dancing.ifp",
      "smoking.ifp",
      "beach.ifp",
      "bar.ifp",
      "cop_ambient.ifp",
      "rifle.ifp",
      "uzi.ifp",
      "shotgun.ifp",
      "colt45.ifp",
      "fight_b.ifp",
      "fight_c.ifp",
      "fight_d.ifp",
    ];
    return [...raw].sort((a, b) => {
      const ia = priority.indexOf(a.name.toLowerCase());
      const ib = priority.indexOf(b.name.toLowerCase());
      if (ia !== -1 && ib !== -1) return ia - ib;
      if (ia !== -1) return -1;
      if (ib !== -1) return 1;
      return a.name.localeCompare(b.name);
    });
  }, [catalog?.ifp_entries]);

  // Exact region ids of this installation (the viewport matches them case-sensitively).
  const knownRegionIds = useMemo(
    () => Array.from(new Set((filesCatalog?.ipl_sources ?? []).map((s) => s.region))),
    [filesCatalog]
  );
  const filesCatalogRef = useRef<MapFilesCatalog | null>(null);
  filesCatalogRef.current = filesCatalog;
  const knownRegionIdsRef = useRef<string[]>([]);
  knownRegionIdsRef.current = knownRegionIds;
  const ifpEntriesRef = useRef<GameIfpEntry[]>([]);
  ifpEntriesRef.current = catalog?.ifp_entries ?? [];

  const selectedActor = useMemo(
    () => actors.find((a) => a.id === selectedActorId) ?? null,
    [actors, selectedActorId]
  );

  const selectedCamKf = useMemo(
    () => cameraKeyframes.find((k) => k.id === selectedCamKfId) ?? null,
    [cameraKeyframes, selectedCamKfId]
  );

  const activeSubtitle = useMemo(
    () => getActiveSubtitle(subtitles, currentTime),
    [subtitles, currentTime]
  );

  // Helper: focus camera on GTA (x, y, z)
  const focusCameraOnGtaPos = useCallback((pos: [number, number, number], dist = 65) => {
    const cam = cameraRef.current;
    const orbit = orbitRef.current;
    if (!cam || !orbit) return;
    const target = gtaToThreePos(pos);
    orbit.target.copy(target);
    cam.position.set(target.x + dist * 0.55, target.y + dist * 0.32, target.z + dist * 0.72);
    orbit.update();
  }, []);

  // Load 1 or more Regions (all IPLs of each chosen region automatically!)
  const handleLoadRegions = useCallback(
    async (regionNames: string[]): Promise<string[] | null> => {
      if (regionNames.length === 0) return null;
      // Right after start-up the map file catalog may still be loading: wait for it (up to 30 s)
      // instead of silently loading no map.
      let filesCatalog = filesCatalogRef.current;
      for (let i = 0; !filesCatalog && i < 60; i++) {
        await new Promise((r) => setTimeout(r, 500));
        filesCatalog = filesCatalogRef.current;
      }
      if (!filesCatalog) {
        notify("err", "Catálogo de mapas indisponível: abra a pasta do GTA antes de carregar regiões.");
        return null;
      }
      const canonical = canonicalRegions(
        regionNames,
        Array.from(new Set(filesCatalog.ipl_sources.map((s) => s.region)))
      );
      regionNames = canonical;
      const nameSet = new Set(canonical);
      const sources = filesCatalog.ipl_sources.filter((s) => nameSet.has(s.region));
      if (sources.length === 0) {
        notify("err", `Nenhum arquivo .ipl encontrado para a região ${regionNames.join(", ")}.`);
        return null;
      }
      setLoadingRegion(true);
      try {
        const loaded = await mapApi.loadIpls(sources);
        setLoadedRegions(regionNames);
        setLoadedSources(sources);
        setMapInstances(loaded);
        setShowStudioGrid(false);

        const nonLod = loaded.filter((m) => !m.model_name.toLowerCase().startsWith("lod"));
        const pool = nonLod.length > 0 ? nonLod : loaded;
        if (pool.length > 0) {
          let sx = 0,
            sy = 0,
            sz = 0;
          for (const m of pool) {
            sx += m.pos[0];
            sy += m.pos[1];
            sz += m.pos[2];
          }
          focusCameraOnGtaPos([sx / pool.length, sy / pool.length, sz / pool.length], 85);
        }

        notify(
          "ok",
          `Região ${regionNames.join(" + ")} carregada no palco (${loaded.length.toLocaleString()} objetos).`
        );
        return regionNames;
      } catch (e) {
        notify("err", String(e));
        return null;
      } finally {
        setLoadingRegion(false);
      }
    },
    [focusCameraOnGtaPos, notify]
  );

  const handleUnloadStage = useCallback(() => {
    setLoadedRegions([]);
    setLoadedSources([]);
    setMapInstances([]);
    setCheckedRegions(new Set());
    setMeshProgress({ loaded: 0, total: 0 });
    setShowStudioGrid(true);
    for (const d of mapProtoDisposablesRef.current) d.dispose();
    mapProtoDisposablesRef.current = [];
    mapProtoCacheRef.current.clear();
    focusCameraOnGtaPos([0, 0, 1], 14);
    notify("ok", "Cenário descarregado (Palco Estúdio ativo).");
  }, [focusCameraOnGtaPos, notify]);

  // Spawn helper: computes GTA position 8m in front of camera (raycasting onto ground if map loaded!)
  const getSpawnPosInFrontOfCamera = useCallback((): [number, number, number] => {
    const cam = cameraRef.current;
    const mapRoot = mapRootRef.current;
    if (!cam) return [0, 0, 0];
    const dir = new THREE.Vector3();
    cam.getWorldDirection(dir);
    const pointThree = cam.position.clone().addScaledVector(dir, 9);

    if (mapRoot && mapRoot.children.length > 0) {
      const raycaster = new THREE.Raycaster(
        new THREE.Vector3(pointThree.x, pointThree.y + 40, pointThree.z),
        new THREE.Vector3(0, -1, 0)
      );
      const hits = raycaster.intersectObjects(mapRoot.children, true);
      if (hits.length > 0) {
        const p = hits[0]!.point;
        return [p.x, -p.z, p.y];
      }
    }
    if (loadedRegions.length === 0) {
      return [pointThree.x, -pointThree.z, 0];
    }
    return threeToGtaPos(pointThree);
  }, [loadedRegions.length]);

  const addActor = useCallback(
    (spec: {
      kind: DirectorActorKind;
      name: string;
      modelName: string;
      txdName: string;
      color1?: string;
      color2?: string;
      effectType?: DirectorEffectType;
    }) => {
      const pos = getSpawnPosInFrontOfCamera();
      const id = makeUid(spec.kind);
      const defaultPedIfp = ifpEntriesSorted.find((e) => e.name.toLowerCase() === "ped.ifp");
      const fxSys =
        spec.kind === "effect"
          ? fxSystemsRef.current.find((s) => s.name === spec.effectType)
          : undefined;
      const isFx = spec.kind === "effect";
      const startNow = Number(timeRef.current.toFixed(2));
      const endNow = isFx
        ? Number(Math.min(durationRef.current, Math.max(startNow + 0.5, startNow + fxDefaultSpan(fxSys))).toFixed(2))
        : 10;
      const actor: DirectorActor = {
        id,
        name: spec.name,
        kind: spec.kind,
        modelName: spec.modelName,
        txdName: spec.txdName,
        visible: true,
        pos,
        rotX: 0,
        rotY: 0,
        rotZ: 0,
        scale: 1,
        ifpRef:
          spec.kind === "ped" && defaultPedIfp
            ? {
                name: defaultPedIfp.name,
                filePath: defaultPedIfp.file_path,
                imgPath: defaultPedIfp.img_path,
                entryName: defaultPedIfp.entry_name,
              }
            : null,
        animName: spec.kind === "ped" && defaultPedIfp ? "IDLE_stance" : null,
        animSpeed: 1,
        animLoop: true,
        animStartTime: 0,
        rootLock: true,
        weaponModel: null,
        weaponTxd: null,
        cjOutfit:
          spec.kind === "ped" &&
          ["cj", "player", "carl"].includes(spec.modelName.trim().toLowerCase())
            ? { ...DEFAULT_CJ_OUTFIT }
            : null,
        color1: spec.color1 ?? "#f59e0b",
        color2: spec.color2 ?? "#18181b",
        wheelSpinSpeed: 0,
        headlightsOn: false,
        lightColor: "#ffdca8",
        lightIntensity: 8,
        lightDistance: 35,
        effectType: isFx ? spec.effectType : undefined,
        effectStartTime: isFx ? startNow : undefined,
        effectEndTime: isFx ? endNow : undefined,
        effectLoop: isFx ? false : undefined,
        keyframes: [],
      };
      setActors((prev) => [...prev, actor]);
      setSelectedActorId(id);
      setLeftTab("cast");
      notify("ok", `Adicionado "${actor.name}" na cena!`);
    },
    [getSpawnPosInFrontOfCamera, ifpEntriesSorted, notify]
  );

  const updateActor = useCallback((id: string, patch: Partial<DirectorActor>) => {
    setActors((prev) => prev.map((a) => (a.id === id ? { ...a, ...patch } : a)));
  }, []);

  const getSelectedActorRoot = useCallback(
    () => (selectedActorId ? actorRuntimesRef.current.get(selectedActorId)?.wrapper ?? null : null),
    [selectedActorId],
  );

  const duplicateActor = useCallback(
    (actor: DirectorActor) => {
      const copy: DirectorActor = {
        ...actor,
        id: makeUid(actor.kind),
        name: `${actor.name} (2)`,
        pos: [actor.pos[0] + 1.8, actor.pos[1], actor.pos[2]],
        keyframes: actor.keyframes.map((k) => ({
          ...k,
          id: makeUid("kf"),
          pos: [k.pos[0] + 1.8, k.pos[1], k.pos[2]],
        })),
      };
      setActors((prev) => [...prev, copy]);
      setSelectedActorId(copy.id);
      notify("ok", `Duplicado "${actor.name}".`);
    },
    [notify]
  );

  const deleteActor = useCallback((id: string) => {
    setActors((prev) => prev.filter((a) => a.id !== id));
    setSelectedActorId((cur) => (cur === id ? null : cur));
  }, []);

  // Snap selected actor straight onto ground/road beneath it
  const snapSelectedActorToGround = useCallback(() => {
    if (!selectedActor) return;
    const mapRoot = mapRootRef.current;
    const runtime = actorRuntimesRef.current.get(selectedActor.id);
    if (!runtime) return;

    const pThree = gtaToThreePos(selectedActor.pos);
    let groundY = 0;

    if (mapRoot && mapRoot.children.length > 0) {
      const ray = new THREE.Raycaster(
        new THREE.Vector3(pThree.x, pThree.y + 30, pThree.z),
        new THREE.Vector3(0, -1, 0)
      );
      const hits = ray.intersectObjects(mapRoot.children, true);
      if (hits.length > 0) {
        groundY = hits[0]!.point.y;
      }
    }

    // Offset so bounding-box bottom rests neatly on groundY
    runtime.wrapper.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(runtime.wrapper);
    const worldPivot = new THREE.Vector3();
    runtime.wrapper.getWorldPosition(worldPivot);
    const pivotAboveBottom = !box.isEmpty() ? Math.max(0, worldPivot.y - box.min.y) : 0;

    const newGtaZ = groundY + pivotAboveBottom;
    updateActor(selectedActor.id, {
      pos: [selectedActor.pos[0], selectedActor.pos[1], Number(newGtaZ.toFixed(3))],
    });
    notify("ok", `"${selectedActor.name}" alinhado ao chão (Z = ${newGtaZ.toFixed(2)}).`);
  }, [notify, selectedActor, updateActor]);

  // Add transform keyframe for selected actor at current timeline time
  const addActorKeyframeAtCurrentTime = useCallback(() => {
    if (!selectedActor) return;
    const t = Number(timeRef.current.toFixed(2));
    const existing = selectedActor.keyframes.filter((k) => Math.abs(k.time - t) > 0.08);
    const nextKfs = [
      ...existing,
      {
        id: makeUid("akf"),
        time: t,
        pos: [...selectedActor.pos] as [number, number, number],
        rotX: selectedActor.rotX,
        rotY: selectedActor.rotY,
        rotZ: selectedActor.rotZ,
        scale: selectedActor.scale,
      },
    ].sort((a, b) => a.time - b.time);
    updateActor(selectedActor.id, { keyframes: nextKfs });
    notify("ok", `Keyframe de "${selectedActor.name}" marcado em ${formatTimelineSec(t)}!`);
  }, [notify, selectedActor, updateActor]);

  // Add Camera Keyframe capturing exact current viewport camera position, target & FOV
  const addCameraKeyframeAtCurrentTime = useCallback(() => {
    const cam = cameraRef.current;
    const orbit = orbitRef.current;
    if (!cam || !orbit) return;
    const t = Number(timeRef.current.toFixed(2));
    const newKf: CameraKeyframe = {
      id: makeUid("cam"),
      time: t,
      pos: [
        Number(cam.position.x.toFixed(3)),
        Number(cam.position.y.toFixed(3)),
        Number(cam.position.z.toFixed(3)),
      ],
      target: [
        Number(orbit.target.x.toFixed(3)),
        Number(orbit.target.y.toFixed(3)),
        Number(orbit.target.z.toFixed(3)),
      ],
      fov: liveFov,
      easing: "smooth",
      trackActorId: null,
    };
    setCameraKeyframes((prev) =>
      [...prev.filter((k) => Math.abs(k.time - t) > 0.08), newKf].sort((a, b) => a.time - b.time)
    );
    setSelectedCamKfId(newKf.id);
    notify("ok", `Keyframe de Câmera marcado em ${formatTimelineSec(t)} (FOV ${liveFov}°)!`);
  }, [liveFov, notify]);

  const updateCameraKf = useCallback((id: string, patch: Partial<CameraKeyframe>) => {
    setCameraKeyframes((prev) =>
      prev
        .map((k) => (k.id === id ? { ...k, ...patch } : k))
        .sort((a, b) => a.time - b.time)
    );
  }, []);

  const deleteCameraKf = useCallback((id: string) => {
    setCameraKeyframes((prev) => prev.filter((k) => k.id !== id));
    setSelectedCamKfId((cur) => (cur === id ? null : cur));
  }, []);

  const duplicateCameraKf = useCallback(
    (kf: CameraKeyframe) => {
      const nextTime = Number(
        (kf.time + 1.0 <= duration ? kf.time + 1.0 : Math.max(0, kf.time - 1.0)).toFixed(2)
      );
      const copy: CameraKeyframe = {
        ...kf,
        id: makeUid("cam"),
        time: nextTime,
        pos: [...kf.pos] as [number, number, number],
        target: [...kf.target] as [number, number, number],
      };
      setCameraKeyframes((prev) => [...prev, copy].sort((a, b) => a.time - b.time));
      setSelectedCamKfId(copy.id);
      notify("ok", `Keyframe de Câmera duplicado em ${formatTimelineSec(nextTime)}!`);
    },
    [duration, notify]
  );

  const updateCameraKfFromViewport = useCallback(
    (id: string) => {
      const cam = cameraRef.current;
      const orbit = orbitRef.current;
      if (!cam || !orbit) return;
      updateCameraKf(id, {
        pos: [
          Number(cam.position.x.toFixed(3)),
          Number(cam.position.y.toFixed(3)),
          Number(cam.position.z.toFixed(3)),
        ],
        target: [
          Number(orbit.target.x.toFixed(3)),
          Number(orbit.target.y.toFixed(3)),
          Number(orbit.target.z.toFixed(3)),
        ],
        fov: liveFov,
      });
      notify("ok", "Posição e lente do Keyframe de Câmera atualizadas!");
    },
    [liveFov, notify, updateCameraKf]
  );

  const updateActorKf = useCallback(
    (actorId: string, kfId: string, patch: Partial<ActorTransformKeyframe>) => {
      setActors((prev) =>
        prev.map((a) =>
          a.id === actorId
            ? {
                ...a,
                keyframes: a.keyframes
                  .map((k) => {
                    if (k.id !== kfId) return k;
                    const next = { ...k, ...patch };
                    if (patch.time !== undefined) {
                      next.time = Number(Math.max(0, Math.min(duration, patch.time)).toFixed(2));
                    }
                    return next;
                  })
                  .sort((x, y) => x.time - y.time),
              }
            : a
        )
      );
    },
    [duration]
  );

  const updateActorKfTime = useCallback(
    (actorId: string, kfId: string, rawTime: number) => {
      updateActorKf(actorId, kfId, { time: rawTime });
    },
    [updateActorKf]
  );

  const updateActorKfFromCurrentPose = useCallback(
    (actorId: string, kfId: string) => {
      const actor = actorsRef.current.find((a) => a.id === actorId);
      if (!actor) return;
      updateActorKf(actorId, kfId, {
        pos: [...actor.pos] as [number, number, number],
        rotX: actor.rotX,
        rotY: actor.rotY,
        rotZ: actor.rotZ,
        scale: actor.scale,
      });
      notify("ok", `Posição/rotação do keyframe de "${actor.name}" atualizada!`);
    },
    [notify, updateActorKf]
  );

  const duplicateActorKf = useCallback(
    (actorId: string, kfId: string) => {
      const actor = actorsRef.current.find((a) => a.id === actorId);
      const src = actor?.keyframes.find((k) => k.id === kfId);
      if (!actor || !src) return;
      const nextTime = Number(
        (src.time + 1.0 <= duration ? src.time + 1.0 : Math.max(0, src.time - 1.0)).toFixed(2)
      );
      const copy = {
        ...src,
        id: makeUid("akf"),
        time: nextTime,
        pos: [...src.pos] as [number, number, number],
      };
      updateActor(actorId, {
        keyframes: [...actor.keyframes, copy].sort((x, y) => x.time - y.time),
      });
      setSelectedActorKfId(copy.id);
      notify("ok", `Keyframe de "${actor.name}" duplicado em ${formatTimelineSec(nextTime)}!`);
    },
    [duration, notify, updateActor]
  );

  const deleteActorKf = useCallback(
    (actorId: string, kfId: string) => {
      setActors((prev) =>
        prev.map((a) =>
          a.id === actorId
            ? { ...a, keyframes: a.keyframes.filter((k) => k.id !== kfId) }
            : a
        )
      );
      setSelectedActorKfId((cur) => (cur === kfId ? null : cur));
    },
    []
  );

  /** Horizontal pointer drag handler for moving any keyframe diamond smoothly along its timeline bar. */
  const startTimelineKfDrag = useCallback(
    (
      e: React.PointerEvent<HTMLButtonElement>,
      onSelectClick: () => void,
      onMoveTime: (nextTime: number) => void
    ) => {
      e.stopPropagation();
      const trackEl = e.currentTarget.parentElement;
      if (!trackEl) return;
      const startX = e.clientX;
      let moved = false;

      const onMove = (mv: PointerEvent) => {
        if (!moved && Math.abs(mv.clientX - startX) < 3) return;
        moved = true;
        const rect = trackEl.getBoundingClientRect();
        if (rect.width <= 0) return;
        const pct = Math.max(0, Math.min(1, (mv.clientX - rect.left) / rect.width));
        const snapDiv = timelineZoomRef.current >= 4 ? 50 : 20; // 0.02s zoomed in, 0.05s default
        const snapped = Math.round(pct * durationRef.current * snapDiv) / snapDiv;
        onMoveTime(Number(snapped.toFixed(2)));
        timeRef.current = snapped;
        setCurrentTime(snapped);
      };

      const onUp = () => {
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onUp);
        if (!moved) onSelectClick();
      };

      window.addEventListener("pointermove", onMove);
      window.addEventListener("pointerup", onUp);
    },
    []
  );

  /** Drag a VFX effect timeline span: mode = 'move' | 'start' | 'end' */
  const startEffectSpanDrag = useCallback(
    (
      e: React.PointerEvent<HTMLElement>,
      actorId: string,
      mode: "move" | "start" | "end",
      initStart: number,
      initEnd: number
    ) => {
      e.preventDefault();
      e.stopPropagation();
      const trackEl = e.currentTarget.closest("[data-fx-track]") as HTMLElement | null;
      if (!trackEl) return;
      const startX = e.clientX;
      const rect = trackEl.getBoundingClientRect();
      if (rect.width <= 0) return;
      const dur = Math.max(1, durationRef.current);
      const spanLen = Math.max(0.2, initEnd - initStart);
      setSelectedActorId(actorId);

      const onMove = (mv: PointerEvent) => {
        const dtSec = ((mv.clientX - startX) / rect.width) * dur;
        let nextStart = initStart;
        let nextEnd = initEnd;
        if (mode === "move") {
          nextStart = Math.max(0, Math.min(dur - spanLen, initStart + dtSec));
          nextEnd = nextStart + spanLen;
        } else if (mode === "start") {
          nextStart = Math.max(0, Math.min(initEnd - 0.15, initStart + dtSec));
        } else {
          nextEnd = Math.min(dur, Math.max(initStart + 0.15, initEnd + dtSec));
        }
        nextStart = Number((Math.round(nextStart * 20) / 20).toFixed(2));
        nextEnd = Number((Math.round(nextEnd * 20) / 20).toFixed(2));
        updateActor(actorId, { effectStartTime: nextStart, effectEndTime: nextEnd });
        const focusT = mode === "end" ? nextEnd : nextStart;
        timeRef.current = focusT;
        setCurrentTime(focusT);
      };

      const onUp = () => {
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onUp);
      };

      window.addEventListener("pointermove", onMove);
      window.addEventListener("pointerup", onUp);
    },
    [updateActor]
  );

  // Load IFP animation summaries when a ped selects an IFP archive
  const ensureIfpListLoaded = useCallback(
    async (ifpRef: DirectorIfpRef) => {
      const key = `${ifpRef.filePath ?? ""}|${ifpRef.imgPath ?? ""}|${ifpRef.entryName ?? ""}`;
      if (ifpAnimLists[key]) return ifpAnimLists[key]!;
      setLoadingIfpKey(key);
      try {
        const list = await ifpApi.peekAnimations({
          filePath: ifpRef.filePath,
          imgPath: ifpRef.imgPath,
          entryName: ifpRef.entryName,
        });
        setIfpAnimLists((prev) => ({ ...prev, [key]: list }));
        return list;
      } catch (e) {
        notify("err", `Falha ao listar animações de ${ifpRef.name}: ${e}`);
        return [];
      } finally {
        setLoadingIfpKey(null);
      }
    },
    [ifpAnimLists, notify]
  );

  // Automatically load IFP anim list for currently selected ped
  useEffect(() => {
    if (selectedActor?.kind === "ped" && selectedActor.ifpRef) {
      void ensureIfpListLoaded(selectedActor.ifpRef);
    }
  }, [selectedActor?.id, selectedActor?.ifpRef, ensureIfpListLoaded]);

  // Automatically detect ModLoader overrides (.dff / .txd) for the currently selected ped/vehicle/prop
  useEffect(() => {
    if (
      !selectedActor ||
      selectedActor.kind === "light" ||
      selectedActor.kind === "effect" ||
      !selectedActor.modelName
    ) {
      setSelectedModOverrides([]);
      return;
    }
    let cancelled = false;
    regionApi
      .listModLoaderOverrides(selectedActor.modelName, selectedActor.txdName || selectedActor.modelName)
      .then((list) => {
        if (!cancelled) setSelectedModOverrides(list);
      })
      .catch(() => {
        if (!cancelled) setSelectedModOverrides([]);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedActor?.id, selectedActor?.kind, selectedActor?.modelName, selectedActor?.txdName]);

  // Fetch full IFP keyframe data for every ped actor that has an assigned animation
  useEffect(() => {
    let cancelled = false;
    for (const a of actors) {
      if (a.kind !== "ped") continue;
      for (const clip of actorAnimClips(a)) {
        const ref = clip.ifpRef;
        const cacheKey = `${ref.filePath ?? ""}|${ref.imgPath ?? ""}|${ref.entryName ?? ""}|${clip.animName.toLowerCase()}`;
        if (ifpAnimCacheRef.current.has(cacheKey)) continue;
        ifpApi
          .readAnimation({
            filePath: ref.filePath,
            imgPath: ref.imgPath,
            entryName: ref.entryName,
            animName: clip.animName,
          })
          .then((anim) => {
            if (!cancelled) ifpAnimCacheRef.current.set(cacheKey, anim);
          })
          .catch(() => {});
      }
    }
    return () => {
      cancelled = true;
    };
  }, [actors]);

  // Full-body base pose (ped.ifp IDLE_stance) under which partial clips such as IDLE_chat are blended
  useEffect(() => {
    const peds = (catalog?.ifp_entries ?? []).filter((e) => e.name.toLowerCase() === "ped.ifp");
    const entry =
      peds.find((e) => !`${e.file_path ?? ""}|${e.img_path ?? ""}`.toLowerCase().replace(/\\/g, "/").includes("/modloader/")) ??
      peds[0];
    if (!entry) return;
    let cancelled = false;
    ifpApi
      .readAnimation({
        filePath: entry.file_path,
        imgPath: entry.img_path,
        entryName: entry.entry_name,
        animName: "IDLE_stance",
      })
      .then((anim) => {
        if (!cancelled) baseStanceAnimRef.current = anim;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [catalog?.ifp_entries]);

  // === Initialize Three.js WebGL2 Cinema Engine ===
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      preserveDrawingBuffer: true,
      powerPreference: "high-performance",
    });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(el.clientWidth || 960, el.clientHeight || 540);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.domElement.style.width = "100%";
    renderer.domElement.style.height = "100%";
    renderer.domElement.style.objectFit = "contain";
    renderer.domElement.style.background = "#09090b";
    el.innerHTML = "";
    el.appendChild(renderer.domElement);
    rendererRef.current = renderer;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x141821);
    const fog = new THREE.Fog(0x141821, 180, 1400);
    scene.fog = fog;
    threeSceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(
      45,
      (el.clientWidth || 960) / Math.max(1, el.clientHeight || 540),
      0.1,
      4500
    );
    camera.position.set(10, 6, 12);
    cameraRef.current = camera;

    const orbit = new OrbitControls(camera, renderer.domElement);
    orbit.enableDamping = true;
    orbit.dampingFactor = 0.08;
    orbit.maxDistance = 2400;
    orbit.target.set(0, 1.2, 0);
    orbit.update();
    orbitRef.current = orbit;

    const tc = new TransformControls(camera, renderer.domElement);
    tc.setSpace("world");
    tc.addEventListener("dragging-changed", (ev) => {
      orbit.enabled = !ev.value;
    });
    tc.addEventListener("objectChange", () => {
      const obj = tc.object;
      const aid = selectedActorIdRef.current;
      if (!obj || !aid) return;
      const p = obj.position;
      const eul = obj.rotation;
      setActors((prev) =>
        prev.map((a) =>
          a.id === aid
            ? {
                ...a,
                pos: [Number(p.x.toFixed(3)), Number(p.y.toFixed(3)), Number(p.z.toFixed(3))],
                rotX: Number(THREE.MathUtils.radToDeg(eul.x).toFixed(1)),
                rotY: Number(THREE.MathUtils.radToDeg(eul.y).toFixed(1)),
                rotZ: Number(THREE.MathUtils.radToDeg(eul.z).toFixed(1)),
              }
            : a
        )
      );
    });
    scene.add(tc.getHelper());
    transformRef.current = tc;

    // SkyDome, Animated GTA SA Ocean (Z=0.0) & Lighting (driven by real GTA SA TimeCyc!)
    const skyDome = createGtaSkyDome();
    scene.add(skyDome.mesh);

    const gtaOcean = createGtaOcean();
    scene.add(gtaOcean.mesh);

    const hemi = new THREE.HemisphereLight(0xdbeafe, 0x27272a, 1.25);
    const sun = new THREE.DirectionalLight(0xfff5e0, 1.35);
    sun.position.set(220, 320, 180);
    const fill = new THREE.DirectionalLight(0x93c5fd, 0.55);
    fill.position.set(-160, 120, -140);
    scene.add(hemi, sun, fill);

    // Studio stage grid (visible when no region is loaded)
    const grid = new THREE.GridHelper(60, 60, 0x52525b, 0x27272a);
    scene.add(grid);
    studioGridRef.current = grid;

    // Native GTA SA Z-up root for both Map Region AND Actors!
    const mapRoot = new THREE.Group();
    mapRoot.name = "director_map_root";
    mapRoot.rotation.x = -Math.PI / 2;
    scene.add(mapRoot);
    mapRootRef.current = mapRoot;

    const actorsRoot = new THREE.Group();
    actorsRoot.name = "director_actors_root";
    actorsRoot.rotation.x = -Math.PI / 2;
    scene.add(actorsRoot);
    actorsRootRef.current = actorsRoot;

    // Camera Spline Path Visualizer (Three.js Y-up space, hidden during Movie Cam / Recording)
    const camPathGroup = new THREE.Group();
    camPathGroup.name = "director_cam_path";
    scene.add(camPathGroup);
    cameraPathGroupRef.current = camPathGroup;

    // Pointer click: select actor OR Move-to-Click
    const raycaster = new THREE.Raycaster();
    let downX = 0;
    let downY = 0;
    const onPointerDown = (e: PointerEvent) => {
      if (e.button === 0) {
        downX = e.clientX;
        downY = e.clientY;
      }
    };
    const onPointerUp = (e: PointerEvent) => {
      if (e.button !== 0 || tc.dragging || movieCamModeRef.current) return;
      if (Math.hypot(e.clientX - downX, e.clientY - downY) > 5) return;

      const rect = renderer.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1
      );
      raycaster.setFromCamera(ndc, camera);

      if (moveToClickRef.current && selectedActorIdRef.current) {
        const targets = mapRoot.children.length > 0 ? mapRoot.children : [grid];
        const hits = raycaster.intersectObjects(targets, true);
        if (hits.length > 0) {
          const pt = hits[0]!.point;
          const aid = selectedActorIdRef.current;
          setActors((prev) =>
            prev.map((a) =>
              a.id === aid
                ? {
                    ...a,
                    pos: [Number(pt.x.toFixed(3)), Number((-pt.z).toFixed(3)), Number(pt.y.toFixed(3))],
                  }
                : a
            )
          );
          setMoveToClickMode(false);
        }
        return;
      }

      // Pick actor
      const actorHits = raycaster.intersectObjects(actorsRoot.children, true);
      if (actorHits.length > 0) {
        let cur: THREE.Object3D | null = actorHits[0]!.object;
        while (cur && cur.parent !== actorsRoot) cur = cur.parent;
        const aid = cur?.userData?.directorActorId as string | undefined;
        if (aid) {
          setSelectedActorId(aid);
          return;
        }
      }
    };
    renderer.domElement.addEventListener("pointerdown", onPointerDown);
    renderer.domElement.addEventListener("pointerup", onPointerUp);

    // Keyboard shortcuts: WASD/QE fly, G/R gizmo, Space play/pause, Esc cancel
    const onKeyDown = (e: KeyboardEvent) => {
      if (!isActiveRef.current) return;
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      const k = e.key.toLowerCase();
      if (k === " ") {
        e.preventDefault();
        setPlaying((p) => !p);
        return;
      }
      if (k === "g") {
        setGizmoMode("translate");
        return;
      }
      if (k === "r") {
        setGizmoMode("rotate");
        return;
      }
      if (k === "escape") {
        setMoveToClickMode(false);
        return;
      }
      keysPressedRef.current.add(k);
    };
    const onKeyUp = (e: KeyboardEvent) => {
      keysPressedRef.current.delete(e.key.toLowerCase());
    };
    const onBlur = () => keysPressedRef.current.clear();
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);

    // TimeCyc live colors
    const curSkyTop = new THREE.Color(0x3b82f6);
    const curSkyBot = new THREE.Color(0x93c5fd);
    const curAmbient = new THREE.Color(0x52525b);
    const curDirect = new THREE.Color(0xfff5e0);
    const curSunCore = new THREE.Color(0xfffbeb);
    const curSunCorona = new THREE.Color(0xfef08a);
    const curSunDir = new THREE.Vector3(0.4, 0.7, 0.4).normalize();
    let curSunVis = 1;
    let curFogNear = 180;
    let curFogFar = 1400;
    const studioSkyBase = new THREE.Color(0xdbeafe);
    const studioGroundBase = new THREE.Color(0x27272a);
    const studioSunBase = new THREE.Color(0xfff8eb);
    const studioMoonBase = new THREE.Color(0x93c5fd);
    const tmpTint = new THREE.Color();
    const fwd = new THREE.Vector3();
    const right = new THREE.Vector3();
    const moveVec = new THREE.Vector3();
    const attachInvRoot = new THREE.Matrix4();
    const attachOffsetMat = new THREE.Matrix4();
    const attachFinalMat = new THREE.Matrix4();
    const attachPos = new THREE.Vector3();
    const attachQuat = new THREE.Quaternion();
    const attachScale = new THREE.Vector3();
    const attachEuler = new THREE.Euler();

    let rafId = 0;
    let lastTs = performance.now();
    let uiSyncAcc = 0;

    const animate = (now: number) => {
      rafId = requestAnimationFrame(animate);
      if (!isActiveRef.current) {
        lastTs = now;
        return;
      }
      const dt = Math.min(0.1, (now - lastTs) / 1000);
      lastTs = now;

      // 0. Post-roll: keep compositing the last frame briefly so the encoder flushes it, then stop.
      if (recordStopAtRef.current !== null && now >= recordStopAtRef.current) {
        recordStopAtRef.current = null;
        if (mediaRecorderRef.current && mediaRecorderRef.current.state === "recording") {
          mediaRecorderRef.current.stop();
        }
      }

      // 1. Advance timeline if playing
      if (playingRef.current) {
        // While recording, the timeline follows the wall clock so the video lasts exactly the
        // scene duration even when frames drop; otherwise it advances by the (clamped) frame time.
        let nextT =
          recordingRef.current && recordClockStartRef.current !== null
            ? (now - recordClockStartRef.current) / 1000
            : timeRef.current + dt;
        const dur = Math.max(1, durationRef.current);
        if (nextT >= dur) {
          if (recordingRef.current) {
            nextT = dur;
            playingRef.current = false;
            setPlaying(false);
            recordClockStartRef.current = null;
            recordWallEndRef.current = now;
            recordStopAtRef.current = now + RECORD_POST_ROLL_MS;
          } else if (loopRef.current) {
            nextT = nextT % dur;
          } else {
            nextT = dur;
            playingRef.current = false;
            setPlaying(false);
          }
        }
        timeRef.current = nextT;
        uiSyncAcc += dt;
        if (uiSyncAcc >= 0.04) {
          uiSyncAcc = 0;
          setCurrentTime(nextT);
        }
      }

      const t = timeRef.current;

      // 2. Update all actors (motion keyframes + IFP GPU skinning + vehicle wheel spin)
      const list = actorsRef.current;
      for (const actor of list) {
        const rt = actorRuntimesRef.current.get(actor.id);
        if (!rt) continue;
        rt.wrapper.visible = evaluateActorVisibility(actor, t);
        if (rt.wrapper.visible) applyHiddenTextures(rt.wrapper, evaluateHiddenTextures(actor, t));

        // Don't overwrite wrapper while user is actively dragging its gizmo!
        const isGizmoDraggingThis = tc.dragging && tc.object === rt.wrapper;
        if (!isGizmoDraggingThis) {
          const tf =
            actor.keyframes.length > 0 && (playingRef.current || movieCamModeRef.current || t > 0)
              ? evaluateActorTransform(actor, t)
              : {
                  pos: actor.pos,
                  rotX: actor.rotX,
                  rotY: actor.rotY,
                  rotZ: actor.rotZ,
                  scale: actor.scale,
                };
          rt.wrapper.position.set(tf.pos[0], tf.pos[1], tf.pos[2]);
          rt.wrapper.rotation.set(
            THREE.MathUtils.degToRad(tf.rotX),
            THREE.MathUtils.degToRad(tf.rotY),
            THREE.MathUtils.degToRad(tf.rotZ),
            "ZYX"
          );
          rt.wrapper.scale.setScalar(tf.scale);
        }

        // Apply IFP GPU SkinnedMesh animation for Peds
        const activeAnim = actor.kind === "ped" ? evaluateActorAnim(actor, t) : null;
        if (actor.kind === "ped" && rt.rig && activeAnim?.ifpRef && activeAnim.animName) {
          const ar = activeAnim.ifpRef;
          const cacheKey = `${ar.filePath ?? ""}|${ar.imgPath ?? ""}|${ar.entryName ?? ""}|${activeAnim.animName.toLowerCase()}`;
          const anim = ifpAnimCacheRef.current.get(cacheKey);
          if (anim) {
            const animDur = anim.tracks.reduce((mx, tr) => {
              const last = tr.frames[tr.frames.length - 1]?.time ?? 0;
              return Math.max(mx, last);
            }, 0);
            if (animDur > 0) {
              const localT = Math.max(0, (t - activeAnim.startTime) * activeAnim.speed);
              const sampleT = activeAnim.loop ? localT % animDur : Math.min(animDur, localT);
              applyIfpPose(rt.rig, anim, sampleT, actor.rootLock, baseStanceAnimRef.current);
            }
          }
        } else if (actor.kind === "ped" && rt.rig && !activeAnim?.animName) {
          resetRigPose(rt.rig);
        }

        // Spin vehicle wheels & toggle headlights
        if (actor.kind === "vehicle") {
          const spin = actor.wheelSpinSpeed ?? 0;
          if (spin !== 0 && rt.wheelNodes.length > 0) {
            const angle = t * spin * 3.0;
            for (const wn of rt.wheelNodes) {
              wn.rotation.x = angle;
            }
          }
          for (const hl of rt.headlights) {
            hl.visible = Boolean(actor.headlightsOn);
          }
        }

        // Hide cinematic light / VFX helper sphere during Movie Cam / Recording
        if (rt.lightHelper) {
          rt.lightHelper.visible = !movieCamModeRef.current && !recordingRef.current;
        }
      }

      // 2B. Resolve Bone Attachments (grudar objetos/props/luzes em qualquer osso de um personagem!)
      const hasAnyAttached = list.some((a) => Boolean(a.attachment));
      if (hasAnyAttached) {
        actorsRoot.updateMatrixWorld(true);
        attachInvRoot.copy(actorsRoot.matrixWorld).invert();
        // Resolve chains (e.g. muzzle flash → shooter's hand → car seat) parents first.
        const byId = new Map(list.map((a) => [a.id, a]));
        const depth = (a: DirectorActor): number => {
          let d = 0;
          for (let cur = a; cur.attachment && d < 8; d++) {
            const next = byId.get(cur.attachment.targetActorId);
            if (!next) break;
            cur = next;
          }
          return d;
        };
        const attachedInOrder = list.filter((a) => a.attachment).sort((a, b) => depth(a) - depth(b));
        for (const actor of attachedInOrder) {
          const att = actor.attachment;
          if (!att) continue;
          const rt = actorRuntimesRef.current.get(actor.id);
          const parentRt = actorRuntimesRef.current.get(att.targetActorId);
          if (!rt || !parentRt) continue;
          // The parent may have just been moved by its own attachment in this loop.
          parentRt.wrapper.updateMatrixWorld(true);
          // Ped target: follow the bone. Vehicle/prop target: follow the whole object, with the
          // offset in its local space (x right, y forward, z up) — e.g. a ped seated in a car.
          let anchor: THREE.Object3D | undefined;
          if (parentRt.rig) {
            const boneIdx = parentRt.rig.frameByBoneId.get(att.boneId);
            anchor = boneIdx !== undefined ? parentRt.rig.bones[boneIdx] : undefined;
          } else {
            anchor = parentRt.wrapper;
          }
          if (!anchor) continue;
          const bone = anchor;

          attachEuler.set(
            THREE.MathUtils.degToRad(att.offsetRot[0]),
            THREE.MathUtils.degToRad(att.offsetRot[1]),
            THREE.MathUtils.degToRad(att.offsetRot[2]),
            "XYZ"
          );
          attachQuat.setFromEuler(attachEuler);
          attachPos.set(att.offsetPos[0], att.offsetPos[1], att.offsetPos[2]);
          if (att.seat && !parentRt.rig) {
            const seatPos = vehicleSeatLocalPosition(parentRt.wrapper, att.seat);
            if (seatPos) attachPos.add(seatPos);
          }
          // A vehicle wrapper already carries its own scale in matrixWorld; keep the child's scale relative.
          attachScale.setScalar(parentRt.rig ? actor.scale : actor.scale / Math.max(0.05, parentRt.wrapper.scale.x));
          attachOffsetMat.compose(attachPos, attachQuat, attachScale);

          attachFinalMat
            .copy(attachInvRoot)
            .multiply(bone.matrixWorld)
            .multiply(attachOffsetMat);
          attachFinalMat.decompose(rt.wrapper.position, rt.wrapper.quaternion, rt.wrapper.scale);
        }
      }

      // 2C. Official GTA FX systems: emit at the (possibly attached) effect actor, particles live in
      // the world (actorsRoot space), deterministic for any timeline time.
      for (const actor of list) {
        if (actor.kind !== "effect") continue;
        const rt = actorRuntimesRef.current.get(actor.id);
        const fx = rt?.fxRuntime;
        if (!rt || !fx) continue;
        rt.wrapper.updateMatrix();
        fx.root.visible = rt.wrapper.visible;
        if (!rt.wrapper.visible) continue;
        fx.update(
          t,
          {
            start: actor.effectStartTime ?? 0,
            end: actor.effectEndTime ?? durationRef.current,
            triggers: actor.effectTriggers ?? [],
            loop: actor.effectLoop ?? false,
          },
          rt.wrapper.matrix,
        );
      }

      // 3. Camera control: Movie Camera (animated keyframes) vs Free Camera (Orbit + WASD)
      const useMovieCam =
        (movieCamModeRef.current ||
          recordingRef.current ||
          (playingRef.current && autoCamOnPlayRef.current)) &&
        cameraKeyframesRef.current.length > 0;
      const hideHelpers = useMovieCam || recordingRef.current;
      tc.getHelper().visible = !hideHelpers && !moveToClickRef.current && Boolean(selectedActorIdRef.current);
      camPathGroup.visible = !hideHelpers;

      if (useMovieCam) {
        const evalCam = evaluateCameraAtTime(cameraKeyframesRef.current, t, list);
        if (evalCam) {
          camera.position.copy(evalCam.pos);
          if (Math.abs(camera.fov - evalCam.fov) > 0.05) {
            camera.fov = evalCam.fov;
            camera.updateProjectionMatrix();
          }
          orbit.target.copy(evalCam.target);
          camera.lookAt(evalCam.target);
        }
      } else {
        // Free Camera WASD / Q / E flight
        const keys = keysPressedRef.current;
        if (keys.size > 0) {
          const speed = (keys.has("shift") ? 75 : 22) * dt;
          camera.getWorldDirection(fwd);
          right.crossVectors(fwd, camera.up).normalize();
          moveVec.set(0, 0, 0);
          if (keys.has("w")) moveVec.addScaledVector(fwd, speed);
          if (keys.has("s")) moveVec.addScaledVector(fwd, -speed);
          if (keys.has("d")) moveVec.addScaledVector(right, speed);
          if (keys.has("a")) moveVec.addScaledVector(right, -speed);
          if (keys.has("e")) moveVec.y += speed;
          if (keys.has("q")) moveVec.y -= speed;
          if (moveVec.lengthSq() > 0) {
            camera.position.add(moveVec);
            orbit.target.add(moveVec);
          }
        }
        orbit.update();
      }

      // 4. TimeCyc Sky & Lighting
      skyDome.mesh.position.copy(camera.position);
      const tcData = timecycDataRef.current;
      if (tcData && lightingModeRef.current === "timecyc") {
        skyDome.mesh.visible = true;
        const activeZone = resolveActiveTimecycZone(
          camera.position.x,
          -camera.position.z,
          loadedZonesRef.current,
          zoneBoundsRef.current
        );
        const weather = pickTimecycWeather(
          tcData,
          activeZone,
          "sunny",
          selectedWeatherIdRef.current
        );
        const target = evaluateTimecyc(tcData, weather, timeHoursRef.current);
        const blend = timecycSnapRef.current ? 1.0 : Math.min(1.0, dt * 4.5);
        timecycSnapRef.current = false;

        curSkyTop.lerp(target.skyTop, blend);
        curSkyBot.lerp(target.skyBottom, blend);
        curAmbient.lerp(target.ambient, blend);
        curDirect.lerp(target.directLight, blend);
        curSunCore.lerp(target.sunCore, blend);
        curSunCorona.lerp(target.sunCorona, blend);
        curSunDir.lerp(target.sunDirection, blend).normalize();
        curSunVis += (target.sunVisibility - curSunVis) * blend;
        curFogNear += (target.fogNear - curFogNear) * blend;
        curFogFar += (target.fogFar - curFogFar) * blend;

        skyDome.uniforms.uSkyTop.value.copy(curSkyTop);
        skyDome.uniforms.uSkyBottom.value.copy(curSkyBot);
        skyDome.uniforms.uSunCore.value.copy(curSunCore);
        skyDome.uniforms.uSunCorona.value.copy(curSunCorona);
        skyDome.uniforms.uSunDir.value.copy(curSunDir);
        skyDome.uniforms.uSunVis.value = curSunVis;

        // Sync GTA San Andreas Ocean at official sea level (Y = 0.0) with live TimeCyc colors & waves
        gtaOcean.mesh.visible = showOceanRef.current && loadedRegionsRef.current.length > 0;
        gtaOcean.mesh.position.set(camera.position.x, 0.0, camera.position.z);
        gtaOcean.uniforms.uTime.value = playingRef.current ? t : now * 0.001;
        gtaOcean.uniforms.uSkyTop.value.copy(curSkyTop);
        gtaOcean.uniforms.uSkyBottom.value.copy(curSkyBot);
        gtaOcean.uniforms.uSunCore.value.copy(curSunCore);
        gtaOcean.uniforms.uSunCorona.value.copy(curSunCorona);
        gtaOcean.uniforms.uSunDir.value.copy(curSunDir);
        gtaOcean.uniforms.uSunVis.value = curSunVis;
        gtaOcean.uniforms.uFogNear.value = curFogNear;
        gtaOcean.uniforms.uFogFar.value = curFogFar;

        if (scene.background instanceof THREE.Color) scene.background.copy(curSkyBot);
        fog.color.copy(curSkyBot);
        fog.near = curFogNear;
        fog.far = curFogFar;

        tmpTint.copy(curSkyTop).lerp(curSkyBot, 0.45);
        hemi.color.copy(studioSkyBase).lerp(tmpTint, 0.35);
        hemi.groundColor.copy(studioGroundBase).lerp(curAmbient, 0.35);
        hemi.intensity = 1.05 + curSunVis * 0.3;

        tmpTint.copy(curDirect).lerp(curSunCore, 0.3);
        sun.color
          .copy(studioMoonBase)
          .lerp(studioSunBase, curSunVis)
          .lerp(tmpTint, 0.28 * curSunVis + 0.12);
        sun.intensity = 0.9 + curSunVis * 0.65 * Math.min(1.3, target.dirMult);
        sun.position.set(
          camera.position.x + curSunDir.x * 500,
          camera.position.y + Math.max(150, curSunDir.y * 500),
          camera.position.z + curSunDir.z * 500
        );
      } else {
        skyDome.mesh.visible = false;
        gtaOcean.mesh.visible = showOceanRef.current && loadedRegionsRef.current.length > 0;
        gtaOcean.mesh.position.set(camera.position.x, 0.0, camera.position.z);
        gtaOcean.uniforms.uTime.value = playingRef.current ? t : now * 0.001;
        gtaOcean.uniforms.uSkyTop.value.setHex(0x285696);
        gtaOcean.uniforms.uSkyBottom.value.setHex(0x14171f);
        gtaOcean.uniforms.uSunVis.value = 0.65;
        gtaOcean.uniforms.uFogNear.value = 900;
        gtaOcean.uniforms.uFogFar.value = 3500;
        if (scene.background instanceof THREE.Color) scene.background.setHex(0x14171f);
        fog.near = 900;
        fog.far = 3500;
        hemi.intensity = 1.35;
        sun.intensity = 1.25;
      }

      renderer.render(scene, camera);

      // 5. Composite frame to 2D video recording canvas when recording
      if (recordingRef.current && recordCtxRef.current) {
        recordFramesRef.current += 1;
        compositeCinemaFrame(recordCtxRef.current, renderer.domElement, {
          letterbox: letterboxRef.current,
          vignette: vignetteRef.current,
          subtitle: getActiveSubtitle(subtitlesRef.current, t),
          videoFormat: videoFormatRef.current,
        });
      }
    };
    rafId = requestAnimationFrame(animate);

    const ro = new ResizeObserver(() => {
      if (exportRenderActiveRef.current) return;
      const w = el.clientWidth;
      const h = el.clientHeight;
      if (w > 0 && h > 0) {
        camera.aspect = w / h;
        camera.updateProjectionMatrix();
        renderer.setSize(w, h, false);
      }
    });
    ro.observe(el);

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      renderer.domElement.removeEventListener("pointerdown", onPointerDown);
      renderer.domElement.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
      skyDome.dispose();
      gtaOcean.dispose();
      tc.dispose();
      orbit.dispose();
      renderer.dispose();
      for (const d of mapProtoDisposablesRef.current) d.dispose();
      mapProtoDisposablesRef.current = [];
      mapProtoCacheRef.current.clear();
      for (const rt of actorRuntimesRef.current.values()) {
        for (const d of rt.disposables) d.dispose();
        for (const d of rt.weaponDisposables) d.dispose();
      }
      actorRuntimesRef.current.clear();
    };
  }, []);

  // Sync studio grid, gizmo mode, FOV, and selected actor gizmo attachment
  useEffect(() => {
    if (studioGridRef.current) {
      studioGridRef.current.visible = showStudioGrid && !movieCamMode && !recording;
    }
  }, [showStudioGrid, movieCamMode, recording]);

  useEffect(() => {
    if (transformRef.current) transformRef.current.setMode(gizmoMode);
  }, [gizmoMode]);

  useEffect(() => {
    const cam = cameraRef.current;
    if (cam && !movieCamMode) {
      cam.fov = liveFov;
      cam.updateProjectionMatrix();
    }
  }, [liveFov, movieCamMode]);

  useEffect(() => {
    const tc = transformRef.current;
    if (!tc) return;
    const selActorObj = actors.find((a) => a.id === selectedActorId);
    if (!selectedActorId || movieCamMode || recording || selActorObj?.attachment) {
      tc.detach();
      return;
    }
    const rt = actorRuntimesRef.current.get(selectedActorId);
    if (rt) tc.attach(rt.wrapper);
    else tc.detach();
  }, [selectedActorId, movieCamMode, recording, actors]);

  // === Sync Map Region Instances into mapRoot (with progressive streaming) ===
  useEffect(() => {
    const mapRoot = mapRootRef.current;
    if (!mapRoot) return;

    while (mapRoot.children.length > 0) mapRoot.remove(mapRoot.children[0]!);
    mapInstObjectsRef.current.clear();

    const visibleInsts = mapInstances.filter(
      (i) => !i.model_name.toLowerCase().startsWith("lod")
    );
    if (visibleInsts.length === 0) {
      setMeshProgress({ loaded: 0, total: 0 });
      return;
    }

    const resolveKey = (inst: MapInstance) => {
      const mLow = inst.model_name.toLowerCase();
      const ide =
        catalogByIdRef.current.get(inst.id) ?? catalogByNameRef.current.get(mLow);
      const tLow = (inst.txd_name || ide?.txd_name || inst.model_name).toLowerCase();
      return { protoKey: `${mLow}|${tLow}`, modelKey: mLow, txdKey: tLow };
    };

    const uniqueNeeded = new Map<string, { modelKey: string; txdKey: string }>();
    for (const inst of visibleInsts) {
      const { protoKey, modelKey, txdKey } = resolveKey(inst);
      const holder = new THREE.Group();
      holder.position.set(inst.pos[0], inst.pos[1], inst.pos[2]);
      holder.quaternion.copy(iplQuatToThree(inst.rot));
      const cached = mapProtoCacheRef.current.get(protoKey);
      if (cached) {
        holder.add(cached.clone(true));
      } else {
        uniqueNeeded.set(protoKey, { modelKey, txdKey });
      }
      mapRoot.add(holder);
      mapInstObjectsRef.current.set(inst.uid, holder);
    }

    if (uniqueNeeded.size === 0) {
      setMeshProgress({ loaded: visibleInsts.length, total: visibleInsts.length });
      return;
    }

    let cancelled = false;
    const queue = Array.from(uniqueNeeded.entries());
    let doneCount = 0;
    const total = queue.length;
    setMeshProgress({ loaded: 0, total });

    const worker = async () => {
      while (!cancelled && queue.length > 0) {
        const item = queue.shift();
        if (!item) break;
        const [protoKey, { modelKey, txdKey }] = item;
        try {
          const bundle = await regionApi.getModelPreview(modelKey, txdKey);
          if (cancelled) return;
          if (bundle?.clump) {
            const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
              lightingMode: "studio",
              nightBlend: 0.75,
              wireframe: false,
              backfaceCulling: false,
              show2dfx: false,
              hiddenAtomics: new Set(),
            });
            mapProtoDisposablesRef.current.push(...built.disposables);
            mapProtoCacheRef.current.set(protoKey, built.root);

            for (const inst of visibleInsts) {
              if (resolveKey(inst).protoKey === protoKey) {
                const holder = mapInstObjectsRef.current.get(inst.uid);
                if (holder) {
                  while (holder.children.length > 0) holder.remove(holder.children[0]!);
                  holder.add(built.root.clone(true));
                }
              }
            }
          }
        } catch {
          // Skip missing models silently
        }
        doneCount++;
        if (!cancelled && (doneCount % 8 === 0 || doneCount === total)) {
          setMeshProgress({ loaded: doneCount, total });
        }
      }
    };

    const concurrency = Math.min(6, queue.length);
    for (let i = 0; i < concurrency; i++) void worker();

    return () => {
      cancelled = true;
    };
  }, [mapInstances]);

  // === Sync Actors (Peds with GPU Skinning + Weapons, Vehicles with Colors/Wheels/Headlights, Props, Lights) ===
  useEffect(() => {
    const actorsRoot = actorsRootRef.current;
    if (!actorsRoot) return;
    let cancelled = false;

    const currentIds = new Set(actors.map((a) => a.id));

    // Remove deleted actors
    for (const [aid, rt] of actorRuntimesRef.current.entries()) {
      if (!currentIds.has(aid)) {
        if (transformRef.current?.object === rt.wrapper) transformRef.current.detach();
        actorsRoot.remove(rt.wrapper);
        for (const d of rt.disposables) d.dispose();
        for (const d of rt.weaponDisposables) d.dispose();
        actorRuntimesRef.current.delete(aid);
      }
    }

    // Create or update actors
    for (const actor of actors) {
      const srcTag = `${actor.assetSource ?? "original"}|${(actor.modFolder ?? "").toLowerCase()}`;
      const cjTag = isCjActor(actor)
        ? `|cj:${JSON.stringify(actor.cjOutfit ?? DEFAULT_CJ_OUTFIT)}`
        : "";
      const desiredModelKey =
        actor.kind === "light"
          ? `light|${actor.lightColor}|${actor.lightIntensity}|${actor.lightDistance}`
          : actor.kind === "effect"
            ? `effect|${actor.id}|${(actor.effectType ?? "").toLowerCase()}`
            : actor.kind === "vehicle"
              ? `veh|${actor.modelName.toLowerCase()}|${actor.txdName.toLowerCase()}|${actor.color1}|${actor.color2}|${srcTag}`
              : `${actor.kind}|${actor.modelName.toLowerCase()}|${actor.txdName.toLowerCase()}|${srcTag}${cjTag}`;

      const existing = actorRuntimesRef.current.get(actor.id);

      // Update light parameters in-place without rebuilding
      if (existing && actor.kind === "light" && existing.pointLight) {
        existing.pointLight.color.set(actor.lightColor ?? "#ffdca8");
        existing.pointLight.intensity = actor.lightIntensity ?? 8;
        existing.pointLight.distance = actor.lightDistance ?? 35;
        existing.modelKey = desiredModelKey;
        continue;
      }

      if (existing && existing.modelKey === desiredModelKey) {
        // Check weapon attachment change on Ped
        if (actor.kind === "ped" && existing.rig) {
          const wantWeaponKey = actor.weaponModel
            ? `${actor.weaponModel.toLowerCase()}|${(actor.weaponTxd || actor.weaponModel).toLowerCase()}`
            : "";
          if (existing.weaponKey !== wantWeaponKey) {
            existing.weaponKey = wantWeaponKey;
            const slot = existing.rig.weaponSlot;
            while (slot.children.length > 0) slot.remove(slot.children[0]!);
            for (const d of existing.weaponDisposables) d.dispose();
            existing.weaponDisposables = [];

            if (actor.weaponModel) {
              const wm = actor.weaponModel.toLowerCase();
              const wt = (actor.weaponTxd || actor.weaponModel).toLowerCase();
              regionApi
                .getModelPreview(wm, wt)
                .then((wb) => {
                  if (cancelled || !wb?.clump) return;
                  const rtNow = actorRuntimesRef.current.get(actor.id);
                  if (!rtNow?.rig || rtNow.weaponKey !== wantWeaponKey) return;
                  const builtW = buildDffSceneGraph(wb.clump, wb.textures, {
                    lightingMode: "studio",
                    nightBlend: 0.85,
                    wireframe: false,
                    backfaceCulling: false,
                    show2dfx: false,
                    hiddenAtomics: new Set(),
                  });
                  rtNow.weaponDisposables.push(...builtW.disposables);
                  rtNow.rig.weaponSlot.add(builtW.root);
                })
                .catch(() => {});
            }
          }
        }
        continue;
      }

      // Rebuild wrapper if model/colors changed
      if (existing) {
        if (transformRef.current?.object === existing.wrapper) transformRef.current.detach();
        actorsRoot.remove(existing.wrapper);
        for (const d of existing.disposables) d.dispose();
        for (const d of existing.weaponDisposables) d.dispose();
        actorRuntimesRef.current.delete(actor.id);
      }

      const wrapper = new THREE.Group();
      wrapper.name = `actor_${actor.id}`;
      wrapper.userData.directorActorId = actor.id;
      wrapper.position.set(actor.pos[0], actor.pos[1], actor.pos[2]);
      wrapper.rotation.set(
        THREE.MathUtils.degToRad(actor.rotX),
        THREE.MathUtils.degToRad(actor.rotY),
        THREE.MathUtils.degToRad(actor.rotZ),
        "ZYX"
      );
      wrapper.scale.setScalar(actor.scale);
      actorsRoot.add(wrapper);

      const rt: LoadedActorRuntime = {
        actorId: actor.id,
        modelKey: desiredModelKey,
        wrapper,
        rig: null,
        wheelNodes: [],
        headlights: [],
        pointLight: null,
        lightHelper: null,
        fxRuntime: null,
        fxKey: "",
        weaponKey: "",
        weaponDisposables: [],
        disposables: [],
      };
      actorRuntimesRef.current.set(actor.id, rt);

      if (actor.kind === "effect") {
        const fxName = actor.effectType ?? "";
        const fxSys = fxSystemsRef.current.find((s) => s.name.toLowerCase() === fxName.toLowerCase());
        const helperGeo = new THREE.OctahedronGeometry(0.28, 0);
        const helperMat = new THREE.MeshBasicMaterial({
          color: fxCategoryStyle(fxSys?.category).color,
          wireframe: true,
        });
        const helperMesh = new THREE.Mesh(helperGeo, helperMat);
        wrapper.add(helperMesh);
        rt.lightHelper = helperMesh;
        rt.fxKey = fxName.toLowerCase();
        rt.disposables.push(helperGeo, helperMat);
        createGtaFxRuntime(fxName, actor.id)
          .then((fx) => {
            const rtNow = actorRuntimesRef.current.get(actor.id);
            if (!fx) {
              notify("err", `Efeito "${fxName}" não existe no effects.fxp do jogo.`);
              return;
            }
            if (cancelled || rtNow !== rt) {
              fx.dispose();
              return;
            }
            rt.fxRuntime = fx;
            actorsRoot.add(fx.root);
            rt.disposables.push({
              dispose: () => {
                fx.root.removeFromParent();
                fx.dispose();
              },
            });
          })
          .catch((e) => notify("err", `Falha ao carregar o efeito "${fxName}": ${String(e)}`));
        if (selectedActorIdRef.current === actor.id && !movieCamModeRef.current) {
          transformRef.current?.attach(wrapper);
        }
        continue;
      }

      if (actor.kind === "light") {
        const pl = new THREE.PointLight(
          actor.lightColor ?? "#ffdca8",
          actor.lightIntensity ?? 8,
          actor.lightDistance ?? 35,
          1.4
        );
        const bulbGeo = new THREE.SphereGeometry(0.28, 12, 12);
        const bulbMat = new THREE.MeshBasicMaterial({ color: actor.lightColor ?? "#ffdca8" });
        const bulb = new THREE.Mesh(bulbGeo, bulbMat);
        wrapper.add(pl, bulb);
        rt.pointLight = pl;
        rt.lightHelper = bulb;
        rt.disposables.push(bulbGeo, bulbMat);
        if (selectedActorIdRef.current === actor.id && !movieCamModeRef.current) {
          transformRef.current?.attach(wrapper);
        }
        continue;
      }

      // Special composite GPU-skinned loader for CJ (Carl Johnson — modular player.img wardrobe!)
      if (isCjActor(actor)) {
        const outfit: DirectorCjOutfit = {
          ...DEFAULT_CJ_OUTFIT,
          ...(actor.cjOutfit ?? {}),
        };
        const headPart = outfit.head ?? { dff: "head", txd: "player_face" };
        const partSpecs: Array<{
          dff: string;
          txd: string;
          baseSkinDff?: string;
          baseSkinTxd?: string;
        }> = outfit.special
          ? [
              { dff: outfit.special.dff, txd: outfit.special.txd },
              {
                dff: headPart.dff,
                txd: headPart.txd,
                baseSkinDff: "head",
                baseSkinTxd: "player_face",
              },
            ]
          : [
              {
                dff: outfit.torso?.dff ?? "torso",
                txd: outfit.torso?.txd ?? "player_torso",
                baseSkinDff: "torso",
                baseSkinTxd: "player_torso",
              },
              {
                dff: headPart.dff,
                txd: headPart.txd,
                baseSkinDff: "head",
                baseSkinTxd: "player_face",
              },
              { dff: "hands", txd: "hands" },
              {
                dff: outfit.legs?.dff ?? "legs",
                txd: outfit.legs?.txd ?? "player_legs",
                baseSkinDff: "legs",
                baseSkinTxd: "player_legs",
              },
              {
                dff: outfit.feet?.dff ?? "feet",
                txd: outfit.feet?.txd ?? "feet",
                baseSkinDff: "feet",
                baseSkinTxd: "player_feet",
              },
              ...(outfit.necklace ? [{ dff: outfit.necklace.dff, txd: outfit.necklace.txd }] : []),
              ...(outfit.watch ? [{ dff: outfit.watch.dff, txd: outfit.watch.txd }] : []),
              ...(outfit.glasses ? [{ dff: outfit.glasses.dff, txd: outfit.glasses.txd }] : []),
              ...(outfit.hat ? [{ dff: outfit.hat.dff, txd: outfit.hat.txd }] : []),
            ];

        const fetchPart = (dff: string, txd: string) =>
          actor.assetSource === "modloader"
            ? regionApi.getModelPreviewHd({
                modelName: dff.toLowerCase(),
                txdName: txd.toLowerCase(),
                assetSource: "modloader",
                modFolder: actor.modFolder ?? null,
              })
            : regionApi.getModelPreview(dff.toLowerCase(), txd.toLowerCase(), "player.img");

        Promise.all(
          partSpecs.map(async (sp) => {
            const bundle = await fetchPart(sp.dff, sp.txd).catch(() => null);
            if (!bundle?.clump) return null;
            let baseSkinTexture = null;
            if (
              sp.baseSkinDff &&
              sp.baseSkinTxd &&
              sp.txd.toLowerCase() !== sp.baseSkinTxd.toLowerCase()
            ) {
              const skinBundle = await fetchPart(sp.baseSkinDff, sp.baseSkinTxd).catch(() => null);
              if (skinBundle && skinBundle.textures.size > 0) {
                // player_torso/legs.txd list the `_ripped` and `_fat` variants first: take the normal skin.
                const part = (Object.keys(CJ_BASE_SKIN) as CjSkinPart[]).find(
                  (k) => CJ_BASE_SKIN[k].txd === sp.baseSkinTxd?.toLowerCase(),
                );
                baseSkinTexture = part
                  ? pickCjBaseSkin(skinBundle.textures, part)
                  : (skinBundle.textures.values().next().value ?? null);
              }
            }
            return {
              clump: bundle.clump,
              textures: bundle.textures,
              baseSkinTexture,
            } as CompositePedPartInput;
          }),
        )
          .then((loaded) => {
            if (cancelled) return;
            const liveRt = actorRuntimesRef.current.get(actor.id);
            if (!liveRt || liveRt !== rt) return;
            const validParts = loaded.filter((p): p is CompositePedPartInput => p !== null);
            if (validParts.length === 0) return;

            const rig = buildCompositePedRig(validParts, false);
            rig.skeletonLines.visible = false;
            wrapper.add(rig.root);
            liveRt.rig = rig;
            liveRt.disposables.push(...rig.disposables);

            if (actor.weaponModel) {
              const wm = actor.weaponModel.toLowerCase();
              const wt = (actor.weaponTxd || actor.weaponModel).toLowerCase();
              liveRt.weaponKey = `${wm}|${wt}`;
              regionApi
                .getModelPreview(wm, wt)
                .then((wb) => {
                  if (cancelled || !wb?.clump || !liveRt.rig) return;
                  const builtW = buildDffSceneGraph(wb.clump, wb.textures, {
                    lightingMode: "studio",
                    nightBlend: 0.85,
                    wireframe: false,
                    backfaceCulling: false,
                    show2dfx: false,
                    hiddenAtomics: new Set(),
                  });
                  liveRt.weaponDisposables.push(...builtW.disposables);
                  liveRt.rig.weaponSlot.add(builtW.root);
                })
                .catch(() => {});
            }

            if (selectedActorIdRef.current === actor.id && !movieCamModeRef.current) {
              transformRef.current?.attach(wrapper);
            }
          })
          .catch(() => {});
        continue;
      }

      // Load 3D DFF+TXD via regionApi (Original game IMG or ModLoader override!)
      const previewPromise =
        actor.assetSource === "modloader"
          ? regionApi.getModelPreviewHd({
              modelName: actor.modelName.toLowerCase(),
              txdName: (actor.txdName || actor.modelName).toLowerCase(),
              assetSource: "modloader",
              modFolder: actor.modFolder ?? null,
            })
          : regionApi.getModelPreview(actor.modelName.toLowerCase(), actor.txdName.toLowerCase());

      previewPromise
        .then((bundle) => {
          if (cancelled || !bundle?.clump) return;
          const liveRt = actorRuntimesRef.current.get(actor.id);
          if (!liveRt || liveRt !== rt) return;

          if (actor.kind === "ped") {
            const rig = buildPedRig(bundle.clump, bundle.textures, false);
            rig.skeletonLines.visible = false;
            wrapper.add(rig.root);
            liveRt.rig = rig;
            liveRt.disposables.push(...rig.disposables);

            // Attach weapon if pre-configured (e.g. when loading saved scene)
            if (actor.weaponModel) {
              const wm = actor.weaponModel.toLowerCase();
              const wt = (actor.weaponTxd || actor.weaponModel).toLowerCase();
              liveRt.weaponKey = `${wm}|${wt}`;
              regionApi
                .getModelPreview(wm, wt)
                .then((wb) => {
                  if (cancelled || !wb?.clump || !liveRt.rig) return;
                  const builtW = buildDffSceneGraph(wb.clump, wb.textures, {
                    lightingMode: "studio",
                    nightBlend: 0.85,
                    wireframe: false,
                    backfaceCulling: false,
                    show2dfx: false,
                    hiddenAtomics: new Set(),
                  });
                  liveRt.weaponDisposables.push(...builtW.disposables);
                  liveRt.rig.weaponSlot.add(builtW.root);
                })
                .catch(() => {});
            }
          } else {
            const hiddenAtomics = new Set<number>();
            if (actor.kind === "vehicle") {
              for (const a of bundle.clump.atomics) {
                const fn = (bundle.clump.frames[a.frame_index]?.name ?? "").toLowerCase();
                if (fn.includes("_dam") || fn.includes("_vlo")) hiddenAtomics.add(a.index);
              }
            }
            const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
              lightingMode: "studio",
              nightBlend: 0.85,
              wireframe: false,
              backfaceCulling: false,
              show2dfx: false,
              hiddenAtomics,
              vehicleColors:
                actor.kind === "vehicle"
                  ? {
                      color1: hexToRgbTuple(actor.color1),
                      color2: hexToRgbTuple(actor.color2),
                    }
                  : undefined,
            });
            wrapper.add(built.root);
            liveRt.disposables.push(...built.disposables);

            if (actor.kind === "vehicle") {
              built.root.traverse((node) => {
                if (/^wheel_/i.test(node.name)) liveRt.wheelNodes.push(node);
              });
              // Add optional front headlights (+Y is forward in GTA Z-up!)
              for (const lx of [-0.72, 0.72]) {
                const spot = new THREE.SpotLight(0xfff4d6, 18, 42, Math.PI * 0.28, 0.45, 1.3);
                spot.position.set(lx, 2.0, 0.55);
                const tgt = new THREE.Object3D();
                tgt.position.set(lx, 18, -0.3);
                wrapper.add(spot, tgt);
                spot.target = tgt;
                spot.visible = Boolean(actor.headlightsOn);
                liveRt.headlights.push(spot);
              }
            }
          }

          if (selectedActorIdRef.current === actor.id && !movieCamModeRef.current) {
            transformRef.current?.attach(wrapper);
          }
        })
        .catch(() => {});
    }

    return () => {
      cancelled = true;
    };
  }, [actors]);

  // === Rebuild Gold Camera Spline Path Visualizer whenever cameraKeyframes change ===
  useEffect(() => {
    const grp = cameraPathGroupRef.current;
    if (!grp) return;
    while (grp.children.length > 0) {
      const ch = grp.children[0]!;
      grp.remove(ch);
      if (ch instanceof THREE.Line || ch instanceof THREE.Mesh) {
        ch.geometry.dispose();
        if (Array.isArray(ch.material)) ch.material.forEach((m) => m.dispose());
        else ch.material.dispose();
      }
    }

    const sorted = [...cameraKeyframes].sort((a, b) => a.time - b.time);
    for (const kf of sorted) {
      const cone = new THREE.Mesh(
        new THREE.ConeGeometry(0.35, 0.75, 4),
        new THREE.MeshBasicMaterial({
          color: kf.id === selectedCamKfId ? 0xfef08a : 0xf59e0b,
          wireframe: true,
        })
      );
      cone.position.set(kf.pos[0], kf.pos[1], kf.pos[2]);
      cone.lookAt(kf.target[0], kf.target[1], kf.target[2]);
      grp.add(cone);
    }

    if (sorted.length >= 2) {
      const pts: THREE.Vector3[] = [];
      const steps = Math.min(180, sorted.length * 24);
      const tStart = sorted[0]!.time;
      const tEnd = sorted[sorted.length - 1]!.time;
      for (let i = 0; i <= steps; i++) {
        const sampleT = tStart + ((tEnd - tStart) * i) / steps;
        const evalP = evaluateCameraAtTime(sorted, sampleT, actorsRef.current);
        if (evalP) pts.push(evalP.pos);
      }
      if (pts.length >= 2) {
        const lineGeo = new THREE.BufferGeometry().setFromPoints(pts);
        const lineMat = new THREE.LineBasicMaterial({ color: 0xf59e0b });
        grp.add(new THREE.Line(lineGeo, lineMat));
      }
    }
  }, [cameraKeyframes, selectedCamKfId]);

  const beginNativeExportRender = (width: number, height: number) => {
    const renderer = rendererRef.current;
    const camera = cameraRef.current;
    if (!renderer || !camera) return;
    exportRenderActiveRef.current = true;
    renderer.setPixelRatio(1);
    renderer.setSize(width, height, false);
    camera.aspect = width / Math.max(1, height);
    camera.updateProjectionMatrix();
  };

  const endNativeExportRender = () => {
    exportRenderActiveRef.current = false;
    const renderer = rendererRef.current;
    const camera = cameraRef.current;
    const el = containerRef.current;
    if (!renderer || !camera || !el) return;
    const w = el.clientWidth || 960;
    const h = el.clientHeight || 540;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(w, h, false);
    camera.aspect = w / Math.max(1, h);
    camera.updateProjectionMatrix();
  };

  /**
   * Where every actor lands in the output frame at the current timeline position, measured with the
   * movie camera at the export aspect: on-screen box (0..1, y down), how much of it is inside the
   * visible frame, which edges cut it, and whether map geometry blocks the line of sight.
   */
  const measureFraming = (t: number, fmt: DirectorVideoFormat) => {
    const camera = cameraRef.current;
    const mapRoot = mapRootRef.current;
    if (!camera) throw new Error("Viewport 3D do Modo Diretor não inicializado.");
    const outSize = getDirectorExportSize(fmt, "720p");
    const letterboxOn = letterboxRef.current && fmt !== "vertical";
    const band = letterboxOn ? 0.115 : 0;
    beginNativeExportRender(outSize.width, outSize.height);
    try {
      camera.updateMatrixWorld(true);
      actorsRootRef.current?.updateMatrixWorld(true);
      const box = new THREE.Box3();
      const meshBox = new THREE.Box3();
      const corner = new THREE.Vector3();
      const center = new THREE.Vector3();
      const ray = new THREE.Raycaster();
      const occluders = mapRoot ? [mapRoot] : [];
      const toGta = (v: THREE.Vector3) => [+v.x.toFixed(2), +(-v.z).toFixed(2), +v.y.toFixed(2)];
      const actorsOut = actorsRef.current.map((actor) => {
        const rt = actorRuntimesRef.current.get(actor.id);
        const base = { id: actor.id, name: actor.name, kind: actor.kind };
        if (!rt) return { ...base, status: "not_loaded" };
        if (!rt.wrapper.visible) return { ...base, status: "hidden" };
        // Only rendered meshes count: rig helpers (skeleton lines, light gizmos) stay hidden and
        // may sit far from the actor, e.g. at the origin for an actor moved by an attachment.
        box.makeEmpty();
        const visibleChain = (o: THREE.Object3D | null): boolean => !o || (o.visible && visibleChain(o.parent));
        rt.wrapper.traverse((o) => {
          if ((o as THREE.Mesh).isMesh && visibleChain(o)) {
            meshBox.setFromObject(o, true);
            if (!meshBox.isEmpty()) box.union(meshBox);
          }
        });
        if (box.isEmpty()) {
          rt.wrapper.getWorldPosition(center);
          box.setFromCenterAndSize(center, new THREE.Vector3(0.6, 0.6, 0.6));
        }
        box.getCenter(center);
        let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity, inFront = 0;
        for (let i = 0; i < 8; i++) {
          corner.set(i & 1 ? box.max.x : box.min.x, i & 2 ? box.max.y : box.min.y, i & 4 ? box.max.z : box.min.z);
          const camSpace = corner.clone().applyMatrix4(camera.matrixWorldInverse);
          if (camSpace.z > -camera.near) continue;
          inFront++;
          corner.project(camera);
          const sx = (corner.x + 1) / 2;
          const sy = (1 - corner.y) / 2;
          minX = Math.min(minX, sx); maxX = Math.max(maxX, sx);
          minY = Math.min(minY, sy); maxY = Math.max(maxY, sy);
        }
        const distance = +camera.position.distanceTo(center).toFixed(2);
        if (inFront === 0) return { ...base, status: "behind_camera", distance_m: distance };
        const area = Math.max(1e-9, (maxX - minX) * (maxY - minY));
        const ix = Math.max(0, Math.min(maxX, 1) - Math.max(minX, 0));
        const iy = Math.max(0, Math.min(maxY, 1 - band) - Math.max(minY, band));
        const insideFraction = Math.min(1, (ix * iy) / area);
        const cut = {
          left: minX < 0,
          right: maxX > 1,
          top: minY < band,
          bottom: maxY > 1 - band,
          behind_camera: inFront < 8,
        };
        // Line of sight from the camera to the box centre and to its top (head for peds).
        const samples = [center.clone(), new THREE.Vector3(center.x, box.max.y - 0.1, center.z)];
        let blocked = 0;
        let occluder: string | null = null;
        for (const target of samples) {
          const dir = target.clone().sub(camera.position);
          const len = dir.length();
          ray.set(camera.position, dir.normalize());
          ray.far = Math.max(0, len - 0.4);
          // Raycasting ignores `visible`; skip hidden meshes (LODs, toggled layers).
          const shown = (o: THREE.Object3D | null): boolean => !o || (o.visible && shown(o.parent));
          const hit =
            occluders.length > 0
              ? ray.intersectObjects(occluders, true).find((h) => shown(h.object))
              : undefined;
          if (hit) {
            blocked++;
            occluder = occluder ?? (hit.object.name || hit.object.parent?.name || "mapa");
          }
        }
        const occlusion = blocked / samples.length;
        const status =
          insideFraction <= 0.02
            ? "out_of_frame"
            : occlusion >= 1
              ? "occluded"
              : insideFraction < 0.9
                ? "partly_out_of_frame"
                : occlusion > 0
                  ? "partly_occluded"
                  : "ok";
        return {
          ...base,
          status,
          screen_box: [minX, minY, maxX, maxY].map((v) => +v.toFixed(3)),
          inside_fraction: +insideFraction.toFixed(3),
          height_fraction: +Math.max(0, Math.min(maxY, 1 - band) - Math.max(minY, band)).toFixed(3),
          cut,
          occlusion: +occlusion.toFixed(2),
          occluder,
          distance_m: distance,
          world_center_gta: toGta(center),
        };
      });
      const target = new THREE.Vector3();
      camera.getWorldDirection(target);
      return {
        time: t,
        frame: { width: outSize.width, height: outSize.height, letterbox_band: band },
        camera: {
          pos_gta: toGta(camera.position),
          look_dir_gta: [+target.x.toFixed(3), +(-target.z).toFixed(3), +target.y.toFixed(3)],
          fov: +camera.fov.toFixed(1),
        },
        subtitle: getActiveSubtitle(subtitlesRef.current, t)?.text ?? null,
        actors: actorsOut,
      };
    } finally {
      endNativeExportRender();
    }
  };

  // === Export Native Full HD PNG Photo (1920x1080 H or 1080x1920 V, with Letterbox + Vignette + GTA Subtitles!) ===
  const handleExportPng = async () => {
    const renderer = rendererRef.current;
    const scene = threeSceneRef.current;
    const camera = cameraRef.current;
    if (!renderer || !scene || !camera) return;
    try {
      const dest = await save({
        title: "Exportar Foto Cinematográfica Full HD (PNG)",
        defaultPath: `${sceneTitle.replace(/[^a-zA-Z0-9_-]/g, "_") || "cena"}.png`,
        filters: [{ name: "PNG Image", extensions: ["png"] }],
      });
      if (!dest) return;

      const outSize = getDirectorExportSize(videoFormat, exportResolution);
      const outCanvas = document.createElement("canvas");
      outCanvas.width = outSize.width;
      outCanvas.height = outSize.height;
      const ctx = outCanvas.getContext("2d");
      if (!ctx) return;

      beginNativeExportRender(outSize.width, outSize.height);
      try {
        renderer.render(scene, camera);
        compositeCinemaFrame(ctx, renderer.domElement, {
          letterbox,
          vignette,
          subtitle: getActiveSubtitle(subtitles, timeRef.current),
          videoFormat,
        });
      } finally {
        endNativeExportRender();
      }

      const blob = await new Promise<Blob | null>((resolve) =>
        outCanvas.toBlob((b) => resolve(b), "image/png")
      );
      if (!blob) throw new Error("Falha ao codificar imagem PNG.");
      const bytes = new Uint8Array(await blob.arrayBuffer());
      await ifpApi.directorWriteBytes(dest, bytes);
      notify("ok", `Foto PNG (${outSize.width}×${outSize.height}) salva em ${dest}!`);
    } catch (e) {
      notify("err", `Erro ao exportar PNG: ${e}`);
    }
  };

  const pickBestRecorderMime = (preferMp4: boolean): string => {
    const candidates = preferMp4
      ? [
          "video/mp4;codecs=avc1.640028",
          "video/mp4;codecs=avc1.4D4028",
          "video/mp4;codecs=avc1.42E01E",
          "video/mp4;codecs=avc1",
          "video/mp4",
          "video/webm;codecs=vp9",
          "video/webm;codecs=h264",
          "video/webm",
        ]
      : ["video/webm;codecs=vp9", "video/webm;codecs=vp8", "video/webm", "video/mp4"];
    for (const c of candidates) {
      if (MediaRecorder.isTypeSupported(c)) return c;
    }
    return "video/webm";
  };

  // === Record Native Full HD 60fps MP4 (H.264 default) or WebM Video directly from the 3D Cinema Viewport ===
  const handleToggleRecordVideo = async () => {
    if (recording) {
      if (mediaRecorderRef.current && mediaRecorderRef.current.state === "recording") {
        mediaRecorderRef.current.stop();
      }
      return;
    }

    const renderer = rendererRef.current;
    if (!renderer) return;

    // Render WebGL natively at Full HD (1920x1080 H or 1080x1920 V) — independent of window size!
    const outSize = getDirectorExportSize(videoFormat, exportResolution);
    const recCanvas = document.createElement("canvas");
    recCanvas.width = outSize.width;
    recCanvas.height = outSize.height;
    const recCtx = recCanvas.getContext("2d");
    if (!recCtx) {
      notify("err", "Não foi possível criar canvas de gravação.");
      return;
    }

    beginNativeExportRender(outSize.width, outSize.height);
    recordCanvasRef.current = recCanvas;
    recordCtxRef.current = recCtx;
    recordChunksRef.current = [];

    const stream = recCanvas.captureStream(60);
    const mimeType = pickBestRecorderMime(true);

    const mr = new MediaRecorder(stream, {
      mimeType,
      videoBitsPerSecond: 16_000_000,
    });

    mr.ondataavailable = (ev) => {
      if (ev.data.size > 0) recordChunksRef.current.push(ev.data);
    };

    mr.onstop = async () => {
      recordingRef.current = false;
      setRecording(false);
      playingRef.current = false;
      setPlaying(false);
      endNativeExportRender();
      const blob = new Blob(recordChunksRef.current, { type: mimeType });
      recordChunksRef.current = [];
      if (blob.size === 0) return;
      try {
        const destRaw = await save({
          title: "Salvar Vídeo Cinematográfico Full HD (.mp4 / .webm)",
          defaultPath: `${sceneTitle.replace(/[^a-zA-Z0-9_-]/g, "_") || "filme_gta"}.mp4`,
          filters: [
            { name: "MP4 Video (H.264 — Padrão)", extensions: ["mp4"] },
            { name: "WebM Video (VP9)", extensions: ["webm"] },
          ],
        });
        if (!destRaw) {
          notify("ok", "Gravação cancelada pelo usuário.");
          return;
        }
        const lowerDest = destRaw.toLowerCase();
        const finalPath =
          lowerDest.endsWith(".mp4") || lowerDest.endsWith(".webm") ? destRaw : `${destRaw}.mp4`;
        const tmpPath = `${finalPath}.gta_tmp_rec`;
        notify("ok", `Finalizando vídeo ${outSize.width}×${outSize.height} ${finalPath.toLowerCase().endsWith(".webm") ? "WebM" : "MP4 (H.264)"}...`);
        const bytes = new Uint8Array(await blob.arrayBuffer());
        await ifpApi.directorWriteBytes(tmpPath, bytes);
        const fin = await ifpApi.directorFinalizeVideo(tmpPath, finalPath, mimeType);
        notify(
          "ok",
          `Vídeo ${fin.format.toUpperCase()} (${outSize.width}×${outSize.height}) salvo (${(fin.file_size_bytes / (1024 * 1024)).toFixed(1)} MB) em ${fin.output_path}!`
        );
      } catch (e) {
        notify("err", `Erro ao salvar vídeo: ${e}`);
      }
    };

    mediaRecorderRef.current = mr;
    if (cameraKeyframes.length > 0) {
      setMovieCamMode(true);
      movieCamModeRef.current = true;
    }
    setCurrentTime(0);
    setRecording(true);
    await startRecordingClock(mr, recordClockRefs, () => setPlaying(true));
    const fmtLabel = videoFormat === "vertical" ? "Vertical 9:16" : "Horizontal 16:9";
    notify(
      "ok",
      `🔴 Gravando vídeo ${fmtLabel} (${outSize.width}×${outSize.height}, ${duration}s a 60fps)... Clique em Parar ou aguarde o fim da timeline.`
    );
  };

  // === Save & Open Scene Project (.gtascene.json) ===
  const handleSaveProject = async () => {
    try {
      const dest = await save({
        title: "Salvar Projeto de Cena (Modo Diretor)",
        defaultPath: `${sceneTitle.replace(/[^a-zA-Z0-9_-]/g, "_") || "minha_cena"}.gtascene.json`,
        filters: [{ name: "GTA Studio Scene", extensions: ["json"] }],
      });
      if (!dest) return;
      const proj: DirectorSceneProject = {
        version: 1,
        title: sceneTitle,
        loadedRegions,
        duration,
        videoFormat,
        timeHours,
        weatherId: selectedWeatherId,
        letterbox,
        vignette,
        actors,
        cameraKeyframes,
        subtitles,
      };
      const bytes = new TextEncoder().encode(JSON.stringify(proj, null, 2));
      await ifpApi.directorWriteBytes(dest, bytes);
      notify("ok", `Projeto de cena salvo em ${dest}!`);
    } catch (e) {
      notify("err", `Erro ao salvar projeto: ${e}`);
    }
  };

  const handleOpenProject = async () => {
    try {
      const picked = await open({
        title: "Abrir Projeto de Cena (.gtascene.json)",
        multiple: false,
        filters: [{ name: "GTA Studio Scene", extensions: ["json"] }],
      });
      if (!picked || typeof picked !== "string") return;
      const raw = await ifpApi.directorReadText(picked);
      const parsed = JSON.parse(raw) as DirectorSceneProject;
      // Hand- or agent-written scenes use `ifpName` shorthand and may omit fields the viewport reads.
      const { scene: normalized, report: normReport } = normalizeDirectorScene(
        parsed,
        catalog?.ifp_entries ?? [],
        knownRegionIds
      );
      const proj = { ...parsed, ...normalized } as DirectorSceneProject;
      if (normReport.problems.length > 0) {
        notify("err", `Projeto aberto com pendências: ${normReport.problems.slice(0, 4).join("; ")}`);
      }
      setSceneTitle(proj.title || "Cena Importada");
      setDuration(proj.duration || 15);
      setVideoFormat(proj.videoFormat === "vertical" ? "vertical" : "horizontal");
      setTimeHours(proj.timeHours ?? 17.5);
      setSelectedWeatherId(proj.weatherId ?? null);
      setLetterbox(proj.letterbox ?? true);
      setVignette(proj.vignette ?? true);
      setActors(proj.actors ?? []);
      setCameraKeyframes(proj.cameraKeyframes ?? []);
      setSubtitles(proj.subtitles ?? []);
      setSelectedActorId(null);
      timeRef.current = 0;
      setCurrentTime(0);
      if (proj.loadedRegions && proj.loadedRegions.length > 0 && filesCatalog) {
        await handleLoadRegions(proj.loadedRegions);
      }
      notify(
        "ok",
        `Cena "${proj.title}" carregada (${(proj.actors ?? []).length} atores${normReport.fixes.length > 0 ? `, ${normReport.fixes.length} ajuste(s) automático(s)` : ""})!`
      );
    } catch (e) {
      notify("err", `Erro ao abrir projeto: ${e}`);
    }
  };

  // === MCP Autonomous AI Director Bridge Executor (127.0.0.1:47892) ===
  useEffect(() => {
    if (!bridgeQueue || bridgeQueue.length === 0) return;
    const req = bridgeQueue.find((r) => !handledBridgeIdsRef.current.has(r.id));
    if (!req) return;
    handledBridgeIdsRef.current.add(req.id);
    onConsumeBridgeReq?.(req.id);

    const runBridgeCmd = async () => {
      try {
        if (req.command === "status") {
          await ifpApi.directorBridgeReply(req.id, true, {
            ready: true,
            title: sceneTitle,
            loaded_regions: loadedRegionsRef.current,
            mesh_progress: meshProgressRef.current,
            duration: durationRef.current,
            video_format: videoFormatRef.current,
            video_aspect_ratio: videoFormatRef.current === "vertical" ? "9:16" : "16:9",
            current_time: timeRef.current,
            actors: actorsRef.current.map((a) => ({
              id: a.id,
              name: a.name,
              kind: a.kind,
              modelName: a.modelName,
              pos: a.pos,
              rotZ: a.rotZ,
              animName: a.animName,
              attachment: a.attachment ?? null,
              effectType: a.effectType ?? null,
              effectStartTime: a.effectStartTime ?? null,
              effectEndTime: a.effectEndTime ?? null,
              assetSource: a.assetSource ?? "original",
              modFolder: a.modFolder ?? null,
              cjOutfit: isCjActor(a) ? (a.cjOutfit ?? DEFAULT_CJ_OUTFIT) : null,
              keyframes_count: a.keyframes.length,
            })),
            camera_keyframes_count: cameraKeyframesRef.current.length,
            subtitles_count: subtitlesRef.current.length,
          });
          return;
        }

        if (req.command === "load_scene") {
          const { scene: p, report: loadReport } = normalizeDirectorScene(
            req.payload as unknown as Partial<DirectorSceneProject>,
            ifpEntriesRef.current,
            knownRegionIdsRef.current
          );
          setAiDirectorBanner(`🎬 IA montando cena: "${p.title ?? "Cena IA"}"...`);
          if (p.title) setSceneTitle(p.title);
          if (typeof p.duration === "number") {
            const clampedDur = Math.max(3, Math.min(600, p.duration));
            setDuration(clampedDur);
            durationRef.current = clampedDur;
          }
          const rawLoadFmt = p.videoFormat ?? (req.payload as Record<string, unknown>).video_format;
          if (rawLoadFmt === "vertical" || rawLoadFmt === "horizontal") {
            setVideoFormat(rawLoadFmt);
            videoFormatRef.current = rawLoadFmt;
          }
          if (typeof p.timeHours === "number") {
            timecycSnapRef.current = true;
            setTimeHours(p.timeHours);
          }
          if (p.weatherId !== undefined) {
            timecycSnapRef.current = true;
            setSelectedWeatherId(p.weatherId);
          }
          if (typeof p.letterbox === "boolean") setLetterbox(p.letterbox);
          if (typeof p.vignette === "boolean") setVignette(p.vignette);
          if (Array.isArray(p.actors)) setActors(p.actors);
          if (Array.isArray(p.cameraKeyframes)) setCameraKeyframes(p.cameraKeyframes);
          if (Array.isArray(p.subtitles)) setSubtitles(p.subtitles);
          setSelectedActorId(null);
          timeRef.current = 0;
          setCurrentTime(0);

          let regionsLoaded: string[] | null = null;
          if (Array.isArray(p.loadedRegions) && p.loadedRegions.length > 0) {
            regionsLoaded = await handleLoadRegions(p.loadedRegions);
          }
          // Wait briefly for actor/map meshes to settle
          await new Promise((r) => setTimeout(r, 900));
          setAiDirectorBanner(null);
          await ifpApi.directorBridgeReply(req.id, true, {
            loaded: true,
            title: p.title ?? "Cena IA",
            duration: durationRef.current,
            video_format: videoFormatRef.current,
            loaded_regions: regionsLoaded ?? [],
            regions_failed:
              Array.isArray(p.loadedRegions) && p.loadedRegions.length > 0 && !regionsLoaded
                ? p.loadedRegions
                : [],
            viewport_fixes: loadReport.fixes,
            viewport_problems: loadReport.problems,
            actors_count: (p.actors ?? []).length,
            camera_keyframes_count: (p.cameraKeyframes ?? []).length,
          });
          return;
        }

        if (req.command === "patch_scene") {
          const p = req.payload as Record<string, unknown>;
          if (typeof p.title === "string") setSceneTitle(p.title);
          if (typeof p.duration === "number") {
            const clampedDur = Math.max(3, Math.min(600, p.duration));
            setDuration(clampedDur);
            durationRef.current = clampedDur;
          }
          const rawPatchFmt = p.videoFormat ?? p.video_format;
          if (rawPatchFmt === "vertical" || rawPatchFmt === "horizontal") {
            setVideoFormat(rawPatchFmt);
            videoFormatRef.current = rawPatchFmt;
          }
          if (typeof p.timeHours === "number") {
            timecycSnapRef.current = true;
            setTimeHours(p.timeHours);
          }
          if (p.weatherId !== undefined) {
            timecycSnapRef.current = true;
            setSelectedWeatherId(p.weatherId as number | null);
          }
          if (typeof p.letterbox === "boolean") setLetterbox(p.letterbox);
          if (typeof p.vignette === "boolean") setVignette(p.vignette);
          const patchReport = { fixes: [] as string[], problems: [] as string[] };
          const entries = ifpEntriesRef.current;
          if (Array.isArray(p.actors)) {
            setActors((p.actors as DirectorActor[]).map((a) => normalizeDirectorActor(a, entries, patchReport)));
          }
          if (Array.isArray(p.upsertActors)) {
            const upserts = p.upsertActors as DirectorActor[];
            // Merge into the live cast first, then normalize the merged actor (resolves ifpName,
            // fills fields a brand-new actor did not send).
            const merged = new Map(actorsRef.current.map((a) => [a.id, a]));
            for (const u of upserts) {
              const old = merged.get(u.id);
              const next =
                old && u.cjOutfit && old.cjOutfit
                  ? { ...old, ...u, cjOutfit: { ...old.cjOutfit, ...u.cjOutfit } }
                  : old
                    ? { ...old, ...u }
                    : u;
              merged.set(u.id, normalizeDirectorActor(next, entries, patchReport));
            }
            setActors((prev) => {
              const map = new Map(prev.map((a) => [a.id, a]));
              for (const u of upserts) {
                const m = merged.get(u.id);
                if (m) map.set(u.id, m);
              }
              return Array.from(map.values());
            });
          }
          if (Array.isArray(p.removeActorIds)) {
            const rem = new Set(p.removeActorIds as string[]);
            setActors((prev) => prev.filter((a) => !rem.has(a.id)));
          }
          if (Array.isArray(p.cameraKeyframes)) {
            setCameraKeyframes(p.cameraKeyframes as CameraKeyframe[]);
          }
          if (Array.isArray(p.subtitles)) {
            setSubtitles(p.subtitles as DirectorSubtitle[]);
          }
          await new Promise((r) => setTimeout(r, 350));
          await ifpApi.directorBridgeReply(req.id, true, {
            patched: true,
            viewport_fixes: patchReport.fixes,
            viewport_problems: patchReport.problems,
          });
          return;
        }

        if (req.command === "check_framing") {
          const times: number[] = Array.isArray(req.payload.times)
            ? (req.payload.times as unknown[]).filter((v): v is number => typeof v === "number")
            : [typeof req.payload.time === "number" ? req.payload.time : timeRef.current];
          const fmt: DirectorVideoFormat =
            req.payload.video_format === "vertical" || req.payload.video_format === "horizontal"
              ? (req.payload.video_format as DirectorVideoFormat)
              : videoFormatRef.current;
          const prevMovie = movieCamModeRef.current;
          setAiDirectorBanner(`🎯 IA conferindo enquadramento em ${times.length} instante(s)...`);
          setMovieCamMode(true);
          movieCamModeRef.current = true;
          const reports = [];
          try {
            for (const t of times) {
              timeRef.current = t;
              setCurrentTime(t);
              await new Promise((r) => setTimeout(r, 220));
              reports.push(measureFraming(t, fmt));
            }
          } finally {
            setMovieCamMode(prevMovie);
            movieCamModeRef.current = prevMovie;
            setAiDirectorBanner(null);
          }
          await ifpApi.directorBridgeReply(req.id, true, {
            video_format: fmt,
            camera_keyframes: cameraKeyframesRef.current.length,
            frames: reports,
          });
          return;
        }

        if (req.command === "capture_frame") {
          const t = typeof req.payload.time === "number" ? req.payload.time : timeRef.current;
          const useMovie = req.payload.use_movie_cam !== false;
          const capFmt: DirectorVideoFormat =
            req.payload.video_format === "vertical" || req.payload.video_format === "horizontal"
              ? (req.payload.video_format as DirectorVideoFormat)
              : videoFormatRef.current;
          const prevMovie = movieCamModeRef.current;
          setAiDirectorBanner(
            `📸 IA inspecionando frame ${capFmt === "vertical" ? "9:16" : "16:9"} em ${formatTimelineSec(t)}...`
          );
          timeRef.current = t;
          setCurrentTime(t);
          if (useMovie) {
            setMovieCamMode(true);
            movieCamModeRef.current = true;
          }
          // Allow 3 animation frames for Three.js + IFP skinning + camera to settle
          await new Promise((r) => setTimeout(r, 220));
          const renderer = rendererRef.current;
          const scene = threeSceneRef.current;
          const camera = cameraRef.current;
          if (!renderer || !scene || !camera) {
            throw new Error("Viewport 3D do Modo Diretor não inicializado.");
          }
          // Render natively in crisp 720p (1280x720 H or 720x1280 V) for AI visual review — independent of window size!
          const outSize = getDirectorExportSize(capFmt, "720p");
          const outCanvas = document.createElement("canvas");
          outCanvas.width = outSize.width;
          outCanvas.height = outSize.height;
          const ctx = outCanvas.getContext("2d");
          if (!ctx) throw new Error("Canvas 2D indisponível.");

          beginNativeExportRender(outSize.width, outSize.height);
          try {
            renderer.render(scene, camera);
            compositeCinemaFrame(ctx, renderer.domElement, {
              letterbox: letterboxRef.current,
              vignette: vignetteRef.current,
              subtitle: getActiveSubtitle(subtitlesRef.current, t),
              videoFormat: capFmt,
            });
          } finally {
            endNativeExportRender();
          }
          const dataUrl = outCanvas.toDataURL("image/png");
          const pngBase64 = dataUrl.split(",")[1] ?? "";
          setMovieCamMode(prevMovie);
          movieCamModeRef.current = prevMovie;
          setAiDirectorBanner(null);
          await ifpApi.directorBridgeReply(req.id, true, {
            png_base64: pngBase64,
            width: outCanvas.width,
            height: outCanvas.height,
            video_format: capFmt,
            loaded_regions: loadedRegionsRef.current,
            actors_count: actorsRef.current.length,
          });
          return;
        }

        if (req.command === "record_take") {
          const outPathRaw = String(req.payload.output_path ?? "").trim();
          if (!outPathRaw) throw new Error("`output_path` obrigatório para record_take.");
          const lowerOut = outPathRaw.toLowerCase();
          const outPath =
            lowerOut.endsWith(".mp4") || lowerOut.endsWith(".webm")
              ? outPathRaw
              : `${outPathRaw}.mp4`;
          const wantMp4 = !outPath.toLowerCase().endsWith(".webm");
          const dur =
            typeof req.payload.duration_override === "number"
              ? Math.max(3, Math.min(600, req.payload.duration_override))
              : durationRef.current;
          if (typeof req.payload.duration_override === "number") {
            setDuration(dur);
            durationRef.current = dur;
          }
          const recFmt: DirectorVideoFormat =
            req.payload.video_format === "vertical" || req.payload.video_format === "horizontal"
              ? (req.payload.video_format as DirectorVideoFormat)
              : videoFormatRef.current;
          if (req.payload.video_format === "vertical" || req.payload.video_format === "horizontal") {
            setVideoFormat(recFmt);
            videoFormatRef.current = recFmt;
          }
          const recRes: DirectorExportResolution =
            req.payload.resolution === "720p" ? "720p" : exportResolutionRef.current;

          // Native Full HD (1920x1080 H or 1080x1920 V) WebGL framebuffer — never limited by window size!
          const outSize = getDirectorExportSize(recFmt, recRes);
          setAiDirectorBanner(
            `🔴 IA gravando ${wantMp4 ? "MP4" : "WebM"} ${outSize.width}×${outSize.height} ${recFmt === "vertical" ? "Vertical 9:16" : "Horizontal 16:9"} (${dur}s a 60fps)...`
          );
          // Wait briefly if map meshes are still streaming (up to 6s)
          for (let i = 0; i < 12; i++) {
            const mp = meshProgressRef.current;
            if (mp.total === 0 || mp.loaded >= mp.total) break;
            await new Promise((r) => setTimeout(r, 500));
          }

          const renderer = rendererRef.current;
          if (!renderer) throw new Error("Viewport 3D indisponível.");
          const recCanvas = document.createElement("canvas");
          recCanvas.width = outSize.width;
          recCanvas.height = outSize.height;
          const recCtx = recCanvas.getContext("2d");
          if (!recCtx) throw new Error("Canvas de gravação indisponível.");

          if (req.payload.mode !== "realtime") {
            // Frame-exact: render every frame at t = i / fps and let FFmpeg encode it, so the
            // video never drops frames however long each frame takes to render.
            const fps =
              typeof req.payload.fps === "number" ? Math.max(12, Math.min(60, Math.round(req.payload.fps))) : 30;
            const totalFrames = Math.max(1, Math.round(dur * fps));
            const scene3 = threeSceneRef.current;
            const camera3 = cameraRef.current;
            if (!scene3 || !camera3) throw new Error("Viewport 3D do Modo Diretor não inicializado.");
            const prevMovie = movieCamModeRef.current;
            if (cameraKeyframesRef.current.length > 0) {
              setMovieCamMode(true);
              movieCamModeRef.current = true;
            }
            playingRef.current = false;
            setPlaying(false);
            const nextFrame = () => new Promise<void>((r) => requestAnimationFrame(() => r()));
            const started = performance.now();
            await ifpApi.directorFramesBegin(outPath, fps);
            beginNativeExportRender(outSize.width, outSize.height);
            let fin: Awaited<ReturnType<typeof ifpApi.directorFramesEnd>>;
            try {
              for (let i = 0; i < totalFrames; i++) {
                const t = Math.min(dur, i / fps);
                timeRef.current = t;
                // Two animation frames: the render loop evaluates actors, attachments and camera at t.
                await nextFrame();
                await nextFrame();
                renderer.render(scene3, camera3);
                compositeCinemaFrame(recCtx, renderer.domElement, {
                  letterbox: letterboxRef.current,
                  vignette: vignetteRef.current,
                  subtitle: getActiveSubtitle(subtitlesRef.current, t),
                  videoFormat: recFmt,
                });
                const blob = await new Promise<Blob | null>((r) => recCanvas.toBlob(r, "image/jpeg", 0.93));
                if (!blob) throw new Error(`Falha ao codificar o quadro ${i}.`);
                await ifpApi.directorFramesPush(new Uint8Array(await blob.arrayBuffer()));
                if (i % 10 === 0) {
                  setCurrentTime(t);
                  setAiDirectorBanner(
                    `🔴 Gravando quadro a quadro ${outSize.width}×${outSize.height} @ ${fps}fps — ${i + 1}/${totalFrames}`
                  );
                }
              }
              setAiDirectorBanner(`🎞️ Finalizando vídeo ${outSize.width}×${outSize.height}...`);
              fin = await ifpApi.directorFramesEnd(false);
            } catch (err) {
              await ifpApi.directorFramesEnd(true).catch(() => {});
              throw err;
            } finally {
              endNativeExportRender();
              setMovieCamMode(prevMovie);
              movieCamModeRef.current = prevMovie;
            }
            setAiDirectorBanner(null);
            notify("ok", `🎬 Take gravado quadro a quadro em ${fin.output_path ?? outPath}!`);
            await ifpApi.directorBridgeReply(req.id, true, {
              output_path: fin.output_path ?? outPath,
              format: fin.format ?? (wantMp4 ? "mp4" : "webm"),
              method: fin.method ?? "frame_exact_ffmpeg",
              mode: "frame_exact",
              fps,
              duration: dur,
              video_format: recFmt,
              width: outSize.width,
              height: outSize.height,
              file_size_bytes: fin.file_size_bytes ?? 0,
              frames_rendered: totalFrames,
              render_seconds: Math.round((performance.now() - started) / 100) / 10,
            });
            return;
          }

          beginNativeExportRender(outSize.width, outSize.height);
          recordCanvasRef.current = recCanvas;
          recordCtxRef.current = recCtx;
          recordChunksRef.current = [];
          const stream = recCanvas.captureStream(60);
          const mimeType = pickBestRecorderMime(wantMp4);
          const mr = new MediaRecorder(stream, { mimeType, videoBitsPerSecond: 16_000_000 });
          mr.ondataavailable = (ev) => {
            if (ev.data.size > 0) recordChunksRef.current.push(ev.data);
          };

          const finishedPromise = new Promise<Uint8Array>((resolve) => {
            mr.onstop = async () => {
              recordingRef.current = false;
              setRecording(false);
              playingRef.current = false;
              setPlaying(false);
              endNativeExportRender();
              const blob = new Blob(recordChunksRef.current, { type: mimeType });
              recordChunksRef.current = [];
              resolve(new Uint8Array(await blob.arrayBuffer()));
            };
          });

          mediaRecorderRef.current = mr;
          if (cameraKeyframesRef.current.length > 0) {
            setMovieCamMode(true);
            movieCamModeRef.current = true;
          }
          setCurrentTime(0);
          setRecording(true);
          await startRecordingClock(mr, recordClockRefs, () => setPlaying(true));

          let bytes: Uint8Array;
          try {
            bytes = await finishedPromise;
          } catch (err) {
            endNativeExportRender();
            throw err;
          }
          setAiDirectorBanner(`🎞️ Finalizando vídeo ${outSize.width}×${outSize.height} ${wantMp4 ? "MP4 (H.264)" : "WebM"}...`);
          const tmpPath = `${outPath}.gta_tmp_rec`;
          await ifpApi.directorWriteBytes(tmpPath, bytes);
          const fin = await ifpApi.directorFinalizeVideo(tmpPath, outPath, mimeType);
          setAiDirectorBanner(null);
          notify("ok", `🎬 Take ${fin.format.toUpperCase()} gravado pela IA em ${fin.output_path}!`);
          const wallEnd = recordWallEndRef.current;
          await ifpApi.directorBridgeReply(req.id, true, {
            output_path: fin.output_path,
            format: fin.format,
            method: fin.method,
            duration: dur,
            video_format: recFmt,
            width: outSize.width,
            height: outSize.height,
            file_size_bytes: fin.file_size_bytes,
            mime_type: mimeType,
            frames_composited: recordFramesRef.current,
            pre_roll_ms: RECORD_PRE_ROLL_MS,
            post_roll_ms: RECORD_POST_ROLL_MS,
            timeline_reached_end: wallEnd !== null,
          });
          return;
        }

        await ifpApi.directorBridgeReply(
          req.id,
          false,
          null,
          `Comando bridge desconhecido: '${req.command}'.`
        );
      } catch (e) {
        setAiDirectorBanner(null);
        await ifpApi.directorBridgeReply(req.id, false, null, String(e));
      }
    };

    void runBridgeCmd();
  }, [bridgeQueue, handleLoadRegions, notify, onConsumeBridgeReq, sceneTitle]);

  // Filtered IFP animations for selected Ped
  const selectedPedIfpKey = selectedActor?.ifpRef
    ? `${selectedActor.ifpRef.filePath ?? ""}|${selectedActor.ifpRef.imgPath ?? ""}|${selectedActor.ifpRef.entryName ?? ""}`
    : "";
  const selectedPedAnims = useMemo(() => {
    const raw = ifpAnimLists[selectedPedIfpKey] ?? [];
    const q = ifpAnimSearch.trim().toLowerCase();
    return q ? raw.filter((a) => a.name.toLowerCase().includes(q)) : raw;
  }, [ifpAnimLists, selectedPedIfpKey, ifpAnimSearch]);

  const scrubTimeline = (nextT: number) => {
    const clamped = Math.max(0, Math.min(duration, nextT));
    timeRef.current = clamped;
    setCurrentTime(clamped);
  };

  // === Timeline Zoom & Horizontal Scroll Helpers ===
  const TIMELINE_LABEL_COL_W = 124; // sticky track label column width (px)
  const timelineTrackViewportW = Math.max(240, timelineViewportW - TIMELINE_LABEL_COL_W - 24);
  const timelineContentWidthPx = Math.max(
    timelineTrackViewportW,
    Math.round(timelineTrackViewportW * timelineZoom)
  );

  // Measure visible width of the timeline scroll container
  useEffect(() => {
    const el = timelineScrollRef.current;
    if (!el) return;
    const syncWidth = () => {
      if (el.clientWidth > 0) setTimelineViewportW(el.clientWidth);
    };
    syncWidth();
    const ro = new ResizeObserver(syncWidth);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Gentler vertical wheel scroll on the timeline (the native step of ~100px per notch skips
  // several tracks). Native non-passive listener so preventDefault() takes effect; modifier
  // wheels (zoom / horizontal pan) stay with handleTimelineWheel.
  useEffect(() => {
    const el = timelineScrollRef.current;
    if (!el) return;
    const WHEEL_FACTOR = 0.35; // fraction of the native wheel step
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey || e.deltaY === 0) return;
      if (el.scrollHeight <= el.clientHeight) return;
      const px = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaMode === 2 ? e.deltaY * el.clientHeight : e.deltaY;
      e.preventDefault();
      el.scrollTop += px * WHEEL_FACTOR;
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  // Apply pending anchored scrollLeft right after React commits the new zoomed width
  useEffect(() => {
    const targetScroll = pendingTimelineScrollRef.current;
    if (targetScroll === null) return;
    pendingTimelineScrollRef.current = null;
    const el = timelineScrollRef.current;
    if (el) {
      el.scrollLeft = Math.max(0, targetScroll);
    }
  }, [timelineZoom, timelineContentWidthPx]);

  // Smoothly auto-follow playhead horizontally while playing when zoomed in
  useEffect(() => {
    if (!playing || timelineZoom <= 1.01) return;
    const el = timelineScrollRef.current;
    if (!el) return;
    const playheadX = (currentTime / Math.max(1, duration)) * timelineContentWidthPx;
    const leftEdge = el.scrollLeft + 24;
    const rightEdge = el.scrollLeft + timelineTrackViewportW - 44;
    if (playheadX > rightEdge) {
      el.scrollLeft = Math.max(0, playheadX - timelineTrackViewportW * 0.2);
    } else if (playheadX < leftEdge) {
      el.scrollLeft = Math.max(0, playheadX - 32);
    }
  }, [playing, currentTime, duration, timelineZoom, timelineContentWidthPx, timelineTrackViewportW]);

  const applyTimelineZoom = useCallback(
    (rawNextZoom: number, anchorClientX?: number) => {
      const nextZoom = Number(Math.max(1, Math.min(20, rawNextZoom)).toFixed(2));
      const prevZoom = timelineZoomRef.current;
      const el = timelineScrollRef.current;
      if (el && Math.abs(nextZoom - prevZoom) > 0.001) {
        const oldContentW = Math.max(timelineTrackViewportW, Math.round(timelineTrackViewportW * prevZoom));
        const newContentW = Math.max(timelineTrackViewportW, Math.round(timelineTrackViewportW * nextZoom));
        const dur = Math.max(1, durationRef.current);

        let anchorViewportX: number;
        let anchorTime: number;
        if (typeof anchorClientX === "number") {
          const rect = el.getBoundingClientRect();
          anchorViewportX = Math.max(
            0,
            Math.min(timelineTrackViewportW, anchorClientX - rect.left - TIMELINE_LABEL_COL_W - 12)
          );
          anchorTime = ((el.scrollLeft + anchorViewportX) / oldContentW) * dur;
        } else {
          // Anchor on playhead if currently visible, otherwise center of viewport
          const playheadX = (timeRef.current / dur) * oldContentW;
          const relPlayhead = playheadX - el.scrollLeft;
          if (relPlayhead >= 0 && relPlayhead <= timelineTrackViewportW) {
            anchorViewportX = relPlayhead;
            anchorTime = timeRef.current;
          } else {
            anchorViewportX = timelineTrackViewportW * 0.5;
            anchorTime = ((el.scrollLeft + anchorViewportX) / oldContentW) * dur;
          }
        }
        const nextScrollLeft = (anchorTime / dur) * newContentW - anchorViewportX;
        pendingTimelineScrollRef.current = nextZoom <= 1 ? 0 : Math.max(0, nextScrollLeft);
      } else if (nextZoom <= 1) {
        pendingTimelineScrollRef.current = 0;
      }
      setTimelineZoom(nextZoom);
    },
    [timelineTrackViewportW]
  );

  const centerTimelineOnPlayhead = useCallback(() => {
    const el = timelineScrollRef.current;
    if (!el) return;
    const dur = Math.max(1, durationRef.current);
    const playheadX = (timeRef.current / dur) * timelineContentWidthPx;
    el.scrollTo({
      left: Math.max(0, playheadX - timelineTrackViewportW * 0.5),
      behavior: "smooth",
    });
  }, [timelineContentWidthPx, timelineTrackViewportW]);

  const handleTimelineWheel = useCallback(
    (e: React.WheelEvent<HTMLDivElement>) => {
      if (e.ctrlKey || e.metaKey || e.altKey) {
        e.preventDefault();
        const factor = e.deltaY < 0 ? 1.25 : 1 / 1.25;
        applyTimelineZoom(timelineZoomRef.current * factor, e.clientX);
        return;
      }
      if (e.shiftKey && Math.abs(e.deltaY) > 0) {
        const el = timelineScrollRef.current;
        if (el && el.scrollWidth > el.clientWidth) {
          e.preventDefault();
          el.scrollLeft += e.deltaY;
        }
      }
    },
    [applyTimelineZoom]
  );

  const startTimelineMiddlePan = useCallback((e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 1) return;
    const el = timelineScrollRef.current;
    if (!el) return;
    e.preventDefault();
    const startX = e.clientX;
    const startY = e.clientY;
    const initScrollLeft = el.scrollLeft;
    const initScrollTop = el.scrollTop;
    const onMove = (mv: PointerEvent) => {
      el.scrollLeft = initScrollLeft - (mv.clientX - startX);
      el.scrollTop = initScrollTop - (mv.clientY - startY);
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }, []);

  const startTimelineRulerScrub = useCallback((e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    const target = e.currentTarget;
    e.preventDefault();
    const updateFromClientX = (clientX: number) => {
      const rect = target.getBoundingClientRect();
      if (rect.width <= 0) return;
      const pct = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
      const nextT = pct * durationRef.current;
      const clamped = Math.max(0, Math.min(durationRef.current, nextT));
      timeRef.current = clamped;
      setCurrentTime(clamped);
    };
    updateFromClientX(e.clientX);
    const onMove = (mv: PointerEvent) => updateFromClientX(mv.clientX);
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }, []);

  const timelineRulerTicks = useMemo(() => {
    const dur = Math.max(1, duration);
    const pxPerSec = timelineContentWidthPx / dur;
    const candidates = [0.2, 0.5, 1, 2, 5, 10, 15, 30, 60];
    const majorStep = candidates.find((s) => s * pxPerSec >= 64) ?? 60;
    const minorStep = majorStep / 2;
    const ticks: Array<{ time: number; pct: number; major: boolean; label: string }> = [];
    const maxSteps = Math.min(2000, Math.floor(dur / minorStep) + 1);
    for (let i = 0; i <= maxSteps; i++) {
      const t = Number((i * minorStep).toFixed(3));
      if (t > dur + 0.0001) break;
      const major = i % 2 === 0;
      const label =
        majorStep < 1
          ? `${t.toFixed(1)}s`
          : t >= 60
            ? `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`
            : `${Math.round(t)}s`;
      ticks.push({
        time: t,
        pct: (t / dur) * 100,
        major,
        label,
      });
    }
    return ticks;
  }, [duration, timelineContentWidthPx]);

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950 text-zinc-100">
      {/* === TOP CINEMA DIRECTOR RIBBON === */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/80 px-3 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex items-center gap-1.5 font-bold text-amber-400">
            <Clapperboard className="h-4 w-4" />
            <span>Modo Diretor</span>
          </div>
          <input
            value={sceneTitle}
            onChange={(e) => setSceneTitle(e.target.value)}
            className="w-36 rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 text-xs text-zinc-200 focus:border-amber-500/60 focus:outline-none"
            title="Título da cena"
          />

          {!catalog?.root_dir ? (
            <button
              disabled={loadingGtaFolder}
              onClick={onPickGlobalGtaFolder}
              className="flex items-center gap-1 rounded-md bg-amber-500 px-2.5 py-1 font-semibold text-zinc-950 hover:bg-amber-400"
            >
              <FolderSearch className="h-3.5 w-3.5" />
              Selecionar Pasta do GTA
            </button>
          ) : (
            <div className="flex items-center gap-1 text-[11px]">
              <button
                onClick={() => setCastPickerKind("ped")}
                className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2 py-1 font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
                title="Abrir Catálogo Visual 3D de Personagens (Peds)"
              >
                <PersonStanding className="h-3.5 w-3.5" /> + Personagem
              </button>
              <button
                onClick={() => setCastPickerKind("vehicle")}
                className="flex items-center gap-1 rounded-md border border-sky-500/40 bg-sky-500/15 px-2 py-1 font-semibold text-sky-200 hover:bg-sky-500 hover:text-zinc-950"
                title="Abrir Catálogo Visual 3D de Veículos"
              >
                <Car className="h-3.5 w-3.5" /> + Veículo
              </button>
              <button
                onClick={() => setShowObjectPicker(true)}
                className="flex items-center gap-1 rounded-md border border-amber-500/40 bg-amber-500/15 px-2 py-1 font-semibold text-amber-200 hover:bg-amber-500 hover:text-zinc-950"
                title="Abrir Catálogo Visual Regiões 3D (mesmo seletor de objetos do Editor de Mapa!)"
              >
                <Box className="h-3.5 w-3.5" /> + Objeto (Regiões 3D)
              </button>
            </div>
          )}

          {/* Gizmo & Placement Controls */}
          <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5 text-[11px]">
            <button
              onClick={() => setGizmoMode("translate")}
              className={`flex items-center gap-1 rounded px-2 py-0.5 font-medium ${
                gizmoMode === "translate"
                  ? "bg-amber-500 text-zinc-950"
                  : "text-zinc-400 hover:text-zinc-100"
              }`}
              title="Mover Ator (Tecla G)"
            >
              <Move className="h-3 w-3" /> Mover
            </button>
            <button
              onClick={() => setGizmoMode("rotate")}
              className={`flex items-center gap-1 rounded px-2 py-0.5 font-medium ${
                gizmoMode === "rotate"
                  ? "bg-amber-500 text-zinc-950"
                  : "text-zinc-400 hover:text-zinc-100"
              }`}
              title="Girar Ator (Tecla R)"
            >
              <RotateCw className="h-3 w-3" /> Girar
            </button>
          </div>

          {selectedActor && (
            <>
              <button
                onClick={snapSelectedActorToGround}
                className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2 py-1 text-[11px] font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
                title="Alinhar base do ator selecionado no chão/rua abaixo"
              >
                <ArrowDownToLine className="h-3 w-3" /> Grudar Chão
              </button>
              <button
                onClick={() => setMoveToClickMode((v) => !v)}
                className={`flex items-center gap-1 rounded-md border px-2 py-1 text-[11px] font-semibold ${
                  moveToClickMode
                    ? "border-sky-400 bg-sky-500 text-zinc-950"
                    : "border-sky-500/40 bg-sky-500/15 text-sky-200 hover:bg-sky-500/25"
                }`}
              >
                <MousePointerClick className="h-3 w-3" />
                {moveToClickMode ? "Clique no chão..." : "Posicionar Clique"}
              </button>
            </>
          )}

          {/* TimeCyc Atmosphere Quick Bar */}
          <div className="flex items-center gap-1.5 rounded-md border border-sky-500/35 bg-sky-950/35 px-2 py-0.5 text-[11px]">
            <Clock className="h-3.5 w-3.5 text-sky-400" />
            <span className="w-10 font-mono font-bold text-sky-200">
              {formatGtaTime(timeHours)}
            </span>
            <input
              type="range"
              min={0}
              max={23.75}
              step={0.25}
              value={timeHours}
              onChange={(e) => {
                timecycSnapRef.current = true;
                setTimeHours(parseFloat(e.target.value));
              }}
              className="w-24 accent-sky-400"
            />
            {([6, 12, 18, 0] as const).map((h) => (
              <button
                key={h}
                onClick={() => {
                  timecycSnapRef.current = true;
                  setTimeHours(h);
                }}
                className={`rounded px-1 text-[10px] font-mono ${
                  Math.abs(timeHours - h) < 0.3
                    ? "bg-sky-400 font-bold text-zinc-950"
                    : "text-sky-300/80 hover:bg-sky-500/20"
                }`}
              >
                {String(h).padStart(2, "0")}h
              </button>
            ))}
            <CloudSun className="h-3.5 w-3.5 text-amber-300 ml-1" />
            <select
              value={selectedWeatherId === null ? "auto" : String(selectedWeatherId)}
              onChange={(e) => {
                timecycSnapRef.current = true;
                setSelectedWeatherId(e.target.value === "auto" ? null : Number(e.target.value));
              }}
              className="rounded border border-sky-500/30 bg-zinc-950 px-1.5 py-0.5 text-[10px] text-sky-100"
            >
              <option value="auto">Clima Auto</option>
              {(timecycData?.weathers ?? []).map((w) => (
                <option key={w.id} value={w.id}>
                  {w.id}: {w.name}
                </option>
              ))}
            </select>
            <button
              onClick={() =>
                setLightingMode((m) => (m === "timecyc" ? "studio" : "timecyc"))
              }
              className="rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 text-[10px] text-zinc-300 hover:text-white"
              title="Alternar Céu TimeCyc vs Fundo Estúdio Escuro"
            >
              {lightingMode === "timecyc" ? "Céu GTA" : "Estúdio"}
            </button>
            <button
              onClick={() => setShowOcean((v) => !v)}
              className={`flex items-center gap-1 rounded border px-1.5 py-0.5 text-[10px] font-medium transition ${
                showOcean
                  ? "border-cyan-500/50 bg-cyan-500/15 text-cyan-300"
                  : "border-zinc-700 bg-zinc-900 text-zinc-400 hover:text-white"
              }`}
              title="Mostrar/ocultar o oceano animado do GTA San Andreas (nível oficial do mar Z = 0.0m)"
            >
              <Waves className="h-3 w-3" /> Oceano
            </button>
          </div>
        </div>

        {/* Right Cinema View & Export Controls */}
        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <button
            onClick={() => setMovieCamMode((v) => !v)}
            className={`flex items-center gap-1 rounded-md border px-2.5 py-1 font-bold transition ${
              movieCamMode
                ? "border-rose-400 bg-rose-500 text-white shadow"
                : "border-zinc-700 bg-zinc-900 text-zinc-200 hover:border-amber-400"
            }`}
            title="Alternar entre Câmera Livre (WASD + Mouse) e Câmera Cinematográfica dos Keyframes"
          >
            <Film className="h-3.5 w-3.5" />
            {movieCamMode ? "Câmera do Filme (ATIVA)" : "Câmera Livre"}
          </button>

          {/* Video Orientation Selector: Horizontal (16:9) vs Vertical (9:16 Shorts/Reels) */}
          <div
            className="flex items-center overflow-hidden rounded-md border border-zinc-700 bg-zinc-950"
            title="Formato do vídeo: Horizontal (16:9 YouTube/Cinema) ou Vertical (9:16 Shorts/Reels/TikTok com grade na tela)"
          >
            <button
              onClick={() => setVideoFormat("horizontal")}
              className={`flex items-center gap-1 px-2 py-1 text-[11px] font-semibold transition ${
                videoFormat === "horizontal"
                  ? "bg-amber-500/25 text-amber-300"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Monitor className="h-3.5 w-3.5" />
              16:9
            </button>
            <button
              onClick={() => setVideoFormat("vertical")}
              className={`flex items-center gap-1 border-l border-zinc-800 px-2 py-1 text-[11px] font-semibold transition ${
                videoFormat === "vertical"
                  ? "bg-cyan-500/25 text-cyan-300"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Smartphone className="h-3.5 w-3.5" />
              9:16
            </button>
            <button
              onClick={() => setExportResolution((r) => (r === "1080p" ? "720p" : "1080p"))}
              title={
                exportResolution === "1080p"
                  ? "Resolução nativa de gravação: Full HD 1080p (1920×1080 H ou 1080×1920 V). Clique para alternar para 720p."
                  : "Resolução nativa de gravação: HD 720p (1280×720 H ou 720×1280 V). Clique para alternar para 1080p Full HD."
              }
              className={`border-l border-zinc-800 px-2 py-1 font-mono text-[10px] font-bold transition ${
                exportResolution === "1080p"
                  ? "bg-emerald-500/20 text-emerald-300"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              {exportResolution}
            </button>
          </div>

          {/* Quick Video Duration Control in Top Bar */}
          <label
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-[11px] text-zinc-300"
            title="Duração total do vídeo em segundos (3s até 600s / 10 minutos)"
          >
            <Clock className="h-3 w-3 text-amber-400" />
            <input
              type="number"
              min={3}
              max={600}
              value={duration}
              onChange={(e) => {
                const v = Math.max(3, Math.min(600, Number(e.target.value) || 15));
                setDuration(v);
              }}
              className="w-12 bg-transparent text-center font-mono text-zinc-100 focus:outline-none"
            />
            <span className="text-[10px] text-zinc-500">s</span>
          </label>

          <button
            onClick={() => setLetterbox((v) => !v)}
            disabled={videoFormat === "vertical"}
            className={`rounded border px-2 py-1 font-medium disabled:opacity-35 ${
              letterbox && videoFormat === "horizontal"
                ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
            title={
              videoFormat === "vertical"
                ? "Letterbox 21:9 disponível apenas no modo Horizontal"
                : "Barras pretas de cinema 21:9"
            }
          >
            21:9
          </button>
          <button
            onClick={() => setVignette((v) => !v)}
            className={`rounded border px-2 py-1 font-medium ${
              vignette
                ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
            title="Vinheta cinematográfica"
          >
            Vinheta
          </button>
          <button
            onClick={() => setShowRuleOfThirds((v) => !v)}
            className={`rounded border p-1 ${
              showRuleOfThirds
                ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
            title="Grade Regra dos Terços"
          >
            <Grid className="h-3.5 w-3.5" />
          </button>

          <div className="mx-0.5 h-4 w-px bg-zinc-800" />

          <button
            onClick={() => void handleExportPng()}
            className="flex items-center gap-1 rounded-md border border-sky-500/40 bg-sky-500/15 px-2 py-1 font-semibold text-sky-200 hover:bg-sky-500 hover:text-zinc-950"
          >
            <Camera className="h-3.5 w-3.5" /> Foto PNG
          </button>

          <button
            onClick={() => void handleToggleRecordVideo()}
            title="Gravar vídeo cinematográfico a 60fps em .mp4 (H.264 padrão) ou .webm"
            className={`flex items-center gap-1 rounded-md border px-2.5 py-1 font-bold transition ${
              recording
                ? "animate-pulse border-red-400 bg-red-600 text-white"
                : "border-red-500/40 bg-red-500/15 text-red-200 hover:bg-red-600 hover:text-white"
            }`}
          >
            {recording ? <Square className="h-3 w-3" /> : <Video className="h-3.5 w-3.5" />}
            {recording ? "Parar Gravação" : "Gravar MP4"}
          </button>

          <button
            onClick={() => void handleSaveProject()}
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-zinc-200 hover:bg-zinc-800"
            title="Salvar projeto (.gtascene.json)"
          >
            <Save className="h-3.5 w-3.5 text-amber-400" />
          </button>
          <button
            onClick={() => void handleOpenProject()}
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-zinc-200 hover:bg-zinc-800"
            title="Abrir projeto (.gtascene.json)"
          >
            <FolderOpen className="h-3.5 w-3.5 text-amber-400" />
          </button>
        </div>
      </div>

      {/* === MAIN 3-COLUMN STUDIO BODY === */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* LEFT SIDEBAR: Simplified Region Stage Loader | Cast & Scene | Subtitles */}
        <aside className="flex w-80 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/75">
          <div className="grid grid-cols-3 border-b border-zinc-800 text-[11px] font-semibold">
            {(
              [
                ["regions", `Regiões (${regionsList.length})`, MapIcon],
                ["cast", `Elenco (${actors.length})`, PersonStanding],
                ["subtitles", `Legendas (${subtitles.length})`, MessageSquare],
              ] as const
            ).map(([id, label, Icon]) => (
              <button
                key={id}
                onClick={() => setLeftTab(id)}
                className={`flex items-center justify-center gap-1 border-b-2 py-2 transition ${
                  leftTab === id
                    ? "border-amber-500 text-amber-400"
                    : "border-transparent text-zinc-400 hover:text-zinc-200"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                <span className="truncate">{label}</span>
              </button>
            ))}
          </div>

          {/* LEFT TAB 1: SIMPLIFIED REGION LOADER (NO SUBCATEGORIES!) */}
          {leftTab === "regions" && (
            <div className="flex min-h-0 flex-1 flex-col">
              <div className="border-b border-zinc-800 p-2.5 space-y-2">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
                  <input
                    value={regionQuery}
                    onChange={(e) => setRegionQuery(e.target.value)}
                    placeholder="Buscar região (LAe, SFn, vegasE, country)..."
                    className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 focus:border-amber-500/70 focus:outline-none"
                  />
                </div>
                <div className="flex gap-1.5">
                  <button
                    disabled={checkedRegions.size === 0 || loadingRegion}
                    onClick={() => void handleLoadRegions(Array.from(checkedRegions))}
                    className="flex flex-1 items-center justify-center gap-1 rounded-md bg-amber-500 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-35"
                  >
                    {loadingRegion ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <MapIcon className="h-3.5 w-3.5" />
                    )}
                    Carregar ({checkedRegions.size})
                  </button>
                  {loadedRegions.length > 0 && (
                    <button
                      onClick={handleUnloadStage}
                      className="flex items-center gap-1 rounded-md border border-rose-500/40 bg-rose-500/15 px-2.5 py-1.5 text-xs font-semibold text-rose-200 hover:bg-rose-500 hover:text-zinc-950"
                      title="Descarregar cenário e usar Palco Estúdio vazio"
                    >
                      <X className="h-3.5 w-3.5" /> Limpar
                    </button>
                  )}
                </div>
                {loadedRegions.length > 0 && (
                  <div className="rounded bg-emerald-500/10 border border-emerald-500/30 px-2 py-1 text-[10px] text-emerald-300">
                    Cenário ativo: <strong>{loadedRegions.join(", ")}</strong>
                    {meshProgress.total > 0 && meshProgress.loaded < meshProgress.total && (
                      <span className="ml-1 font-mono text-amber-300">
                        ({meshProgress.loaded}/{meshProgress.total} malhas)
                      </span>
                    )}
                  </div>
                )}
              </div>

              <div className="flex-1 overflow-y-auto p-2 space-y-1.5">
                {!catalog?.root_dir ? (
                  <div className="p-4 text-center text-xs text-zinc-500 space-y-2">
                    <MapIcon className="mx-auto h-8 w-8 text-zinc-700" />
                    <p>
                      Selecione a <strong>Pasta do GTA</strong> no topo para carregar qualquer
                      região de San Andreas como cenário 3D.
                    </p>
                  </div>
                ) : (
                  regionsList.map((r) => {
                    const isLoaded = loadedRegions.includes(r.region);
                    const isChecked = checkedRegions.has(r.region);
                    return (
                      <div
                        key={r.region}
                        className={`flex items-center justify-between gap-2 rounded-lg border px-2.5 py-2 transition ${
                          isLoaded
                            ? "border-emerald-500/50 bg-emerald-500/10"
                            : "border-zinc-800/80 bg-zinc-950/60 hover:border-zinc-700"
                        }`}
                      >
                        <label className="flex items-center gap-2 min-w-0 cursor-pointer flex-1">
                          <input
                            type="checkbox"
                            checked={isChecked}
                            onChange={(e) => {
                              setCheckedRegions((prev) => {
                                const next = new Set(prev);
                                if (e.target.checked) next.add(r.region);
                                else next.delete(r.region);
                                return next;
                              });
                            }}
                            className="accent-amber-500"
                          />
                          <div className="min-w-0">
                            <div className="flex items-center gap-1.5">
                              <span className="font-mono text-xs font-bold text-amber-400">
                                {r.region}
                              </span>
                              <span className="text-[10px] text-zinc-500 truncate">
                                {r.macroZone}
                              </span>
                            </div>
                            <div className="text-[10px] text-zinc-500">
                              {r.sources.length} IPL(s) carregados automaticamente
                            </div>
                          </div>
                        </label>
                        <button
                          disabled={loadingRegion}
                          onClick={() => {
                            setCheckedRegions(new Set([r.region]));
                            void handleLoadRegions([r.region]);
                          }}
                          className="rounded border border-amber-500/40 bg-amber-500/15 px-2 py-1 text-[10px] font-semibold text-amber-200 hover:bg-amber-500 hover:text-zinc-950 shrink-0 disabled:opacity-40"
                        >
                          {isLoaded ? "Recarregar" : "Carregar"}
                        </button>
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          )}

          {/* LEFT TAB 2: CAST & SCENE ACTORS */}
          {leftTab === "cast" && (
            <div className="flex min-h-0 flex-1 flex-col">
              {/* Quick Add Actor Panel */}
              <div className="border-b border-zinc-800 p-2.5 space-y-2">
                <div className="grid grid-cols-5 gap-1 text-[10px] font-semibold">
                  {(
                    [
                      ["ped", "Ped", PersonStanding],
                      ["vehicle", "Veículo", Car],
                      ["prop", "Prop", Box],
                      ["light", "Luz", Lightbulb],
                      ["effect", "Efeito", Flame],
                    ] as const
                  ).map(([k, lbl, Icon]) => (
                    <button
                      key={k}
                      onClick={() => {
                        setAddKind(k);
                        setCatalogSearch("");
                      }}
                      className={`flex flex-col items-center gap-0.5 rounded border py-1 ${
                        addKind === k
                          ? k === "effect"
                            ? "border-orange-400 bg-orange-500/20 text-orange-200"
                            : "border-amber-400 bg-amber-500/20 text-amber-200"
                          : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      <Icon className="h-3.5 w-3.5" />
                      {lbl}
                    </button>
                  ))}
                </div>

                {addKind === "light" ? (
                  <button
                    onClick={() =>
                      addActor({
                        kind: "light",
                        name: `Holofote #${actors.filter((a) => a.kind === "light").length + 1}`,
                        modelName: "light",
                        txdName: "light",
                      })
                    }
                    className="flex w-full items-center justify-center gap-1.5 rounded-md bg-amber-500 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
                  >
                    <Plus className="h-3.5 w-3.5" /> Adicionar Luz Cinematográfica
                  </button>
                ) : addKind === "effect" ? (
                  <div className="space-y-1.5">
                    <div className="text-[10px] text-orange-300/90">
                      Clique para criar o efeito em{" "}
                      <span className="font-mono font-bold">{formatTimelineSec(currentTime)}</span>{" "}
                      (gerencie início/fim na timeline):
                    </div>
                    <div className="relative">
                      <Search className="pointer-events-none absolute left-2 top-1.5 h-3.5 w-3.5 text-zinc-500" />
                      <input
                        value={fxQuery}
                        onChange={(e) => setFxQuery(e.target.value)}
                        placeholder={`Buscar entre ${fxSystems.length} efeitos do jogo (effects.fxp)…`}
                        className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-[11px] text-zinc-200 placeholder:text-zinc-600 focus:border-orange-400 focus:outline-none"
                      />
                    </div>
                    {fxSystems.length === 0 ? (
                      <div className="text-[10px] text-zinc-500">
                        Carregando models/effects.fxp… (abra a pasta do GTA SA)
                      </div>
                    ) : (
                      <div className="max-h-56 space-y-1.5 overflow-y-auto pr-0.5">
                        {groupFxSystems(fxSystems, fxQuery).map(([category, list]) => {
                          const style = fxCategoryStyle(category);
                          return (
                            <div key={category}>
                              <div
                                className="mb-0.5 text-[9px] font-bold uppercase tracking-wide"
                                style={{ color: style.color }}
                              >
                                {style.emoji} {category} ({list.length})
                              </div>
                              <div className="grid grid-cols-2 gap-1">
                                {list.map((fx) => (
                                  <button
                                    key={fx.name}
                                    onClick={() =>
                                      addActor({
                                        kind: "effect",
                                        name: `${style.emoji} ${fx.label}`,
                                        modelName: fx.name,
                                        txdName: "effectsPC",
                                        effectType: fx.name,
                                      })
                                    }
                                    title={`${fx.name} — ${fx.play_mode === 0 ? "único (one-shot)" : "contínuo (loop)"}, ${fx.length.toFixed(2)}s, ${fx.prims.length} emissor(es)`}
                                    className="flex flex-col rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-left text-[10px] text-zinc-200 hover:border-orange-400 hover:bg-orange-500/10 hover:text-orange-200"
                                  >
                                    <span className="truncate font-medium">{fx.label}</span>
                                    <span className="truncate font-mono text-[9px] text-zinc-500">{fx.name}</span>
                                  </button>
                                ))}
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                ) : (
                  <>
                    <div className="relative">
                      <Search className="pointer-events-none absolute left-2 top-1.5 h-3.5 w-3.5 text-zinc-500" />
                      <input
                        value={catalogSearch}
                        onChange={(e) => setCatalogSearch(e.target.value)}
                        placeholder={
                          addKind === "ped"
                            ? "Buscar qualquer ped (smoke, fam1, cop)..."
                            : addKind === "vehicle"
                              ? "Buscar veículo (infernus, hydra, bmx)..."
                              : "Buscar prop/objeto do catálogo..."
                        }
                        className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-[11px] text-zinc-100 focus:border-amber-500/60 focus:outline-none"
                      />
                    </div>

                    {!catalogSearch.trim() ? (
                      <div className="flex flex-wrap gap-1 max-h-28 overflow-y-auto">
                        {addKind === "ped" &&
                          PED_PRESETS.map((p) => (
                            <button
                              key={p.model}
                              onClick={() =>
                                addActor({
                                  kind: "ped",
                                  name: p.label,
                                  modelName: p.model,
                                  txdName: p.txd,
                                })
                              }
                              className="rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 text-[10px] text-zinc-200 hover:border-amber-400 hover:text-amber-300"
                            >
                              + {p.label}
                            </button>
                          ))}
                        {addKind === "vehicle" &&
                          VEHICLE_PRESETS.map((v) => (
                            <button
                              key={v.model}
                              onClick={() =>
                                addActor({
                                  kind: "vehicle",
                                  name: v.label,
                                  modelName: v.model,
                                  txdName: v.model,
                                  color1: v.color1,
                                  color2: v.color2,
                                })
                              }
                              className="rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 text-[10px] text-zinc-200 hover:border-amber-400 hover:text-amber-300"
                            >
                              + {v.label}
                            </button>
                          ))}
                        {addKind === "prop" &&
                          PROP_PRESETS.map((pr) => (
                            <button
                              key={pr.model}
                              onClick={() => {
                                const found = catalogByNameRef.current.get(pr.model.toLowerCase());
                                addActor({
                                  kind: "prop",
                                  name: pr.label,
                                  modelName: pr.model,
                                  txdName: pr.txd || found?.txd_name || pr.model,
                                });
                              }}
                              className="rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 text-[10px] text-zinc-200 hover:border-amber-400 hover:text-amber-300"
                            >
                              + {pr.label}
                            </button>
                          ))}
                      </div>
                    ) : (
                      <div className="max-h-32 overflow-y-auto space-y-1">
                        {cjMatchesAddSearch && (
                          <button
                            onClick={() =>
                              addActor({
                                kind: "ped",
                                name: "CJ (Carl Johnson)",
                                modelName: "cj",
                                txdName: "player_torso",
                              })
                            }
                            className="flex w-full items-center justify-between rounded border border-amber-500/50 bg-amber-500/10 px-2 py-1 text-left text-[11px] hover:border-amber-400"
                          >
                            <span className="font-semibold text-amber-200 truncate">
                              ⭐ CJ (Carl Johnson — Guarda-Roupa)
                            </span>
                            <span className="text-[10px] font-mono text-amber-400">#0</span>
                          </button>
                        )}
                        {catalogItemsForAdd.map((m) => (
                          <button
                            key={`${m.id}_${m.model_name}`}
                            onClick={() =>
                              addActor({
                                kind: addKind,
                                name: m.game_display_name || m.model_name,
                                modelName: m.model_name,
                                txdName: m.txd_name || m.model_name,
                              })
                            }
                            className="flex w-full items-center justify-between rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-left text-[11px] hover:border-amber-400"
                          >
                            <span className="font-mono text-amber-300 truncate">
                              {m.model_name}
                            </span>
                            <span className="text-[10px] text-zinc-500">#{m.id}</span>
                          </button>
                        ))}
                      </div>
                    )}
                  </>
                )}
              </div>

              {/* Active Scene Cast List */}
              <div className="flex-1 overflow-y-auto p-2 space-y-1.5">
                <div className="text-[10px] font-bold uppercase tracking-wider text-zinc-500 px-1">
                  Atores na Cena ({actors.length})
                </div>
                {actors.length === 0 ? (
                  <p className="p-3 text-center text-[11px] text-zinc-500">
                    Adicione personagens, veículos, props ou luzes acima para montar sua cena!
                  </p>
                ) : (
                  actors.map((a) => {
                    const isSel = a.id === selectedActorId;
                    return (
                      <div
                        key={a.id}
                        onClick={() => setSelectedActorId(a.id)}
                        className={`flex items-center justify-between gap-1.5 rounded-lg border px-2.5 py-2 cursor-pointer transition ${
                          isSel
                            ? "border-amber-400 bg-amber-500/15"
                            : "border-zinc-800 bg-zinc-950/60 hover:border-zinc-700"
                        }`}
                      >
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-1.5 text-xs font-semibold text-zinc-100 truncate">
                            {a.kind === "ped" && <PersonStanding className="h-3.5 w-3.5 text-emerald-400 shrink-0" />}
                            {a.kind === "vehicle" && <Car className="h-3.5 w-3.5 text-sky-400 shrink-0" />}
                            {a.kind === "prop" && <Box className="h-3.5 w-3.5 text-amber-400 shrink-0" />}
                            {a.kind === "light" && <Lightbulb className="h-3.5 w-3.5 text-yellow-300 shrink-0" />}
                            {a.kind === "effect" && <Flame className="h-3.5 w-3.5 text-orange-400 shrink-0" />}
                            <span className="truncate">{a.name}</span>
                            {isCjActor(a) && (
                              <span className="rounded bg-amber-500/25 border border-amber-400/40 px-1 py-0 text-[8px] font-bold text-amber-200 shrink-0">
                                CJ
                              </span>
                            )}
                            {a.assetSource === "modloader" && (
                              <span className="rounded bg-purple-500/25 border border-purple-400/40 px-1 py-0 text-[8px] font-bold text-purple-200 shrink-0">
                                MOD
                              </span>
                            )}
                          </div>
                          <div className="text-[10px] text-zinc-500 truncate">
                            {a.attachment
                              ? `📎 ${ATTACH_BONE_OPTIONS.find((b) => b.id === a.attachment?.boneId)?.short ?? `Bone ${a.attachment.boneId}`}`
                              : a.kind === "effect"
                                ? `⏱ ${(a.effectStartTime ?? 0).toFixed(1)}s → ${(a.effectEndTime ?? duration).toFixed(1)}s`
                                : a.kind === "ped" && a.animName
                                  ? `🎬 ${a.animName}`
                                  : a.modelName}
                            {a.keyframes.length > 0 && ` · ${a.keyframes.length} kf`}
                          </div>
                        </div>
                        <div className="flex items-center gap-0.5 shrink-0">
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              focusCameraOnGtaPos(a.pos, 9);
                            }}
                            className="p-1 text-zinc-400 hover:text-sky-300"
                            title="Focar câmera neste ator"
                          >
                            <Crosshair className="h-3 w-3" />
                          </button>
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              updateActor(a.id, { visible: !a.visible });
                            }}
                            className="p-1 text-zinc-400 hover:text-amber-300"
                            title="Mostrar/Ocultar"
                          >
                            {a.visible ? <Eye className="h-3 w-3" /> : <EyeOff className="h-3 w-3" />}
                          </button>
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              duplicateActor(a);
                            }}
                            className="p-1 text-zinc-400 hover:text-zinc-100"
                            title="Duplicar"
                          >
                            <Copy className="h-3 w-3" />
                          </button>
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              deleteActor(a.id);
                            }}
                            className="p-1 text-zinc-400 hover:text-rose-400"
                            title="Remover"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          )}

          {/* LEFT TAB 3: GTA SA SUBTITLES */}
          {leftTab === "subtitles" && (
            <div className="flex min-h-0 flex-1 flex-col p-2.5 space-y-2.5">
              <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-2.5 space-y-2">
                <div className="text-[11px] font-bold text-amber-300">
                  Nova Legenda (em {formatTimelineSec(currentTime)})
                </div>
                <input
                  value={subSpeaker}
                  onChange={(e) => setSubSpeaker(e.target.value)}
                  placeholder="Personagem (ex: Big Smoke)"
                  className="w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 text-xs text-zinc-100"
                />
                <textarea
                  rows={2}
                  value={subText}
                  onChange={(e) => setSubText(e.target.value)}
                  placeholder="Use tags GTA: ~r~vermelho ~g~verde ~y~amarelo ~b~azul ~w~branco"
                  className="w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 text-xs text-zinc-100"
                />
                <button
                  onClick={() => {
                    if (!subText.trim()) return;
                    const st = Number(timeRef.current.toFixed(2));
                    const en = Number(Math.min(duration, st + 3.5).toFixed(2));
                    setSubtitles((prev) =>
                      [
                        ...prev,
                        {
                          id: makeUid("sub"),
                          startTime: st,
                          endTime: en,
                          speaker: subSpeaker.trim() || "Fala",
                          text: subText.trim(),
                        },
                      ].sort((a, b) => a.startTime - b.startTime)
                    );
                    notify("ok", `Legenda adicionada (${st}s → ${en}s)!`);
                  }}
                  className="flex w-full items-center justify-center gap-1 rounded bg-purple-600 py-1.5 text-xs font-semibold text-white hover:bg-purple-500"
                >
                  <Plus className="h-3.5 w-3.5" /> Adicionar na Timeline
                </button>
              </div>

              <div className="flex-1 overflow-y-auto space-y-1.5">
                {subtitles.map((s) => (
                  <div
                    key={s.id}
                    className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-2 text-[11px] space-y-1"
                  >
                    <div className="flex items-center justify-between">
                      <span className="font-bold text-purple-300">{s.speaker}</span>
                      <div className="flex items-center gap-1">
                        <span className="font-mono text-[10px] text-zinc-500">
                          {s.startTime.toFixed(1)}s → {s.endTime.toFixed(1)}s
                        </span>
                        <button
                          onClick={() =>
                            setSubtitles((prev) => prev.filter((x) => x.id !== s.id))
                          }
                          className="text-zinc-500 hover:text-rose-400"
                        >
                          <Trash2 className="h-3 w-3" />
                        </button>
                      </div>
                    </div>
                    <div className="text-zinc-200">{s.text}</div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </aside>

        {/* CENTER: 3D CINEMA VIEWPORT */}
        <main className="relative flex min-w-0 flex-1 flex-col bg-black overflow-hidden">
          <div ref={containerRef} className="h-full w-full" />

          {/* Cinematic Vignette Overlay */}
          {vignette && (
            <div
              className="pointer-events-none absolute inset-0"
              style={{
                background:
                  "radial-gradient(circle at center, rgba(0,0,0,0) 48%, rgba(0,0,0,0.55) 100%)",
              }}
            />
          )}

          {/* 21:9 Cinema Letterbox Bars (Horizontal Mode Only) */}
          {letterbox && videoFormat === "horizontal" && (
            <>
              <div className="pointer-events-none absolute inset-x-0 top-0 h-[11.5%] bg-black" />
              <div className="pointer-events-none absolute inset-x-0 bottom-0 h-[11.5%] bg-black" />
            </>
          )}

          {/* Vertical 9:16 Safe Frame Mask & Composition Grid (Shows EXACTLY what will be recorded!) */}
          {videoFormat === "vertical" && (
            <div className="pointer-events-none absolute inset-0 flex items-stretch justify-center">
              {/* Left dimmed area (cropped out in vertical export) */}
              <div className="flex-1 bg-black/70 backdrop-blur-[1px]" />
              {/* Active 9:16 Vertical Capture Window */}
              <div
                className="relative h-full shrink-0 border-x-2 border-cyan-400/90 shadow-[0_0_0_1px_rgba(34,211,238,0.35)]"
                style={{ aspectRatio: "9 / 16" }}
              >
                {/* Internal 3x3 framing grid inside the 9:16 vertical frame */}
                {!recording && (
                  <div className="absolute inset-0 grid grid-cols-3 grid-rows-3">
                    {Array.from({ length: 9 }).map((_, idx) => (
                      <div key={idx} className="border border-cyan-300/20" />
                    ))}
                  </div>
                )}
                {/* Cinema corner brackets */}
                <div className="absolute left-1.5 top-1.5 h-4 w-4 border-l-2 border-t-2 border-cyan-300" />
                <div className="absolute right-1.5 top-1.5 h-4 w-4 border-r-2 border-t-2 border-cyan-300" />
                <div className="absolute bottom-1.5 left-1.5 h-4 w-4 border-b-2 border-l-2 border-cyan-300" />
                <div className="absolute bottom-1.5 right-1.5 h-4 w-4 border-b-2 border-r-2 border-cyan-300" />
                {/* Top badge */}
                {!recording && (
                  <div className="absolute left-1/2 top-2 -translate-x-1/2 whitespace-nowrap rounded-full border border-cyan-400/50 bg-zinc-950/85 px-2.5 py-0.5 text-[10px] font-bold tracking-wide text-cyan-200 shadow">
                    📱 VERTICAL 9:16 · ÁREA DO VÍDEO
                  </div>
                )}
                {/* Subtle safe-zone bottom hint for Shorts/Reels/TikTok UI */}
                {!recording && (
                  <div className="absolute inset-x-0 bottom-[10%] border-t border-dashed border-amber-300/35" />
                )}
              </div>
              {/* Right dimmed area (cropped out in vertical export) */}
              <div className="flex-1 bg-black/70 backdrop-blur-[1px]" />
            </div>
          )}

          {/* Rule of Thirds Composition Guide (Horizontal Editor Only) */}
          {showRuleOfThirds && videoFormat === "horizontal" && !recording && (
            <div className="pointer-events-none absolute inset-0 grid grid-cols-3 grid-rows-3">
              {Array.from({ length: 9 }).map((_, idx) => (
                <div key={idx} className="border border-white/15" />
              ))}
            </div>
          )}

          {/* Live GTA SA Styled Subtitle Overlay */}
          {activeSubtitle && (
            <div
              className="pointer-events-none absolute left-1/2 -translate-x-1/2 px-4 text-center font-bold tracking-wide drop-shadow-[0_2px_4px_rgba(0,0,0,0.95)]"
              style={{
                bottom:
                  videoFormat === "vertical"
                    ? "11%"
                    : letterbox
                      ? "13.5%"
                      : "6%",
                width: videoFormat === "vertical" ? "min(92%, calc(100% * 9 / 16))" : "92%",
                fontSize:
                  videoFormat === "vertical"
                    ? "clamp(13px, 1.45vw, 20px)"
                    : "clamp(16px, 2.2vw, 28px)",
                WebkitTextStroke: "1.2px rgba(0,0,0,0.92)",
              }}
            >
              {parseGtaSubtitleSpans(activeSubtitle.text).map((sp, i) => (
                <span key={i} style={{ color: sp.color }}>
                  {sp.text}
                </span>
              ))}
            </div>
          )}

          {/* Top-Left HUD Badge */}
          <div className="pointer-events-none absolute left-3 top-3 flex items-center gap-2">
            {aiDirectorBanner && (
              <span className="flex items-center gap-1.5 rounded bg-purple-600/95 px-2.5 py-0.5 text-[11px] font-bold text-white shadow">
                <Loader2 className="h-3 w-3 animate-spin" /> {aiDirectorBanner}
              </span>
            )}
            {recording && (
              <span className="flex items-center gap-1.5 rounded bg-red-600 px-2.5 py-0.5 text-[11px] font-bold text-white shadow">
                <span className="h-2 w-2 animate-ping rounded-full bg-white" /> REC 60FPS
              </span>
            )}
            {!recording && (
              <span className="rounded bg-zinc-950/75 border border-zinc-800 px-2 py-0.5 text-[10px] text-zinc-300">
                {movieCamMode
                  ? "🎥 Preview Câmera do Filme"
                  : "WASD + Q/E Voar · Shift Acelerar · Clique Selecionar Ator · Espaço Play/Pause"}
              </span>
            )}
          </div>
        </main>

        {/* RIGHT INSPECTOR: Selected Actor Animation/Weapon/Transform + Camera Keyframe Director */}
        <aside className="flex w-80 shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/75 overflow-y-auto p-3 space-y-3 text-xs">
          {/* CAMERA DIRECTOR CARD (Always Accessible!) */}
          <div className="rounded-xl border border-amber-500/30 bg-zinc-950/75 p-3 space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="font-bold text-amber-300 flex items-center gap-1.5">
                <Camera className="h-3.5 w-3.5" /> Câmera Cinematográfica
              </span>
              <span className="font-mono text-[10px] text-zinc-400">
                {cameraKeyframes.length} kf
              </span>
            </div>

            <div className="space-y-1">
              <div className="flex justify-between text-[10px] text-zinc-400">
                <span>Lente / FOV:</span>
                <span className="font-mono text-amber-300">{liveFov}°</span>
              </div>
              <input
                type="range"
                min={18}
                max={95}
                value={liveFov}
                onChange={(e) => setLiveFov(Number(e.target.value))}
                className="w-full accent-amber-400"
              />
            </div>

            <button
              onClick={addCameraKeyframeAtCurrentTime}
              className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-amber-500 py-1.5 text-xs font-bold text-zinc-950 hover:bg-amber-400"
            >
              <Plus className="h-3.5 w-3.5" />
              Marcar Câmera em {formatTimelineSec(currentTime)}
            </button>

            {selectedCamKf && (
              <div className="rounded-lg border border-zinc-800 bg-zinc-900/80 p-2 space-y-2 text-[11px]">
                <div className="flex items-center justify-between gap-1">
                  <span className="font-semibold text-amber-200">
                    Keyframe @ {formatTimelineSec(selectedCamKf.time)}
                  </span>
                  <div className="flex items-center gap-1">
                    <button
                      onClick={() => updateCameraKfFromViewport(selectedCamKf.id)}
                      className="rounded border border-sky-500/40 bg-sky-500/15 px-1.5 py-0.5 text-[10px] text-sky-200 hover:bg-sky-500 hover:text-zinc-950"
                      title="Atualizar este keyframe com a posição/ângulo atual da câmera"
                    >
                      Atualizar
                    </button>
                    <button
                      onClick={() => duplicateCameraKf(selectedCamKf)}
                      className="p-0.5 text-zinc-300 hover:text-amber-300"
                      title="Duplicar keyframe de câmera"
                    >
                      <Copy className="h-3.5 w-3.5" />
                    </button>
                    <button
                      onClick={() => deleteCameraKf(selectedCamKf.id)}
                      className="p-0.5 text-rose-400 hover:text-rose-300"
                      title="Excluir keyframe de câmera"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
                <div className="grid grid-cols-3 gap-1.5">
                  <div>
                    <label className="block text-[9px] text-zinc-500">Tempo (s)</label>
                    <input
                      type="number"
                      min={0}
                      max={duration}
                      step={0.1}
                      value={selectedCamKf.time}
                      onChange={(e) => {
                        const nt = Math.max(0, Math.min(duration, Number(e.target.value) || 0));
                        updateCameraKf(selectedCamKf.id, { time: Number(nt.toFixed(2)) });
                      }}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-[11px] text-amber-200"
                    />
                  </div>
                  <div>
                    <label className="block text-[9px] text-zinc-500">Curva / Velocidade</label>
                    <select
                      value={selectedCamKf.easing === "step" ? "cut" : selectedCamKf.easing}
                      onChange={(e) =>
                        updateCameraKf(selectedCamKf.id, {
                          easing: e.target.value as CameraEasing,
                        })
                      }
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 text-[10px]"
                    >
                      {DIRECTOR_EASING_CATALOG.map((ea) => (
                        <option key={ea.id} value={ea.id}>
                          {ea.shortLabel}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className="block text-[9px] text-zinc-500">FOV (°)</label>
                    <input
                      type="number"
                      min={18}
                      max={95}
                      value={selectedCamKf.fov}
                      onChange={(e) =>
                        updateCameraKf(selectedCamKf.id, {
                          fov: Math.max(18, Math.min(95, Number(e.target.value) || 45)),
                        })
                      }
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-[11px]"
                    />
                  </div>
                </div>
                {/* Visual Velocity Curve Preview (Camera) */}
                <div className="rounded border border-amber-500/25 bg-zinc-950/90 p-1.5 space-y-1">
                  <div className="flex items-center justify-between text-[9px]">
                    <span className="font-semibold text-amber-300">
                      {getEasingMeta(selectedCamKf.easing).label}
                    </span>
                    <span className="text-zinc-500">curva de velocidade</span>
                  </div>
                  <svg
                    viewBox="0 0 180 48"
                    className="h-10 w-full rounded bg-zinc-900/70 border border-zinc-800"
                  >
                    <line x1="6" y1="36" x2="174" y2="36" stroke="#27272a" strokeDasharray="3 3" />
                    <line x1="6" y1="12" x2="174" y2="12" stroke="#27272a" strokeDasharray="3 3" />
                    <polyline
                      fill="none"
                      stroke="#f59e0b"
                      strokeWidth="2.2"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      points={buildEasingSvgPolyline(selectedCamKf.easing, 180, 48)}
                    />
                  </svg>
                  <div className="text-[9px] text-zinc-400 leading-tight">
                    {getEasingMeta(selectedCamKf.easing).description}
                  </div>
                </div>
                <div>
                  <label className="block text-[9px] text-zinc-500">
                    Seguir Ator automaticamente (LookAt)
                  </label>
                  <select
                    value={selectedCamKf.trackActorId ?? ""}
                    onChange={(e) =>
                      updateCameraKf(selectedCamKf.id, {
                        trackActorId: e.target.value || null,
                      })
                    }
                    className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-1 text-[11px]"
                  >
                    <option value="">(Alvo Fixo da Câmera)</option>
                    {actors.map((a) => (
                      <option key={a.id} value={a.id}>
                        🎯 Seguir: {a.name}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            )}
          </div>

          {/* SELECTED ACTOR INSPECTOR */}
          {selectedActor ? (
            <div className="rounded-xl border border-zinc-800 bg-zinc-950/75 p-3 space-y-3">
              <div className="flex items-center justify-between gap-2">
                <input
                  value={selectedActor.name}
                  onChange={(e) => updateActor(selectedActor.id, { name: e.target.value })}
                  className="flex-1 rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-xs font-bold text-emerald-300"
                />
                <button
                  onClick={addActorKeyframeAtCurrentTime}
                  className="rounded border border-sky-500/40 bg-sky-500/15 px-2 py-1 text-[10px] font-bold text-sky-200 hover:bg-sky-500 hover:text-zinc-950 shrink-0"
                  title="Salvar posição/rotação deste ator na timeline no tempo atual"
                >
                  + Keyframe
                </button>
              </div>

              {/* Transform XYZ + Heading + Scale */}
              {/* ASSET SOURCE: ORIGINAL (VANILLA IMG) VS MODLOADER */}
              {(selectedActor.kind === "ped" ||
                selectedActor.kind === "vehicle" ||
                selectedActor.kind === "prop") && (
                <div className="rounded-lg border border-purple-500/30 bg-purple-500/5 p-2 space-y-1.5">
                  <div className="flex items-center justify-between text-[10px]">
                    <span className="font-bold text-purple-200">
                      🧩 Versão do Modelo ({selectedActor.modelName})
                    </span>
                    <span className="text-[9px] text-zinc-400">
                      {selectedModOverrides.length > 0
                        ? `${selectedModOverrides.length} no ModLoader`
                        : "sem override"}
                    </span>
                  </div>
                  <div className="grid grid-cols-2 gap-1 text-[10px] font-semibold">
                    <button
                      onClick={() =>
                        updateActor(selectedActor.id, {
                          assetSource: "original",
                          modFolder: null,
                        })
                      }
                      className={`rounded border py-1 transition ${
                        (selectedActor.assetSource ?? "original") === "original"
                          ? "border-amber-400 bg-amber-500/20 text-amber-200"
                          : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      🎮 Original (Jogo)
                    </button>
                    <button
                      onClick={() =>
                        updateActor(selectedActor.id, {
                          assetSource: "modloader",
                          modFolder:
                            selectedActor.modFolder ??
                            selectedModOverrides[0]?.mod_folder ??
                            null,
                        })
                      }
                      className={`rounded border py-1 transition ${
                        selectedActor.assetSource === "modloader"
                          ? "border-purple-400 bg-purple-500/25 text-purple-100"
                          : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      🧩 ModLoader
                    </button>
                  </div>
                  {selectedActor.assetSource === "modloader" && (
                    <div className="space-y-1">
                      <select
                        value={selectedActor.modFolder ?? ""}
                        onChange={(e) =>
                          updateActor(selectedActor.id, {
                            assetSource: "modloader",
                            modFolder: e.target.value || null,
                          })
                        }
                        className="w-full rounded border border-purple-500/40 bg-zinc-950 px-1.5 py-1 text-[10px] text-purple-100"
                      >
                        <option value="">Automático (1º override no ModLoader)</option>
                        {selectedModOverrides.map((ov) => (
                          <option key={ov.mod_folder} value={ov.mod_folder}>
                            📁 {ov.mod_folder} [
                            {[ov.dff_path ? "DFF" : null, ov.txd_path ? "TXD" : null]
                              .filter(Boolean)
                              .join(" + ")}
                            ]
                          </option>
                        ))}
                      </select>
                      {selectedModOverrides.length === 0 && (
                        <div className="text-[9px] text-amber-300/80">
                          Nenhum `{selectedActor.modelName}.dff` ou `{selectedActor.txdName || selectedActor.modelName}.txd` encontrado em `modloader/` (usando fallback original).
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}

              <div className="grid grid-cols-3 gap-1.5">
                {(["X", "Y", "Z"] as const).map((axis, idx) => (
                  <div key={axis}>
                    <label className="block text-[9px] text-zinc-500">Pos {axis}</label>
                    <input
                      type="number"
                      step={0.25}
                      value={selectedActor.pos[idx]}
                      onChange={(e) => {
                        const nextPos: [number, number, number] = [...selectedActor.pos];
                        nextPos[idx] = Number(e.target.value) || 0;
                        updateActor(selectedActor.id, { pos: nextPos });
                      }}
                      className="w-full rounded border border-zinc-800 bg-zinc-900 px-1.5 py-0.5 font-mono text-[11px]"
                    />
                  </div>
                ))}
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                <div>
                  <label className="block text-[9px] text-zinc-500">Rotação Z (Direção °)</label>
                  <input
                    type="range"
                    min={-180}
                    max={180}
                    value={selectedActor.rotZ}
                    onChange={(e) =>
                      updateActor(selectedActor.id, { rotZ: Number(e.target.value) })
                    }
                    className="w-full accent-amber-400"
                  />
                </div>
                <div>
                  <label className="block text-[9px] text-zinc-500">
                    Escala ({selectedActor.scale.toFixed(2)}x)
                  </label>
                  <input
                    type="range"
                    min={0.2}
                    max={3.0}
                    step={0.05}
                    value={selectedActor.scale}
                    onChange={(e) =>
                      updateActor(selectedActor.id, { scale: Number(e.target.value) })
                    }
                    className="w-full accent-amber-400"
                  />
                </div>
              </div>

              {/* CJ WARDROBE SELECTOR (ONLY WHEN ACTOR IS CJ) */}
              {isCjActor(selectedActor) && (
                <div className="space-y-2 border-t border-amber-500/30 pt-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex items-center gap-1.5 text-[11px] font-bold text-amber-300">
                      <Shirt className="h-3.5 w-3.5" /> Guarda-Roupa do CJ
                    </span>
                    <button
                      onClick={() => setShowCjWardrobe(true)}
                      className="rounded-md border border-amber-400/60 bg-amber-500/20 px-2 py-0.5 text-[10px] font-bold text-amber-200 hover:bg-amber-400 hover:text-zinc-950"
                    >
                      👕 Seletor de Roupas
                    </button>
                  </div>

                  {/* Quick 1-click outfit presets */}
                  <div className="flex flex-wrap gap-1">
                    {DIRECTOR_CJ_OUTFIT_PRESETS.map((pr) => (
                      <button
                        key={pr.id}
                        onClick={() => {
                          updateActor(selectedActor.id, { cjOutfit: { ...pr.outfit } });
                          notify("ok", `Visual "${pr.label}" aplicado no CJ!`);
                        }}
                        className="rounded border border-zinc-800 bg-zinc-900 px-1.5 py-0.5 text-[10px] text-zinc-200 hover:border-amber-400 hover:text-amber-200"
                      >
                        {pr.emoji} {pr.label}
                      </button>
                    ))}
                  </div>

                  {/* Active pieces compact summary */}
                  {(() => {
                    const o = { ...DEFAULT_CJ_OUTFIT, ...(selectedActor.cjOutfit ?? {}) };
                    const pills = o.special
                      ? [`Especial: ${o.special.txd}`, `Cabeça: ${o.head?.txd ?? "player_face"}`]
                      : [
                          `Torso: ${o.torso?.txd ?? "player_torso"}`,
                          `Cabeça: ${o.head?.txd ?? "player_face"}`,
                          `Calça: ${o.legs?.txd ?? "player_legs"}`,
                          `Pés: ${o.feet?.txd ?? "feet"}`,
                          ...(o.hat ? [`Chapéu: ${o.hat.txd}`] : []),
                          ...(o.glasses ? [`Óculos: ${o.glasses.txd}`] : []),
                          ...(o.necklace ? [`Colar: ${o.necklace.txd}`] : []),
                          ...(o.watch ? [`Relógio: ${o.watch.txd}`] : []),
                        ];
                    return (
                      <div className="flex flex-wrap gap-1">
                        {pills.map((label) => (
                          <span
                            key={label}
                            className="rounded border border-zinc-800 bg-zinc-900/90 px-1.5 py-0.5 font-mono text-[9px] text-zinc-300"
                          >
                            {label}
                          </span>
                        ))}
                      </div>
                    );
                  })()}
                </div>
              )}

              {/* PED ANIMATION (.IFP) & WEAPON IN HAND */}
              {selectedActor.kind === "ped" && (
                <div className="space-y-2.5 border-t border-zinc-800 pt-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] font-bold text-emerald-300 flex items-center gap-1.5">
                      <Sparkles className="h-3.5 w-3.5" /> Animação .IFP
                    </span>
                    <button
                      onClick={() => setShowAnimPicker(true)}
                      className="rounded-md border border-emerald-500/50 bg-emerald-500/20 px-2 py-0.5 text-[10px] font-bold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
                      title="Abrir tela de seleção de grupos e animações com preview 3D no male01"
                    >
                      🎬 Catálogo (Preview male01)
                    </button>
                  </div>

                  <div>
                    <label className="block text-[9px] text-zinc-500 mb-0.5">
                      Arquivo .IFP ({ifpEntriesSorted.length})
                    </label>
                    <select
                      value={selectedActor.ifpRef?.name ?? ""}
                      onChange={(e) => {
                        const found: GameIfpEntry | undefined = ifpEntriesSorted.find(
                          (x) => x.name === e.target.value
                        );
                        if (!found) {
                          updateActor(selectedActor.id, { ifpRef: null, animName: null });
                          return;
                        }
                        const refObj: DirectorIfpRef = {
                          name: found.name,
                          filePath: found.file_path,
                          imgPath: found.img_path,
                          entryName: found.entry_name,
                        };
                        updateActor(selectedActor.id, { ifpRef: refObj, animName: null });
                        void ensureIfpListLoaded(refObj).then((list) => {
                          if (list.length > 0) {
                            updateActor(selectedActor.id, {
                              ifpRef: refObj,
                              animName: list[0]!.name,
                            });
                          }
                        });
                      }}
                      className="w-full rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-[11px]"
                    >
                      <option value="">(Sem Animação — Pose T)</option>
                      {ifpEntriesSorted.map((entry) => (
                        <option key={`${entry.source_label}_${entry.name}`} value={entry.name}>
                          {entry.name} ({entry.source_label})
                        </option>
                      ))}
                    </select>
                  </div>

                  {selectedActor.ifpRef && (
                    <div className="space-y-1.5">
                      <input
                        value={ifpAnimSearch}
                        onChange={(e) => setIfpAnimSearch(e.target.value)}
                        placeholder="Filtrar animação (idle, walk, dance, gun)..."
                        className="w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 text-[11px]"
                      />
                      {loadingIfpKey === selectedPedIfpKey ? (
                        <div className="flex items-center gap-1.5 text-[11px] text-zinc-400 py-2">
                          <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-400" />
                          Lendo animações...
                        </div>
                      ) : (
                        <div className="max-h-32 overflow-y-auto rounded border border-zinc-800 bg-zinc-900/80 divide-y divide-zinc-800/50">
                          {selectedPedAnims.slice(0, 80).map((an) => (
                            <button
                              key={an.name}
                              onClick={() =>
                                updateActor(selectedActor.id, { animName: an.name })
                              }
                              className={`flex w-full items-center justify-between px-2 py-1 text-left text-[11px] ${
                                selectedActor.animName?.toLowerCase() === an.name.toLowerCase()
                                  ? "bg-emerald-500/20 font-bold text-emerald-300"
                                  : "text-zinc-300 hover:bg-zinc-800"
                              }`}
                            >
                              <span className="font-mono truncate">{an.name}</span>
                              <span className="font-mono text-[9px] text-zinc-500">
                                {an.duration.toFixed(1)}s
                              </span>
                            </button>
                          ))}
                        </div>
                      )}

                      <div className="grid grid-cols-2 gap-2 pt-1">
                        <div>
                          <label className="block text-[9px] text-zinc-500">
                            Velocidade ({selectedActor.animSpeed.toFixed(2)}x)
                          </label>
                          <input
                            type="range"
                            min={0.1}
                            max={2.5}
                            step={0.05}
                            value={selectedActor.animSpeed}
                            onChange={(e) =>
                              updateActor(selectedActor.id, {
                                animSpeed: Number(e.target.value),
                              })
                            }
                            className="w-full accent-emerald-400"
                          />
                        </div>
                        <div className="flex flex-col justify-center gap-1 text-[10px]">
                          <label className="flex items-center gap-1.5 cursor-pointer">
                            <input
                              type="checkbox"
                              checked={selectedActor.animLoop}
                              onChange={(e) =>
                                updateActor(selectedActor.id, { animLoop: e.target.checked })
                              }
                              className="accent-emerald-400"
                            />
                            Loop Contínuo
                          </label>
                          <label className="flex items-center gap-1.5 cursor-pointer">
                            <input
                              type="checkbox"
                              checked={selectedActor.rootLock}
                              onChange={(e) =>
                                updateActor(selectedActor.id, { rootLock: e.target.checked })
                              }
                              className="accent-emerald-400"
                            />
                            Travar Raiz
                          </label>
                        </div>
                      </div>
                    </div>
                  )}

                  {/* Weapon in Right Hand */}
                  <div className="border-t border-zinc-800 pt-2">
                    <label className="block text-[10px] font-semibold text-amber-300 mb-1">
                      🔫 Arma na Mão Direita
                    </label>
                    <select
                      value={selectedActor.weaponModel ?? ""}
                      onChange={(e) => {
                        const chosen = WEAPON_HAND_PRESETS.find((w) => w.model === e.target.value);
                        updateActor(selectedActor.id, {
                          weaponModel: chosen?.model || null,
                          weaponTxd: chosen?.txd || null,
                        });
                      }}
                      className="w-full rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-[11px]"
                    >
                      {WEAPON_HAND_PRESETS.map((w) => (
                        <option key={w.model || "none"} value={w.model}>
                          {w.label}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
              )}

              {/* VEHICLE CONTROLS */}
              {selectedActor.kind === "vehicle" && (
                <div className="space-y-2 border-t border-zinc-800 pt-2.5">
                  <div className="text-[11px] font-bold text-sky-300">
                    🚗 Pintura, Rodas & Faróis
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <label className="flex items-center gap-2 rounded border border-zinc-800 bg-zinc-900 px-2 py-1 text-[11px]">
                      <input
                        type="color"
                        value={selectedActor.color1 ?? "#f59e0b"}
                        onChange={(e) =>
                          updateActor(selectedActor.id, { color1: e.target.value })
                        }
                        className="h-5 w-6 bg-transparent border-0 cursor-pointer"
                      />
                      Cor 1
                    </label>
                    <label className="flex items-center gap-2 rounded border border-zinc-800 bg-zinc-900 px-2 py-1 text-[11px]">
                      <input
                        type="color"
                        value={selectedActor.color2 ?? "#18181b"}
                        onChange={(e) =>
                          updateActor(selectedActor.id, { color2: e.target.value })
                        }
                        className="h-5 w-6 bg-transparent border-0 cursor-pointer"
                      />
                      Cor 2
                    </label>
                  </div>
                  <div>
                    <label className="block text-[10px] text-zinc-400">
                      Giro das Rodas ({selectedActor.wheelSpinSpeed ?? 0})
                    </label>
                    <input
                      type="range"
                      min={-12}
                      max={12}
                      step={1}
                      value={selectedActor.wheelSpinSpeed ?? 0}
                      onChange={(e) =>
                        updateActor(selectedActor.id, {
                          wheelSpinSpeed: Number(e.target.value),
                        })
                      }
                      className="w-full accent-sky-400"
                    />
                  </div>
                  <label className="flex items-center gap-2 text-[11px] cursor-pointer">
                    <input
                      type="checkbox"
                      checked={Boolean(selectedActor.headlightsOn)}
                      onChange={(e) =>
                        updateActor(selectedActor.id, { headlightsOn: e.target.checked })
                      }
                      className="accent-amber-400"
                    />
                    💡 Ligar Faróis Dianteiros (SpotLight)
                  </label>
                </div>
              )}

              {/* CINEMATIC LIGHT CONTROLS */}
              {selectedActor.kind === "light" && (
                <div className="space-y-2 border-t border-zinc-800 pt-2.5">
                  <div className="text-[11px] font-bold text-yellow-300">
                    💡 Luz Cinematográfica
                  </div>
                  <label className="flex items-center gap-2 rounded border border-zinc-800 bg-zinc-900 px-2 py-1 text-[11px]">
                    <input
                      type="color"
                      value={selectedActor.lightColor ?? "#ffdca8"}
                      onChange={(e) =>
                        updateActor(selectedActor.id, { lightColor: e.target.value })
                      }
                      className="h-5 w-7 bg-transparent border-0"
                    />
                    Cor da Luz
                  </label>
                  <div>
                    <label className="block text-[10px] text-zinc-400">
                      Intensidade ({selectedActor.lightIntensity ?? 8})
                    </label>
                    <input
                      type="range"
                      min={1}
                      max={40}
                      value={selectedActor.lightIntensity ?? 8}
                      onChange={(e) =>
                        updateActor(selectedActor.id, {
                          lightIntensity: Number(e.target.value),
                        })
                      }
                      className="w-full accent-yellow-400"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] text-zinc-400">
                      Alcance ({selectedActor.lightDistance ?? 35}m)
                    </label>
                    <input
                      type="range"
                      min={5}
                      max={120}
                      value={selectedActor.lightDistance ?? 35}
                      onChange={(e) =>
                        updateActor(selectedActor.id, {
                          lightDistance: Number(e.target.value),
                        })
                      }
                      className="w-full accent-yellow-400"
                    />
                  </div>
                </div>
              )}

              {/* VFX EFFECT CONTROLS (FIRE, EXPLOSION, BUBBLES, ETC.) */}
              {selectedActor.kind === "effect" && (
                <div className="space-y-2 border-t border-zinc-800 pt-2.5">
                  <div className="text-[11px] font-bold text-orange-300">
                    🔥 Efeito oficial do jogo (effects.fxp) &amp; Janela na Timeline
                  </div>

                  <div>
                    <label className="block text-[10px] text-zinc-400 mb-0.5">Sistema de partículas</label>
                    <select
                      value={selectedActor.effectType ?? ""}
                      onChange={(e) => {
                        const nextType: DirectorEffectType = e.target.value;
                        updateActor(selectedActor.id, {
                          effectType: nextType,
                          modelName: nextType,
                          txdName: "effectsPC",
                        });
                      }}
                      className="w-full rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-[11px] text-zinc-100"
                    >
                      {selectedActor.effectType &&
                        !fxSystems.some((s) => s.name === selectedActor.effectType) && (
                          <option value={selectedActor.effectType}>
                            ⚠ {selectedActor.effectType} (não existe no effects.fxp)
                          </option>
                        )}
                      {groupFxSystems(fxSystems, "").map(([category, list]) => (
                        <optgroup key={category} label={`${fxCategoryStyle(category).emoji} ${category}`}>
                          {list.map((fx) => (
                            <option key={fx.name} value={fx.name}>
                              {fx.label} — {fx.name}
                            </option>
                          ))}
                        </optgroup>
                      ))}
                    </select>
                    {(() => {
                      const sys = fxSystems.find((s) => s.name === selectedActor.effectType);
                      if (!sys) return null;
                      return (
                        <div className="mt-0.5 text-[9px] text-zinc-500">
                          {sys.play_mode === 0 ? "Único (one-shot)" : "Contínuo (loop)"} · duração{" "}
                          {sys.length.toFixed(2)}s · {sys.prims.length} emissor(es) · texturas{" "}
                          {[...new Set(sys.prims.flatMap((p) => p.textures))].join(", ")}
                        </div>
                      );
                    })()}
                  </div>

                  {/* Start / End Time on Timeline */}
                  <div className="grid grid-cols-2 gap-1.5">
                    <div className="rounded border border-zinc-800 bg-zinc-900/70 p-1.5">
                      <div className="flex items-center justify-between text-[10px] text-zinc-400 mb-0.5">
                        <span>Início (s)</span>
                        <button
                          onClick={() =>
                            updateActor(selectedActor.id, {
                              effectStartTime: Number(
                                Math.min(
                                  (selectedActor.effectEndTime ?? duration) - 0.1,
                                  currentTime
                                ).toFixed(2)
                              ),
                            })
                          }
                          className="text-[9px] text-orange-300 hover:underline"
                          title="Usar o tempo atual da timeline"
                        >
                          = Agora
                        </button>
                      </div>
                      <input
                        type="number"
                        step={0.1}
                        min={0}
                        max={duration}
                        value={selectedActor.effectStartTime ?? 0}
                        onChange={(e) =>
                          updateActor(selectedActor.id, {
                            effectStartTime: Math.max(0, Math.min(duration, Number(e.target.value))),
                          })
                        }
                        className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-[11px] text-zinc-100"
                      />
                    </div>
                    <div className="rounded border border-zinc-800 bg-zinc-900/70 p-1.5">
                      <div className="flex items-center justify-between text-[10px] text-zinc-400 mb-0.5">
                        <span>Fim (s)</span>
                        <button
                          onClick={() =>
                            updateActor(selectedActor.id, {
                              effectEndTime: Number(
                                Math.max(
                                  (selectedActor.effectStartTime ?? 0) + 0.1,
                                  currentTime
                                ).toFixed(2)
                              ),
                            })
                          }
                          className="text-[9px] text-orange-300 hover:underline"
                          title="Usar o tempo atual da timeline"
                        >
                          = Agora
                        </button>
                      </div>
                      <input
                        type="number"
                        step={0.1}
                        min={0}
                        max={duration}
                        value={selectedActor.effectEndTime ?? duration}
                        onChange={(e) =>
                          updateActor(selectedActor.id, {
                            effectEndTime: Math.max(0, Math.min(duration, Number(e.target.value))),
                          })
                        }
                        className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-[11px] text-zinc-100"
                      />
                    </div>
                  </div>

                  {(() => {
                    const sys = fxSystems.find((s) => s.name === selectedActor.effectType);
                    if (sys && sys.play_mode !== 0) {
                      return (
                        <div className="text-[10px] text-zinc-500">
                          Sistema contínuo: emite durante toda a janela; ao fim, as partículas vivas
                          terminam a vida naturalmente.
                        </div>
                      );
                    }
                    const triggers = [...(selectedActor.effectTriggers ?? [])].sort((a, b) => a - b);
                    return (
                      <div className="space-y-1.5">
                        <label className="flex items-center gap-2 text-[11px] cursor-pointer">
                          <input
                            type="checkbox"
                            checked={selectedActor.effectLoop ?? false}
                            onChange={(e) =>
                              updateActor(selectedActor.id, { effectLoop: e.target.checked })
                            }
                            className="accent-orange-400"
                          />
                          Repetir a cada {sys ? sys.length.toFixed(2) : "?"}s durante a janela
                        </label>
                        <div className="rounded border border-zinc-800 bg-zinc-900/70 p-1.5">
                          <div className="mb-1 flex items-center justify-between text-[10px] text-zinc-400">
                            <span>Disparos extras ({triggers.length})</span>
                            <button
                              onClick={() =>
                                updateActor(selectedActor.id, {
                                  effectTriggers: [
                                    ...triggers.filter((t) => Math.abs(t - currentTime) > 0.005),
                                    Number(currentTime.toFixed(3)),
                                  ].sort((a, b) => a - b),
                                })
                              }
                              className="rounded bg-orange-500/20 px-1.5 py-0.5 text-[9px] font-semibold text-orange-200 hover:bg-orange-500/30"
                              title="Dispara o efeito de novo no tempo atual (ex.: cada tiro)"
                            >
                              + Disparar em {formatTimelineSec(currentTime)}
                            </button>
                          </div>
                          {triggers.length === 0 ? (
                            <div className="text-[9px] text-zinc-600">
                              O efeito dispara no início da janela. Adicione disparos para tiros,
                              explosões em sequência etc.
                            </div>
                          ) : (
                            <div className="flex flex-wrap gap-1">
                              {triggers.map((t) => (
                                <button
                                  key={t}
                                  onClick={() =>
                                    updateActor(selectedActor.id, {
                                      effectTriggers: triggers.filter((x) => x !== t),
                                    })
                                  }
                                  className="rounded bg-zinc-800 px-1.5 py-0.5 font-mono text-[9px] text-zinc-300 hover:bg-red-500/30 hover:text-red-200"
                                  title="Remover este disparo"
                                >
                                  {t.toFixed(2)}s ✕
                                </button>
                              ))}
                            </div>
                          )}
                        </div>
                      </div>
                    );
                  })()}
                </div>
              )}

              {(selectedActor.kind === "ped" ||
                selectedActor.kind === "vehicle" ||
                selectedActor.kind === "prop") && (
                <TextureVisibilityPanel
                  actor={selectedActor}
                  getRoot={getSelectedActorRoot}
                  currentTime={currentTime}
                  onChange={(patch) => updateActor(selectedActor.id, patch)}
                />
              )}

              {/* BONE ATTACHMENT (ATTACH TO ANY PED BONE — HAND, HEAD, BACK, ETC.) */}
              {selectedActor.kind !== "ped" && (
                <div className="space-y-2 border-t border-zinc-800 pt-2.5">
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] font-bold text-purple-300 flex items-center gap-1.5">
                      <Link2 className="h-3.5 w-3.5" /> Grudar em Osso (Attach)
                    </span>
                    {selectedActor.attachment && (
                      <button
                        onClick={() => updateActor(selectedActor.id, { attachment: null })}
                        className="text-[10px] text-rose-400 hover:underline"
                      >
                        Desgrudar
                      </button>
                    )}
                  </div>

                  <div>
                    <label className="block text-[9px] text-zinc-500 mb-0.5">
                      Personagem Alvo
                    </label>
                    <select
                      value={selectedActor.attachment?.targetActorId ?? ""}
                      onChange={(e) => {
                        const targetId = e.target.value;
                        if (!targetId) {
                          updateActor(selectedActor.id, { attachment: null });
                          return;
                        }
                        const targetIsVehicle = actors.find((a) => a.id === targetId)?.kind === "vehicle";
                        const seatDefault: VehicleSeat | null =
                          targetIsVehicle && selectedActor.kind === "ped" ? "driver" : null;
                        updateActor(selectedActor.id, {
                          attachment: selectedActor.attachment
                            ? {
                                ...selectedActor.attachment,
                                targetActorId: targetId,
                                seat: targetIsVehicle ? (selectedActor.attachment.seat ?? seatDefault) : null,
                              }
                            : {
                                targetActorId: targetId,
                                boneId: targetIsVehicle ? 0 : 24, // R Hand default for ped targets
                                offsetPos: [0, 0, 0],
                                offsetRot: [0, 0, 0],
                                seat: seatDefault,
                              },
                        });
                      }}
                      className="w-full rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-[11px]"
                    >
                      <option value="">(Solto no Cenário)</option>
                      {actors
                        .filter((a) => a.kind === "ped" && a.id !== selectedActor.id)
                        .map((ped) => (
                          <option key={ped.id} value={ped.id}>
                            🧍 {ped.name}
                          </option>
                        ))}
                      {actors
                        .filter((a) => a.kind === "vehicle" && a.id !== selectedActor.id)
                        .map((veh) => (
                          <option key={veh.id} value={veh.id}>
                            🚗 {veh.name}
                          </option>
                        ))}
                    </select>
                  </div>

                  {selectedActor.attachment &&
                    actors.find((a) => a.id === selectedActor.attachment?.targetActorId)?.kind === "vehicle" && (
                      <div className="space-y-1 rounded-lg border border-purple-500/30 bg-purple-950/20 p-2">
                        <label className="block text-[9px] text-zinc-400 mb-0.5">Assento</label>
                        <select
                          value={selectedActor.attachment.seat ?? ""}
                          onChange={(e) =>
                            updateActor(selectedActor.id, {
                              attachment: {
                                ...selectedActor.attachment!,
                                seat: (e.target.value || null) as VehicleSeat | null,
                              },
                            })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-[11px] text-purple-200"
                        >
                          <option value="">(Livre: só o offset)</option>
                          <option value="driver">Motorista (anim CAR_sit)</option>
                          <option value="passenger">Passageiro (anim CAR_sitp)</option>
                          <option value="rear_left">Traseiro esquerdo</option>
                          <option value="rear_right">Traseiro direito</option>
                        </select>
                        <p className="text-[9px] text-zinc-500">
                          Usa o ponto real do assento do modelo (ped_frontseat / ped_backseat). O offset abaixo vira ajuste fino.
                        </p>
                      </div>
                    )}

                  {selectedActor.attachment && (
                    <div className="space-y-2 rounded-lg border border-purple-500/30 bg-purple-950/20 p-2">
                      {actors.find((a) => a.id === selectedActor.attachment?.targetActorId)?.kind !== "vehicle" && (
                      <div>
                        <label className="block text-[9px] text-zinc-400 mb-0.5">
                          Osso / Parte do Corpo
                        </label>
                        <select
                          value={selectedActor.attachment.boneId}
                          onChange={(e) =>
                            updateActor(selectedActor.id, {
                              attachment: {
                                ...selectedActor.attachment!,
                                boneId: Number(e.target.value),
                              },
                            })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-[11px] text-purple-200"
                        >
                          {ATTACH_BONE_OPTIONS.map((b) => (
                            <option key={b.id} value={b.id}>
                              {b.label}
                            </option>
                          ))}
                        </select>
                      </div>
                      )}

                      <div className="grid grid-cols-3 gap-1">
                        {(["X", "Y", "Z"] as const).map((ax, i) => (
                          <div key={`ap_${ax}`}>
                            <label className="block text-[9px] text-zinc-500">Offset {ax}</label>
                            <input
                              type="number"
                              step={0.02}
                              value={selectedActor.attachment!.offsetPos[i]}
                              onChange={(e) => {
                                const nextOff: [number, number, number] = [
                                  ...selectedActor.attachment!.offsetPos,
                                ];
                                nextOff[i] = Number(e.target.value) || 0;
                                updateActor(selectedActor.id, {
                                  attachment: {
                                    ...selectedActor.attachment!,
                                    offsetPos: nextOff,
                                  },
                                });
                              }}
                              className="w-full rounded border border-zinc-800 bg-zinc-950 px-1 py-0.5 font-mono text-[10px]"
                            />
                          </div>
                        ))}
                      </div>

                      <div className="grid grid-cols-3 gap-1">
                        {(["RotX°", "RotY°", "RotZ°"] as const).map((ax, i) => (
                          <div key={`ar_${ax}`}>
                            <label className="block text-[9px] text-zinc-500">{ax}</label>
                            <input
                              type="number"
                              step={5}
                              value={selectedActor.attachment!.offsetRot[i]}
                              onChange={(e) => {
                                const nextRot: [number, number, number] = [
                                  ...selectedActor.attachment!.offsetRot,
                                ];
                                nextRot[i] = Number(e.target.value) || 0;
                                updateActor(selectedActor.id, {
                                  attachment: {
                                    ...selectedActor.attachment!,
                                    offsetRot: nextRot,
                                  },
                                });
                              }}
                              className="w-full rounded border border-zinc-800 bg-zinc-950 px-1 py-0.5 font-mono text-[10px]"
                            />
                          </div>
                        ))}
                      </div>

                      <button
                        onClick={() =>
                          updateActor(selectedActor.id, {
                            attachment: {
                              ...selectedActor.attachment!,
                              offsetPos: [0, 0, 0],
                              offsetRot: [0, 0, 0],
                            },
                          })
                        }
                        className="w-full rounded border border-zinc-700 bg-zinc-900 py-0.5 text-[10px] text-zinc-300 hover:bg-zinc-800"
                      >
                        Resetar Offset (0, 0, 0)
                      </button>
                    </div>
                  )}
                </div>
              )}

              {/* Actor Movement Keyframes List + Selected Keyframe Transition Editor */}
              {selectedActor.keyframes.length > 0 && (
                <div className="border-t border-zinc-800 pt-2 space-y-2">
                  <div className="text-[10px] font-bold text-sky-300">
                    Keyframes de Movimento ({selectedActor.keyframes.length}) — Clique em um para editar transição:
                  </div>
                  <div className="space-y-1 max-h-36 overflow-y-auto pr-0.5">
                    {selectedActor.keyframes.map((kf) => {
                      const isSelKf = kf.id === selectedActorKfId;
                      const eaMeta = getEasingMeta(kf.easing);
                      return (
                        <div
                          key={kf.id}
                          onClick={() => {
                            setSelectedActorKfId(kf.id);
                            scrubTimeline(kf.time);
                          }}
                          className={`flex items-center justify-between gap-1 rounded border px-1.5 py-1 text-[10px] cursor-pointer ${
                            isSelKf
                              ? "border-sky-400 bg-sky-500/20"
                              : "border-sky-500/25 bg-sky-500/5 hover:border-sky-400/60"
                          }`}
                        >
                          <div className="flex items-center gap-1 min-w-0">
                            <input
                              type="number"
                              min={0}
                              max={duration}
                              step={0.1}
                              value={kf.time}
                              onClick={(e) => e.stopPropagation()}
                              onChange={(e) =>
                                updateActorKfTime(
                                  selectedActor.id,
                                  kf.id,
                                  Number(e.target.value) || 0
                                )
                              }
                              className="w-12 rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 font-mono text-[10px] text-sky-200"
                              title="Tempo do keyframe em segundos"
                            />
                            <span className="text-zinc-500">s</span>
                            <span className="truncate rounded bg-zinc-900/90 border border-zinc-700/80 px-1 py-0.5 text-[9px] text-sky-300">
                              {eaMeta.shortLabel}
                            </span>
                          </div>
                          <div className="flex items-center gap-1 shrink-0">
                            <button
                              onClick={(e) => {
                                e.stopPropagation();
                                duplicateActorKf(selectedActor.id, kf.id);
                              }}
                              className="p-0.5 text-zinc-400 hover:text-amber-300"
                              title="Duplicar keyframe"
                            >
                              <Copy className="h-3 w-3" />
                            </button>
                            <button
                              onClick={(e) => {
                                e.stopPropagation();
                                deleteActorKf(selectedActor.id, kf.id);
                              }}
                              className="p-0.5 text-zinc-400 hover:text-rose-400"
                              title="Excluir keyframe"
                            >
                              <Trash2 className="h-3 w-3" />
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>

                  {/* Detailed Editor for Clicked Actor Keyframe (Easing Curve + Position/Rotation) */}
                  {(() => {
                    const activeKf = selectedActor.keyframes.find(
                      (k) => k.id === selectedActorKfId
                    );
                    if (!activeKf) return null;
                    const eaMeta = getEasingMeta(activeKf.easing);
                    return (
                      <div className="rounded-lg border border-sky-500/40 bg-zinc-900/90 p-2 space-y-2 text-[10px]">
                        <div className="flex items-center justify-between gap-1">
                          <span className="font-bold text-sky-200">
                            ✦ Keyframe @ {formatTimelineSec(activeKf.time)}
                          </span>
                          <button
                            onClick={() =>
                              updateActorKfFromCurrentPose(selectedActor.id, activeKf.id)
                            }
                            className="rounded border border-sky-500/40 bg-sky-500/15 px-1.5 py-0.5 text-[9px] font-semibold text-sky-200 hover:bg-sky-500 hover:text-zinc-950"
                            title="Copiar posição/rotação atual do objeto para este keyframe"
                          >
                            Atualizar Pose
                          </button>
                        </div>

                        <div>
                          <label className="block text-[9px] text-zinc-400 mb-0.5">
                            Transição / Curva de Velocidade (até o próximo keyframe)
                          </label>
                          <select
                            value={activeKf.easing === "step" ? "cut" : activeKf.easing ?? "smooth"}
                            onChange={(e) =>
                              updateActorKf(selectedActor.id, activeKf.id, {
                                easing: e.target.value as DirectorEasing,
                              })
                            }
                            className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-1 text-[10px] text-sky-100"
                          >
                            {DIRECTOR_EASING_CATALOG.map((ea) => (
                              <option key={ea.id} value={ea.id}>
                                {ea.label}
                              </option>
                            ))}
                          </select>
                        </div>

                        {/* Visual Curve SVG */}
                        <div className="rounded border border-sky-500/20 bg-zinc-950/90 p-1.5 space-y-1">
                          <svg
                            viewBox="0 0 180 48"
                            className="h-10 w-full rounded bg-zinc-900/70 border border-zinc-800"
                          >
                            <line
                              x1="6"
                              y1="36"
                              x2="174"
                              y2="36"
                              stroke="#27272a"
                              strokeDasharray="3 3"
                            />
                            <line
                              x1="6"
                              y1="12"
                              x2="174"
                              y2="12"
                              stroke="#27272a"
                              strokeDasharray="3 3"
                            />
                            <polyline
                              fill="none"
                              stroke="#38bdf8"
                              strokeWidth="2.2"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              points={buildEasingSvgPolyline(activeKf.easing, 180, 48)}
                            />
                          </svg>
                          <div className="text-[9px] text-zinc-400 leading-tight">
                            {eaMeta.description}
                          </div>
                        </div>

                        {/* Position & Heading Override on Keyframe */}
                        <div className="grid grid-cols-3 gap-1">
                          {(["X", "Y", "Z"] as const).map((ax, i) => (
                            <div key={`akf_p_${ax}`}>
                              <label className="block text-[9px] text-zinc-500">Pos {ax}</label>
                              <input
                                type="number"
                                step={0.2}
                                value={Number(activeKf.pos[i]!.toFixed(2))}
                                onChange={(e) => {
                                  const np: [number, number, number] = [...activeKf.pos];
                                  np[i] = Number(e.target.value) || 0;
                                  updateActorKf(selectedActor.id, activeKf.id, { pos: np });
                                }}
                                className="w-full rounded border border-zinc-800 bg-zinc-950 px-1 py-0.5 font-mono text-[10px]"
                              />
                            </div>
                          ))}
                        </div>
                        <div className="grid grid-cols-2 gap-1">
                          <div>
                            <label className="block text-[9px] text-zinc-500">RotZ (°)</label>
                            <input
                              type="number"
                              step={5}
                              value={Math.round(activeKf.rotZ)}
                              onChange={(e) =>
                                updateActorKf(selectedActor.id, activeKf.id, {
                                  rotZ: Number(e.target.value) || 0,
                                })
                              }
                              className="w-full rounded border border-zinc-800 bg-zinc-950 px-1 py-0.5 font-mono text-[10px]"
                            />
                          </div>
                          <div>
                            <label className="block text-[9px] text-zinc-500">Escala</label>
                            <input
                              type="number"
                              step={0.1}
                              min={0.1}
                              max={10}
                              value={Number(activeKf.scale.toFixed(2))}
                              onChange={(e) =>
                                updateActorKf(selectedActor.id, activeKf.id, {
                                  scale: Math.max(0.1, Number(e.target.value) || 1),
                                })
                              }
                              className="w-full rounded border border-zinc-800 bg-zinc-950 px-1 py-0.5 font-mono text-[10px]"
                            />
                          </div>
                        </div>
                      </div>
                    );
                  })()}
                </div>
              )}
            </div>
          ) : (
            <div className="rounded-xl border border-zinc-800/80 bg-zinc-950/50 p-4 text-center text-[11px] text-zinc-500 space-y-1">
              <p className="font-semibold text-zinc-300">Nenhum ator selecionado</p>
              <p>
                Clique em um personagem/veículo na cena ou adicione um novo na aba{" "}
                <strong>Elenco</strong> à esquerda.
              </p>
            </div>
          )}
        </aside>
      </div>

      {/* === BOTTOM CINEMATIC TIMELINE (SFM / ROCKSTAR EDITOR STYLE) === */}
      <div className="flex h-48 shrink-0 flex-col border-t border-zinc-800 bg-zinc-900/95">
        {/* Transport Controls Bar + Timeline Zoom */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 px-3 py-1.5 text-xs">
          <div className="flex items-center gap-1.5">
            <button
              onClick={() => scrubTimeline(0)}
              className="rounded border border-zinc-700 bg-zinc-950 p-1 text-zinc-300 hover:text-white"
              title="Voltar ao início (00:00)"
            >
              <SkipBack className="h-3.5 w-3.5" />
            </button>
            <button
              onClick={() => setPlaying((p) => !p)}
              className="flex items-center gap-1 rounded bg-amber-500 px-3 py-1 font-bold text-zinc-950 hover:bg-amber-400"
            >
              {playing ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
              {playing ? "Pausar" : "Play"}
            </button>
            <button
              onClick={() => setLoop((v) => !v)}
              className={`rounded border p-1 ${
                loop
                  ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                  : "border-zinc-800 bg-zinc-950 text-zinc-500"
              }`}
              title="Repetir (Loop)"
            >
              <Repeat className="h-3.5 w-3.5" />
            </button>

            <span className="ml-2 font-mono text-xs font-bold text-amber-300">
              {formatTimelineSec(currentTime)}{" "}
              <span className="text-zinc-500">/ {formatTimelineSec(duration)}</span>
            </span>

            <label
              className="ml-2 flex items-center gap-1.5 text-[11px] text-zinc-300 cursor-pointer select-none"
              title="Executar automaticamente o movimento da câmera dos keyframes ao clicar em Play"
            >
              <input
                type="checkbox"
                checked={autoCamOnPlay}
                onChange={(e) => setAutoCamOnPlay(e.target.checked)}
                className="accent-amber-400"
              />
              🎥 Animar Câmera no Play
            </label>
          </div>

          <div className="flex flex-wrap items-center gap-2 text-[11px]">
            {/* Timeline Zoom & Scroll Controls */}
            <div
              className="flex items-center gap-1 rounded-md border border-zinc-700/80 bg-zinc-950/90 px-1.5 py-0.5"
              title="Zoom na timeline (Ctrl+Scroll = Zoom · Shift+Scroll ou botão do meio = Rolar horizontal)"
            >
              <button
                onClick={() => applyTimelineZoom(timelineZoom / 1.4)}
                disabled={timelineZoom <= 1.01}
                className="rounded p-0.5 text-zinc-300 hover:bg-zinc-800 hover:text-white disabled:opacity-35"
                title="Diminuir zoom da timeline"
              >
                <ZoomOut className="h-3.5 w-3.5" />
              </button>
              <input
                type="range"
                min={1}
                max={20}
                step={0.1}
                value={timelineZoom}
                onChange={(e) => applyTimelineZoom(parseFloat(e.target.value))}
                className="w-20 cursor-pointer accent-amber-400"
                title={`Zoom da timeline: ${timelineZoom.toFixed(1)}x`}
              />
              <button
                onClick={() => applyTimelineZoom(timelineZoom * 1.4)}
                disabled={timelineZoom >= 19.99}
                className="rounded p-0.5 text-zinc-300 hover:bg-zinc-800 hover:text-white disabled:opacity-35"
                title="Aumentar zoom da timeline"
              >
                <ZoomIn className="h-3.5 w-3.5" />
              </button>
              <span className="w-9 text-center font-mono text-[10px] font-bold text-amber-300">
                {timelineZoom.toFixed(1)}x
              </span>
              {timelineZoom > 1.05 && (
                <>
                  <button
                    onClick={centerTimelineOnPlayhead}
                    className="rounded border border-zinc-700 bg-zinc-900 px-1 py-0.5 text-[10px] text-zinc-200 hover:border-amber-400 hover:text-amber-200"
                    title="Centralizar scroll horizontal na agulha atual"
                  >
                    <Crosshair className="h-3 w-3" />
                  </button>
                  <button
                    onClick={() => applyTimelineZoom(1)}
                    className="rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 font-mono text-[9px] text-zinc-300 hover:border-amber-400 hover:text-amber-200"
                    title="Resetar zoom para 1.0x (ver toda a duração)"
                  >
                    1x
                  </button>
                </>
              )}
            </div>

            <div className="flex items-center gap-1">
              {[
                { label: "15s", val: 15 },
                { label: "30s", val: 30 },
                { label: "1m", val: 60 },
                { label: "3m", val: 180 },
              ].map((preset) => (
                <button
                  key={preset.val}
                  onClick={() => setDuration(preset.val)}
                  className={`rounded border px-1.5 py-0.5 font-mono text-[10px] transition ${
                    duration === preset.val
                      ? "border-amber-400 bg-amber-500/20 text-amber-200 font-bold"
                      : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:border-zinc-600 hover:text-zinc-200"
                  }`}
                >
                  {preset.label}
                </button>
              ))}
            </div>
            <label className="flex items-center gap-1.5 text-zinc-400">
              Duração (s):
              <input
                type="number"
                min={3}
                max={600}
                value={duration}
                onChange={(e) => setDuration(Math.max(3, Math.min(600, Number(e.target.value) || 15)))}
                className="w-16 rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 text-center font-mono text-zinc-100"
              />
            </label>
          </div>
        </div>

        {/* Zoomable + Horizontally & Vertically Scrollable Multi-Track Timeline */}
        <div
          ref={timelineScrollRef}
          onWheel={handleTimelineWheel}
          onPointerDown={startTimelineMiddlePan}
          className="flex-1 overflow-x-auto overflow-y-auto px-2 pb-2"
        >
          <div
            className="space-y-1.5"
            style={{ width: `${TIMELINE_LABEL_COL_W + timelineContentWidthPx + 8}px` }}
          >
            {/* Sticky Interactive Time Ruler (Zoom-Adaptive Ticks + Playhead Handle) */}
            <div className="sticky top-0 z-30 flex items-center bg-zinc-900/95 pt-1.5 pb-1 border-b border-zinc-800/80">
              <div
                className="sticky left-0 z-40 shrink-0 bg-zinc-900/95 pr-2 font-mono text-[10px] font-bold text-zinc-400 flex items-center justify-between"
                style={{ width: `${TIMELINE_LABEL_COL_W}px` }}
              >
                <span>⏱️ TEMPO</span>
                {timelineZoom > 1.05 && (
                  <span className="text-[9px] font-normal text-amber-400/90">
                    {timelineZoom.toFixed(1)}x
                  </span>
                )}
              </div>
              <div
                onPointerDown={startTimelineRulerScrub}
                className="relative h-6 shrink-0 rounded border border-zinc-800 bg-zinc-950 cursor-ew-resize select-none overflow-hidden"
                style={{ width: `${timelineContentWidthPx}px` }}
                title="Clique ou arraste na régua para mover a agulha · Ctrl+Scroll = Zoom · Shift+Scroll = Rolar horizontal"
              >
                {/* Adaptive Ruler Ticks */}
                {timelineRulerTicks.map((tk) => (
                  <div
                    key={`tk_${tk.time}`}
                    className="pointer-events-none absolute top-0 bottom-0"
                    style={{ left: `${tk.pct}%` }}
                  >
                    <div
                      className={`w-px ${
                        tk.major ? "h-3 bg-zinc-500/80" : "h-1.5 bg-zinc-700/70"
                      }`}
                    />
                    {tk.major && (
                      <span className="absolute top-2.5 left-1 font-mono text-[9px] text-zinc-400 whitespace-nowrap">
                        {tk.label}
                      </span>
                    )}
                  </div>
                ))}
                {/* Playhead Handle & Line */}
                <div
                  className="pointer-events-none absolute top-0 bottom-0 z-20"
                  style={{ left: `${(currentTime / Math.max(1, duration)) * 100}%` }}
                >
                  <div className="absolute -left-1.5 top-0 h-2.5 w-3 rounded-b-sm bg-rose-500 shadow" />
                  <div className="absolute left-0 top-0 bottom-0 w-0.5 bg-rose-500" />
                </div>
              </div>
            </div>

            {/* Camera Keyframe Track */}
            <div className="flex items-center">
              <span
                className="sticky left-0 z-20 shrink-0 bg-zinc-900/95 pr-2 text-[10px] font-bold text-amber-400 truncate"
                style={{ width: `${TIMELINE_LABEL_COL_W}px` }}
              >
                🎥 Câmera ({cameraKeyframes.length})
              </span>
              <div
                onPointerDown={startTimelineRulerScrub}
                className="relative h-6 shrink-0 rounded border border-zinc-800 bg-zinc-950/90"
                style={{ width: `${timelineContentWidthPx}px` }}
              >
                {/* Playhead vertical line */}
                <div
                  className="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-rose-500 z-20"
                  style={{ left: `${(currentTime / Math.max(1, duration)) * 100}%` }}
                />
                {cameraKeyframes.map((kf) => (
                  <button
                    key={kf.id}
                    onPointerDown={(e) =>
                      startTimelineKfDrag(
                        e,
                        () => {
                          setSelectedCamKfId(kf.id);
                          scrubTimeline(kf.time);
                          const cam = cameraRef.current;
                          const orbit = orbitRef.current;
                          if (cam && orbit) {
                            cam.position.set(kf.pos[0], kf.pos[1], kf.pos[2]);
                            orbit.target.set(kf.target[0], kf.target[1], kf.target[2]);
                            cam.fov = kf.fov;
                            cam.updateProjectionMatrix();
                            setLiveFov(kf.fov);
                            orbit.update();
                          }
                        },
                        (nextT) => {
                          setSelectedCamKfId(kf.id);
                          updateCameraKf(kf.id, { time: nextT });
                        }
                      )
                    }
                    title={`Câmera @ ${kf.time.toFixed(2)}s (FOV ${kf.fov}°, ${getEasingMeta(kf.easing).label}) — Clique para editar curva ou arraste`}
                    className={`absolute top-1/2 -translate-x-1/2 -translate-y-1/2 h-3.5 w-3.5 rotate-45 border z-10 cursor-ew-resize transition ${
                      kf.id === selectedCamKfId
                        ? "border-white bg-amber-300 scale-125"
                        : kf.easing === "cut" || kf.easing === "step"
                          ? "border-rose-200 bg-rose-500 hover:scale-110"
                          : "border-amber-200 bg-amber-500 hover:scale-110"
                    }`}
                    style={{ left: `${(kf.time / Math.max(1, duration)) * 100}%` }}
                  />
                ))}
              </div>
            </div>

            {/* Actor & VFX Effect Tracks */}
            {actors.map((a) => {
              const fxStart = a.effectStartTime ?? 0;
              const fxEnd = a.effectEndTime ?? duration;
              const fxMeta =
                a.kind === "effect"
                  ? fxCategoryStyle(
                      fxSystems.find((s) => s.name === a.effectType)?.category ?? "outros",
                    )
                  : null;
              return (
                <div key={a.id} className="flex items-center">
                  <button
                    onClick={() => setSelectedActorId(a.id)}
                    className={`sticky left-0 z-20 shrink-0 bg-zinc-900/95 pr-2 text-left text-[10px] truncate ${
                      a.id === selectedActorId
                        ? a.kind === "effect"
                          ? "font-bold text-orange-300"
                          : "font-bold text-emerald-300"
                        : "text-zinc-400"
                    }`}
                    style={{ width: `${TIMELINE_LABEL_COL_W}px` }}
                  >
                    {a.kind === "ped"
                      ? "🧍"
                      : a.kind === "vehicle"
                        ? "🚗"
                        : a.kind === "light"
                          ? "💡"
                          : a.kind === "effect"
                            ? fxMeta?.emoji ?? "🔥"
                            : "📦"}{" "}
                    {a.name}
                  </button>
                  <div
                    data-fx-track="1"
                    onPointerDown={startTimelineRulerScrub}
                    className="relative h-5 shrink-0 rounded border border-zinc-800/80 bg-zinc-950/70"
                    style={{ width: `${timelineContentWidthPx}px` }}
                  >
                    <div
                      className="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-rose-500/80 z-20"
                      style={{ left: `${(currentTime / Math.max(1, duration)) * 100}%` }}
                    />
                    {a.kind === "ped" && a.animName && (
                      <div
                        className="pointer-events-none absolute top-0.5 bottom-0.5 rounded bg-emerald-500/20 border border-emerald-500/40 px-1.5 text-[9px] font-mono text-emerald-200 truncate"
                        style={{
                          left: `${(a.animStartTime / Math.max(1, duration)) * 100}%`,
                          right: "0%",
                        }}
                      >
                        {a.animName}
                      </div>
                    )}
                    {a.kind === "effect" && (
                      <div
                        onPointerDown={(e) =>
                          startEffectSpanDrag(e, a.id, "move", fxStart, fxEnd)
                        }
                        title={`${a.name}: ${fxStart.toFixed(2)}s → ${fxEnd.toFixed(2)}s (arraste para mover, ou puxe as bordas para editar início/fim)`}
                        className={`absolute top-0.5 bottom-0.5 flex items-center justify-between rounded border px-1.5 text-[9px] font-mono text-white cursor-grab active:cursor-grabbing select-none z-10 ${
                          a.id === selectedActorId
                            ? "border-white ring-1 ring-orange-300/70"
                            : "border-orange-300/50"
                        }`}
                        style={{
                          left: `${(fxStart / Math.max(1, duration)) * 100}%`,
                          width: `${Math.max(1.2, ((fxEnd - fxStart) / Math.max(1, duration)) * 100)}%`,
                          backgroundColor: `${fxMeta?.color ?? "#ea580c"}cc`,
                        }}
                      >
                        <span
                          onPointerDown={(e) =>
                            startEffectSpanDrag(e, a.id, "start", fxStart, fxEnd)
                          }
                          title="Arraste para alterar o INÍCIO do efeito"
                          className="absolute left-0 top-0 bottom-0 w-2 cursor-ew-resize rounded-l bg-white/30 hover:bg-white/70"
                        />
                        <span className="truncate px-1.5 pointer-events-none">
                          {fxStart.toFixed(1)}s–{fxEnd.toFixed(1)}s
                        </span>
                        <span
                          onPointerDown={(e) =>
                            startEffectSpanDrag(e, a.id, "end", fxStart, fxEnd)
                          }
                          title="Arraste para alterar o FIM do efeito"
                          className="absolute right-0 top-0 bottom-0 w-2 cursor-ew-resize rounded-r bg-white/30 hover:bg-white/70"
                        />
                      </div>
                    )}
                    {a.kind === "effect" &&
                      (a.effectTriggers ?? []).map((t) => (
                        <div
                          key={`trig-${t}`}
                          title={`Disparo em ${t.toFixed(2)}s`}
                          className="pointer-events-none absolute top-0 bottom-0 z-20 w-px bg-yellow-200"
                          style={{ left: `${(t / Math.max(1, duration)) * 100}%` }}
                        />
                      ))}
                    {a.keyframes.map((kf) => (
                      <button
                        key={kf.id}
                        onPointerDown={(e) =>
                          startTimelineKfDrag(
                            e,
                            () => {
                              setSelectedActorId(a.id);
                              setSelectedActorKfId(kf.id);
                              scrubTimeline(kf.time);
                            },
                            (nextT) => {
                              setSelectedActorId(a.id);
                              setSelectedActorKfId(kf.id);
                              updateActorKfTime(a.id, kf.id, nextT);
                            }
                          )
                        }
                        title={`${a.name} @ ${kf.time.toFixed(2)}s [${getEasingMeta(kf.easing).label}] — Clique para editar transição ou arraste`}
                        className={`absolute top-1/2 -translate-x-1/2 -translate-y-1/2 h-3 w-3 rotate-45 border z-10 cursor-ew-resize transition ${
                          kf.id === selectedActorKfId
                            ? "border-white bg-sky-300 scale-125"
                            : kf.easing === "cut" || kf.easing === "step"
                              ? "border-rose-200 bg-rose-500 hover:scale-125"
                              : "border-sky-200 bg-sky-500 hover:scale-125"
                        }`}
                        style={{ left: `${(kf.time / Math.max(1, duration)) * 100}%` }}
                      />
                    ))}
                  </div>
                </div>
              );
            })}

            {/* Subtitle Track */}
            {subtitles.length > 0 && (
              <div className="flex items-center">
                <span
                  className="sticky left-0 z-20 shrink-0 bg-zinc-900/95 pr-2 text-[10px] font-bold text-purple-300"
                  style={{ width: `${TIMELINE_LABEL_COL_W}px` }}
                >
                  💬 Legendas
                </span>
                <div
                  onPointerDown={startTimelineRulerScrub}
                  className="relative h-5 shrink-0 rounded border border-zinc-800/80 bg-zinc-950/70"
                  style={{ width: `${timelineContentWidthPx}px` }}
                >
                  <div
                    className="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-rose-500/80 z-20"
                    style={{ left: `${(currentTime / Math.max(1, duration)) * 100}%` }}
                  />
                  {subtitles.map((s) => (
                    <button
                      key={s.id}
                      onPointerDown={(e) => e.stopPropagation()}
                      onClick={() => scrubTimeline(s.startTime)}
                      className="absolute top-0.5 bottom-0.5 rounded bg-purple-500/30 border border-purple-400/60 px-1 text-[9px] text-purple-100 truncate"
                      style={{
                        left: `${(s.startTime / Math.max(1, duration)) * 100}%`,
                        width: `${Math.max(1.2, ((s.endTime - s.startTime) / Math.max(1, duration)) * 100)}%`,
                      }}
                      title={`${s.speaker}: ${s.text}`}
                    >
                      {s.speaker}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
      {/* === VISUAL PICKER MODALS (OBJECTS REGIONS 3D / CAST PEDS+VEHICLES / IFP ANIMATIONS WITH male01 PREVIEW) === */}
      {showObjectPicker && (
        <div className="fixed inset-0 z-50 flex flex-col bg-zinc-950/95 p-3 backdrop-blur">
          <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-zinc-700 bg-zinc-950 shadow-2xl">
            <RegionCatalogView
              catalog={catalog}
              img={img}
              tolerantMode={tolerantMode}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={onPickGlobalGtaFolder}
              onOpenImgFile={() => {}}
              onOpenInViewport3D={() => {}}
              onOpenTxdInEditor={() => {}}
              notify={notify}
              pickerMode={{
                onPickModel: (model) => {
                  setShowObjectPicker(false);
                  addActor({
                    kind:
                      model.category === "Ped"
                        ? "ped"
                        : model.category === "Vehicle"
                          ? "vehicle"
                          : "prop",
                    name: model.game_display_name || model.model_name,
                    modelName: model.model_name,
                    txdName: model.txd_name || model.model_name,
                  });
                },
                onCancel: () => setShowObjectPicker(false),
              }}
            />
          </div>
        </div>
      )}

      {castPickerKind && (
        <DirectorCastPickerModal
          initialKind={castPickerKind}
          models={catalog?.models ?? []}
          onPick={(pickedKind, model) => {
            setCastPickerKind(null);
            addActor({
              kind: pickedKind,
              name: model.game_display_name || model.model_name,
              modelName: model.model_name,
              txdName: model.txd_name || model.model_name,
            });
          }}
          onClose={() => setCastPickerKind(null)}
        />
      )}

      {showAnimPicker && selectedActor?.kind === "ped" && (
        <DirectorAnimPickerModal
          ifpEntries={ifpEntriesSorted}
          currentIfpName={selectedActor.ifpRef?.name}
          currentAnimName={selectedActor.animName}
          onSelect={(ifpRef, animName) => {
            setShowAnimPicker(false);
            updateActor(selectedActor.id, { ifpRef, animName });
            void ensureIfpListLoaded(ifpRef);
            notify(
              "ok",
              `Animação "${animName}" (${ifpRef.name}) aplicada em ${selectedActor.name}!`
            );
          }}
          onClose={() => setShowAnimPicker(false)}
        />
      )}

      {showCjWardrobe && selectedActor && isCjActor(selectedActor) && (
        <DirectorCjWardrobeModal
          open={showCjWardrobe}
          actorName={selectedActor.name}
          outfit={{ ...DEFAULT_CJ_OUTFIT, ...(selectedActor.cjOutfit ?? {}) }}
          onChangeOutfit={(nextOutfit) => {
            updateActor(selectedActor.id, { cjOutfit: nextOutfit });
          }}
          onClose={() => setShowCjWardrobe(false)}
        />
      )}
    </div>
  );
}
