import { useCallback, useEffect, useMemo, useRef, useState, type MutableRefObject, type ReactNode } from "react";
import * as THREE from "three";
import type { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { TransformControls } from "three/examples/jsm/controls/TransformControls.js";
import { loadMarkerProto } from "./enexModels";
import {
  AlertTriangle,
  Crosshair,
  DoorOpen,
  Eye,
  Loader2,
  MousePointerClick,
  Plus,
  RefreshCw,
  Save,
  Trash2,
  X,
} from "lucide-react";
import { ENEX_FLAGS, enexApi, enexLinked, headingDir, type EnexEntry, type EnexList } from "../../api/enexApi";
import { savegameApi, type SaveGameSummary } from "../../api/savegameApi";
import { confirmGameWrite } from "../../lib/gameWriteConfirm";
import { EnexExitPreview } from "./EnexExitPreview";

type Notify = (kind: "ok" | "err", msg: string) => void;

/** What the next click on the map does. */
type Pick =
  | { kind: "enter" | "exit"; uid: number }
  | { kind: "create-entrance" }
  | { kind: "create-exit"; fromUid: number };

/**
 * Click handler the map editor calls: `point` is the surface hit (GTA coords), `enexUid` a clicked marker,
 * `interior` the interior id of the clicked map object (null when unknown). Returns true when handled.
 */
export type EnexClickHandler = (
  point: [number, number, number] | null,
  enexUid: number | null,
  interior: number | null,
  part?: "enter" | "exit",
) => boolean;

interface Props {
  isActive: boolean;
  sceneRef: MutableRefObject<THREE.Scene | null>;
  cameraRef: MutableRefObject<THREE.PerspectiveCamera | null>;
  rendererRef: MutableRefObject<THREE.WebGLRenderer | null>;
  orbitRef: MutableRefObject<OrbitControls | null>;
  rootRef: MutableRefObject<THREE.Group | null>;
  clickRef: MutableRefObject<EnexClickHandler | null>;
  focus: (pos: [number, number, number], dist?: number) => void;
  notify: Notify;
}

const LS_SHOW = "map_enex_show";
const lsGet = (k: string) => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};
const lsSet = (k: string, v: string) => {
  try {
    localStorage.setItem(k, v);
  } catch {
    /* ignore */
  }
};

const COLORS = {
  normal: 0xf59e0b,
  enabled: 0x22c55e,
  disabled: 0x71717a,
  unlinked: 0xef4444,
  selected: 0x38bdf8,
};

/** Player position stands about 1 m above the ground (ped centre). */
const PED_ABOVE_GROUND = 1;

function fileShort(p: string) {
  return p.replace(/\\/g, "/").split("/").slice(-2).join("/");
}

