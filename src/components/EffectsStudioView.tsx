import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { invoke } from "@tauri-apps/api/core";
import { open } from "../i18n/dialog";
import {
  ChevronDown,
  ChevronRight,
  Copy,
  Eye,
  EyeOff,
  ImagePlus,
  Pause,
  Play,
  Plus,
  Redo2,
  RotateCcw,
  Save,
  Search,
  SkipBack,
  Sparkles,
  Trash2,
  Undo2,
  Zap,
} from "lucide-react";
import {
  fxCategoryStyle,
  fxSystemMaxLife,
  GtaFxRuntime,
  groupFxSystems,
  invalidateFxCaches,
  loadFxSystems,
  loadFxTextureCatalog,
  type FxInfo,
  type FxInterp,
  type FxPrim,
  type FxSourceVariant,
  type FxSystemDef,
  type FxTextureEntry,
} from "../utils/gtaFx";
import {
  addableInfoKinds,
  FX_BLEND_NAMES,
  FX_BLEND_PRESETS,
  fxInfoDoc,
  newFxInfo,
  orderedChannels,
} from "../utils/fxInfoDocs";

interface EffectsStudioViewProps {
  isActive: boolean;
  /** Game folder; the view (re)loads the effects when it changes. */
  gtaRoot: string | null;
  notify: (kind: "ok" | "err", msg: string) => void;
}

type SaveTarget = "modloader" | "direct";
type Background = "escuro" | "claro" | "céu";

const BACKGROUNDS: Record<Background, number> = { escuro: 0x0c0d10, claro: 0xb9bec7, "céu": 0x7aa7d6 };
const SPEEDS = [0.1, 0.25, 0.5, 1, 2];
const UNDO_LIMIT = 80;

/** Deterministic preview length: one-shots show their whole life; loops a few seconds. */
function previewSpan(sys: FxSystemDef): number {
  if (sys.play_mode === 0) return Math.max(1, Math.min(sys.length, 6) + fxSystemMaxLife(sys) + 0.3);
  return 8;
}

/** Rough radius (m) the particles reach: sprite size plus travel during their life. */
function systemExtent(sys: FxSystemDef): number {
  const peak = (c?: FxInterp) => Math.max(0, ...(c?.keys.map((k) => Math.abs(k.v)) ?? [0]));
  let r = 0.5;
  for (const p of sys.prims) {
    const get = (k: string) => p.infos.find((i) => i.kind === k);
    const size = Math.max(peak(get("SIZE")?.channels.SIZEX), peak(get("SIZE")?.channels.SIZEY));
    const speed = peak(get("EMSPEED")?.channels.SPEED) + peak(get("EMSPEED")?.channels.BIAS);
    const life = peak(get("EMLIFE")?.channels.LIFE) + peak(get("EMLIFE")?.channels.BIAS);
    const area = Math.max(...Object.values(get("EMSIZE")?.channels ?? {}).map((c) => peak(c)), 0);
    // Friction usually stops particles well before speed × life; keep the travel term modest.
    r = Math.max(r, size + area + Math.min(speed * life * 0.5, 15));
  }
  return r;
}

/** Texture list kept in sync with the four slots that are written to the file. */
function setTextureSlot(prim: FxPrim, slot: number, name: string): void {
  const slots = [...(prim.texture_slots ?? prim.textures)];
  while (slots.length < 4) slots.push("NULL");
  slots[slot] = name.trim() ? name.trim() : "NULL";
  prim.texture_slots = slots;
  prim.textures = slots.filter((s) => s && s.toUpperCase() !== "NULL").map((s) => s.toLowerCase());
}

/** Where `effects.fxp` / `effectsPC.txd` were read from (what the game loads). */
interface FxProjectResponse {
  /** Which copy was read: what the game loads (`active`) or the game's own `models/` (`original`). */
  variant?: FxSourceVariant;
  /** Some ModLoader mod replaces the effects files. */
  modloader_available?: boolean;
  active_modloader_rel?: string | null;
  source: string;
  from_modloader: boolean;
  modloader_rel?: string | null;
  modloader_priority?: number | null;
  texture_source: string;
  textures_from_modloader: boolean;
  textures_modloader_rel?: string | null;
}

interface FxSource {
  fxp: string;
  fromModloader: boolean;
  /** Path under `modloader/` of the active copy (e.g. `Prioridade 5/NextGen Effects/models/effects.fxp`). */
  fxpRel: string | null;
  txd: string;
  txdModloader: boolean;
  txdRel: string | null;
  modloaderAvailable: boolean;
  activeModRel: string | null;
}

function toFxSource(raw: FxProjectResponse): FxSource {
  return {
    fxp: raw.source,
    fromModloader: raw.from_modloader,
    fxpRel: raw.modloader_rel ?? null,
    txd: raw.texture_source,
    txdModloader: raw.textures_from_modloader,
    txdRel: raw.textures_modloader_rel ?? null,
    modloaderAvailable: raw.modloader_available ?? raw.from_modloader,
    activeModRel: raw.active_modloader_rel ?? null,
  };
}

/** Top folder(s) of a ModLoader path without the `models/<file>` tail. */
function modName(rel: string | null): string {
  if (!rel) return "";
  const parts = rel.split("/");
  const models = parts.findIndex((p) => p.toLowerCase() === "models");
  return parts.slice(0, models > 0 ? models : Math.max(1, parts.length - 1)).join("/");
}

function textureSlots(prim: FxPrim): string[] {
  const slots = [...(prim.texture_slots ?? prim.textures)];
  while (slots.length < 4) slots.push("NULL");
  return slots;
}

function scaleCurve(c: FxInterp | undefined, f: number, lo = -Infinity, hi = Infinity): void {
  if (!c) return;
  for (const k of c.keys) k.v = Math.min(hi, Math.max(lo, k.v * f));
}

/** Quick multipliers: one row per analyst-facing property, applied to every key of its channels. */
const QUICK_SCALES: {
  label: string;
  hint: string;
  apply: (prim: FxPrim, f: number) => void;
}[] = [
  {
    label: "Quantidade",
    hint: "EMRATE · partículas por segundo",
    apply: (p, f) => scaleCurve(info(p, "EMRATE")?.channels.RATE, f, 0),
  },
  {
    label: "Duração",
    hint: "EMLIFE · vida de cada partícula",
    apply: (p, f) => {
      const i = info(p, "EMLIFE");
      scaleCurve(i?.channels.LIFE, f, 0.005);
      scaleCurve(i?.channels.BIAS, f, 0);
    },
  },
  {
    label: "Velocidade",
    hint: "EMSPEED · velocidade de saída",
    apply: (p, f) => {
      const i = info(p, "EMSPEED");
      scaleCurve(i?.channels.SPEED, f);
      scaleCurve(i?.channels.BIAS, f, 0);
    },
  },
  {
    label: "Espalhamento (cone)",
    hint: "EMANGLE · abertura em graus",
    apply: (p, f) => {
      const i = info(p, "EMANGLE");
      scaleCurve(i?.channels.MIN, f, 0, 180);
      scaleCurve(i?.channels.MAX, f, 0, 180);
    },
  },
  {
    label: "Espalhamento (área)",
    hint: "EMSIZE · raio ou caixa de nascimento",
    apply: (p, f) => {
      const i = info(p, "EMSIZE");
      if (!i) return;
      for (const c of Object.values(i.channels)) scaleCurve(c, f);
    },
  },
  {
    label: "Tamanho",
    hint: "SIZE · largura e altura do sprite",
    apply: (p, f) => {
      const i = info(p, "SIZE");
      if (!i) return;
      for (const c of Object.values(i.channels)) scaleCurve(c, f);
    },
  },
  {
    label: "Força / gravidade",
    hint: "FORCE · aceleração",
    apply: (p, f) => {
      const i = info(p, "FORCE");
      if (!i) return;
      for (const c of Object.values(i.channels)) scaleCurve(c, f);
    },
  },
  {
    label: "Opacidade",
    hint: "COLOUR/COLOURBRIGHT · ALPHA",
    apply: (p, f) => {
      scaleCurve(info(p, "COLOUR")?.channels.ALPHA, f, 0, 255);
      scaleCurve(info(p, "COLOURBRIGHT")?.channels.ALPHA, f, 0, 255);
    },
  },
];

