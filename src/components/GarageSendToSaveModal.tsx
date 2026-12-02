import React, { useEffect, useState } from "react";
import { uiLocale } from "../i18n";
import { Car, CheckCircle2, HardDrive, Loader2, Save, Shield, X } from "lucide-react";
import {
  SAFEHOUSE_GARAGE_NAMES,
  garageSlotIndex,
  savegameApi,
  type SaveGameData,
  type SaveGameSummary,
} from "../api/savegameApi";

interface GarageSendToSaveModalProps {
  open: boolean;
  onClose: () => void;
  modelId: number;
  modelName: string;
  gameName: string;
  color1: number;
  color2: number;
  color3: number;
  color4: number;
  color1Hex?: string;
  color2Hex?: string;
  equippedModNames: string[];
  /** Paintjob chosen in the garage (0 = none). */
  paintjob?: number;
  notify: (kind: "ok" | "err", msg: string) => void;
}

export const GarageSendToSaveModal: React.FC<GarageSendToSaveModalProps> = ({
  open,
  onClose,
  modelId,
  modelName,
  gameName,
  color1,
  color2,
  color3,
  color4,
  color1Hex,
  color2Hex,
  equippedModNames,
  paintjob = 0,
  notify,
}) => {
  const [loadingSaves, setLoadingSaves] = useState(false);
  const [saves, setSaves] = useState<SaveGameSummary[]>([]);
  const [selectedSavePath, setSelectedSavePath] = useState<string>("");
  const [loadedSave, setLoadedSave] = useState<SaveGameData | null>(null);
  const [garageIndex, setGarageIndex] = useState<number>(0); // 0 = Johnson House (Grove St)
  const [slotInGarage, setSlotInGarage] = useState<number>(0);

  // Extras
  const hasNitroPart = equippedModNames.some((p) => p.toLowerCase().startsWith("nto_"));
  const [nitros, setNitros] = useState<number>(hasNitroPart ? 10 : 0);
  const [hydraulics, setHydraulics] = useState<boolean>(false);
  const [bulletproof, setBulletproof] = useState<boolean>(false);
  const [fireproof, setFireproof] = useState<boolean>(false);
  const [explosionProof, setExplosionProof] = useState<boolean>(false);
  const [collisionProof, setCollisionProof] = useState<boolean>(false);
  const [autoBackup, setAutoBackup] = useState<boolean>(true);
  const [submitting, setSubmitting] = useState<boolean>(false);

  useEffect(() => {
    if (!open) return;
    setNitros(equippedModNames.some((p) => p.toLowerCase().startsWith("nto_")) ? 10 : 0);
    setLoadingSaves(true);
    savegameApi
      .list()
      .then((res) => {
        setSaves(res.saves);
        if (res.saves.length > 0 && !res.saves.some((s) => s.file_path === selectedSavePath)) {
          setSelectedSavePath(res.saves[0]!.file_path);
        }
      })
      .catch((e) => notify("err", `Falha ao listar savegames: ${e}`))
      .finally(() => setLoadingSaves(false));
  }, [open, equippedModNames, notify, selectedSavePath]);

  useEffect(() => {
    if (!open || !selectedSavePath) {
      setLoadedSave(null);
      return;
    }
    let alive = true;
    savegameApi
      .load(selectedSavePath)
      .then((data) => {
        if (alive) setLoadedSave(data);
      })
      .catch(() => {
        if (alive) setLoadedSave(null);
      });
    return () => {
      alive = false;
    };
  }, [open, selectedSavePath]);

  // Auto-pick first empty slot in selected garage if available
  useEffect(() => {
    if (!loadedSave) return;
    const base = garageIndex * 4;
    const occupied = new Set(loadedSave.garage_cars.map((c) => c.slot_index));
    for (let s = 0; s < 4; s++) {
      if (!occupied.has(base + s)) {
        setSlotInGarage(s);
        return;
      }
    }
    setSlotInGarage(0);
  }, [loadedSave, garageIndex]);

  if (!open) return null;

  const occupiedMap = new Map<number, number>();
  if (loadedSave) {
    for (const c of loadedSave.garage_cars) {
      occupiedMap.set(c.slot_index, c.model_id);
    }
  }

  const handleSubmit = async () => {
    if (!selectedSavePath) {
      notify("err", "Selecione um savegame de destino.");
      return;
    }
    setSubmitting(true);
    try {
      const msg = await savegameApi.putGarageCar({
        file_path: selectedSavePath,
        garage_index: garageIndex,
        slot_in_garage: slotInGarage,
        model_id: modelId,
        color1,
        color2,
        color3,
        color4,
        mod_names: equippedModNames,
        nitros,
        hydraulics,
        bulletproof,
        fireproof,
        explosion_proof: explosionProof,
        collision_proof: collisionProof,
        radio: 5, // Radio Los Santos
        // The save stores paintjobs 0-based; 255 means none.
        paintjob: paintjob > 0 ? paintjob - 1 : 255,
        auto_backup: autoBackup,
      });
      notify("ok", msg);
      onClose();
    } catch (e) {
      notify("err", `Falha ao salvar veículo no savegame: ${e}`);
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="w-full max-w-xl rounded-2xl border border-zinc-700 bg-zinc-950 shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-zinc-800 bg-zinc-900/80 px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-amber-500/15 border border-amber-500/30 flex items-center justify-center text-amber-400">
              <HardDrive className="w-4 h-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-zinc-100">
                Enviar Veículo para Garagem de Savegame
              </h3>
              <p className="text-[11px] text-zinc-400">
                Grava o carro com pintura e peças montadas direto no Bloco 3 do arquivo <code className="text-amber-300">.b</code>
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-5 space-y-4 max-h-[75vh] overflow-y-auto">
          {/* Vehicle Summary Card */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-3 flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <Car className="w-5 h-5 text-amber-400" />
              <div>
                <div className="text-xs font-bold text-zinc-100">
                  {gameName || modelName.toUpperCase()}{" "}
                  <span className="font-mono text-amber-300">(#{modelId})</span>
                </div>
                <div className="text-[11px] text-zinc-400">
                  {equippedModNames.length > 0
                    ? `${equippedModNames.length} peça(s) de tuning: ${equippedModNames.join(", ")}`
                    : "Sem peças extras de tuning (original)"}
                </div>
              </div>
            </div>
            <div className="flex items-center gap-2 text-[11px] font-mono text-zinc-300">
              <span className="inline-flex items-center gap-1 rounded bg-zinc-950 border border-zinc-800 px-2 py-0.5">
                <span
                  className="w-2.5 h-2.5 rounded-full border border-white/30"
                  style={{ backgroundColor: color1Hex || "#999" }}
                />
                C1: {color1}
              </span>
              <span className="inline-flex items-center gap-1 rounded bg-zinc-950 border border-zinc-800 px-2 py-0.5">
                <span
                  className="w-2.5 h-2.5 rounded-full border border-white/30"
                  style={{ backgroundColor: color2Hex || "#666" }}
                />
                C2: {color2}
              </span>
            </div>
          </div>

          {/* 1. Choose Savegame */}
          <div className="space-y-1.5">
            <label className="text-xs font-semibold text-zinc-300">1. Escolha o Savegame</label>
            {loadingSaves ? (
              <div className="flex items-center gap-2 text-xs text-zinc-400 py-2">
                <Loader2 className="w-4 h-4 animate-spin text-amber-400" /> Carregando saves...
              </div>
            ) : saves.length === 0 ? (
              <div className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-300">
                Nenhum savegame encontrado em <code>Documents\GTA San Andreas User Files</code>.
              </div>
            ) : (
              <select
                value={selectedSavePath}
                onChange={(e) => setSelectedSavePath(e.target.value)}
                className="w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100"
              >
                {saves.map((s) => (
                  <option key={s.file_path} value={s.file_path}>
                    {s.file_name} — {s.save_name || "Sem título"} ({s.progress_pct.toFixed(1)}% · $
                    {s.money.toLocaleString(uiLocale())})
                  </option>
                ))}
              </select>
            )}
          </div>

          {/* 2. Choose House / Garage */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <label className="text-xs font-semibold text-zinc-300">
                2. Garagem / Casa de Destino
              </label>
              <select
                value={garageIndex}
                onChange={(e) => setGarageIndex(Number(e.target.value))}
                className="w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100"
              >
                {SAFEHOUSE_GARAGE_NAMES.map((name, idx) => {
                  const countInG = [0, 1, 2, 3].filter((s) => occupiedMap.has(garageSlotIndex(idx, s))).length;
                  return (
                    <option key={name} value={idx}>
                      {name} ({countInG}/4 ocupado)
                    </option>
                  );
                })}
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-semibold text-zinc-300">3. Vaga na Garagem</label>
              <div className="grid grid-cols-4 gap-1.5">
                {[0, 1, 2, 3].map((s) => {
                  const existingModel = occupiedMap.get(garageSlotIndex(garageIndex, s));
                  const isSel = slotInGarage === s;
                  return (
                    <button
                      key={s}
                      type="button"
                      onClick={() => setSlotInGarage(s)}
                      className={`rounded-lg border px-2 py-1.5 text-center transition ${
                        isSel
                          ? "border-amber-400 bg-amber-500/20 text-amber-200"
                          : existingModel
                          ? "border-zinc-700 bg-zinc-900 text-zinc-400 hover:border-zinc-600"
                          : "border-emerald-800/50 bg-emerald-950/20 text-emerald-300 hover:border-emerald-600"
                      }`}
                    >
                      <div className="text-[11px] font-bold">#{s + 1}</div>
                      <div className="text-[9px] truncate">
                        {existingModel ? `ID ${existingModel}` : "Livre"}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>

          {/* 3. Extras & Protections */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-3 space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-zinc-200 flex items-center gap-1.5">
                <Shield className="w-3.5 h-3.5 text-amber-400" /> Extras & Proteções Especiais
              </span>
              <div className="flex items-center gap-2">
                <span className="text-[11px] text-zinc-400">Nitro:</span>
                <select
                  value={nitros}
                  onChange={(e) => setNitros(Number(e.target.value))}
                  className="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-xs text-sky-300 font-mono"
                >
                  <option value={0}>Nenhum</option>
                  <option value={2}>2x</option>
                  <option value={5}>5x</option>
                  <option value={10}>10x</option>
                </select>
              </div>
            </div>
            <div className="flex flex-wrap gap-2">
              {(
                [
                  [hydraulics, setHydraulics, "Hidráulica"],
                  [bulletproof, setBulletproof, "À Prova de Balas"],
                  [fireproof, setFireproof, "À Prova de Fogo"],
                  [explosionProof, setExplosionProof, "À Prova de Explosão"],
                  [collisionProof, setCollisionProof, "À Prova de Colisão"],
                ] as const
              ).map(([val, setter, lbl]) => (
                <label
                  key={lbl}
                  className="inline-flex items-center gap-1.5 rounded border border-zinc-800 bg-zinc-950 px-2.5 py-1 text-[11px] text-zinc-300 cursor-pointer"
                >
                  <input
                    type="checkbox"
                    checked={val}
                    onChange={(e) => setter(e.target.checked)}
                    className="accent-amber-400"
                  />
                  <span>{lbl}</span>
                </label>
              ))}
            </div>
          </div>

          {/* Auto-backup toggle */}
          <label className="flex items-center gap-2 text-xs text-zinc-400 cursor-pointer">
            <input
              type="checkbox"
              checked={autoBackup}
              onChange={(e) => setAutoBackup(e.target.checked)}
              className="accent-emerald-500"
            />
            <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400" />
            Criar backup automático do save antes de gravar o carro
          </label>
        </div>

        {/* Footer */}
        <div className="flex items-center justify-end gap-2 border-t border-zinc-800 bg-zinc-900/60 px-5 py-3">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-zinc-700 bg-zinc-800 px-3.5 py-1.5 text-xs text-zinc-300 hover:bg-zinc-700"
          >
            Cancelar
          </button>
          <button
            type="button"
            disabled={submitting || !selectedSavePath}
            onClick={() => void handleSubmit()}
            className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-4 py-1.5 text-xs font-bold text-zinc-950 hover:bg-amber-400 disabled:opacity-40"
          >
            {submitting ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Save className="w-3.5 h-3.5" />
            )}
            {submitting ? "Gravando..." : "Salvar Carro no Savegame"}
          </button>
        </div>
      </div>
    </div>
  );
};
