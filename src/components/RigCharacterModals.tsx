import { useCallback, useMemo, useState } from "react";
import { open } from "../i18n/dialog";
import {
  ArrowRight,
  Bone,
  CheckCircle2,
  FileUp,
  Layers,
  RefreshCw,
  Sparkles,
  UserPlus,
  X,
} from "lucide-react";
import {
  GTA_SA_BONE_OPTIONS,
  rigApi,
  type ExternalCharacterInspection,
  type RigConvertOutcome,
} from "../api/rigApi";
import type { GameCatalog } from "../types/catalog";

interface ConvertSkeletonModalProps {
  onClose: () => void;
  onSuccess: (outcome: RigConvertOutcome) => void;
  onToast: (kind: "ok" | "err", text: string) => void;
}

const DONOR_PED_PRESETS = ["smoke", "male01", "fam1", "sweet", "ryder", "bmycr"];

const OVERLAY_GTA_PED_PRESETS = [
  { label: "Ryder", name: "ryder" },
  { label: "Sweet", name: "sweet" },
  { label: "Big Smoke", name: "smoke" },
  { label: "Ballas 1", name: "ballas1" },
  { label: "Grove Fam2", name: "fam2" },
  { label: "Cesar", name: "cesar" },
  { label: "Woozie", name: "wuzi" },
  { label: "Truth", name: "truth" },
  { label: "OG Loc", name: "ogloc" },
];