function info(prim: FxPrim, kind: string): FxInfo | undefined {
  return prim.infos.find((i) => i.kind === kind);
}

function NumberField({
  value,
  onChange,
  step = 0.1,
  className = "",
  title,
}: {
  value: number;
  onChange: (v: number) => void;
  step?: number;
  className?: string;
  title?: string;
}) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(Number(value.toFixed(4)))), [value]);
  return (
    <input
      type="number"
      step={step}
      value={text}
      title={title}
      onChange={(e) => {
        setText(e.target.value);
        const n = Number(e.target.value);
        if (e.target.value.trim() !== "" && Number.isFinite(n)) onChange(n);
      }}
      className={`w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-[11px] text-zinc-100 focus:border-orange-400 focus:outline-none ${className}`}
    />
  );
}

function Section({
  title,
  children,
  defaultOpen = true,
  right,
}: {
  title: ReactNode;
  children: ReactNode;
  defaultOpen?: boolean;
  right?: ReactNode;
}) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <div className="border-b border-zinc-800">
      <div className="flex items-center gap-1 px-2 py-1.5">
        <button
          onClick={() => setOpen(!open)}
          className="flex flex-1 items-center gap-1 text-left text-[11px] font-bold text-zinc-200"
        >
          {open ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
          {title}
        </button>
        {right}
      </div>
      {open && <div className="space-y-2 px-2 pb-2.5">{children}</div>}
    </div>
  );
}

/** Keyframe table + sparkline for one channel. */
function CurveEditor({
  name,
  hint,
  curve,
  prt,
  onChange,
}: {
  name: string;
  hint: string | undefined;
  curve: FxInterp;
  prt: boolean;
  onChange: (c: FxInterp) => void;
}) {
  const [open, setOpen] = useState(false);
  const keys = curve.keys;
  const summary =
    keys.length === 1
      ? `${Number(keys[0]!.v.toFixed(3))}`
      : `${keys.length} chaves: ${keys.map((k) => Number(k.v.toFixed(2))).join(" → ")}`;
  const vs = keys.map((k) => k.v);
  const vmin = Math.min(...vs, 0);
  const vmax = Math.max(...vs, vmin + 1e-6);
  const tmax = Math.max(...keys.map((k) => k.t), prt ? 1 : 0.001);
  const pts = keys
    .map((k) => `${(k.t / tmax) * 100},${28 - ((k.v - vmin) / (vmax - vmin)) * 26}`)
    .join(" ");
  const edit = (fn: (c: FxInterp) => void) => {
    const c = structuredClone(curve);
    fn(c);
    c.keys.sort((a, b) => a.t - b.t);
    onChange(c);
  };
  return (
    <div className="rounded border border-zinc-800 bg-zinc-900/60">
      <button
        onClick={() => setOpen(!open)}
        className="flex w-full items-center gap-1.5 px-1.5 py-1 text-left"
        title={hint}
      >
        {open ? <ChevronDown className="h-3 w-3 text-zinc-500" /> : <ChevronRight className="h-3 w-3 text-zinc-500" />}
        <span className="w-20 shrink-0 font-mono text-[10px] font-bold text-orange-200">{name}</span>
        <span className="min-w-0 flex-1 truncate font-mono text-[10px] text-zinc-400">{summary}</span>
        {keys.length > 1 && (
          <svg viewBox="0 0 100 30" className="h-4 w-16 shrink-0" preserveAspectRatio="none">
            <polyline points={pts} fill="none" stroke="#fb923c" strokeWidth="2" vectorEffect="non-scaling-stroke" />
          </svg>
        )}
      </button>
      {open && (
        <div className="space-y-1 border-t border-zinc-800 px-1.5 py-1.5">
          {hint && <div className="text-[9px] text-zinc-500">{hint}</div>}
          <div className="grid grid-cols-[1fr_1fr_auto] gap-1 text-[9px] text-zinc-500">
            <span>{prt ? "tempo (0–1 da vida)" : "tempo (s)"}</span>
            <span>valor</span>
            <span />
          </div>
          {keys.map((k, i) => (
            <div key={i} className="grid grid-cols-[1fr_1fr_auto] gap-1">
              <NumberField value={k.t} step={prt ? 0.05 : 0.1} onChange={(v) => edit((c) => (c.keys[i]!.t = Math.max(0, v)))} />
              <NumberField value={k.v} onChange={(v) => edit((c) => (c.keys[i]!.v = v))} />
              <button
                disabled={keys.length <= 1}
                onClick={() => edit((c) => c.keys.splice(i, 1))}
                className="rounded px-1 text-zinc-500 hover:text-red-300 disabled:opacity-30"
                title="Remover chave"
              >
                <Trash2 className="h-3 w-3" />
              </button>
            </div>
          ))}
          <div className="flex items-center justify-between pt-0.5">
            <button
              onClick={() =>
                edit((c) => {
                  const last = c.keys[c.keys.length - 1];
                  c.keys.push({ t: (last?.t ?? 0) + (prt ? 0.25 : 0.5), v: last?.v ?? 0 });
                })
              }
              className="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] text-zinc-200 hover:bg-zinc-700"
            >
              <Plus className="h-3 w-3" /> chave
            </button>
            <label className="flex items-center gap-1 text-[10px] text-zinc-400">
              <input
                type="checkbox"
                checked={curve.looped}
                onChange={(e) => edit((c) => (c.looped = e.target.checked))}
                className="accent-orange-400"
              />
              repetir curva
            </label>
          </div>
        </div>
      )}
    </div>
  );
}