export function EnexLayer({ isActive, sceneRef, cameraRef, rendererRef, orbitRef, rootRef, clickRef, focus, notify }: Props) {
  const [show, setShow] = useState(() => lsGet(LS_SHOW) === "1");
  const [showInteriors, setShowInteriors] = useState(true);
  const [data, setData] = useState<EnexList | null>(null);
  const [entries, setEntries] = useState<EnexEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [selectedUid, setSelectedUid] = useState<number | null>(null);
  const [pick, setPick] = useState<Pick | null>(null);
  const [dirtyFiles, setDirtyFiles] = useState<Set<string>>(new Set());
  const [saving, setSaving] = useState(false);
  const [preview, setPreview] = useState<{ target: EnexEntry; from: EnexEntry | null } | null>(null);
  const [saves, setSaves] = useState<SaveGameSummary[]>([]);
  const [savePath, setSavePath] = useState("");
  /** Enabled state per uid from the chosen savegame (block 25 follows the gta.dat load order). */
  const [saveState, setSaveState] = useState<Map<number, boolean> | null>(null);
  const [newInterior, setNewInterior] = useState(0);
  const [query, setQuery] = useState("");

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const d = await enexApi.list();
      setData(d);
      setEntries(d.entries);
      setDirtyFiles(new Set());
      setSelectedUid(null);
    } catch (e) {
      notify("err", `Falha ao ler os ENEX: ${String(e)}`);
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    lsSet(LS_SHOW, show ? "1" : "0");
    if (show && !data && !loading) void load();
  }, [show, data, loading, load]);

  useEffect(() => {
    if (!show || saves.length > 0) return;
    savegameApi
      .list()
      .then((l) => setSaves(l.saves ?? []))
      .catch(() => undefined);
  }, [show, saves.length]);

  // Savegame block 25 has one slot per ENEX in load order; slots after the files' entries are created by scripts.
  useEffect(() => {
    if (!savePath || !data) {
      setSaveState(null);
      return;
    }
    let cancelled = false;
    savegameApi
      .load(savePath)
      .then((s) => {
        if (cancelled) return;
        const slots = s.entry_exits ?? [];
        const m = new Map<number, boolean>();
        data.entries.forEach((e, i) => {
          const slot = slots[i];
          if (slot) m.set(e.uid, (slot.flags & 0x4000) !== 0);
        });
        setSaveState(m);
      })
      .catch((e) => notify("err", `Falha ao ler o savegame: ${String(e)}`));
    return () => {
      cancelled = true;
    };
  }, [savePath, data, notify]);

  const byUid = useMemo(() => new Map(entries.map((e) => [e.uid, e])), [entries]);
  const selected = selectedUid !== null ? (byUid.get(selectedUid) ?? null) : null;
  const limit = data ? (data.limit.adjuster?.value ?? data.limit.vanilla) : 400;
  const overLimit = entries.length > limit;

  const markerState = useCallback(
    (e: EnexEntry): keyof typeof COLORS => {
      if (enexLinked(e, entries).length === 0) return "unlinked";
      if (saveState) {
        const s = saveState.get(e.uid);
        if (s === undefined) return "normal";
        return s ? "enabled" : "disabled";
      }
      return "normal";
    },
    [entries, saveState],
  );

  // ---------- 3D markers ----------
  // The game's marker model (models/generic/arrow.dff), shared by every entrance.
  const [markerProto, setMarkerProto] = useState<THREE.Group | null>(null);
  useEffect(() => {
    if (!data?.marker_dff) return;
    let alive = true;
    void loadMarkerProto(data.marker_dff).then((p) => alive && setMarkerProto(p));
    return () => {
      alive = false;
    };
  }, [data?.marker_dff]);

  /** Part of the selected ENEX the gizmo moves. */
  const [selectedPart, setSelectedPart] = useState<"enter" | "exit">("enter");
  const partObjectsRef = useRef(new Map<string, THREE.Object3D>());

  useEffect(() => {
    const scene = sceneRef.current;
    if (!scene) return;
    const root = new THREE.Group();
    root.rotation.x = -Math.PI / 2;
    root.visible = show;
    scene.add(root);
    rootRef.current = root;
    const parts = partObjectsRef.current;
    parts.clear();
    const geos: THREE.BufferGeometry[] = [];
    const mats = new Map<number, THREE.Material>();
    const mat = (color: number, opacity: number) => {
      const key = color * 10 + Math.round(opacity * 9);
      let m = mats.get(key);
      if (!m) {
        m = new THREE.MeshBasicMaterial({ color, transparent: true, opacity, depthWrite: false, side: THREE.DoubleSide });
        mats.set(key, m);
      }
      return m;
    };
    const tag = (o: THREE.Object3D, uid: number, part: "enter" | "exit") =>
      o.traverse((c) => {
        c.userData.enexUid = uid;
        c.userData.enexPart = part;
      });
    const ring = new THREE.CylinderGeometry(1, 1, 0.08, 24, 1, true);
    const cyl = new THREE.CylinderGeometry(0.45, 0.45, 1.2, 12);
    const cone = new THREE.ConeGeometry(0.3, 0.8, 10);
    geos.push(ring, cyl, cone);
    const lineMats: THREE.LineBasicMaterial[] = [];
    for (const e of show ? entries : []) {
      if (!showInteriors && e.interior !== 0) continue;
      const st = e.uid === selectedUid ? "selected" : markerState(e);
      const color = COLORS[st];
      const g = new THREE.Group();

      // Entrance: the game's marker model over the activation area (ring on the floor).
      const enter = new THREE.Group();
      enter.position.set(...e.enter_pos);
      if (markerProto) {
        const m = markerProto.clone(true);
        m.traverse((c) => {
          const mesh = c as THREE.Mesh;
          if (mesh.isMesh) mesh.material = mat(color, 0.8);
        });
        enter.add(m);
      } else {
        enter.add(new THREE.Mesh(cyl, mat(color, 0.6)));
      }
      const area = new THREE.Mesh(ring, mat(color, st === "selected" ? 0.7 : 0.45));
      area.rotation.x = Math.PI / 2;
      area.rotation.y = e.enter_rot;
      area.scale.set(Math.max(0.4, e.size[0] / 2), 1, Math.max(0.4, e.size[1] / 2));
      area.position.z = -PED_ABOVE_GROUND + 0.05;
      enter.add(area);
      tag(enter, e.uid, "enter");
      g.add(enter);
      parts.set(`${e.uid}:enter`, enter);

      // Exit point with the facing direction.
      const exit = new THREE.Group();
      exit.position.set(...e.exit_pos);
      const [dx, dy] = headingDir(e.exit_angle);
      const tip = new THREE.Mesh(cone, mat(color, 0.85));
      tip.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), new THREE.Vector3(dx, dy, 0));
      exit.add(tip);
      tag(exit, e.uid, "exit");
      g.add(exit);
      parts.set(`${e.uid}:exit`, exit);

      const lg = new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(...e.enter_pos), new THREE.Vector3(...e.exit_pos)]);
      geos.push(lg);
      const lm = new THREE.LineBasicMaterial({ color });
      lineMats.push(lm);
      g.add(new THREE.Line(lg, lm));
      root.add(g);
    }
    // Line from the selected marker to where it sends the player.
    if (show && selected) {
      for (const d of enexLinked(selected, entries)) {
        const lg = new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(...selected.enter_pos), new THREE.Vector3(...d.exit_pos)]);
        geos.push(lg);
        const lm = new THREE.LineDashedMaterial({ color: COLORS.selected, dashSize: 3, gapSize: 2 });
        lineMats.push(lm);
        const line = new THREE.Line(lg, lm);
        line.computeLineDistances();
        root.add(line);
      }
    }
    return () => {
      scene.remove(root);
      if (rootRef.current === root) rootRef.current = null;
      parts.clear();
      for (const gg of geos) gg.dispose();
      for (const m of mats.values()) m.dispose();
      for (const m of lineMats) m.dispose();
    };
  }, [sceneRef, rootRef, show, showInteriors, entries, selectedUid, selected, markerState, markerProto]);

  // ---------- move gizmo (like the map objects) ----------
  const commitMoveRef = useRef<(uid: number, part: "enter" | "exit", pos: [number, number, number]) => void>(() => undefined);
  const gizmoRef = useRef<TransformControls | null>(null);
  useEffect(() => {
    const scene = sceneRef.current;
    const camera = cameraRef.current;
    const renderer = rendererRef.current;
    if (!scene || !camera || !renderer || !show) return;
    const tc = new TransformControls(camera, renderer.domElement);
    tc.setMode("translate");
    tc.setSize(0.8);
    tc.addEventListener("dragging-changed", (ev) => {
      const orbit = orbitRef.current;
      if (orbit) orbit.enabled = !ev.value;
      const obj = tc.object;
      if (!ev.value && obj && typeof obj.userData.enexUid === "number") {
        commitMoveRef.current(obj.userData.enexUid as number, obj.userData.enexPart as "enter" | "exit", [
          obj.position.x,
          obj.position.y,
          obj.position.z,
        ]);
      }
    });
    const helper = tc.getHelper();
    scene.add(helper);
    gizmoRef.current = tc;
    return () => {
      tc.detach();
      scene.remove(helper);
      tc.dispose();
      gizmoRef.current = null;
    };
    // `data` arrives after the map editor created its scene, so this re-runs once that exists.
  }, [sceneRef, cameraRef, rendererRef, orbitRef, show, data]);

  // Attach the gizmo to the selected ENEX part after every marker rebuild.
  useEffect(() => {
    const tc = gizmoRef.current;
    if (!tc) return;
    const obj = selectedUid !== null && isActive ? partObjectsRef.current.get(`${selectedUid}:${selectedPart}`) : undefined;
    if (obj) tc.attach(obj);
    else tc.detach();
  });

  // ---------- editing ----------
  const markDirty = (...files: string[]) =>
    setDirtyFiles((prev) => {
      const n = new Set(prev);
      for (const f of files) n.add(f);
      return n;
    });
  const update = (uid: number, patch: Partial<EnexEntry>) => {
    const cur = byUid.get(uid);
    if (!cur) return;
    markDirty(cur.source_file, patch.source_file ?? cur.source_file);
    setEntries((prev) => prev.map((e) => (e.uid === uid ? { ...e, ...patch } : e)));
  };
  const nextUid = () => entries.reduce((m, e) => Math.max(m, e.uid), 0) + 1;
  const nearestFile = (p: [number, number, number]) => {
    let best = data?.files.find((f) => f.count > 0)?.path ?? data?.files[0]?.path ?? "";
    let bd = Infinity;
    for (const e of entries) {
      const d = Math.hypot(e.enter_pos[0] - p[0], e.enter_pos[1] - p[1]) + (e.interior !== 0 ? 1e6 : 0);
      if (d < bd) {
        bd = d;
        best = e.source_file;
      }
    }
    return best;
  };
  /** File of the nearest existing marker in the same interior (interior markers live in interior IPLs). */
  const nearestInteriorFile = (p: [number, number, number], interior: number, fallback?: string) => {
    let best = fallback ?? "";
    let bd = Infinity;
    for (const e of entries) {
      if (e.interior !== interior) continue;
      const d = Math.hypot(e.enter_pos[0] - p[0], e.enter_pos[1] - p[1], e.enter_pos[2] - p[2]);
      if (d < bd) {
        bd = d;
        best = e.source_file;
      }
    }
    return best || nearestFile(p);
  };
  const uniqueName = () => {
    const names = new Set(entries.map((e) => e.name.toUpperCase()));
    for (let i = 1; ; i++) {
      const n = `NEWENX${String(i).padStart(2, "0")}`;
      if (!names.has(n)) return n;
    }
  };
  const confirmLimit = (adding: number) => {
    const after = entries.length + adding;
    if (after <= limit) return true;
    return window.confirm(
      data?.limit.adjuster
        ? `Com este ENEX o total fica em ${after}, acima do limite de ${limit} configurado em ${data.limit.adjuster.file}. O jogo pode travar ou ignorar entradas. Continuar mesmo assim?`
        : `Com este ENEX o total fica em ${after}, acima do limite de ${limit} do jogo original. Sem um limit adjuster que aumente o limite de ENEX, o jogo pode travar ou ignorar entradas. Continuar mesmo assim?`,
    );
  };

  commitMoveRef.current = (uid, part, pos) => {
    const cur = byUid.get(uid);
    const was = part === "enter" ? cur?.enter_pos : cur?.exit_pos;
    if (!was || pos.every((v, i) => Math.abs(v - was[i]!) < 1e-4)) return; // released without moving
    update(uid, part === "enter" ? { enter_pos: pos } : { exit_pos: pos });
  };

  const handleClick: EnexClickHandler = (point, enexUid, clickedInterior, part) => {
    if (!show) return false;
    if (pick) {
      if (!point) {
        notify("err", "Clique sobre o chão ou um objeto do mapa.");
        return true;
      }
      const p: [number, number, number] = [point[0], point[1], point[2] + PED_ABOVE_GROUND];
      // The marker lives where it was clicked: take that object's interior.
      const where = clickedInterior !== null ? { interior: clickedInterior } : {};
      if (pick.kind === "enter") update(pick.uid, { enter_pos: p, ...where });
      else if (pick.kind === "exit") update(pick.uid, { exit_pos: p });
      else if (pick.kind === "create-entrance") {
        const uid = nextUid();
        const interior = clickedInterior ?? 0;
        const file = interior !== 0 ? nearestInteriorFile(p, interior) : nearestFile(p);
        const e: EnexEntry = {
          uid,
          source_file: file,
          enter_pos: p,
          enter_rot: 0,
          size: [2, 2],
          unknown: 8,
          exit_pos: [p[0], p[1] - 2, p[2]],
          exit_angle: 180,
          interior,
          flags: interior !== 0 ? 0 : 4,
          name: uniqueName(),
          sky: 0,
          num_peds: 2,
          time_on: 0,
          time_off: 24,
          raw: null,
        };
        markDirty(file);
        setEntries((prev) => [...prev, e]);
        setSelectedUid(uid);
        setPick({ kind: "create-exit", fromUid: uid });
        notify("ok", `Entrada "${e.name}" criada no interior ${interior}. Agora clique onde fica a saída (o outro lado).`);
        return true;
      } else if (pick.kind === "create-exit") {
        createExitAt(pick.fromUid, p, clickedInterior ?? newInterior);
        return true;
      }
      setPick(null);
      return true;
    }
    if (enexUid !== null) {
      setSelectedUid(enexUid);
      setSelectedPart(part ?? "enter");
      return true;
    }
    return false;
  };
  clickRef.current = isActive ? handleClick : null;

  const createExitAt = (fromUid: number, p: [number, number, number], interior: number) => {
    const from = byUid.get(fromUid);
    if (!from) return;
    const uid = nextUid();
    const file = interior !== 0 ? nearestInteriorFile(p, interior, from.source_file) : nearestFile(p);
    const e: EnexEntry = {
      ...from,
      uid,
      source_file: file,
      enter_pos: p,
      exit_pos: [p[0], p[1] + 2, p[2]],
      exit_angle: 0,
      interior,
      flags: 0,
      raw: null,
    };
    markDirty(file);
    setEntries((prev) => [...prev, e]);
    setSelectedUid(uid);
    setPick(null);
    notify("ok", `Saída de "${from.name}" criada no interior ${interior}. Ajuste os pontos de saída de cada lado.`);
  };

  const remove = (uid: number) => {
    const cur = byUid.get(uid);
    if (!cur) return;
    markDirty(cur.source_file);
    setEntries((prev) => prev.filter((e) => e.uid !== uid));
    setSelectedUid(null);
  };

  const saveAll = async (target: "modloader" | "game") => {
    if (dirtyFiles.size === 0) return;
    if (target === "game" && !(await confirmGameWrite([...dirtyFiles].map(fileShort).join(", ")))) return;
    setSaving(true);
    try {
      const msgs: string[] = [];
      for (const f of dirtyFiles) {
        msgs.push(await enexApi.save(f, entries.filter((e) => e.source_file === f), target));
      }
      notify("ok", msgs.join(" · "));
      await load();
    } catch (e) {
      notify("err", `Falha ao salvar ENEX: ${String(e)}`);
    } finally {
      setSaving(false);
    }
  };

  // ESC cancels a pending click action.
  useEffect(() => {
    if (!pick) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPick(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pick]);

  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return entries.filter((e) => e.name.toLowerCase().includes(q)).slice(0, 40);
  }, [entries, query]);

  const linked = selected ? enexLinked(selected, entries) : [];
  const num = (v: string, d = 0) => {
    const n = Number(v.replace(",", "."));
    return Number.isFinite(n) ? n : d;
  };

  return (
    <>
      {/* Bottom-left ENEX bar */}
      <div className="absolute left-3 bottom-3 z-20 flex flex-col gap-1.5 rounded-lg border border-zinc-800/80 bg-zinc-950/85 px-2.5 py-2 text-[11px] backdrop-blur max-w-[min(560px,calc(100%-24px))]">
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={() => setShow((s) => !s)}
            className={`inline-flex items-center gap-1 rounded border px-2 py-1 font-semibold ${
              show ? "border-amber-500/60 bg-amber-500/20 text-amber-200" : "border-zinc-700 bg-zinc-900 text-zinc-300 hover:text-amber-200"
            }`}
            title="Mostrar as entradas e saídas (ENEX) no mapa"
          >
            <DoorOpen className="h-3.5 w-3.5" />
            ENEX {data ? `(${entries.length})` : ""}
          </button>
          {show && (
            <>
              <button
                type="button"
                onClick={() => {
                  if (!confirmLimit(2)) return;
                  setPick({ kind: "create-entrance" });
                }}
                className="inline-flex items-center gap-1 rounded border border-emerald-500/50 bg-emerald-500/15 px-2 py-1 font-semibold text-emerald-200 hover:bg-emerald-500/25"
              >
                <Plus className="h-3.5 w-3.5" />
                Criar ENEX
              </button>
              <label className="inline-flex items-center gap-1 text-zinc-300">
                <input type="checkbox" checked={showInteriors} onChange={(e) => setShowInteriors(e.target.checked)} />
                Interiores
              </label>
              <select
                value={savePath}
                onChange={(e) => setSavePath(e.target.value)}
                className="max-w-[170px] rounded border border-zinc-700 bg-zinc-900 px-1 py-0.5 text-zinc-200"
                title="Mostra quais portas estão ativadas ou desativadas neste savegame"
              >
                <option value="">Estado: sem savegame</option>
                {saves.map((s) => (
                  <option key={s.file_path} value={s.file_path}>
                    {`Estado: ${s.file_name}${s.save_name ? ` (${s.save_name})` : ""}`}
                  </option>
                ))}
              </select>
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Buscar nome..."
                className="w-28 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 text-zinc-200"
              />
              <button type="button" onClick={() => void load()} className="rounded p-1 text-zinc-400 hover:text-zinc-100" title="Recarregar ENEX">
                {loading ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <RefreshCw className="h-3.5 w-3.5" />}
              </button>
            </>
          )}
        </div>
        {show && data && (
          <div className={`flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[10px] ${overLimit ? "text-red-300" : "text-zinc-400"}`}>
            {overLimit && <AlertTriangle className="h-3 w-3" />}
            <span>
              {data.limit.adjuster
                ? `${entries.length} / ${limit} ENEX (limite do limit adjuster: ${data.limit.adjuster.file})`
                : `${entries.length} / ${limit} ENEX (limite do jogo original; um limit adjuster pode aumentar)`}
            </span>
            <span className="text-zinc-500">Scripts do jogo também criam ENEX durante o jogo.</span>
          </div>
        )}
        {show && (
          <div className="flex flex-wrap items-center gap-x-2.5 text-[10px] text-zinc-400">
            {saveState ? (
              <>
                <Legend c={COLORS.enabled} t="ativada no save" />
                <Legend c={COLORS.disabled} t="desativada no save" />
              </>
            ) : (
              <Legend c={COLORS.normal} t="ENEX" />
            )}
            <Legend c={COLORS.unlinked} t="sem par (não leva a lugar nenhum)" />
            <Legend c={COLORS.selected} t="selecionada" />
            <span>cone = ponto de saída e direção</span>
          </div>
        )}
        {matches.length > 0 && (
          <div className="max-h-40 overflow-auto rounded border border-zinc-800">
            {matches.map((e) => (
              <button
                key={e.uid}
                type="button"
                onClick={() => {
                  setSelectedUid(e.uid);
                  focus(e.enter_pos, 25);
                }}
                className="block w-full truncate px-2 py-0.5 text-left font-mono text-[10px] text-zinc-300 hover:bg-zinc-800"
              >
                {e.name} · int {e.interior} · {e.enter_pos.map((v) => v.toFixed(0)).join(", ")}
              </button>
            ))}
          </div>
        )}
        {dirtyFiles.size > 0 && (
          <div className="flex flex-wrap items-center gap-1.5 border-t border-zinc-800 pt-1.5">
            <span className="text-[10px] text-amber-300">
              {`Alterações em ${[...dirtyFiles].map(fileShort).join(", ")}`}
            </span>
            <button
              type="button"
              disabled={saving}
              onClick={() => void saveAll("modloader")}
              className="inline-flex items-center gap-1 rounded border border-amber-500/60 bg-amber-500/25 px-2 py-0.5 font-semibold text-amber-100 hover:bg-amber-500/35 disabled:opacity-50"
            >
              {saving ? <Loader2 className="h-3 w-3 animate-spin" /> : <Save className="h-3 w-3" />}
              Salvar no ModLoader
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={() => void saveAll("game")}
              className="rounded border border-zinc-700 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:text-zinc-100 disabled:opacity-50"
            >
              Salvar no jogo
            </button>
            <button type="button" disabled={saving} onClick={() => void load()} className="px-1 text-zinc-500 hover:text-zinc-200">
              Descartar
            </button>
          </div>
        )}
      </div>

      {/* Pending click action */}
      {pick && (
        <div className="absolute left-1/2 top-3 z-30 -translate-x-1/2 flex items-center gap-2 rounded-lg border border-sky-400/60 bg-sky-500/20 px-3 py-1.5 text-[11px] font-semibold text-sky-100 backdrop-blur">
          <MousePointerClick className="h-3.5 w-3.5" />
          {pick.kind === "create-entrance" &&
            "Clique no mapa onde fica a ENTRADA do novo ENEX (o interior vem do objeto clicado)"}
          {pick.kind === "create-exit" && (
            <>
              Clique onde fica a SAÍDA (o outro lado). O interior vem do objeto clicado; sem objeto, usa
              <input
                type="number"
                value={newInterior}
                onChange={(e) => setNewInterior(Math.max(0, Math.round(num(e.target.value))))}
                className="w-12 rounded border border-sky-400/40 bg-zinc-950 px-1 text-sky-100"
              />
            </>
          )}
          {pick.kind === "enter" && "Clique onde fica a área do marcador"}
          {pick.kind === "exit" && "Clique onde o jogador deve aparecer"}
          <span className="font-normal text-sky-200/80">· ESC cancela</span>
        </div>
      )}

      {/* Side panel */}
      {show && selected && (
        <div className="absolute right-3 top-3 bottom-3 z-20 w-80 overflow-auto rounded-xl border border-sky-500/40 bg-zinc-950/95 p-3 text-xs shadow-2xl backdrop-blur space-y-2.5">
          <div className="flex items-center gap-2 border-b border-zinc-800 pb-2">
            <DoorOpen className="h-4 w-4 text-sky-300" />
            <input
              value={selected.name}
              onChange={(e) => update(selected.uid, { name: e.target.value.replace(/[",\s]/g, "").toUpperCase() })}
              className="min-w-0 flex-1 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 font-mono font-bold text-sky-200"
              title="Nome: marcadores com o mesmo nome ficam ligados"
            />
            <button type="button" onClick={() => setSelectedUid(null)} className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800">
              <X className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="flex items-center gap-1 text-[10px] text-zinc-400">
            <span>Gizmo no mapa move:</span>
            {(["enter", "exit"] as const).map((p) => (
              <button
                key={p}
                type="button"
                onClick={() => setSelectedPart(p)}
                className={`rounded border px-1.5 py-0.5 ${
                  selectedPart === p ? "border-sky-500/60 bg-sky-500/20 text-sky-200" : "border-zinc-700 text-zinc-300 hover:text-zinc-100"
                }`}
              >
                {p === "enter" ? "Marcador (entrada)" : "Ponto de saída"}
              </button>
            ))}
          </div>

          <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-2 space-y-1.5">
            <div className="font-semibold text-zinc-200">Ao entrar neste marcador</div>
            {linked.length === 0 ? (
              <div className="text-red-300">
                Nenhum marcador com o mesmo nome: esta porta não leva a lugar nenhum.
                {pick?.kind !== "create-exit" && (
                  <button
                    type="button"
                    onClick={() => setPick({ kind: "create-exit", fromUid: selected.uid })}
                    className="ml-1 underline text-sky-300"
                  >
                    Criar a saída
                  </button>
                )}
              </div>
            ) : (
              linked.map((d) => (
                <div key={d.uid} className="flex items-start gap-1.5">
                  <div className="min-w-0 flex-1 text-zinc-300">
                    {`O jogador vai para o interior ${d.interior} em ${d.exit_pos.map((v) => v.toFixed(1)).join(", ")}, virado a ${d.exit_angle}°`}
                  </div>
                  <div className="flex shrink-0 flex-col gap-1">
                    <button
                      type="button"
                      onClick={() => setPreview({ target: d, from: selected })}
                      className="inline-flex items-center gap-1 rounded border border-sky-500/50 bg-sky-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-sky-200 hover:bg-sky-500/25"
                    >
                      <Eye className="h-3 w-3" /> Ver
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setSelectedUid(d.uid);
                        focus(d.enter_pos, 25);
                      }}
                      className="rounded border border-zinc-700 px-1.5 py-0.5 text-[10px] text-zinc-300 hover:text-zinc-100"
                    >
                      Abrir
                    </button>
                  </div>
                </div>
              ))
            )}
            {linked.length > 1 && (
              <div className="text-[10px] text-zinc-500">
                Vários marcadores com este nome: o jogo usa o do interior de destino; ao sair, volta pela porta usada.
              </div>
            )}
            <button
              type="button"
              onClick={() => setPreview({ target: selected, from: null })}
              className="text-[10px] text-sky-300 underline"
            >
              Ver onde o jogador aparece ao sair por este marcador
            </button>
          </div>

          {saveState && saveState.has(selected.uid) && (
            <div className={`text-[11px] ${saveState.get(selected.uid) ? "text-emerald-300" : "text-zinc-400"}`}>
              {saveState.get(selected.uid)
                ? "No savegame escolhido: ativada (os scripts do jogo ativam e desativam portas durante as missões)."
                : "No savegame escolhido: desativada (os scripts do jogo ativam e desativam portas durante as missões)."}
            </div>
          )}

          <Section title="Área do marcador (entrada)">
            <Vec3 v={selected.enter_pos} onChange={(v) => update(selected.uid, { enter_pos: v })} />
            <div className="grid grid-cols-3 gap-1">
              <NumField label="Largura" v={selected.size[0]} onChange={(n) => update(selected.uid, { size: [n, selected.size[1]] })} />
              <NumField label="Profund." v={selected.size[1]} onChange={(n) => update(selected.uid, { size: [selected.size[0], n] })} />
              <NumField
                label="Rotação °"
                v={Math.round(((selected.enter_rot * 180) / Math.PI) * 100) / 100}
                onChange={(n) => update(selected.uid, { enter_rot: (n * Math.PI) / 180 })}
              />
            </div>
            <PickBtn onClick={() => setPick({ kind: "enter", uid: selected.uid })} label="Posicionar com clique" />
          </Section>

          <Section title="Ponto de saída (onde o jogador aparece ao chegar por aqui)">
            <Vec3 v={selected.exit_pos} onChange={(v) => update(selected.uid, { exit_pos: v })} />
            <NumField label="Direção do jogador (°)" v={selected.exit_angle} onChange={(n) => update(selected.uid, { exit_angle: n })} />
            <PickBtn onClick={() => setPick({ kind: "exit", uid: selected.uid })} label="Posicionar com clique" />
          </Section>

          <Section title="Geral">
            <div className="grid grid-cols-2 gap-1">
              <NumField label="Interior deste marcador" v={selected.interior} onChange={(n) => update(selected.uid, { interior: Math.round(n) })} />
              <NumField label="Céu" v={selected.sky} onChange={(n) => update(selected.uid, { sky: Math.round(n) })} />
              <NumField label="Pedestres" v={selected.num_peds} onChange={(n) => update(selected.uid, { num_peds: Math.round(n) })} />
              <NumField label="Sétimo campo" v={selected.unknown} onChange={(n) => update(selected.uid, { unknown: n })} />
              <NumField label="Abre às (h)" v={selected.time_on} onChange={(n) => update(selected.uid, { time_on: Math.round(n) })} />
              <NumField label="Fecha às (h)" v={selected.time_off} onChange={(n) => update(selected.uid, { time_off: Math.round(n) })} />
            </div>
            <label className="block text-[10px] text-zinc-500">
              Arquivo
              <select
                value={selected.source_file}
                onChange={(e) => update(selected.uid, { source_file: e.target.value })}
                className="mt-0.5 w-full rounded border border-zinc-700 bg-zinc-900 px-1 py-0.5 text-zinc-200"
              >
                {(data?.files ?? []).map((f) => (
                  <option key={f.path} value={f.path}>
                    {f.modloader_path ? `${f.label} (cópia no ModLoader)` : f.label}
                  </option>
                ))}
              </select>
            </label>
          </Section>

          <Section title={`Flags (${selected.flags})`}>
            <div className="grid grid-cols-2 gap-x-2 gap-y-0.5">
              {ENEX_FLAGS.map((f) => (
                <label key={f.bit} className="flex items-center gap-1 text-[10px] text-zinc-300">
                  <input
                    type="checkbox"
                    checked={(selected.flags & f.bit) !== 0}
                    onChange={(e) => update(selected.uid, { flags: e.target.checked ? selected.flags | f.bit : selected.flags & ~f.bit })}
                  />
                  {f.label}
                </label>
              ))}
            </div>
            <div className="text-[10px] text-zinc-500">Nomes das flags conforme a documentação da comunidade.</div>
          </Section>

          <div className="flex gap-1.5">
            <button
              type="button"
              onClick={() => focus(selected.enter_pos, 25)}
              className="inline-flex flex-1 items-center justify-center gap-1 rounded border border-zinc-700 px-2 py-1 text-zinc-300 hover:text-zinc-100"
            >
              <Crosshair className="h-3.5 w-3.5" /> Ir até ele
            </button>
            <button
              type="button"
              onClick={() => remove(selected.uid)}
              className="inline-flex items-center justify-center gap-1 rounded border border-red-500/40 px-2 py-1 text-red-300 hover:bg-red-500/10"
            >
              <Trash2 className="h-3.5 w-3.5" /> Excluir
            </button>
          </div>
        </div>
      )}

      {preview && <EnexExitPreview target={preview.target} from={preview.from} onClose={() => setPreview(null)} />}
    </>
  );
}

function Legend({ c, t }: { c: number; t: string }) {
  return (
    <span className="inline-flex items-center gap-1">
      <span className="inline-block h-2 w-2 rounded-full" style={{ background: `#${c.toString(16).padStart(6, "0")}` }} />
      {t}
    </span>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="space-y-1">
      <div className="text-[10px] font-semibold uppercase text-zinc-400">{title}</div>
      {children}
    </div>
  );
}

function NumField({ label, v, onChange }: { label: string; v: number; onChange: (n: number) => void }) {
  const [text, setText] = useState(String(v));
  // Keep what the user is typing ("12." stays) unless the value changed from elsewhere.
  useEffect(() => {
    setText((t) => (Number(t.replace(",", ".")) === v ? t : String(v)));
  }, [v]);
  return (
    <label className="block text-[10px] text-zinc-500">
      {label}
      <input
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          const n = Number(e.target.value.replace(",", "."));
          if (e.target.value.trim() !== "" && Number.isFinite(n)) onChange(n);
        }}
        className="mt-0.5 w-full rounded border border-zinc-700 bg-zinc-900 px-1 py-0.5 font-mono text-zinc-200"
      />
    </label>
  );
}

function Vec3({ v, onChange }: { v: [number, number, number]; onChange: (v: [number, number, number]) => void }) {
  return (
    <div className="grid grid-cols-3 gap-1">
      {(["X", "Y", "Z"] as const).map((axis, i) => (
        <NumField
          key={axis}
          label={axis}
          v={Math.round(v[i]! * 1000) / 1000}
          onChange={(n) => {
            const next: [number, number, number] = [v[0], v[1], v[2]];
            next[i] = n;
            onChange(next);
          }}
        />
      ))}
    </div>
  );
}

function PickBtn({ onClick, label }: { onClick: () => void; label: string }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="inline-flex items-center gap-1 rounded border border-sky-500/40 bg-sky-500/10 px-1.5 py-0.5 text-[10px] text-sky-200 hover:bg-sky-500/20"
    >
      <MousePointerClick className="h-3 w-3" /> {label}
    </button>
  );
}