export function ConvertSkeletonModal({
  onClose,
  onSuccess,
  onToast,
}: ConvertSkeletonModalProps) {
  const [sourcePath, setSourcePath] = useState("");
  const [modelName, setModelName] = useState("custom_ped");
  const [donorPed, setDonorPed] = useState("smoke");
  const [upAxis, setUpAxis] = useState<"auto" | "y" | "z">("auto");
  const [transferMode, setTransferMode] = useState<
    "auto" | "skeleton_convert" | "nearest_vertex_transfer" | "proximity_heat"
  >("auto");
  const [armPoseDeg, setArmPoseDeg] = useState(0);
  const [rotZ, setRotZ] = useState(0);
  const [scaleVal, setScaleVal] = useState(1.0);
  const [fitSkeleton, setFitSkeleton] = useState(true);
  const [smoothIters, setSmoothIters] = useState(1);
  const [defaultTex, setDefaultTex] = useState("");
  const [inspection, setInspection] = useState<ExternalCharacterInspection | null>(null);
  const [overrides, setOverrides] = useState<Record<string, number>>({});
  const [busy, setBusy] = useState(false);

  const inspectFile = useCallback(
    async (path: string) => {
      if (!path.trim()) return;
      setBusy(true);
      try {
        const insp = await rigApi.inspectExternalCharacter(path.trim());
        setInspection(insp);
        setOverrides({});
        onToast(
          "ok",
          `Analisado: ${insp.detected_convention} (${insp.mapped_joint_count}/${insp.joint_count} ossos mapeados, ${insp.embedded_textures.length} textura(s)).`,
        );
      } catch (err) {
        setInspection(null);
        onToast("err", String(err));
      } finally {
        setBusy(false);
      }
    },
    [onToast],
  );

  const handleBrowse = useCallback(async () => {
    const picked = await open({
      title: "Importar Personagem 3D (.GLB / .GLTF / .OBJ / .DFF)",
      filters: [
        {
          name: "Modelos 3D de Personagens",
          extensions: ["glb", "gltf", "obj", "dff"],
        },
      ],
    });
    if (typeof picked === "string" && picked) {
      setSourcePath(picked);
      const base =
        picked
          .split(/[\\/]/)
          .pop()
          ?.replace(/\.(glb|gltf|obj|dff)$/i, "") ?? "custom_ped";
      setModelName(base.toLowerCase().replace(/[^a-z0-9_]/g, "_").slice(0, 20));
      await inspectFile(picked);
    }
  }, [inspectFile]);

  const handleConvert = useCallback(async () => {
    if (!sourcePath.trim() || !modelName.trim()) {
      onToast("err", "Selecione um arquivo 3D (.glb, .gltf, .obj ou .dff) e informe o nome.");
      return;
    }
    setBusy(true);
    try {
      const outcome = await rigApi.convertExternalCharacter({
        source: sourcePath.trim(),
        donorPedDff: donorPed.trim() || null,
        options: {
          model_name: modelName.trim(),
          input_up_axis: upAxis,
          transfer_mode: transferMode,
          bone_mapping_overrides: overrides,
          fit_to_base_skeleton: fitSkeleton,
          scale: [scaleVal, scaleVal, scaleVal],
          offset: [0, 0, 0],
          rotate_deg: [0, 0, rotZ],
          arm_pose_correction_deg: armPoseDeg,
          default_texture: defaultTex.trim() || null,
          smooth_iterations: smoothIters,
          replace_mesh: true,
        },
      });
      onSuccess(outcome);
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [
    sourcePath,
    modelName,
    donorPed,
    upAxis,
    transferMode,
    overrides,
    fitSkeleton,
    scaleVal,
    rotZ,
    armPoseDeg,
    defaultTex,
    smoothIters,
    onSuccess,
    onToast,
  ]);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
      <div className="flex max-h-[90vh] w-full max-w-3xl flex-col rounded-xl border border-slate-700 bg-[#0f1623] shadow-2xl">
        <div className="flex items-center justify-between border-b border-slate-800 px-4 py-3">
          <div className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-cyan-400" />
            <span className="text-sm font-bold text-white">
              Importar Personagem 3D & Converter Esqueleto → Padrão GTA SA (32 Bones)
            </span>
          </div>
          <button
            onClick={onClose}
            className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-3 text-xs">
          {/* File picker */}
          <div>
            <label className="font-medium text-slate-300">
              Modelo 3D de Personagem (.GLB / .GLTF Mixamo, Blender Rigify, Unreal, Unity, VRM, .OBJ ou .DFF)
            </label>
            <div className="mt-1 flex gap-1.5">
              <input
                value={sourcePath}
                onChange={(e) => setSourcePath(e.target.value)}
                placeholder="C:\modelos\personagem_mixamo.glb"
                className="flex-1 rounded border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono text-xs"
              />
              <button
                onClick={() => void handleBrowse()}
                disabled={busy}
                className="flex items-center gap-1 rounded bg-cyan-600 px-3 py-1.5 font-semibold text-white hover:bg-cyan-500"
              >
                <FileUp className="h-3.5 w-3.5" /> Procurar...
              </button>
              <button
                onClick={() => void inspectFile(sourcePath)}
                disabled={busy || !sourcePath.trim()}
                className="rounded border border-slate-700 bg-slate-800 px-2.5 py-1.5 hover:bg-slate-700 disabled:opacity-40"
              >
                Analisar
              </button>
            </div>
          </div>

          {/* Inspection summary banner */}
          {inspection && (
            <div className="rounded-lg border border-cyan-500/35 bg-cyan-500/10 p-2.5 space-y-1.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                  <span className="font-bold text-white">
                    Rig Detectado: <span className="text-cyan-300">{inspection.detected_convention}</span>
                  </span>
                </div>
                <span className="font-mono text-[11px] text-slate-300">
                  {inspection.vertex_count.toLocaleString()} verts ·{" "}
                  {inspection.triangle_count.toLocaleString()} tris ·{" "}
                  {inspection.mapped_joint_count}/{inspection.joint_count} ossos mapeados ·{" "}
                  {inspection.embedded_textures.length} textura(s)
                </span>
              </div>
              {inspection.embedded_textures.length > 0 && (
                <div className="text-[11px] text-emerald-300">
                  Texturas embutidas detectadas:{" "}
                  {inspection.embedded_textures
                    .map((t) => `${t.name} (${t.width}x${t.height})`)
                    .join(", ")}{" "}
                  — serão carregadas no preview 3D e prontas para gerar <code>.txd</code> automático!
                </div>
              )}
            </div>
          )}

          {/* Core conversion settings */}
          <div className="grid grid-cols-3 gap-2.5">
            <label className="block">
              <span className="text-slate-300 font-medium">Nome do Modelo GTA SA</span>
              <input
                value={modelName}
                onChange={(e) => setModelName(e.target.value)}
                className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5 font-mono"
              />
            </label>
            <label className="block">
              <span className="text-slate-300 font-medium">Esqueleto Base (Ped GTA SA)</span>
              <input
                value={donorPed}
                onChange={(e) => setDonorPed(e.target.value)}
                className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5 font-mono"
              />
              <div className="mt-1 flex flex-wrap gap-1">
                {DONOR_PED_PRESETS.map((p) => (
                  <button
                    key={p}
                    onClick={() => setDonorPed(p)}
                    className={`rounded px-1.5 py-0.5 text-[10px] font-mono ${
                      donorPed === p
                        ? "bg-cyan-600 text-white"
                        : "bg-slate-800 text-slate-400 hover:text-white"
                    }`}
                  >
                    {p}
                  </button>
                ))}
              </div>
            </label>
            <label className="block">
              <span className="text-slate-300 font-medium">Transferência de Pesos</span>
              <select
                value={transferMode}
                onChange={(e) =>
                  setTransferMode(
                    e.target.value as
                      | "auto"
                      | "skeleton_convert"
                      | "nearest_vertex_transfer"
                      | "proximity_heat",
                  )
                }
                className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5"
              >
                <option value="auto">Automático (Converter Esqueleto ou Malha Base)</option>
                <option value="skeleton_convert">Converter Esqueleto Original (Mixamo/Rigify/GLB)</option>
                <option value="nearest_vertex_transfer">Copiar Pesos da Malha Base Rockstar</option>
                <option value="proximity_heat">Auto-Rig por Proximidade dos Ossos</option>
              </select>
            </label>
          </div>

          <div className="grid grid-cols-4 gap-2.5">
            <label className="block">
              <span className="text-slate-300">Postura dos Braços</span>
              <select
                value={armPoseDeg}
                onChange={(e) => setArmPoseDeg(Number(e.target.value))}
                className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5"
              >
                <option value={0}>Manter postura original (0°)</option>
                <option value={18}>A-Pose → GTA SA (18°)</option>
                <option value={42}>T-Pose → GTA SA (42°)</option>
              </select>
            </label>
            <label className="block">
              <span className="text-slate-300">Eixo Vertical</span>
              <select
                value={upAxis}
                onChange={(e) => setUpAxis(e.target.value as "auto" | "y" | "z")}
                className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5"
              >
                <option value="auto">Auto (Y-Up p/ GLB/OBJ)</option>
                <option value="y">Forçar Y-Up (Blender/Mixamo)</option>
                <option value="z">Forçar Z-Up (GTA SA)</option>
              </select>
            </label>
            <label className="block">
              <span className="text-slate-300">Girar Z (Frente)</span>
              <select
                value={rotZ}
                onChange={(e) => setRotZ(Number(e.target.value))}
                className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5"
              >
                <option value={0}>0° (Normal)</option>
                <option value={180}>180° (Inverter Frente/Costas)</option>
                <option value={90}>90°</option>
                <option value={-90}>-90°</option>
              </select>
            </label>
            <label className="block">
              <span className="text-slate-300">Suavização Juntas</span>
              <input
                type="number"
                min={0}
                max={6}
                value={smoothIters}
                onChange={(e) => setSmoothIters(Math.max(0, Math.min(6, Number(e.target.value) || 0)))}
                className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5 font-mono"
              />
            </label>
          </div>

          <div className="flex flex-wrap items-center gap-4">
            <label className="flex items-center gap-2 text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                checked={fitSkeleton}
                onChange={(e) => setFitSkeleton(e.target.checked)}
                className="accent-cyan-500"
              />
              Auto-alinhar altura e centro ao esqueleto GTA SA
            </label>
            <label className="flex items-center gap-1.5 text-slate-300">
              Escala:
              <input
                type="number"
                step="0.05"
                value={scaleVal}
                onChange={(e) => setScaleVal(parseFloat(e.target.value) || 1)}
                className="w-20 rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 font-mono"
              />
            </label>
            <label className="flex items-center gap-1.5 text-slate-300">
              Textura padrão:
              <input
                value={defaultTex}
                onChange={(e) => setDefaultTex(e.target.value)}
                placeholder="(opcional)"
                className="w-32 rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 font-mono"
              />
            </label>
          </div>

          {/* Interactive Bone Mapping Table */}
          {inspection && inspection.joints.length > 0 && (
            <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-2.5 space-y-2">
              <div className="flex items-center justify-between">
                <span className="font-semibold text-cyan-300 flex items-center gap-1.5">
                  <Bone className="h-3.5 w-3.5" />
                  Mapeamento de Ossos: Esqueleto Original → 32 Bones GTA San Andreas
                </span>
                <span className="text-[10px] text-slate-400">
                  Ossos não mapeados herdam automaticamente o osso pai
                </span>
              </div>
              <div className="max-h-52 overflow-y-auto divide-y divide-slate-800/70 rounded border border-slate-800">
                {inspection.joints.map((j) => {
                  const curVal =
                    overrides[j.name] !== undefined
                      ? String(overrides[j.name])
                      : j.suggested_gta_bone_id !== null
                        ? String(j.suggested_gta_bone_id)
                        : "";
                  return (
                    <div
                      key={j.joint_index}
                      className="flex items-center justify-between gap-2 px-2.5 py-1 text-[11px]"
                    >
                      <span className="truncate font-mono text-slate-200 w-56" title={j.name}>
                        {j.name}
                      </span>
                      <ArrowRight className="h-3 w-3 shrink-0 text-slate-500" />
                      <select
                        value={curVal}
                        onChange={(e) => {
                          const v = e.target.value;
                          setOverrides((prev) => {
                            const next = { ...prev };
                            if (v === "") {
                              delete next[j.name];
                            } else {
                              next[j.name] = Number(v);
                            }
                            return next;
                          });
                        }}
                        className={`flex-1 rounded border px-1.5 py-0.5 text-[11px] ${
                          curVal
                            ? "border-emerald-500/40 bg-slate-900 text-emerald-200"
                            : "border-slate-700 bg-slate-950 text-slate-400"
                        }`}
                      >
                        <option value="">(Herdar do osso pai)</option>
                        {GTA_SA_BONE_OPTIONS.map((opt) => (
                          <option key={opt.id} value={opt.id}>
                            {opt.label}
                          </option>
                        ))}
                      </select>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>

        <div className="flex items-center justify-between border-t border-slate-800 px-4 py-3">
          <span className="text-[11px] text-slate-400">
            Salvo em memória no Estúdio — teste animações <code>.IFP</code> antes de instalar no ModLoader!
          </span>
          <div className="flex gap-2">
            <button
              onClick={onClose}
              className="rounded border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs hover:bg-slate-700"
            >
              Cancelar
            </button>
            <button
              onClick={() => void handleConvert()}
              disabled={busy || !sourcePath.trim()}
              className="flex items-center gap-1.5 rounded bg-cyan-600 px-4 py-1.5 text-xs font-bold text-white hover:bg-cyan-500 disabled:opacity-40"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${busy ? "animate-spin" : ""}`} />
              {busy ? "Convertendo Esqueleto..." : "Converter para Padrão GTA SA"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

// =========================================================================
// MODAL 2: OVERLAY ANOTHER CHARACTER'S SKIN ONTO CURRENT ORIGINAL GTA BONES
// =========================================================================

interface OverlaySkinModalProps {
  baseModelName: string;
  catalog: GameCatalog | null;
  preferModloader: boolean;
  onClose: () => void;
  onSuccess: (outcome: RigConvertOutcome) => void;
  onToast: (kind: "ok" | "err", text: string) => void;
}

export function OverlaySkinModal({
  baseModelName,
  catalog,
  preferModloader,
  onClose,
  onSuccess,
  onToast,
}: OverlaySkinModalProps) {
  const [sourceTab, setSourceTab] = useState<"gta" | "file">("gta");
  const [gtaSkinQuery, setGtaSkinQuery] = useState("ryder");
  const [fileSkinPath, setFileSkinPath] = useState("");
  const [replaceMesh, setReplaceMesh] = useState(true);
  const [transferMode, setTransferMode] = useState<
    "auto" | "nearest_vertex_transfer" | "skeleton_convert" | "proximity_heat"
  >("auto");
  const [fitToBase, setFitToBase] = useState(true);
  const [scaleVal, setScaleVal] = useState(1.0);
  const [offset, setOffset] = useState<[number, number, number]>([0, 0, 0]);
  const [rotZ, setRotZ] = useState(0);
  const [armPoseDeg, setArmPoseDeg] = useState(0);
  const [smoothIters, setSmoothIters] = useState(1);
  const [busy, setBusy] = useState(false);

  const gtaSuggestions = useMemo(() => {
    const q = gtaSkinQuery.trim().toLowerCase();
    if (!catalog || q.length < 2) return [];
    return catalog.models
      .filter((m) => m.model_name.toLowerCase().includes(q))
      .slice(0, 6);
  }, [catalog, gtaSkinQuery]);

  const handleBrowseSkin = useCallback(async () => {
    const picked = await open({
      title: "Selecionar Skin / Modelo 3D para Sobrepor nos Ossos Originais",
      filters: [
        {
          name: "Skins / Modelos 3D",
          extensions: ["dff", "glb", "gltf", "obj"],
        },
      ],
    });
    if (typeof picked === "string" && picked) {
      setFileSkinPath(picked);
    }
  }, []);

  const handleApplyOverlay = useCallback(async () => {
    const skinSource = sourceTab === "gta" ? gtaSkinQuery.trim() : fileSkinPath.trim();
    if (!skinSource) {
      onToast("err", "Escolha um personagem do GTA ou selecione um arquivo 3D de skin.");
      return;
    }
    setBusy(true);
    try {
      const outcome = await rigApi.overlaySkinOntoCurrent({
        skinSource,
        preferModloader,
        options: {
          model_name: baseModelName,
          input_up_axis: "auto",
          transfer_mode: transferMode,
          fit_to_base_skeleton: fitToBase,
          scale: [scaleVal, scaleVal, scaleVal],
          offset,
          rotate_deg: [0, 0, rotZ],
          arm_pose_correction_deg: armPoseDeg,
          smooth_iterations: smoothIters,
          replace_mesh: replaceMesh,
        },
      });
      onSuccess(outcome);
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [
    sourceTab,
    gtaSkinQuery,
    fileSkinPath,
    preferModloader,
    baseModelName,
    transferMode,
    fitToBase,
    scaleVal,
    offset,
    rotZ,
    armPoseDeg,
    smoothIters,
    replaceMesh,
    onSuccess,
    onToast,
  ]);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
      <div className="w-full max-w-xl rounded-xl border border-slate-700 bg-[#0f1623] shadow-2xl">
        <div className="flex items-center justify-between border-b border-slate-800 px-4 py-3">
          <div className="flex items-center gap-2">
            <UserPlus className="h-4 w-4 text-emerald-400" />
            <span className="text-sm font-bold text-white">
              Sobrepor Skin por Cima dos Ossos Originais de{" "}
              <span className="font-mono text-emerald-300">{baseModelName}.dff</span>
            </span>
          </div>
          <button
            onClick={onClose}
            className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="p-4 space-y-3 text-xs">
          <p className="rounded border border-emerald-500/30 bg-emerald-500/10 p-2 text-[11px] text-emerald-200">
            Preserva <strong>100% do esqueleto original do GTA SA</strong> (<code>FrameList</code> +{" "}
            <code>HAnimPLG</code> + <code>inverse_bind_matrices</code> de{" "}
            <code>{baseModelName}</code>) e transfere a malha e os pesos da nova skin por cima dos
            ossos originais!
          </p>

          {/* Source selector tabs */}
          <div className="grid grid-cols-2 gap-1.5 rounded-lg bg-slate-950 p-1 border border-slate-800">
            <button
              onClick={() => setSourceTab("gta")}
              className={`rounded py-1.5 font-semibold ${
                sourceTab === "gta"
                  ? "bg-emerald-600 text-white"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Outro Personagem do GTA SA
            </button>
            <button
              onClick={() => setSourceTab("file")}
              className={`rounded py-1.5 font-semibold ${
                sourceTab === "file"
                  ? "bg-emerald-600 text-white"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Arquivo em Disco (.DFF / .GLB / .OBJ)
            </button>
          </div>

          {sourceTab === "gta" ? (
            <div className="space-y-2">
              <input
                value={gtaSkinQuery}
                onChange={(e) => setGtaSkinQuery(e.target.value)}
                placeholder="Digite o nome do ped (ex: ryder, sweet, ballas1, cesar)..."
                className="w-full rounded border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono"
              />
              {gtaSuggestions.length > 0 && (
                <div className="flex flex-wrap gap-1">
                  {gtaSuggestions.map((m) => (
                    <button
                      key={`${m.id}-${m.model_name}`}
                      onClick={() => setGtaSkinQuery(m.model_name)}
                      className="rounded border border-slate-700 bg-slate-800 px-2 py-0.5 font-mono text-[10px] text-cyan-300 hover:border-emerald-400"
                    >
                      {m.model_name} (#{m.id})
                    </button>
                  ))}
                </div>
              )}
              <div className="flex flex-wrap gap-1">
                {OVERLAY_GTA_PED_PRESETS.map((p) => (
                  <button
                    key={p.name}
                    onClick={() => setGtaSkinQuery(p.name)}
                    className={`rounded px-2 py-0.5 text-[11px] ${
                      gtaSkinQuery === p.name
                        ? "bg-emerald-600 text-white font-semibold"
                        : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                    }`}
                  >
                    {p.label}
                  </button>
                ))}
              </div>
            </div>
          ) : (
            <div className="flex gap-1.5">
              <input
                value={fileSkinPath}
                onChange={(e) => setFileSkinPath(e.target.value)}
                placeholder="C:\mods\nova_skin.glb (ou .dff / .gltf / .obj)"
                className="flex-1 rounded border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono"
              />
              <button
                onClick={() => void handleBrowseSkin()}
                className="rounded bg-slate-800 border border-slate-700 px-3 py-1.5 hover:bg-slate-700"
              >
                Procurar...
              </button>
            </div>
          )}

          {/* Replace vs Stack Overlay */}
          <div className="grid grid-cols-2 gap-2">
            <button
              onClick={() => setReplaceMesh(true)}
              className={`rounded-lg border p-2 text-left ${
                replaceMesh
                  ? "border-emerald-400 bg-emerald-500/15 text-white"
                  : "border-slate-800 bg-slate-900/60 text-slate-400"
              }`}
            >
              <div className="font-bold text-xs">Substituir Pele / Corpo</div>
              <div className="text-[10px] mt-0.5 opacity-80">
                Troca a malha pela nova skin mantendo 100% os ossos originais do jogo.
              </div>
            </button>
            <button
              onClick={() => setReplaceMesh(false)}
              className={`rounded-lg border p-2 text-left ${
                !replaceMesh
                  ? "border-violet-400 bg-violet-500/15 text-white"
                  : "border-slate-800 bg-slate-900/60 text-slate-400"
              }`}
            >
              <div className="font-bold text-xs flex items-center gap-1">
                <Layers className="h-3.5 w-3.5" /> Vestir por Cima (Combinar)
              </div>
              <div className="text-[10px] mt-0.5 opacity-80">
                Mantém o corpo original e sobrepõe a nova malha (armadura, roupa, capa) skined!
              </div>
            </button>
          </div>

          <div className="grid grid-cols-2 gap-2.5">
            <label className="block">
              <span className="text-slate-300 font-medium">Transferência de Pesos SkinPLG</span>
              <select
                value={transferMode}
                onChange={(e) =>
                  setTransferMode(
                    e.target.value as
                      | "auto"
                      | "nearest_vertex_transfer"
                      | "skeleton_convert"
                      | "proximity_heat",
                  )
                }
                className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5"
              >
                <option value="auto">Automático Inteligente</option>
                <option value="nearest_vertex_transfer">
                  Copiar Pesos da Malha Base Rockstar (Recomendado p/ Skins)
                </option>
                <option value="skeleton_convert">Mapeamento de Ossos da Skin</option>
                <option value="proximity_heat">Auto-Rig por Proximidade dos Ossos</option>
              </select>
            </label>
            <label className="block">
              <span className="text-slate-300 font-medium">Postura dos Braços / Girar Z</span>
              <div className="mt-1 grid grid-cols-2 gap-1">
                <select
                  value={armPoseDeg}
                  onChange={(e) => setArmPoseDeg(Number(e.target.value))}
                  className="rounded border border-slate-700 bg-slate-950 px-1.5 py-1.5 text-[11px]"
                >
                  <option value={0}>Pose 0°</option>
                  <option value={18}>A-Pose 18°</option>
                  <option value={42}>T-Pose 42°</option>
                </select>
                <select
                  value={rotZ}
                  onChange={(e) => setRotZ(Number(e.target.value))}
                  className="rounded border border-slate-700 bg-slate-950 px-1.5 py-1.5 text-[11px]"
                >
                  <option value={0}>Frente 0°</option>
                  <option value={180}>Girar 180°</option>
                </select>
              </div>
            </label>
          </div>

          {/* Fine alignment */}
          <div className="grid grid-cols-4 gap-2">
            <label className="block">
              <span className="text-[10px] text-slate-400">Escala</span>
              <input
                type="number"
                step="0.05"
                value={scaleVal}
                onChange={(e) => setScaleVal(parseFloat(e.target.value) || 1)}
                className="w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-1 font-mono"
              />
            </label>
            {(["Offset X", "Offset Y", "Offset Z"] as const).map((lbl, i) => (
              <label key={lbl} className="block">
                <span className="text-[10px] text-slate-400">{lbl}</span>
                <input
                  type="number"
                  step="0.02"
                  value={offset[i]}
                  onChange={(e) => {
                    const next: [number, number, number] = [...offset];
                    next[i] = parseFloat(e.target.value) || 0;
                    setOffset(next);
                  }}
                  className="w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-1 font-mono"
                />
              </label>
            ))}
          </div>

          <div className="flex items-center justify-between">
            <label className="flex items-center gap-2 text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                checked={fitToBase}
                onChange={(e) => setFitToBase(e.target.checked)}
                className="accent-emerald-500"
              />
              Auto-ajustar altura e centro aos ossos de {baseModelName}
            </label>
            <label className="flex items-center gap-1.5 text-slate-300">
              Suavizar:
              <input
                type="number"
                min={0}
                max={6}
                value={smoothIters}
                onChange={(e) => setSmoothIters(Math.max(0, Math.min(6, Number(e.target.value) || 0)))}
                className="w-14 rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 font-mono"
              />
            </label>
          </div>
        </div>

        <div className="flex justify-end gap-2 border-t border-slate-800 px-4 py-3">
          <button
            onClick={onClose}
            className="rounded border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs hover:bg-slate-700"
          >
            Cancelar
          </button>
          <button
            onClick={() => void handleApplyOverlay()}
            disabled={busy}
            className="rounded bg-emerald-600 px-4 py-1.5 text-xs font-bold text-white hover:bg-emerald-500 disabled:opacity-40"
          >
            {busy ? "Aplicando Skin..." : "Aplicar Skin sobre os Ossos"}
          </button>
        </div>
      </div>
    </div>
  );
}