/** Colour stops of a COLOUR/COLOURBRIGHT block when R, G and B share key times. */
function ColourStops({ inf, onChange }: { inf: FxInfo; onChange: (i: FxInfo) => void }) {
  const r = inf.channels.RED;
  const g = inf.channels.GREEN;
  const b = inf.channels.BLUE;
  if (!r || !g || !b) return null;
  const same =
    r.keys.length === g.keys.length &&
    r.keys.length === b.keys.length &&
    r.keys.every((k, i) => Math.abs(k.t - g.keys[i]!.t) < 1e-4 && Math.abs(k.t - b.keys[i]!.t) < 1e-4);
  if (!same) return null;
  const hex = (v: number) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, "0");
  const a = inf.channels.ALPHA;
  return (
    <div className="flex flex-wrap items-center gap-1.5 rounded border border-zinc-800 bg-zinc-900/60 p-1.5">
      <span className="text-[9px] text-zinc-500">Cores ao longo da vida:</span>
      {r.keys.map((k, i) => (
        <label key={i} className="flex flex-col items-center gap-0.5" title={`tempo ${k.t}`}>
          <input
            type="color"
            value={`#${hex(k.v)}${hex(g.keys[i]!.v)}${hex(b.keys[i]!.v)}`}
            onChange={(e) => {
              const n = structuredClone(inf);
              const v = e.target.value;
              n.channels.RED!.keys[i]!.v = parseInt(v.slice(1, 3), 16);
              n.channels.GREEN!.keys[i]!.v = parseInt(v.slice(3, 5), 16);
              n.channels.BLUE!.keys[i]!.v = parseInt(v.slice(5, 7), 16);
              onChange(n);
            }}
            className="h-5 w-7 cursor-pointer border-0 bg-transparent"
          />
          <span className="font-mono text-[8px] text-zinc-500">
            {Number(k.t.toFixed(2))}
            {a && a.keys.length === r.keys.length ? ` · α${Math.round(a.keys[i]!.v)}` : ""}
          </span>
        </label>
      ))}
    </div>
  );
}

function InfoBlock({
  inf,
  onChange,
  onRemove,
}: {
  inf: FxInfo;
  onChange: (i: FxInfo) => void;
  onRemove: () => void;
}) {
  const doc = fxInfoDoc(inf.kind);
  const prt = inf.time_mode_prt !== false && !doc.emission;
  return (
    <Section
      defaultOpen={false}
      title={
        <span className="flex min-w-0 items-center gap-1.5">
          <span className="truncate">{doc.label}</span>
          <span className="font-mono text-[9px] font-normal text-zinc-500">{inf.kind}</span>
          {!doc.simulated && (
            <span
              className="rounded bg-zinc-800 px-1 text-[8px] font-normal text-zinc-400"
              title="Salvo no arquivo, mas a prévia do estúdio não reproduz este bloco"
            >
              sem prévia
            </span>
          )}
        </span>
      }
      right={
        <button onClick={onRemove} className="rounded p-0.5 text-zinc-500 hover:text-red-300" title="Remover bloco">
          <Trash2 className="h-3 w-3" />
        </button>
      }
    >
      {doc.description && <div className="text-[10px] text-zinc-500">{doc.description}</div>}
      {inf.time_mode_prt !== undefined && (
        <label className="flex items-center gap-1.5 text-[10px] text-zinc-300">
          <input
            type="checkbox"
            checked={inf.time_mode_prt}
            onChange={(e) => onChange({ ...inf, time_mode_prt: e.target.checked })}
            className="accent-orange-400"
          />
          Curvas pela vida da partícula (desmarcado = pelo tempo do sistema)
        </label>
      )}
      {(inf.kind === "COLOUR" || inf.kind === "COLOURBRIGHT") && <ColourStops inf={inf} onChange={onChange} />}
      {orderedChannels(inf).map((name) => (
        <CurveEditor
          key={name}
          name={name}
          hint={doc.channels[name]}
          curve={inf.channels[name]!}
          prt={inf.time_mode_prt === undefined ? false : prt}
          onChange={(c) => onChange({ ...inf, channels: { ...inf.channels, [name]: c } })}
        />
      ))}
      {orderedChannels(inf).length === 0 && <div className="text-[10px] text-zinc-600">Bloco sem parâmetros.</div>}
    </Section>
  );
}

function TexturePicker({
  catalog,
  value,
  onPick,
}: {
  catalog: Map<string, FxTextureEntry> | null;
  value: string;
  onPick: (name: string) => void;
}) {
  const [q, setQ] = useState("");
  const list = useMemo(
    () => [...(catalog?.values() ?? [])].filter((t) => t.name.includes(q.trim().toLowerCase())),
    [catalog, q],
  );
  if (!catalog) return <div className="text-[10px] text-zinc-500">Carregando effectsPC.txd…</div>;
  return (
    <div className="space-y-1">
      <input
        value={q}
        onChange={(e) => setQ(e.target.value)}
        placeholder={`Filtrar ${catalog.size} texturas…`}
        className="w-full rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 text-[10px] text-zinc-200 focus:border-orange-400 focus:outline-none"
      />
      <div className="grid max-h-44 grid-cols-5 gap-1 overflow-y-auto pr-0.5">
        {list.map((t) => (
          <button
            key={t.name}
            onClick={() => onPick(t.name)}
            title={`${t.name} · ${t.width}x${t.height} · ${t.compression}`}
            className={`flex flex-col items-center rounded border p-0.5 ${
              t.name === value.toLowerCase()
                ? "border-orange-400 bg-orange-500/15"
                : "border-zinc-800 bg-zinc-950 hover:border-zinc-600"
            }`}
          >
            <div className="flex h-9 w-9 items-center justify-center bg-[conic-gradient(#3f3f46_25%,#27272a_0_50%,#3f3f46_0_75%,#27272a_0)] bg-[length:8px_8px]">
              {t.url && <img src={t.url} alt="" className="max-h-9 max-w-9" />}
            </div>
            <span className="w-full truncate text-center text-[8px] text-zinc-400">{t.name}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

/** Effects Manager: browse, preview and edit the game's official particle systems. */
export function EffectsStudioView({ isActive, gtaRoot, notify }: EffectsStudioViewProps) {
  const [systems, setSystems] = useState<FxSystemDef[]>([]);
  const [originals, setOriginals] = useState<Map<string, string>>(new Map());
  const [source, setSource] = useState<FxSource | null>(
    null,
  );
  const [loadError, setLoadError] = useState<string | null>(null);
  const [selectedName, setSelectedName] = useState<string>("explosion_medium");
  const [primIndex, setPrimIndex] = useState(0);
  const [hiddenPrims, setHiddenPrims] = useState<Set<number>>(new Set());
  const [query, setQuery] = useState("");
  const [playing, setPlaying] = useState(true);
  const [speed, setSpeed] = useState(1);
  const [loopPreview, setLoopPreview] = useState(true);
  const [repeatOneShot, setRepeatOneShot] = useState(false);
  const [background, setBackground] = useState<Background>("escuro");
  const [span, setSpan] = useState(4);
  const [shownTime, setShownTime] = useState(0);
  const [particleCount, setParticleCount] = useState(0);
  const [texCatalog, setTexCatalog] = useState<Map<string, FxTextureEntry> | null>(null);
  const [saveTarget, setSaveTarget] = useState<SaveTarget>("modloader");
  const [variant, setVariant] = useState<FxSourceVariant>("active");
  const [busy, setBusy] = useState(false);
  const [newTexName, setNewTexName] = useState("");
  const [addKind, setAddKind] = useState("");
  const [undoTick, setUndoTick] = useState(0);

  const undoRef = useRef(new Map<string, string[]>());
  const redoRef = useRef(new Map<string, string[]>());
  const canvasHostRef = useRef<HTMLDivElement | null>(null);
  const timeRef = useRef(0);
  const playingRef = useRef(playing);
  const speedRef = useRef(speed);
  const loopRef = useRef(loopPreview);
  const spanRef = useRef(span);
  const scheduleRef = useRef({ start: 0, end: 4, triggers: [] as number[], loop: false });
  const runtimeRef = useRef<GtaFxRuntime | null>(null);
  const worldRef = useRef<THREE.Group | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const activeRef = useRef(isActive);
  playingRef.current = playing;
  speedRef.current = speed;
  loopRef.current = loopPreview;
  spanRef.current = span;
  activeRef.current = isActive;

  const selected = systems.find((s) => s.name === selectedName) ?? null;
  const prim = selected?.prims[primIndex] ?? null;
  const dirtyNames = useMemo(
    () => new Set(systems.filter((s) => originals.get(s.name) !== JSON.stringify(s)).map((s) => s.name)),
    [systems, originals],
  );

  // ---- Loading -------------------------------------------------------------------------------
  const variantRef = useRef(variant);
  variantRef.current = variant;
  const reload = useCallback(async (next?: FxSourceVariant) => {
    if (!gtaRoot) return;
    const v = next ?? variantRef.current;
    setLoadError(null);
    try {
      invalidateFxCaches();
      const raw = await invoke<FxProjectResponse & { systems: FxSystemDef[] }>("director_fx_project", { source: v });
      setSystems(raw.systems);
      setOriginals(new Map(raw.systems.map((s) => [s.name, JSON.stringify(s)])));
      setSource(toFxSource(raw));
      setVariant(v);
      setSelectedName((cur) => (raw.systems.some((s) => s.name === cur) ? cur : (raw.systems[0]?.name ?? cur)));
      setPrimIndex(0);
      setHiddenPrims(new Set());
      undoRef.current.clear();
      redoRef.current.clear();
      setTexCatalog(await loadFxTextureCatalog(v));
      // Warm the shared cache so the Director sees the same data.
      void loadFxSystems().catch(() => undefined);
    } catch (e) {
      setLoadError(String(e));
    }
  }, [gtaRoot]);

  const loadedRootRef = useRef<string | null>(null);
  useEffect(() => {
    if (!isActive || !gtaRoot || loadedRootRef.current === gtaRoot) return;
    loadedRootRef.current = gtaRoot;
    void reload();
  }, [isActive, gtaRoot, reload]);

  const switchVariant = (next: FxSourceVariant) => {
    if (next === variant || busy) return;
    if (
      dirtyNames.size > 0 &&
      !window.confirm(`Há ${dirtyNames.size} efeito(s) editado(s) sem salvar. Trocar de versão descarta essas alterações. Continuar?`)
    ) {
      return;
    }
    void reload(next);
  };

  // ---- Editing (with per-system undo) ----------------------------------------------------------
  const systemsRef = useRef(systems);
  systemsRef.current = systems;

  const editSystem = useCallback(
    (fn: (s: FxSystemDef) => void) => {
      const cur = systemsRef.current.find((s) => s.name === selectedName);
      if (!cur) return;
      const stack = undoRef.current.get(cur.name) ?? [];
      stack.push(JSON.stringify(cur));
      if (stack.length > UNDO_LIMIT) stack.shift();
      undoRef.current.set(cur.name, stack);
      redoRef.current.set(cur.name, []);
      const next = structuredClone(cur);
      fn(next);
      const updated = systemsRef.current.map((s) => (s.name === cur.name ? next : s));
      systemsRef.current = updated;
      setSystems(updated);
      setUndoTick((n) => n + 1);
    },
    [selectedName],
  );

  const editPrim = useCallback(
    (fn: (p: FxPrim, s: FxSystemDef) => void) =>
      editSystem((s) => {
        const p = s.prims[primIndex];
        if (p) fn(p, s);
      }),
    [editSystem, primIndex],
  );

  const undoRedo = useCallback(
    (dir: "undo" | "redo") => {
      const from = dir === "undo" ? undoRef.current : redoRef.current;
      const to = dir === "undo" ? redoRef.current : undoRef.current;
      const cur = systemsRef.current.find((s) => s.name === selectedName);
      const snap = from.get(selectedName)?.pop();
      if (!cur || !snap) return;
      const other = to.get(selectedName) ?? [];
      other.push(JSON.stringify(cur));
      to.set(selectedName, other);
      const restored = JSON.parse(snap) as FxSystemDef;
      const updated = systemsRef.current.map((s) => (s.name === selectedName ? restored : s));
      systemsRef.current = updated;
      setSystems(updated);
      setUndoTick((n) => n + 1);
    },
    [selectedName],
  );
  const canUndo = (undoRef.current.get(selectedName)?.length ?? 0) > 0;
  const canRedo = (redoRef.current.get(selectedName)?.length ?? 0) > 0;
  void undoTick;

  // ---- Viewport --------------------------------------------------------------------------------
  useEffect(() => {
    const host = canvasHostRef.current;
    if (!host) return;
    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    host.appendChild(renderer.domElement);
    renderer.domElement.style.display = "block";

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(BACKGROUNDS.escuro);
    sceneRef.current = scene;
    const camera = new THREE.PerspectiveCamera(50, 1, 0.02, 2000);
    camera.position.set(5, 3, 6);
    cameraRef.current = camera;
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.set(0, 1, 0);
    controls.enableDamping = true;
    controlsRef.current = controls;

    const grid = new THREE.GridHelper(20, 20, 0x52525b, 0x27272a);
    scene.add(grid);
    // GTA space (Z up) inside the Y-up scene.
    const world = new THREE.Group();
    world.rotation.x = -Math.PI / 2;
    scene.add(world);
    worldRef.current = world;
    const axes = new THREE.AxesHelper(0.6);
    world.add(axes);
    // A 1.8 m reference silhouette to judge the effect's scale.
    const ref = new THREE.Mesh(
      new THREE.CapsuleGeometry(0.25, 1.3, 4, 8),
      new THREE.MeshBasicMaterial({ color: 0x3f3f46, wireframe: true }),
    );
    ref.position.set(1.6, 0, 0.9);
    ref.rotation.x = Math.PI / 2;
    world.add(ref);

    const resize = () => {
      const w = host.clientWidth || 1;
      const h = host.clientHeight || 1;
      renderer.setSize(w, h, false);
      renderer.domElement.style.width = "100%";
      renderer.domElement.style.height = "100%";
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
    };
    const ro = new ResizeObserver(resize);
    ro.observe(host);
    resize();

    const identity = new THREE.Matrix4();
    let last = performance.now();
    let uiAcc = 0;
    let raf = 0;
    const tick = (now: number) => {
      raf = requestAnimationFrame(tick);
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (!activeRef.current) return;
      if (playingRef.current) {
        let t = timeRef.current + dt * speedRef.current;
        if (t > spanRef.current) {
          if (loopRef.current) t = 0;
          else {
            t = spanRef.current;
            setPlaying(false);
          }
        }
        timeRef.current = t;
      }
      const rt = runtimeRef.current;
      if (rt) rt.update(timeRef.current, scheduleRef.current, identity);
      controls.update();
      renderer.render(scene, camera);
      uiAcc += dt;
      if (uiAcc > 0.06) {
        uiAcc = 0;
        setShownTime(timeRef.current);
        setParticleCount(rt?.particleCount ?? 0);
      }
    };
    raf = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
      controls.dispose();
      runtimeRef.current?.dispose();
      runtimeRef.current = null;
      renderer.dispose();
      renderer.domElement.remove();
    };
  }, []);

  useEffect(() => {
    if (sceneRef.current) sceneRef.current.background = new THREE.Color(BACKGROUNDS[background]);
  }, [background]);

  // Rebuild the runtime whenever the selected system's data or the textures change.
  const selectedJson = selected ? JSON.stringify(selected) : "";
  useEffect(() => {
    const world = worldRef.current;
    if (!world || !selected || !texCatalog) return;
    const handle = window.setTimeout(() => {
      runtimeRef.current?.root.removeFromParent();
      runtimeRef.current?.dispose();
      const textures = new Map<string, THREE.Texture | null>();
      for (const p of selected.prims) {
        const n = p.textures[0];
        if (n) textures.set(n, texCatalog.get(n.toLowerCase())?.texture ?? null);
      }
      const rt = new GtaFxRuntime(selected, textures, "effects-studio");
      selected.prims.forEach((_, i) => rt.setPrimVisible(i, !hiddenPrims.has(i)));
      world.add(rt.root);
      runtimeRef.current = rt;
    }, 60);
    return () => window.clearTimeout(handle);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedJson, texCatalog]);

  useEffect(() => {
    const rt = runtimeRef.current;
    selected?.prims.forEach((_, i) => rt?.setPrimVisible(i, !hiddenPrims.has(i)));
  }, [hiddenPrims, selected]);

  // Schedule: loops emit for the whole preview; one-shots fire at 0 (optionally every LENGTH).
  useEffect(() => {
    scheduleRef.current = { start: 0, end: span, triggers: [], loop: repeatOneShot };
  }, [span, repeatOneShot]);

  // New system → frame it, restart.
  useEffect(() => {
    if (!selected) return;
    setSpan(previewSpan(selected));
    setPrimIndex(0);
    setHiddenPrims(new Set());
    timeRef.current = 0;
    setPlaying(true);
    const b = selected.bounding_sphere;
    const r = Math.max(1.5, (b?.[3] ?? 1) * 2.5, systemExtent(selected) * 1.6);
    const cz = b?.[2] ?? 0.5;
    const cam = cameraRef.current;
    const controls = controlsRef.current;
    if (cam && controls) {
      controls.target.set(b?.[0] ?? 0, cz, -(b?.[1] ?? 0));
      cam.position.set(controls.target.x + r * 1.1, cz + r * 0.6, controls.target.z + r * 1.3);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selected ? selectedName : ""]);

  // Keyboard: space play/pause, ctrl+z / ctrl+y.
  useEffect(() => {
    if (!isActive) return;
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT")) return;
      if (e.code === "Space") {
        e.preventDefault();
        setPlaying((p) => !p);
      } else if (e.ctrlKey && e.key.toLowerCase() === "z") {
        e.preventDefault();
        undoRedo(e.shiftKey ? "redo" : "undo");
      } else if (e.ctrlKey && e.key.toLowerCase() === "y") {
        e.preventDefault();
        undoRedo("redo");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isActive, undoRedo]);

  // ---- Files -----------------------------------------------------------------------------------
  const saveProject = async () => {
    setBusy(true);
    try {
      const res = await invoke<{ message: string; backup_path: string | null; warning?: string | null }>("fx_save_project", {
        project: { systems },
        target: saveTarget,
      });
      notify(res.warning ? "err" : "ok", res.backup_path ? `${res.message} · backup ${res.backup_path}` : res.message);
      setOriginals(new Map(systems.map((s) => [s.name, JSON.stringify(s)])));
      invalidateFxCaches();
      setSource(toFxSource(await invoke<FxProjectResponse>("director_fx_project", { source: variant })));
    } catch (e) {
      notify("err", `Falha ao salvar effects.fxp: ${e}`);
    } finally {
      setBusy(false);
    }
  };

  const importTexture = async (name: string, assignToPrim: boolean) => {
    const file = await open({
      multiple: false,
      filters: [{ name: "Imagem", extensions: ["png", "dds", "tga", "bmp", "jpg", "jpeg"] }],
    });
    if (typeof file !== "string") return;
    setBusy(true);
    try {
      const res = await invoke<{ message: string; warning?: string | null }>("fx_import_texture", {
        name,
        imagePath: file,
        target: saveTarget,
        source: variant,
      });
      invalidateFxCaches();
      setTexCatalog(await loadFxTextureCatalog(variant));
      if (assignToPrim) editPrim((p) => setTextureSlot(p, 0, name));
      notify(res.warning ? "err" : "ok", res.message);
    } catch (e) {
      notify("err", `Falha ao importar textura: ${e}`);
    } finally {
      setBusy(false);
    }
  };

  const revertSystem = () => {
    const orig = originals.get(selectedName);
    if (!orig) return;
    editSystem((s) => Object.assign(s, JSON.parse(orig) as FxSystemDef));
  };

  // ---- Render ----------------------------------------------------------------------------------
  const groups = useMemo(() => groupFxSystems(systems, query), [systems, query]);
  const infoKinds = useMemo(() => addableInfoKinds(systems), [systems]);
  const oneShot = selected?.play_mode === 0;
  const slots = prim ? textureSlots(prim) : [];
  const mainTex = slots[0] && slots[0].toUpperCase() !== "NULL" ? slots[0] : "";

  if (!gtaRoot) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-zinc-400">
        Abra a pasta do GTA SA para usar o Gerenciador de Effects.
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0 bg-zinc-950 text-zinc-200">
      {/* Systems */}
      <div className="flex w-60 shrink-0 flex-col border-r border-zinc-800">
        <div className="space-y-1.5 border-b border-zinc-800 p-2">
          <div className="flex items-center gap-1.5 text-xs font-bold text-orange-300">
            <Sparkles className="h-4 w-4" /> Effects do jogo ({systems.length})
          </div>
          <div className="relative">
            <Search className="pointer-events-none absolute left-2 top-1.5 h-3.5 w-3.5 text-zinc-500" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar (nome, categoria)…"
              className="w-full rounded border border-zinc-800 bg-zinc-900 py-1 pl-7 pr-2 text-[11px] focus:border-orange-400 focus:outline-none"
            />
          </div>
          {source?.modloaderAvailable && (
            <div
              className="grid grid-cols-2 gap-0.5 rounded border border-zinc-800 bg-zinc-900 p-0.5 text-[10px]"
              title={`Qual versão dos efeitos ver e editar. O jogo usa a do ModLoader (${modName(source.activeModRel)}).`}
            >
              {(
                [
                  ["active", "📦 ModLoader"],
                  ["original", "🎮 Original"],
                ] as const
              ).map(([v, label]) => (
                <button
                  key={v}
                  disabled={busy}
                  onClick={() => switchVariant(v)}
                  className={`rounded py-0.5 font-semibold ${
                    variant === v ? "bg-orange-500 text-zinc-950" : "text-zinc-400 hover:bg-zinc-800"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          )}
          {source && (
            <div className="space-y-0.5 text-[9px] leading-tight text-zinc-500">
              <div className="truncate" title={`O jogo carrega: ${source.fxp}`}>
                {source.fromModloader ? `📦 ${modName(source.fxpRel)}: ` : "🎮 Jogo: "}
                {source.fxp.split(/[\\/]/).slice(-2).join("/")}
              </div>
              <div className="truncate" title={`O jogo carrega: ${source.txd}`}>
                {source.txdModloader ? `📦 ${modName(source.txdRel)}: ` : "🎮 Jogo: "}
                {source.txd.split(/[\\/]/).slice(-2).join("/")}
              </div>
            </div>
          )}
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto p-1.5">
          {loadError && <div className="p-2 text-[11px] text-red-300">{loadError}</div>}
          {groups.map(([category, list]) => {
            const style = fxCategoryStyle(category);
            return (
              <div key={category} className="mb-2">
                <div className="px-1 text-[9px] font-bold uppercase tracking-wide" style={{ color: style.color }}>
                  {style.emoji} {category} ({list.length})
                </div>
                {list.map((s) => (
                  <button
                    key={s.name}
                    onClick={() => setSelectedName(s.name)}
                    className={`flex w-full items-center gap-1 rounded px-1.5 py-1 text-left ${
                      s.name === selectedName ? "bg-orange-500/15 text-orange-100" : "hover:bg-zinc-900"
                    }`}
                  >
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[11px]">{s.label || s.name}</span>
                      <span className="block truncate font-mono text-[9px] text-zinc-500">{s.name}</span>
                    </span>
                    {dirtyNames.has(s.name) && (
                      <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-amber-400" title="Editado, não salvo" />
                    )}
                  </button>
                ))}
              </div>
            );
          })}
        </div>
        <div className="space-y-1.5 border-t border-zinc-800 p-2">
          <div className="text-[10px] text-zinc-400">
            {dirtyNames.size > 0 ? `${dirtyNames.size} efeito(s) editado(s) sem salvar` : "Nenhuma alteração pendente"}
          </div>
          <select
            value={saveTarget}
            onChange={(e) => setSaveTarget(e.target.value as SaveTarget)}
            className="w-full rounded border border-zinc-700 bg-zinc-900 px-1.5 py-1 text-[10px]"
            title="Onde salvar effects.fxp e as texturas importadas"
          >
            <option value="modloader">Salvar no ModLoader (modloader/gta-studio/models) — recomendado</option>
            <option value="direct">Salvar direto em models/ do jogo (cria .bak)</option>
          </select>
          {source?.modloaderAvailable && modName(source.activeModRel).toLowerCase() !== "gta-studio" && (
            <div
              className={`text-[9px] leading-tight ${
                saveTarget === "direct" || variant === "original" ? "text-amber-300" : "text-zinc-500"
              }`}
              title={source.fxp}
            >
              {saveTarget === "direct"
                ? `⚠ O jogo usa os efeitos do mod "${modName(source.activeModRel)}" (ModLoader); salvar em models/ não aparece no jogo.`
                : variant === "original"
                  ? `⚠ Base: efeitos originais do jogo. Salvar grava em gta-studio e o jogo passa a usar esta versão no lugar do mod "${modName(source.activeModRel)}" (o mod não é apagado).`
                  : `Base: mod "${modName(source.activeModRel)}". Salvar cria a cópia editada em gta-studio, que tem prioridade maior; o mod original não é alterado.`}
            </div>
          )}
          <button
            disabled={busy || dirtyNames.size === 0}
            onClick={() => void saveProject()}
            className="flex w-full items-center justify-center gap-1.5 rounded bg-orange-500 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-orange-400 disabled:opacity-40"
          >
            <Save className="h-3.5 w-3.5" /> Salvar effects.fxp
          </button>
          <button
            disabled={busy}
            onClick={() => void reload()}
            className="flex w-full items-center justify-center gap-1.5 rounded border border-zinc-700 py-1 text-[10px] text-zinc-300 hover:bg-zinc-800"
            title="Descarta tudo que não foi salvo e relê os arquivos"
          >
            <RotateCcw className="h-3 w-3" /> Recarregar do disco
          </button>
        </div>
      </div>

      {/* Viewport + transport */}
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex items-center gap-2 border-b border-zinc-800 px-3 py-1.5 text-[11px]">
          <span className="font-bold text-zinc-100">{selected?.label || selected?.name || "—"}</span>
          {selected && (
            <span className="font-mono text-[10px] text-zinc-500">
              {selected.name} · {oneShot ? "único (one-shot)" : "contínuo"} · {selected.prims.length} emissor(es)
            </span>
          )}
          <span className="flex-1" />
          <span className="text-zinc-500">Fundo</span>
          {(Object.keys(BACKGROUNDS) as Background[]).map((b) => (
            <button
              key={b}
              onClick={() => setBackground(b)}
              className={`rounded px-1.5 py-0.5 text-[10px] ${background === b ? "bg-zinc-700 text-white" : "text-zinc-400 hover:bg-zinc-800"}`}
            >
              {b}
            </button>
          ))}
        </div>
        <div ref={canvasHostRef} className="relative min-h-0 flex-1">
          <div className="pointer-events-none absolute left-2 top-2 z-10 rounded bg-black/50 px-2 py-1 font-mono text-[10px] text-zinc-300">
            {particleCount} partículas · arraste p/ girar · roda p/ zoom · espaço = play/pause
          </div>
        </div>
        <div className="space-y-1.5 border-t border-zinc-800 px-3 py-2">
          <div className="flex items-center gap-2">
            <button
              onClick={() => {
                timeRef.current = 0;
                setShownTime(0);
              }}
              className="rounded p-1 hover:bg-zinc-800"
              title="Voltar ao início"
            >
              <SkipBack className="h-4 w-4" />
            </button>
            <button
              onClick={() => {
                if (!playing && timeRef.current >= span - 1e-3) timeRef.current = 0;
                setPlaying(!playing);
              }}
              className="flex items-center gap-1 rounded bg-orange-500 px-3 py-1 text-xs font-semibold text-zinc-950 hover:bg-orange-400"
            >
              {playing ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
              {playing ? "Pausar" : "Play"}
            </button>
            {oneShot && (
              <button
                onClick={() => {
                  timeRef.current = 0;
                  setPlaying(true);
                }}
                className="flex items-center gap-1 rounded border border-zinc-700 px-2 py-1 text-[11px] hover:bg-zinc-800"
                title="Dispara o efeito de novo"
              >
                <Zap className="h-3.5 w-3.5 text-yellow-300" /> Disparar
              </button>
            )}
            <input
              type="range"
              min={0}
              max={span}
              step={0.001}
              value={Math.min(shownTime, span)}
              onChange={(e) => {
                setPlaying(false);
                timeRef.current = Number(e.target.value);
                setShownTime(timeRef.current);
              }}
              className="flex-1 accent-orange-400"
            />
            <span className="w-24 text-right font-mono text-[11px] text-zinc-300">
              {shownTime.toFixed(2)} / {span.toFixed(1)}s
            </span>
          </div>
          <div className="flex flex-wrap items-center gap-3 text-[10px] text-zinc-400">
            <span className="flex items-center gap-1">
              Velocidade
              {SPEEDS.map((s) => (
                <button
                  key={s}
                  onClick={() => setSpeed(s)}
                  className={`rounded px-1.5 py-0.5 ${speed === s ? "bg-zinc-700 text-white" : "hover:bg-zinc-800"}`}
                >
                  {s}x
                </button>
              ))}
            </span>
            <label className="flex items-center gap-1">
              <input type="checkbox" checked={loopPreview} onChange={(e) => setLoopPreview(e.target.checked)} className="accent-orange-400" />
              repetir prévia
            </label>
            {oneShot && (
              <label className="flex items-center gap-1" title="Dispara de novo a cada LENGTH do sistema">
                <input
                  type="checkbox"
                  checked={repeatOneShot}
                  onChange={(e) => setRepeatOneShot(e.target.checked)}
                  className="accent-orange-400"
                />
                redisparar a cada {selected?.length.toFixed(2)}s
              </label>
            )}
            <label className="flex items-center gap-1">
              duração da prévia
              <input
                type="number"
                min={0.2}
                step={0.5}
                value={Number(span.toFixed(2))}
                onChange={(e) => setSpan(Math.max(0.2, Number(e.target.value) || 1))}
                className="w-14 rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 font-mono text-[10px]"
              />
              s
            </label>
          </div>
        </div>
      </div>

      {/* Inspector */}
      <div className="flex w-80 shrink-0 flex-col border-l border-zinc-800">
        {!selected ? (
          <div className="p-3 text-[11px] text-zinc-500">Escolha um efeito na lista.</div>
        ) : (
          <>
            <div className="flex items-center gap-1 border-b border-zinc-800 p-2">
              <button
                disabled={!canUndo}
                onClick={() => undoRedo("undo")}
                className="rounded p-1 hover:bg-zinc-800 disabled:opacity-30"
                title="Desfazer (Ctrl+Z)"
              >
                <Undo2 className="h-3.5 w-3.5" />
              </button>
              <button
                disabled={!canRedo}
                onClick={() => undoRedo("redo")}
                className="rounded p-1 hover:bg-zinc-800 disabled:opacity-30"
                title="Refazer (Ctrl+Y)"
              >
                <Redo2 className="h-3.5 w-3.5" />
              </button>
              <span className="flex-1" />
              <button
                disabled={!dirtyNames.has(selected.name)}
                onClick={revertSystem}
                className="flex items-center gap-1 rounded border border-zinc-700 px-1.5 py-0.5 text-[10px] text-zinc-300 hover:bg-zinc-800 disabled:opacity-30"
                title="Volta este efeito ao que está salvo no disco"
              >
                <RotateCcw className="h-3 w-3" /> Reverter efeito
              </button>
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto">
              <Section title="Sistema">
                <div className="grid grid-cols-2 gap-1.5 text-[10px]">
                  <label className="space-y-0.5">
                    <span className="text-zinc-400">Duração do sistema (s)</span>
                    <NumberField value={selected.length} onChange={(v) => editSystem((s) => (s.length = Math.max(0, v)))} />
                  </label>
                  <label className="space-y-0.5">
                    <span className="text-zinc-400">Modo</span>
                    <select
                      value={selected.play_mode}
                      onChange={(e) => editSystem((s) => (s.play_mode = Number(e.target.value)))}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 text-[11px]"
                    >
                      <option value={0}>0 · único (one-shot)</option>
                      <option value={1}>1 · contínuo</option>
                      <option value={2}>2 · contínuo (loop)</option>
                    </select>
                  </label>
                  <label className="space-y-0.5">
                    <span className="text-zinc-400">Distância de corte (m)</span>
                    <NumberField value={selected.cull_dist} step={5} onChange={(v) => editSystem((s) => (s.cull_dist = Math.max(0, v)))} />
                  </label>
                  <label className="space-y-0.5">
                    <span className="text-zinc-400">Intervalo mín. loop</span>
                    <NumberField
                      value={selected.loop_interval_min}
                      onChange={(v) => editSystem((s) => (s.loop_interval_min = Math.max(0, v)))}
                    />
                  </label>
                </div>
                <div className="text-[9px] text-zinc-500">
                  O nome ({selected.name}) é usado pelo código do jogo e não pode ser alterado.
                </div>
              </Section>

              <Section title={`Emissores (${selected.prims.length})`}>
                <div className="space-y-1">
                  {selected.prims.map((p, i) => (
                    <div
                      key={i}
                      className={`flex items-center gap-1 rounded border px-1.5 py-1 ${
                        i === primIndex ? "border-orange-400 bg-orange-500/10" : "border-zinc-800"
                      }`}
                    >
                      <button onClick={() => setPrimIndex(i)} className="min-w-0 flex-1 text-left">
                        <span className="block truncate text-[11px]">{p.name || `emissor ${i + 1}`}</span>
                        <span className="block truncate font-mono text-[9px] text-zinc-500">
                          {p.textures[0] ?? "sem textura"} · {p.infos.length} blocos · {runtimeRef.current?.primCounts[i] ?? 0} part.
                        </span>
                        {p.infos.some((inf) => inf.kind === "HEATHAZE") && (
                          <span
                            className="block truncate text-[9px] text-sky-400"
                            title="No jogo este emissor só alimenta a distorção de calor da tela; a textura e a mistura dele não são desenhadas."
                          >
                            distorção de calor · invisível na prévia
                          </span>
                        )}
                      </button>
                      <button
                        onClick={() =>
                          setHiddenPrims((prev) => {
                            const n = new Set(prev);
                            if (n.has(i)) n.delete(i);
                            else n.add(i);
                            return n;
                          })
                        }
                        className="rounded p-0.5 text-zinc-400 hover:text-white"
                        title={hiddenPrims.has(i) ? "Mostrar na prévia" : "Ocultar na prévia"}
                      >
                        {hiddenPrims.has(i) ? <EyeOff className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
                      </button>
                      <button
                        onClick={() =>
                          editSystem((s) => {
                            const copy = structuredClone(s.prims[i]!);
                            copy.name = `${copy.name}_copia`;
                            s.prims.splice(i + 1, 0, copy);
                          })
                        }
                        className="rounded p-0.5 text-zinc-400 hover:text-white"
                        title="Duplicar emissor"
                      >
                        <Copy className="h-3.5 w-3.5" />
                      </button>
                      <button
                        disabled={selected.prims.length <= 1}
                        onClick={() => {
                          editSystem((s) => s.prims.splice(i, 1));
                          setPrimIndex(0);
                        }}
                        className="rounded p-0.5 text-zinc-400 hover:text-red-300 disabled:opacity-30"
                        title="Remover emissor"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
                </div>
              </Section>

              {prim && (
                <>
                  <Section title="Ajustes rápidos">
                    <div className="text-[9px] text-zinc-500">
                      Multiplica todas as chaves do parâmetro no emissor selecionado.
                    </div>
                    {QUICK_SCALES.map((q) => (
                      <div key={q.label} className="flex items-center gap-1" title={q.hint}>
                        <span className="w-28 shrink-0 truncate text-[10px] text-zinc-300">{q.label}</span>
                        {[0.5, 0.8, 1.25, 2].map((f) => (
                          <button
                            key={f}
                            onClick={() => editPrim((p) => q.apply(p, f))}
                            className="flex-1 rounded bg-zinc-800 py-0.5 font-mono text-[10px] text-zinc-200 hover:bg-zinc-700"
                          >
                            ×{f}
                          </button>
                        ))}
                      </div>
                    ))}
                  </Section>

                  <Section title="Textura e mistura">
                    <div className="flex items-center gap-2">
                      <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded border border-zinc-700 bg-[conic-gradient(#3f3f46_25%,#27272a_0_50%,#3f3f46_0_75%,#27272a_0)] bg-[length:8px_8px]">
                        {mainTex && texCatalog?.get(mainTex.toLowerCase())?.url && (
                          <img src={texCatalog.get(mainTex.toLowerCase())!.url} alt="" className="max-h-12 max-w-12" />
                        )}
                      </div>
                      <div className="min-w-0 flex-1 text-[10px]">
                        <div className="truncate font-mono text-orange-200">{mainTex || "sem textura"}</div>
                        {mainTex && !texCatalog?.has(mainTex.toLowerCase()) && (
                          <div className="text-red-300">não existe no effectsPC.txd</div>
                        )}
                        <button
                          disabled={busy || !mainTex}
                          onClick={() => void importTexture(mainTex, false)}
                          className="mt-0.5 flex items-center gap-1 text-orange-300 hover:underline disabled:opacity-40"
                          title="Substitui esta textura no effectsPC.txd (afeta todos os efeitos que a usam)"
                        >
                          <ImagePlus className="h-3 w-3" /> Substituir por imagem…
                        </button>
                      </div>
                    </div>
                    <TexturePicker catalog={texCatalog} value={mainTex} onPick={(n) => editPrim((p) => setTextureSlot(p, 0, n))} />
                    <div className="flex items-center gap-1">
                      <input
                        value={newTexName}
                        onChange={(e) => setNewTexName(e.target.value.replace(/\s/g, "_").slice(0, 31))}
                        placeholder="nome da nova textura"
                        className="min-w-0 flex-1 rounded border border-zinc-800 bg-zinc-950 px-1.5 py-0.5 text-[10px] focus:border-orange-400 focus:outline-none"
                      />
                      <button
                        disabled={busy || !newTexName.trim() || Boolean(texCatalog?.has(newTexName.toLowerCase()))}
                        onClick={() => void importTexture(newTexName.trim(), true).then(() => setNewTexName(""))}
                        className="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] hover:bg-zinc-700 disabled:opacity-40"
                        title="Adiciona uma imagem ao effectsPC.txd e usa neste emissor"
                      >
                        <ImagePlus className="h-3 w-3" /> Nova
                      </button>
                    </div>
                    <details className="text-[10px]">
                      <summary className="cursor-pointer text-zinc-400">Texturas 2–4 (textura animada)</summary>
                      <div className="mt-1 space-y-1">
                        {[1, 2, 3].map((i) => (
                          <label key={i} className="flex items-center gap-1">
                            <span className="w-16 text-zinc-500">TEXTURE{i + 1}</span>
                            <input
                              value={slots[i] ?? "NULL"}
                              onChange={(e) => editPrim((p) => setTextureSlot(p, i, e.target.value))}
                              className="min-w-0 flex-1 rounded border border-zinc-800 bg-zinc-950 px-1 py-0.5 font-mono text-[10px]"
                            />
                          </label>
                        ))}
                      </div>
                    </details>
                    <div className="flex flex-wrap gap-1">
                      {FX_BLEND_PRESETS.map((b) => (
                        <button
                          key={b.label}
                          onClick={() =>
                            editPrim((p) => {
                              p.src_blend = b.src;
                              p.dst_blend = b.dst;
                              p.alpha_on = true;
                            })
                          }
                          className={`rounded px-1.5 py-0.5 text-[10px] ${
                            prim.alpha_on && prim.src_blend === b.src && prim.dst_blend === b.dst
                              ? "bg-orange-500/25 text-orange-100"
                              : "bg-zinc-800 text-zinc-300 hover:bg-zinc-700"
                          }`}
                        >
                          {b.label}
                        </button>
                      ))}
                    </div>
                    <div className="grid grid-cols-2 gap-1.5 text-[10px]">
                      {(["src_blend", "dst_blend"] as const).map((k) => (
                        <label key={k} className="space-y-0.5">
                          <span className="text-zinc-400">{k === "src_blend" ? "Origem" : "Destino"}</span>
                          <select
                            value={prim[k]}
                            onChange={(e) => editPrim((p) => (p[k] = Number(e.target.value)))}
                            className="w-full rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 text-[10px]"
                          >
                            {FX_BLEND_NAMES.map((n, i) => (
                              <option key={n} value={i}>
                                {i} · {n}
                              </option>
                            ))}
                          </select>
                        </label>
                      ))}
                    </div>
                    <label className="flex items-center gap-1.5 text-[10px] text-zinc-300">
                      <input
                        type="checkbox"
                        checked={prim.alpha_on}
                        onChange={(e) => editPrim((p) => (p.alpha_on = e.target.checked))}
                        className="accent-orange-400"
                      />
                      Transparência ligada (ALPHAON)
                    </label>
                  </Section>

                  <Section title="Posição e alcance do emissor" defaultOpen={false}>
                    <div className="text-[10px] text-zinc-400">Posição em relação ao efeito (m, Z = cima)</div>
                    <div className="grid grid-cols-3 gap-1">
                      {[9, 10, 11].map((mi, i) => (
                        <NumberField
                          key={mi}
                          value={prim.matrix[mi] ?? 0}
                          title={["X", "Y", "Z"][i]}
                          onChange={(v) => editPrim((p) => (p.matrix[mi] = v))}
                        />
                      ))}
                    </div>
                    <details className="text-[10px]">
                      <summary className="cursor-pointer text-zinc-400">Matriz completa (right, up, at)</summary>
                      <div className="mt-1 grid grid-cols-3 gap-1">
                        {prim.matrix.slice(0, 9).map((v, mi) => (
                          <NumberField key={mi} value={v} onChange={(n) => editPrim((p) => (p.matrix[mi] = n))} />
                        ))}
                      </div>
                    </details>
                    <div className="grid grid-cols-2 gap-1.5 text-[10px]">
                      <label className="space-y-0.5">
                        <span className="text-zinc-400">LOD início (m)</span>
                        <NumberField value={prim.lod_start} step={5} onChange={(v) => editPrim((p) => (p.lod_start = v))} />
                      </label>
                      <label className="space-y-0.5">
                        <span className="text-zinc-400">LOD fim (m)</span>
                        <NumberField value={prim.lod_end} step={5} onChange={(v) => editPrim((p) => (p.lod_end = v))} />
                      </label>
                    </div>
                  </Section>

                  <Section
                    title={`Parâmetros (${prim.infos.length} blocos)`}
                    right={
                      <span className="flex items-center gap-1">
                        <select
                          value={addKind}
                          onChange={(e) => setAddKind(e.target.value)}
                          className="max-w-24 rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 text-[10px]"
                        >
                          <option value="">+ bloco…</option>
                          {infoKinds
                            .filter((k) => !prim.infos.some((i) => i.kind === k))
                            .map((k) => (
                              <option key={k} value={k}>
                                {fxInfoDoc(k).label}
                              </option>
                            ))}
                        </select>
                        <button
                          disabled={!addKind}
                          onClick={() => {
                            const inf = newFxInfo(addKind, systems);
                            if (!inf) return;
                            editPrim((p) => p.infos.push(inf));
                            setAddKind("");
                          }}
                          className="rounded bg-zinc-800 p-0.5 hover:bg-zinc-700 disabled:opacity-30"
                          title="Adicionar bloco"
                        >
                          <Plus className="h-3.5 w-3.5" />
                        </button>
                      </span>
                    }
                  >
                    {prim.infos.map((inf, i) => (
                      <InfoBlock
                        key={`${primIndex}-${inf.kind}-${i}`}
                        inf={inf}
                        onChange={(n) => editPrim((p) => (p.infos[i] = n))}
                        onRemove={() => editPrim((p) => p.infos.splice(i, 1))}
                      />
                    ))}
                  </Section>
                </>
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
