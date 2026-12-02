import React, { useMemo, useState } from "react";
import {
  AlertTriangle,
  Car,
  Compass,
  DoorOpen,
  Flame,
  MapPin,
  Package,
  Radio,
  Search,
  Shield,
  ShieldCheck,
  Shirt,
  Swords,
  Terminal,
  Trash2,
  Trophy,
  Wrench,
} from "lucide-react";
import type { VehicleIdeEntry } from "../api/dataApi";
import type {
  SaveCarGenerator,
  SaveEntryExit,
  SaveGameData,
  SaveGangInfo,
  SavePedRelation,
  SaveRadarBlip,
  SaveStuntJump,
  SaveWorldPickup,
} from "../api/savegameApi";

interface SaveAdvancedBlocksViewProps {
  data: SaveGameData;
  vehicles: VehicleIdeEntry[];
  onPatchSave: (patch: Partial<SaveGameData>) => void;
  onTeleportCj: (x: number, y: number, z: number, label: string) => void;
  notify: (kind: "ok" | "err", msg: string) => void;
}

type AdvTab = "gangs" | "relations" | "cargen" | "stunts" | "pickups" | "blips" | "fixes" | "world";

const RADAR_SPRITE_NAMES: Record<number, string> = {
  0: "Sem Ícone (Quadrado/Script)",
  5: "Aeroporto",
  6: "Ammu-Nation",
  7: "Barbearia",
  8: "Big Smoke",
  9: "Escola de Barco",
  10: "Burger Shot",
  11: "Quarry (Pedreira)",
  12: "Catalina",
  13: "Cesar",
  14: "Cluckin' Bell",
  15: "CJ (Casa)",
  16: "CRASH",
  17: "Restaurante",
  18: "Ammu-Nation",
  19: "Bandeira (Corrida)",
  20: "Fogo",
  21: "Namorada",
  22: "Coração",
  23: "Loco Syndicate",
  24: "Madd Dogg",
  25: "Máfia (Caligula's)",
  26: "MC Strap / OG Loc",
  27: "Oficina de Tuning",
  28: "OG Loc",
  29: "Well Stacked Pizza",
  30: "Polícia",
  31: "Casa à Venda (Verde)",
  32: "Casa Comprada (Vermelha)",
  33: "Corrida",
  34: "Ryder",
  35: "Salvar Jogo (Disquete)",
  36: "Auto-Escola",
  37: "Polícia / Alvo",
  38: "Sweet",
  39: "Tatuagem",
  40: "The Truth",
  41: "Waypoint",
  42: "Toreno Ranch",
  43: "Triads",
  44: "Cassino Four Dragons",
  45: "Loja de Roupas",
  46: "Woozie",
  47: "Zero",
  48: "Boate / Dança",
  49: "Bar / Bebida",
  50: "Restaurante",
  51: "Caminhão (Trucking)",
  52: "Dinheiro / Apostas",
  53: "Corrida de Rua",
  54: "Academia (Gym)",
  55: "Garagem / Impound",
  58: "Gangue / Alvo",
  60: "Cifrão",
  62: "Toreno",
  63: "Pay 'n' Spray",
};

const SAVE_VERSIONS: Array<{ id: number; label: string }> = [
  { id: 0x35da8175, label: "PC v1.00 (Unmodified — Recomendado p/ Mods)" },
  { id: 0x86716254, label: "PC v1.00 (Modified)" },
  { id: 0x52171283, label: "PC v1.01 (Unmodified)" },
  { id: 0x53455650, label: "PC v2.00 (Steam / Rockstar)" },
];

const GANG_NAMES = [
  "0 — Ballas",
  "1 — Grove Street Families",
  "2 — Los Santos Vagos",
  "3 — San Fierro Rifa",
  "4 — Da Nang Boys",
  "5 — Mafia (Leone/Sindacco)",
  "6 — Triads (Mountain Cloud)",
  "7 — Varrios Los Aztecas",
  "8 — Gangue 9 (Extra)",
  "9 — Gangue 10 (Extra)",
];

const WEAPON_OPTIONS: Array<{ id: number; name: string }> = [
  { id: 0, name: "0 — Desarmado (Soco)" },
  { id: 1, name: "1 — Soco Inglês" },
  { id: 2, name: "2 — Taco de Golfe" },
  { id: 3, name: "3 — Cassetete" },
  { id: 4, name: "4 — Faca" },
  { id: 5, name: "5 — Taco de Beisebol" },
  { id: 6, name: "6 — Pá" },
  { id: 7, name: "7 — Taco de Sinuca" },
  { id: 8, name: "8 — Katana" },
  { id: 9, name: "9 — Motosserra" },
  { id: 16, name: "16 — Granada" },
  { id: 18, name: "18 — Molotov" },
  { id: 22, name: "22 — Pistola 9mm" },
  { id: 23, name: "23 — Pistola Silenciada" },
  { id: 24, name: "24 — Desert Eagle" },
  { id: 25, name: "25 — Escopeta (Shotgun)" },
  { id: 26, name: "26 — Cano Serrado" },
  { id: 27, name: "27 — Combat Shotgun (SPAS-12)" },
  { id: 28, name: "28 — Micro SMG (Uzi)" },
  { id: 29, name: "29 — MP5" },
  { id: 30, name: "30 — AK-47" },
  { id: 31, name: "31 — M4" },
  { id: 32, name: "32 — Tec-9" },
  { id: 33, name: "33 — Rifle de Caça" },
  { id: 34, name: "34 — Sniper Rifle" },
  { id: 35, name: "35 — RPG (Lança-Foguetes)" },
  { id: 36, name: "36 — Lança-Míssil Teleguiado" },
  { id: 37, name: "37 — Lança-Chamas" },
  { id: 38, name: "38 — Minigun" },
];

const PED_TYPES: Array<{ id: number; name: string }> = [
  { id: 0, name: "PLAYER1 (CJ)" },
  { id: 4, name: "CIVMALE (Civil H)" },
  { id: 5, name: "CIVFEMALE (Civil M)" },
  { id: 6, name: "COP (Polícia)" },
  { id: 7, name: "GANG1 (Ballas)" },
  { id: 8, name: "GANG2 (Grove St)" },
  { id: 9, name: "GANG3 (Vagos)" },
  { id: 10, name: "GANG4 (SF Rifa)" },
  { id: 11, name: "GANG5 (Da Nang)" },
  { id: 12, name: "GANG6 (Mafia)" },
  { id: 13, name: "GANG7 (Triads)" },
  { id: 14, name: "GANG8 (Aztecas)" },
  { id: 17, name: "DEALER (Traficante)" },
  { id: 18, name: "MEDIC (Paramédico)" },
  { id: 19, name: "FIREMAN (Bombeiro)" },
  { id: 20, name: "CRIMINAL" },
  { id: 21, name: "BUM (Morador de Rua)" },
  { id: 22, name: "PROSTITUTE" },
];

const PICKUP_MODELS: Record<number, string> = {
  331: "Soco Inglês",
  333: "Taco de Golfe",
  334: "Cassetete",
  335: "Faca",
  336: "Taco Beisebol",
  337: "Pá",
  338: "Taco Sinuca",
  339: "Katana",
  341: "Motosserra",
  342: "Granada",
  344: "Molotov",
  346: "Pistola 9mm",
  347: "Pistola Silenciada",
  348: "Desert Eagle",
  349: "Shotgun",
  350: "Cano Serrado",
  351: "SPAS-12",
  352: "Micro SMG",
  353: "MP5",
  355: "AK-47",
  356: "M4",
  357: "Rifle",
  358: "Sniper",
  359: "RPG",
  360: "Míssil Teleguiado",
  361: "Lança-Chamas",
  362: "Minigun",
  363: "Satchel Charge",
  365: "Lata de Spray",
  366: "Extintor",
  367: "Câmera",
  371: "Paraquedas",
  1240: "Vida (Coração)",
  1242: "Colete Balístico",
  1247: "Suborno Policial (Estrela)",
  1212: "Dinheiro",
};

const KNOWN_SCRIPT_VARS: Array<{ idx: number; name: string; hint: string }> = [
  { idx: 112, name: "$CITIES_PASSED", hint: "0=Só LS, 1=LS+SF, 2=LS+SF+LV (libera pontes sem 4 estrelas!)" },
  { idx: 1067, name: "$GYM_DAY", hint: "Dia do último treino na academia (zere para corrigir Gym Glitch)" },
  { idx: 1068, name: "$GYM_MONTH", hint: "Mês do último treino na academia (zere para corrigir Gym Glitch)" },
  { idx: 195, name: "$CESAR_VIALPANDO", hint: "Progresso missão Cesar Vialpando" },
  { idx: 448, name: "$INTRO_PROGRESS", hint: "Progresso da introdução" },
  { idx: 452, name: "$SWEET_PROGRESS", hint: "Progresso missões do Sweet" },
  { idx: 453, name: "$RYDER_PROGRESS", hint: "Progresso missões do Ryder" },
  { idx: 454, name: "$SMOKE_PROGRESS", hint: "Progresso missões do Big Smoke" },
  { idx: 455, name: "$OGLOC_PROGRESS", hint: "Progresso missões do OG Loc" },
  { idx: 456, name: "$CRASH_LS_PROGRESS", hint: "Progresso CRASH Los Santos" },
  { idx: 627, name: "$GROVE_RETURN", hint: "Progresso retorno a Los Santos" },
  { idx: 629, name: "$RIOT_PROGRESS", hint: "Progresso missões Riot / End of the Line" },
  { idx: 2330, name: "$RACES_WON_COUNT", hint: "Corridas de rua vencidas (0..25)" },
];

export const SaveAdvancedBlocksView: React.FC<SaveAdvancedBlocksViewProps> = ({
  data,
  vehicles,
  onPatchSave,
  onTeleportCj,
  notify,
}) => {
  const [tab, setTab] = useState<AdvTab>("fixes");
  const [carSearch, setCarSearch] = useState("");
  const [pickupSearch, setPickupSearch] = useState("");
  const [stuntFilter, setStuntFilter] = useState<"all" | "done" | "pending">("all");
  const [relPedType, setRelPedType] = useState<number>(8); // Grove default
  const [customVarIdx, setCustomVarIdx] = useState("");
  const [customVarVal, setCustomVarVal] = useState("0");
  const [blipFilter, setBlipFilter] = useState<"all" | "suspicious" | "official">("all");
  const [blipSearch, setBlipSearch] = useState("");

  const vehicleNameById = useMemo(() => {
    const m = new Map<number, string>();
    for (const v of vehicles) m.set(v.id, v.model_name);
    return m;
  }, [vehicles]);

  const gangWeapons = data.gang_weapons ?? [];
  const pedRelations = data.ped_relations ?? [];
  const carGenerators = data.car_generators ?? [];
  const stuntJumps = data.stunt_jumps ?? [];
  const worldPickups = data.world_pickups ?? [];
  const entryExits = data.entry_exits ?? [];
  const boughtItems = data.bought_items ?? [];
  const scriptVars = data.script_vars_editable ?? {};
  const radarBlips = data.radar_blips ?? [];

  // Detect suspicious / extra / mod-created blips in Block 9 (CRadar)
  const analyzedBlips = useMemo(() => {
    const seenPositions: Array<{ sprite: number; x: number; y: number; idx: number }> = [];
    return radarBlips.map((b) => {
      const reasons: string[] = [];
      if (b.sprite === 0) reasons.push("Sem ícone / Script");
      if (b.sprite > 63) reasons.push(`Sprite inválido (${b.sprite})`);
      if (Math.abs(b.x) > 3000 || Math.abs(b.y) > 3000 || (Math.abs(b.x) < 1 && Math.abs(b.y) < 1)) {
        reasons.push("Fora do mapa / (0,0)");
      }
      if (b.entity_handle !== 0) {
        reasons.push(`Entidade #${b.entity_handle}`);
      }
      const dup = seenPositions.find(
        (p) => p.sprite === b.sprite && Math.hypot(p.x - b.x, p.y - b.y) < 15
      );
      if (dup) {
        reasons.push(`Duplicado (#${dup.idx})`);
      } else {
        seenPositions.push({ sprite: b.sprite, x: b.x, y: b.y, idx: b.index });
      }
      return { blip: b, reasons, suspicious: reasons.length > 0 };
    });
  }, [radarBlips]);

  const suspiciousBlipsCount = useMemo(
    () => analyzedBlips.filter((a) => a.suspicious).length,
    [analyzedBlips]
  );

  const filteredBlips = useMemo(() => {
    const q = blipSearch.trim().toLowerCase();
    return analyzedBlips.filter((a) => {
      if (blipFilter === "suspicious" && !a.suspicious) return false;
      if (blipFilter === "official" && a.suspicious) return false;
      if (!q) return true;
      const sname = (RADAR_SPRITE_NAMES[a.blip.sprite] ?? "").toLowerCase();
      return (
        sname.includes(q) ||
        String(a.blip.sprite).includes(q) ||
        String(a.blip.index).includes(q) ||
        a.reasons.some((r) => r.toLowerCase().includes(q))
      );
    });
  }, [analyzedBlips, blipFilter, blipSearch]);

  const deleteRadarBlip = (idx: number) => {
    const next: SaveRadarBlip[] = radarBlips.filter((b) => b.index !== idx);
    onPatchSave({ radar_blips: next });
  };

  const deleteAllSuspiciousBlips = () => {
    const keep = analyzedBlips.filter((a) => !a.suspicious).map((a) => a.blip);
    const removed = radarBlips.length - keep.length;
    if (removed === 0) {
      notify("ok", "Nenhum blip extra/suspeito detectado neste save!");
      return;
    }
    onPatchSave({ radar_blips: keep });
    notify(
      "ok",
      `${removed} blip(s) extra(s)/suspeito(s) removidos do Bloco 9! Clique em "Salvar Savegame" para gravar.`
    );
  };

  const updateGangWeapon = (gIdx: number, patch: Partial<SaveGangInfo>) => {
    const next = gangWeapons.map((g) => (g.gang_index === gIdx ? { ...g, ...patch } : g));
    onPatchSave({ gang_weapons: next });
  };

  const updatePedRelation = (pt: number, patch: Partial<SavePedRelation>) => {
    const next = pedRelations.map((p) => (p.ped_type === pt ? { ...p, ...patch } : p));
    onPatchSave({ ped_relations: next });
  };

  const toggleRelationBit = (
    srcPed: number,
    targetPed: number,
    field: "respect" | "like" | "dislike" | "hate"
  ) => {
    const row = pedRelations.find((p) => p.ped_type === srcPed);
    if (!row) return;
    const bit = (1 << targetPed) >>> 0;
    const isSet = ((row[field] >>> 0) & bit) !== 0;
    const nextVal = isSet ? ((row[field] >>> 0) & ~bit) >>> 0 : ((row[field] >>> 0) | bit) >>> 0;
    updatePedRelation(srcPed, { [field]: nextVal });
  };

  const updateCarGen = (idx: number, patch: Partial<SaveCarGenerator>) => {
    const next = carGenerators.map((c) => (c.index === idx ? { ...c, ...patch } : c));
    onPatchSave({ car_generators: next });
  };

  const updateStunt = (idx: number, patch: Partial<SaveStuntJump>) => {
    const next = stuntJumps.map((s) => (s.index === idx ? { ...s, ...patch } : s));
    onPatchSave({ stunt_jumps: next });
  };

  const updatePickup = (idx: number, patch: Partial<SaveWorldPickup>) => {
    const next = worldPickups.map((w) => (w.index === idx ? { ...w, ...patch } : w));
    onPatchSave({ world_pickups: next });
  };

  const updateEnex = (idx: number, unlocked: boolean) => {
    const next: SaveEntryExit[] = entryExits.map((e) =>
      e.index === idx ? { ...e, unlocked } : e
    );
    onPatchSave({ entry_exits: next });
  };

  const filteredCarGens = useMemo(() => {
    const q = carSearch.trim().toLowerCase();
    return carGenerators.filter((c) => {
      if (!q) return true;
      const vname = (vehicleNameById.get(c.model_id) ?? "").toLowerCase();
      return (
        vname.includes(q) ||
        String(c.model_id).includes(q) ||
        String(c.index).includes(q)
      );
    });
  }, [carGenerators, carSearch, vehicleNameById]);

  const filteredPickups = useMemo(() => {
    const q = pickupSearch.trim().toLowerCase();
    return worldPickups.filter((p) => {
      if (!q) return true;
      const pname = (PICKUP_MODELS[p.model_id] ?? "").toLowerCase();
      return pname.includes(q) || String(p.model_id).includes(q);
    });
  }, [worldPickups, pickupSearch]);

  const filteredStunts = useMemo(() => {
    return stuntJumps.filter((s) => {
      if (stuntFilter === "done") return s.done;
      if (stuntFilter === "pending") return !s.done;
      return true;
    });
  }, [stuntJumps, stuntFilter]);

  const boughtCount = boughtItems.filter(Boolean).length;
  const unlockedEnexCount = entryExits.filter((e) => e.unlocked).length;
  const doneStuntsCount = stuntJumps.filter((s) => s.done).length;
  const revealedSquares = (data.map_zones_visited ?? []).filter((v) => v > 0).length;

  const activeRelRow = pedRelations.find((p) => p.ped_type === relPedType);

  return (
    <div className="space-y-4">
      {/* Sub-navigation pills */}
      <div className="flex flex-wrap gap-1.5 rounded-xl border border-zinc-800 bg-zinc-900/70 p-2">
        {(
          [
            ["fixes", "Reparos & Bugs Clássicos", ShieldCheck],
            [
              "blips",
              `Blips Radar (${radarBlips.length}${suspiciousBlipsCount > 0 ? ` · ${suspiciousBlipsCount} ⚠️` : ""})`,
              Radio,
            ],
            ["gangs", `Armas Gangues (${gangWeapons.length})`, Swords],
            ["relations", "Alianças & Guerra", Flame],
            ["cargen", `Carros Mapa (${carGenerators.length})`, Car],
            ["stunts", `Saltos (${doneStuntsCount}/${stuntJumps.length})`, Trophy],
            ["pickups", `Pickups (${worldPickups.length})`, Package],
            ["world", "Armário, Pontes & Scripts", Wrench],
          ] as const
        ).map(([id, label, Icon]) => (
          <button
            key={id}
            type="button"
            onClick={() => setTab(id)}
            className={`flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold transition ${
              tab === id
                ? "border-amber-400 bg-amber-500/20 text-amber-200"
                : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Icon className="w-3.5 h-3.5" />
            {label}
          </button>
        ))}
      </div>

      {/* 0A. CLASSIC SAVE BUG FIXES & VERSION CONVERTER */}
      {tab === "fixes" && (
        <div className="grid gap-4 md:grid-cols-2">
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 space-y-3">
            <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400 flex items-center gap-1.5">
              <ShieldCheck className="w-4 h-4" /> Corrigir Bugs Clássicos do Save
            </h3>

            {/* Madd Dogg Mansion / Basketball Glitch */}
            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="text-xs font-bold text-zinc-100">
                🏀 Bug da Mansão do Madd Dogg (Basquete & Interior)
              </div>
              <p className="text-[11px] text-zinc-400">
                Salvar dentro da Mansão do Madd Dogg pode travar o interior (ID 5) e corromper a quadra de basquete. Este reparo reposiciona o CJ com segurança na entrada externa, zera o interior (0) e limpa blips duplicados/órfãos próximos.
              </p>
              <button
                type="button"
                onClick={() => {
                  const keptBlips = analyzedBlips
                    .filter((a) => {
                      const nearMansion =
                        Math.hypot(a.blip.x - 1261, a.blip.y - -785) < 120;
                      return !(a.suspicious && nearMansion);
                    })
                    .map((a) => a.blip);
                  const removed = radarBlips.length - keptBlips.length;
                  onPatchSave({
                    pos_x: 1261.1,
                    pos_y: -785.4,
                    pos_z: 92.1,
                    interior_id: 0,
                    radar_blips: keptBlips,
                    script_vars_editable: {
                      ...scriptVars,
                      "1067": 0,
                      "1068": 0,
                    },
                  });
                  notify(
                    "ok",
                    `Bug da Mansão do Madd Dogg corrigido (CJ fora do interior, interior=0${removed > 0 ? `, ${removed} blip(s) órfão(s) limpo(s)` : ""})! Clique em "Salvar Savegame".`
                  );
                }}
                className="w-full rounded-lg border border-amber-500/40 bg-amber-500/15 px-3 py-1.5 text-xs font-semibold text-amber-200 hover:bg-amber-500/25"
              >
                🏀 Corrigir Bug da Mansão do Madd Dogg
              </button>
            </div>

            {/* Gym Glitch */}
            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="text-xs font-bold text-zinc-100">
                🏋️ Bug da Academia (&quot;Você já malhou demais hoje&quot;)
              </div>
              <p className="text-[11px] text-zinc-400">
                Reseta os contadores de data de treino no Bloco 1 (<code>$1067</code> e <code>$1068</code>) que travam permanentemente o acesso às academias.
              </p>
              <button
                type="button"
                onClick={() => {
                  onPatchSave({
                    script_vars_editable: { ...scriptVars, "1067": 0, "1068": 0 },
                  });
                  notify("ok", "Bug da Academia corrigido ($1067=0, $1068=0)! Clique em Salvar.");
                }}
                className="w-full rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-3 py-1.5 text-xs font-semibold text-emerald-200 hover:bg-emerald-500/25"
              >
                🏋️ Corrigir Bug da Academia
              </button>
            </div>

            {/* Cheated Flag + Stat 137 */}
            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="text-xs font-bold text-zinc-100">
                🛡️ Limpar Flag de Trapaça (Cheated + Stat 137)
              </div>
              <p className="text-[11px] text-zinc-400">
                Remove o aviso de trapaça ao salvar (Bloco 0) e zera o contador interno <em>Times cheated</em> (Stat 137 no Bloco 16).
              </p>
              <button
                type="button"
                onClick={() => {
                  const nextInts = [...(data.raw_int_stats ?? [])];
                  if (nextInts.length >= 18) nextInts[137 - 120] = 0;
                  onPatchSave({
                    cheated: false,
                    raw_int_stats: nextInts.length > 0 ? nextInts : data.raw_int_stats,
                  });
                  notify("ok", "Flag Cheated removida e Stat 137 (Times cheated) zerado!");
                }}
                className="w-full rounded-lg border border-sky-500/40 bg-sky-500/15 px-3 py-1.5 text-xs font-semibold text-sky-200 hover:bg-sky-500/25"
              >
                🛡️ Limpar Trapaças do Save
              </button>
            </div>
          </div>

          <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 space-y-3">
            <h3 className="text-xs font-bold uppercase tracking-wider text-sky-400 flex items-center gap-1.5">
              <Wrench className="w-4 h-4" /> Territórios & Conversor de Versão (GTASnP)
            </h3>

            {/* Fix Invisible Gang Territories */}
            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="text-xs font-bold text-zinc-100">
                🗺️ Corrigir Territórios Invisíveis no Radar (Flag 0x20)
              </div>
              <p className="text-[11px] text-zinc-400">
                Ativa a flag <code>0x20</code> em todas as zonas que possuem gangue no Bloco 10 para que apareçam corretamente coloridas no radar.
              </p>
              <button
                type="button"
                onClick={() => {
                  const zones = data.gang_zones ?? [];
                  let fixed = 0;
                  const nextZones = zones.map((z) => {
                    const hasGang = z.gang_density.some((d) => d > 0);
                    if (hasGang && (z.flags & 0x20) === 0) {
                      fixed++;
                      return { ...z, flags: z.flags | 0x20 };
                    }
                    return z;
                  });
                  onPatchSave({ gang_zones: nextZones });
                  notify("ok", `${fixed} zona(s) com gangue corrigida(s) para exibir cor no radar!`);
                }}
                className="w-full rounded-lg border border-purple-500/40 bg-purple-500/15 px-3 py-1.5 text-xs font-semibold text-purple-200 hover:bg-purple-500/25"
              >
                🗺️ Corrigir Visibilidade dos Territórios
              </button>
            </div>

            {/* Version Converter v1.0 <-> v2.0 */}
            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="text-xs font-bold text-zinc-100">
                🔄 Conversor de Versão do Save (v1.00 ↔ v2.00)
              </div>
              <p className="text-[11px] text-zinc-400">
                Altera o <code>version_id</code> no cabeçalho do Bloco 0 (igual ao GTASnP) para carregar saves v2.0/Steam no GTA SA v1.0 com mods sem travar no loading.
              </p>
              <select
                value={data.version_id}
                onChange={(e) => {
                  const vid = Number(e.target.value);
                  const found = SAVE_VERSIONS.find((v) => v.id === vid);
                  onPatchSave({
                    version_id: vid,
                    version_label: found?.label ?? `0x${vid.toString(16).toUpperCase()}`,
                  });
                  notify("ok", `Versão do save alterada para ${found?.label ?? vid}!`);
                }}
                className="w-full rounded border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-100"
              >
                {SAVE_VERSIONS.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.label} (0x{v.id.toString(16).toUpperCase()})
                  </option>
                ))}
              </select>
            </div>

            {/* Quick Link to Radar Blip Cleaner */}
            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="flex items-center justify-between text-xs font-bold text-zinc-100">
                <span>📡 Blips Extras no Radar (Mods CLEO)</span>
                <span className={suspiciousBlipsCount > 0 ? "text-amber-300" : "text-emerald-400"}>
                  {suspiciousBlipsCount} suspeito(s)
                </span>
              </div>
              <button
                type="button"
                onClick={deleteAllSuspiciousBlips}
                className="w-full rounded-lg border border-red-500/40 bg-red-500/15 px-3 py-1.5 text-xs font-semibold text-red-200 hover:bg-red-500/25"
              >
                🧹 Limpar Todos os Blips Extras/Suspeitos ({suspiciousBlipsCount})
              </button>
            </div>
          </div>
        </div>
      )}

      {/* 0B. RADAR BLIPS DETECTOR & CLEANER (BLOCK 9) */}
      {tab === "blips" && (
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400 flex items-center gap-1.5">
                <Radio className="w-3.5 h-3.5" /> Detector de Blips Extras no Radar (Bloco 9 — CRadar)
              </h3>
              <p className="text-[11px] text-zinc-400">
                {radarBlips.length} blips ativos ·{" "}
                <strong className={suspiciousBlipsCount > 0 ? "text-amber-300" : "text-emerald-400"}>
                  {suspiciousBlipsCount} suspeito(s)/extra(s)
                </strong>{" "}
                (duplicados &lt;15m, sem ícone/script, fora do mapa ou presos a entidade).
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              {(["all", "suspicious", "official"] as const).map((f) => (
                <button
                  key={f}
                  type="button"
                  onClick={() => setBlipFilter(f)}
                  className={`rounded-md border px-2 py-1 text-[11px] font-semibold ${
                    blipFilter === f
                      ? "border-amber-400 bg-amber-500/20 text-amber-200"
                      : "border-zinc-800 bg-zinc-950 text-zinc-400"
                  }`}
                >
                  {f === "all"
                    ? `Todos (${radarBlips.length})`
                    : f === "suspicious"
                      ? `⚠️ Suspeitos (${suspiciousBlipsCount})`
                      : `✅ Oficiais (${radarBlips.length - suspiciousBlipsCount})`}
                </button>
              ))}
              <button
                type="button"
                onClick={deleteAllSuspiciousBlips}
                className="rounded-lg border border-red-500/40 bg-red-500/15 px-2.5 py-1 text-[11px] font-semibold text-red-200 hover:bg-red-500/25"
              >
                🧹 Apagar Todos Suspeitos
              </button>
            </div>
          </div>

          <div className="relative">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              value={blipSearch}
              onChange={(e) => setBlipSearch(e.target.value)}
              placeholder="Buscar blip por nome, sprite ID (ex: 63=Pay'n'Spray, 31=Casa, 0=Script) ou motivo..."
              className="w-full rounded-lg border border-zinc-800 bg-zinc-950 pl-8 pr-3 py-1.5 text-xs text-zinc-100"
            />
          </div>

          <div className="max-h-[430px] overflow-y-auto space-y-1.5 pr-1">
            {filteredBlips.length === 0 ? (
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-6 text-center text-xs text-zinc-500">
                Nenhum blip encontrado para este filtro.
              </div>
            ) : (
              filteredBlips.map(({ blip, reasons, suspicious }) => (
                <div
                  key={blip.index}
                  className={`flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 text-[11px] ${
                    suspicious
                      ? "border-amber-500/40 bg-amber-500/10"
                      : "border-zinc-800 bg-zinc-900/60"
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="font-mono text-[10px] rounded bg-zinc-800 px-1.5 py-0.5 text-zinc-300">
                        Slot #{blip.index}
                      </span>
                      <span className="font-semibold text-zinc-100">
                        {RADAR_SPRITE_NAMES[blip.sprite] ?? `Sprite #${blip.sprite}`}
                      </span>
                      <span className="font-mono text-[10px] text-zinc-500">
                        (sprite {blip.sprite})
                      </span>
                      {suspicious && (
                        <span className="inline-flex items-center gap-1 rounded bg-amber-500/20 border border-amber-500/40 px-1.5 py-0.5 text-[10px] font-semibold text-amber-200">
                          <AlertTriangle className="w-3 h-3" />
                          {reasons.join(" · ")}
                        </span>
                      )}
                    </div>
                    <div className="text-[10px] font-mono text-zinc-500 mt-0.5">
                      Posição: ({blip.x.toFixed(1)}, {blip.y.toFixed(1)}, {blip.z.toFixed(1)}) · cor 0x
                      {blip.color.toString(16).toUpperCase().padStart(8, "0")}
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      onClick={() =>
                        onTeleportCj(
                          blip.x,
                          blip.y,
                          blip.z + 2,
                          RADAR_SPRITE_NAMES[blip.sprite] ?? `Blip #${blip.index}`
                        )
                      }
                      className="flex items-center gap-1 rounded border border-sky-500/40 bg-sky-500/15 px-2 py-1 text-[10px] font-semibold text-sky-200 hover:bg-sky-500/25"
                    >
                      <MapPin className="w-3 h-3" /> Ir
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        deleteRadarBlip(blip.index);
                        notify("ok", `Blip #${blip.index} removido do Bloco 9!`);
                      }}
                      className="flex items-center gap-1 rounded border border-red-500/40 bg-red-500/15 px-2 py-1 text-[10px] font-semibold text-red-200 hover:bg-red-500/25"
                    >
                      <Trash2 className="w-3 h-3" /> Apagar
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      )}

      {/* 1. GANG WEAPONS (BLOCK 11) */}
      {tab === "gangs" && (
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                Armas das 10 Gangues (Bloco 11 — CGangs)
              </h3>
              <p className="text-[11px] text-zinc-400">
                Defina os 3 slots de armas que cada gangue carrega nas ruas de San Andreas.
              </p>
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button
                type="button"
                onClick={() => {
                  updateGangWeapon(1, { weapon1: 31, weapon2: 35, weapon3: 38 });
                  notify("ok", "Grove Street armada com M4 + RPG + Minigun!");
                }}
                className="rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 text-[11px] font-semibold text-emerald-200 hover:bg-emerald-500/25"
              >
                🟢 Grove c/ M4 + RPG + Minigun
              </button>
              <button
                type="button"
                onClick={() => {
                  const next = gangWeapons.map((g) =>
                    g.gang_index === 0 || g.gang_index === 2
                      ? { ...g, weapon1: 2, weapon2: 0, weapon3: 0 }
                      : g
                  );
                  onPatchSave({ gang_weapons: next });
                  notify("ok", "Ballas e Vagos só com Taco de Golfe!");
                }}
                className="rounded-lg border border-purple-500/40 bg-purple-500/15 px-2.5 py-1 text-[11px] font-semibold text-purple-200 hover:bg-purple-500/25"
              >
                ⛳ Ballas & Vagos só c/ Taco de Golfe
              </button>
            </div>
          </div>

          <div className="grid gap-2.5 md:grid-cols-2">
            {gangWeapons.map((g) => (
              <div
                key={g.gang_index}
                className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-3 space-y-2"
              >
                <div className="text-xs font-bold text-zinc-100">
                  {GANG_NAMES[g.gang_index] ?? `Gangue #${g.gang_index}`}
                </div>
                <div className="grid grid-cols-3 gap-1.5">
                  {(["weapon1", "weapon2", "weapon3"] as const).map((slotKey, sIdx) => (
                    <div key={slotKey}>
                      <label className="block text-[10px] text-zinc-500 mb-0.5">
                        Arma {sIdx + 1}
                      </label>
                      <select
                        value={g[slotKey]}
                        onChange={(e) =>
                          updateGangWeapon(g.gang_index, { [slotKey]: Number(e.target.value) })
                        }
                        className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-1 text-[11px] text-zinc-100"
                      >
                        {WEAPON_OPTIONS.map((w) => (
                          <option key={w.id} value={w.id}>
                            {w.name}
                          </option>
                        ))}
                      </select>
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* 2. PED & GANG RELATIONS (BLOCK 19) */}
      {tab === "relations" && (
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-rose-400">
                Alianças & Ódio entre Gangues e Pedestres (Bloco 19 — CPedType)
              </h3>
              <p className="text-[11px] text-zinc-400">
                Edite quem respeita, gosta ou ataca quem nas ruas (bitmasks de 32 tipos de ped).
              </p>
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button
                type="button"
                onClick={() => {
                  const ballasVagos = ((1 << 7) | (1 << 9)) >>> 0;
                  const next = pedRelations.map((p) =>
                    p.ped_type === 6 ? { ...p, hate: ((p.hate >>> 0) | ballasVagos) >>> 0 } : p
                  );
                  onPatchSave({ ped_relations: next });
                  notify("ok", "Polícia agora odeia e ataca Ballas & Vagos!");
                }}
                className="rounded-lg border border-sky-500/40 bg-sky-500/15 px-2.5 py-1 text-[11px] font-semibold text-sky-200 hover:bg-sky-500/25"
              >
                🚓 Polícia ataca Ballas & Vagos
              </button>
              <button
                type="button"
                onClick={() => {
                  const cjAndGrove = ((1 << 0) | (1 << 8)) >>> 0;
                  const next = pedRelations.map((p) =>
                    p.ped_type === 13 || p.ped_type === 14
                      ? {
                          ...p,
                          respect: ((p.respect >>> 0) | cjAndGrove) >>> 0,
                          like: ((p.like >>> 0) | cjAndGrove) >>> 0,
                          hate: ((p.hate >>> 0) & ~cjAndGrove) >>> 0,
                          dislike: ((p.dislike >>> 0) & ~cjAndGrove) >>> 0,
                        }
                      : p
                  );
                  onPatchSave({ ped_relations: next });
                  notify("ok", "Triads e Aztecas agora são aliados do CJ e da Grove Street!");
                }}
                className="rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 text-[11px] font-semibold text-emerald-200 hover:bg-emerald-500/25"
              >
                🤝 Triads & Aztecas aliados do CJ
              </button>
              <button
                type="button"
                onClick={() => {
                  const allMask = 0x007ffff0 >>> 0;
                  const next = pedRelations.map((p) =>
                    p.ped_type >= 4 && p.ped_type <= 22
                      ? { ...p, hate: (allMask & ~(1 << p.ped_type)) >>> 0 }
                      : p
                  );
                  onPatchSave({ ped_relations: next });
                  notify("ok", "Modo Guerra Total ativado: todos os pedestres e gangues se odeiam!");
                }}
                className="rounded-lg border border-red-500/40 bg-red-500/15 px-2.5 py-1 text-[11px] font-semibold text-red-200 hover:bg-red-500/25"
              >
                🔥 Guerra Total (Todos se odeiam)
              </button>
            </div>
          </div>

          <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-3 space-y-3">
            <div className="flex items-center gap-2">
              <span className="text-xs text-zinc-400">Ver/editar comportamento de:</span>
              <select
                value={relPedType}
                onChange={(e) => setRelPedType(Number(e.target.value))}
                className="rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs font-semibold text-amber-200"
              >
                {PED_TYPES.map((pt) => (
                  <option key={pt.id} value={pt.id}>
                    {pt.name}
                  </option>
                ))}
              </select>
            </div>

            {activeRelRow && (
              <div className="grid gap-1.5 sm:grid-cols-2 lg:grid-cols-3">
                {PED_TYPES.map((target) => {
                  const bit = (1 << target.id) >>> 0;
                  const isRespect = ((activeRelRow.respect >>> 0) & bit) !== 0;
                  const isLike = ((activeRelRow.like >>> 0) & bit) !== 0;
                  const isHate = ((activeRelRow.hate >>> 0) & bit) !== 0;
                  return (
                    <div
                      key={target.id}
                      className="flex items-center justify-between gap-2 rounded-lg border border-zinc-800 bg-zinc-950/70 px-2.5 py-1.5 text-[11px]"
                    >
                      <span className="truncate font-medium text-zinc-200">{target.name}</span>
                      <div className="flex items-center gap-1 shrink-0">
                        <button
                          type="button"
                          onClick={() => toggleRelationBit(relPedType, target.id, "respect")}
                          className={`px-1.5 py-0.5 rounded text-[10px] font-bold ${
                            isRespect
                              ? "bg-emerald-500 text-zinc-950"
                              : "bg-zinc-800 text-zinc-500 hover:text-zinc-200"
                          }`}
                          title="Respeita"
                        >
                          Resp
                        </button>
                        <button
                          type="button"
                          onClick={() => toggleRelationBit(relPedType, target.id, "like")}
                          className={`px-1.5 py-0.5 rounded text-[10px] font-bold ${
                            isLike
                              ? "bg-sky-500 text-zinc-950"
                              : "bg-zinc-800 text-zinc-500 hover:text-zinc-200"
                          }`}
                          title="Gosta / Aliado"
                        >
                          Gosta
                        </button>
                        <button
                          type="button"
                          onClick={() => toggleRelationBit(relPedType, target.id, "hate")}
                          className={`px-1.5 py-0.5 rounded text-[10px] font-bold ${
                            isHate
                              ? "bg-red-500 text-white"
                              : "bg-zinc-800 text-zinc-500 hover:text-zinc-200"
                          }`}
                          title="Odeia / Ataca"
                        >
                          Odeia
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* 3. PARKED CAR GENERATORS (BLOCK 12) */}
      {tab === "cargen" && (
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                Carros Estacionados no Mapa (Bloco 12 — CTheCarGenerators)
              </h3>
              <p className="text-[11px] text-zinc-400">
                {carGenerators.length} geradores fixos. Troque qualquer carro do mapa (ex.: coloque Hydra 520, Infernus 411 ou Rhino 432) e defina Spawns = 101 para nascer sempre!
              </p>
            </div>
            <div className="relative w-60">
              <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
              <input
                value={carSearch}
                onChange={(e) => setCarSearch(e.target.value)}
                placeholder="Filtrar por nome ou ID (411, greenwoo)..."
                className="w-full rounded-lg border border-zinc-700 bg-zinc-950 pl-8 pr-2.5 py-1 text-xs text-zinc-100"
              />
            </div>
          </div>

          <div className="max-h-[460px] overflow-y-auto space-y-1.5 pr-1">
            {filteredCarGens.slice(0, 120).map((cg) => {
              const vname = vehicleNameById.get(cg.model_id) ?? `ID ${cg.model_id}`;
              return (
                <div
                  key={cg.index}
                  className="grid grid-cols-12 items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-900/60 px-2.5 py-1.5 text-[11px]"
                >
                  <div className="col-span-3 min-w-0">
                    <div className="font-mono font-bold text-amber-300 truncate">
                      #{cg.index} · {vname}
                    </div>
                    <div className="text-[10px] font-mono text-zinc-500">
                      ({cg.x.toFixed(0)}, {cg.y.toFixed(0)}, {cg.z.toFixed(0)})
                    </div>
                  </div>
                  <div className="col-span-3">
                    <label className="block text-[9px] text-zinc-500">Modelo (400–611)</label>
                    <input
                      type="number"
                      min={400}
                      max={611}
                      value={cg.model_id}
                      onChange={(e) =>
                        updateCarGen(cg.index, { model_id: Number(e.target.value) || 411 })
                      }
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-xs text-zinc-100"
                    />
                  </div>
                  <div className="col-span-2">
                    <label className="block text-[9px] text-zinc-500">Cor 1 / 2</label>
                    <div className="flex gap-1">
                      <input
                        type="number"
                        min={-1}
                        max={126}
                        value={cg.color1}
                        onChange={(e) =>
                          updateCarGen(cg.index, { color1: Number(e.target.value) })
                        }
                        className="w-1/2 rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 font-mono text-[10px] text-zinc-100"
                      />
                      <input
                        type="number"
                        min={-1}
                        max={126}
                        value={cg.color2}
                        onChange={(e) =>
                          updateCarGen(cg.index, { color2: Number(e.target.value) })
                        }
                        className="w-1/2 rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 font-mono text-[10px] text-zinc-100"
                      />
                    </div>
                  </div>
                  <div className="col-span-2">
                    <label className="block text-[9px] text-zinc-500">Spawns (101=∞)</label>
                    <input
                      type="number"
                      min={0}
                      max={101}
                      value={cg.remaining_spawns}
                      onChange={(e) =>
                        updateCarGen(cg.index, { remaining_spawns: Number(e.target.value) })
                      }
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-zinc-100"
                    />
                  </div>
                  <div className="col-span-2 flex justify-end">
                    <button
                      type="button"
                      onClick={() =>
                        onTeleportCj(cg.x, cg.y, cg.z + 2, `Carro #${cg.index} (${vname})`)
                      }
                      className="flex items-center gap-1 rounded border border-sky-500/40 bg-sky-500/15 px-2 py-1 text-[10px] font-semibold text-sky-200 hover:bg-sky-500/25"
                    >
                      <MapPin className="w-3 h-3" /> Ir
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* 4. UNIQUE STUNT JUMPS (BLOCK 24) */}
      {tab === "stunts" && (
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                70 Saltos Únicos Individuais (Bloco 24 — CStuntJumpManager)
              </h3>
              <p className="text-[11px] text-zinc-400">
                Completos: <strong className="text-emerald-400">{doneStuntsCount}</strong> / {stuntJumps.length} (sincroniza automaticamente o Stat 142 ao salvar).
              </p>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {(["all", "pending", "done"] as const).map((f) => (
                <button
                  key={f}
                  type="button"
                  onClick={() => setStuntFilter(f)}
                  className={`rounded-md border px-2 py-1 text-[11px] font-semibold ${
                    stuntFilter === f
                      ? "border-amber-400 bg-amber-500/20 text-amber-200"
                      : "border-zinc-800 bg-zinc-950 text-zinc-400"
                  }`}
                >
                  {f === "all" ? "Todos" : f === "pending" ? "Pendentes" : "Feitos"}
                </button>
              ))}
              <button
                type="button"
                onClick={() => {
                  onPatchSave({
                    stunt_jumps: stuntJumps.map((s) => ({ ...s, done: true, found: true })),
                  });
                  notify("ok", "Todos os 70 Saltos Únicos marcados como completos!");
                }}
                className="rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 text-[11px] font-semibold text-emerald-200 hover:bg-emerald-500/25"
              >
                🏆 Completar Todos os 70
              </button>
            </div>
          </div>

          <div className="grid gap-1.5 sm:grid-cols-2 lg:grid-cols-3 max-h-[440px] overflow-y-auto pr-1">
            {filteredStunts.map((s) => (
              <div
                key={s.index}
                className={`flex items-center justify-between gap-2 rounded-lg border px-2.5 py-1.5 text-[11px] ${
                  s.done
                    ? "border-emerald-500/40 bg-emerald-500/10"
                    : "border-zinc-800 bg-zinc-900/60"
                }`}
              >
                <label className="flex items-center gap-2 cursor-pointer min-w-0">
                  <input
                    type="checkbox"
                    checked={s.done}
                    onChange={(e) =>
                      updateStunt(s.index, { done: e.target.checked, found: e.target.checked || s.found })
                    }
                    className="accent-emerald-400"
                  />
                  <div className="min-w-0">
                    <div className="font-semibold text-zinc-100">Salto #{s.index + 1}</div>
                    <div className="text-[10px] font-mono text-zinc-500 truncate">
                      ({s.x.toFixed(0)}, {s.y.toFixed(0)}, {s.z.toFixed(0)}) · ${s.reward}
                    </div>
                  </div>
                </label>
                <button
                  type="button"
                  onClick={() => onTeleportCj(s.x, s.y, s.z + 2, `Salto Único #${s.index + 1}`)}
                  className="rounded border border-sky-500/30 bg-sky-500/10 px-1.5 py-0.5 text-[10px] text-sky-200 hover:bg-sky-500/20 shrink-0"
                >
                  Ir
                </button>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* 5. WORLD PICKUPS (BLOCK 6) */}
      {tab === "pickups" && (
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                Pickups do Mapa (Bloco 6 — Armas, Coletes, Vidas & Subornos)
              </h3>
              <p className="text-[11px] text-zinc-400">
                {worldPickups.length} pickups ativos no mapa. Troque o modelo (ex.: 362=Minigun, 359=RPG, 1242=Colete, 1240=Vida) ou munição.
              </p>
            </div>
            <div className="relative w-60">
              <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
              <input
                value={pickupSearch}
                onChange={(e) => setPickupSearch(e.target.value)}
                placeholder="Buscar pickup (Minigun, Colete, 362)..."
                className="w-full rounded-lg border border-zinc-700 bg-zinc-950 pl-8 pr-2.5 py-1 text-xs text-zinc-100"
              />
            </div>
          </div>

          <div className="max-h-[450px] overflow-y-auto space-y-1.5 pr-1">
            {filteredPickups.slice(0, 120).map((wp) => (
              <div
                key={wp.index}
                className="grid grid-cols-12 items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-900/60 px-2.5 py-1.5 text-[11px]"
              >
                <div className="col-span-4 min-w-0">
                  <div className="font-semibold text-zinc-100 truncate">
                    #{wp.index} · {PICKUP_MODELS[wp.model_id] ?? `Modelo ${wp.model_id}`}
                  </div>
                  <div className="text-[10px] font-mono text-zinc-500">
                    ({wp.x.toFixed(0)}, {wp.y.toFixed(0)}, {wp.z.toFixed(0)})
                  </div>
                </div>
                <div className="col-span-3">
                  <label className="block text-[9px] text-zinc-500">Model ID</label>
                  <input
                    type="number"
                    value={wp.model_id}
                    onChange={(e) =>
                      updatePickup(wp.index, { model_id: Number(e.target.value) || wp.model_id })
                    }
                    className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-xs text-zinc-100"
                  />
                </div>
                <div className="col-span-3">
                  <label className="block text-[9px] text-zinc-500">Munição</label>
                  <input
                    type="number"
                    min={0}
                    max={65535}
                    value={wp.ammo}
                    onChange={(e) =>
                      updatePickup(wp.index, { ammo: Number(e.target.value) || 0 })
                    }
                    className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-xs text-zinc-100"
                  />
                </div>
                <div className="col-span-2 flex justify-end">
                  <button
                    type="button"
                    onClick={() =>
                      onTeleportCj(
                        wp.x,
                        wp.y,
                        wp.z + 1.5,
                        PICKUP_MODELS[wp.model_id] ?? `Pickup #${wp.index}`
                      )
                    }
                    className="flex items-center gap-1 rounded border border-sky-500/40 bg-sky-500/15 px-2 py-1 text-[10px] font-semibold text-sky-200 hover:bg-sky-500/25"
                  >
                    <MapPin className="w-3 h-3" /> Ir
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* 6. WARDROBE (B22), FREE GARAGES (B03), MAP FOG (B10), INTERIORS (B25), BRIDGES & SCRIPTS (B01) */}
      {tab === "world" && (
        <div className="grid gap-4 md:grid-cols-2">
          {/* Wardrobe + Free Garages + Map Reveal */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 space-y-3">
            <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400 flex items-center gap-1.5">
              <Shirt className="w-3.5 h-3.5" /> Armário (B22), Garagens (B03) & Mapa (B10)
            </h3>

            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="flex items-center justify-between text-xs">
                <span className="text-zinc-300 font-semibold">Guarda-Roupa Comprado (Bloco 22)</span>
                <span className="font-mono text-amber-300">
                  {boughtCount} / {boughtItems.length}
                </span>
              </div>
              <button
                type="button"
                disabled={boughtItems.length === 0}
                onClick={() => {
                  onPatchSave({ bought_items: boughtItems.map(() => true) });
                  notify("ok", `Todos os ${boughtItems.length} itens de roupas/lojas marcados como comprados no armário do CJ!`);
                }}
                className="w-full rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-3 py-1.5 text-xs font-semibold text-emerald-200 hover:bg-emerald-500/25 disabled:opacity-40"
              >
                👕 Desbloquear 100% do Guarda-Roupa nas Casas do CJ
              </button>
            </div>

            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="flex items-center justify-between text-xs">
                <span className="text-zinc-300 font-semibold flex items-center gap-1">
                  <Compass className="w-3.5 h-3.5 text-sky-400" /> Neblina de Guerra do Mapa (Bloco 10)
                </span>
                <span className="font-mono text-sky-300">{revealedSquares} / 100</span>
              </div>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => {
                    onPatchSave({
                      map_zones_visited: new Array(100).fill(1),
                      map_zones_revealed: 100,
                    });
                    notify("ok", "100% do mapa de San Andreas revelado (sem neblina cinza)!");
                  }}
                  className="flex-1 rounded-lg border border-sky-500/40 bg-sky-500/15 px-2.5 py-1.5 text-xs font-semibold text-sky-200 hover:bg-sky-500/25"
                >
                  🗺️ Revelar 100% do Mapa
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onPatchSave({
                      map_zones_visited: new Array(100).fill(0),
                      map_zones_revealed: 0,
                    });
                    notify("ok", "Neblina do mapa resetada.");
                  }}
                  className="rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-400 hover:text-zinc-200"
                >
                  Esconder
                </button>
              </div>
            </div>

            <div className="space-y-2">
              <label className="flex items-center gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2 text-xs text-zinc-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={Boolean(data.free_resprays)}
                  onChange={(e) => onPatchSave({ free_resprays: e.target.checked })}
                  className="accent-amber-400"
                />
                <span>🎨 Pay &apos;n&apos; Spray Grátis (Bloco 3 — FreeResprays)</span>
              </label>
              <label className="flex items-center gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2 text-xs text-zinc-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={Boolean(data.free_bombs)}
                  onChange={(e) => onPatchSave({ free_bombs: e.target.checked })}
                  className="accent-amber-400"
                />
                <span>💣 Bombas Automotivas Grátis (Bloco 3 — FreeBombs)</span>
              </label>
            </div>
          </div>

          {/* Interiors (B25) + Bridges & main.scm Global Vars (B01) */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 space-y-3">
            <h3 className="text-xs font-bold uppercase tracking-wider text-purple-400 flex items-center gap-1.5">
              <DoorOpen className="w-3.5 h-3.5" /> Interiores (B25), Pontes & Scripts (B01)
            </h3>

            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="flex items-center justify-between text-xs">
                <span className="text-zinc-300 font-semibold">Portas & Interiores (Bloco 25)</span>
                <span className="font-mono text-purple-300">
                  {unlockedEnexCount} / {entryExits.length} abertos
                </span>
              </div>
              <button
                type="button"
                disabled={entryExits.length === 0}
                onClick={() => {
                  onPatchSave({
                    entry_exits: entryExits.map((e) => ({ ...e, unlocked: true })),
                  });
                  notify("ok", `Todos os ${entryExits.length} interiores/portas destrancados no Bloco 25!`);
                }}
                className="w-full rounded-lg border border-purple-500/40 bg-purple-500/15 px-3 py-1.5 text-xs font-semibold text-purple-200 hover:bg-purple-500/25 disabled:opacity-40"
              >
                🚪 Destrancar Todos os Interiores & Portas do Mapa
              </button>
              <div className="flex flex-wrap gap-1 max-h-20 overflow-y-auto pt-1">
                {entryExits.slice(0, 48).map((ee) => (
                  <button
                    key={ee.index}
                    type="button"
                    onClick={() => updateEnex(ee.index, !ee.unlocked)}
                    className={`rounded px-1.5 py-0.5 font-mono text-[9px] border ${
                      ee.unlocked
                        ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-200"
                        : "border-zinc-800 bg-zinc-900 text-zinc-500"
                    }`}
                    title={`EnEx #${ee.enex_id} (flags 0x${ee.flags.toString(16).toUpperCase()})`}
                  >
                    #{ee.enex_id}
                  </button>
                ))}
              </div>
            </div>

            <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2">
              <div className="flex items-center justify-between text-xs">
                <span className="text-zinc-300 font-semibold flex items-center gap-1">
                  <Terminal className="w-3.5 h-3.5 text-amber-400" /> Scripts `main.scm` & Pontes (Bloco 1)
                </span>
                <span className="font-mono text-[10px] text-zinc-500">
                  {data.script_vars_count ?? 0} vars globais
                </span>
              </div>

              <div className="flex flex-wrap gap-1.5">
                <button
                  type="button"
                  onClick={() => {
                    onPatchSave({
                      script_vars_editable: { ...scriptVars, "112": 2 },
                    });
                    notify("ok", "Pontes de San Fierro e Las Venturas liberadas ($CITIES_PASSED = 2)!");
                  }}
                  className="rounded-lg border border-amber-500/40 bg-amber-500/15 px-2.5 py-1 text-[11px] font-semibold text-amber-200 hover:bg-amber-500/25"
                >
                  🌉 Liberar Pontes SF & LV
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onPatchSave({
                      script_vars_editable: { ...scriptVars, "1067": 0, "1068": 0 },
                    });
                    notify("ok", "Bug da Academia corrigido ($GYM_DAY = 0, $GYM_MONTH = 0)!");
                  }}
                  className="rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 text-[11px] font-semibold text-emerald-200 hover:bg-emerald-500/25"
                >
                  <Shield className="w-3 h-3 inline mr-1" />
                  Consertar Bug da Academia
                </button>
              </div>

              {/* Quick preset global vars */}
              <div className="max-h-36 overflow-y-auto space-y-1 pt-1">
                {KNOWN_SCRIPT_VARS.map((kv) => (
                  <div
                    key={kv.idx}
                    className="flex items-center justify-between gap-2 text-[11px]"
                    title={kv.hint}
                  >
                    <span className="font-mono text-zinc-300 truncate">
                      ${kv.idx} <span className="text-zinc-500">({kv.name})</span>
                    </span>
                    <input
                      type="number"
                      value={scriptVars[String(kv.idx)] ?? 0}
                      onChange={(e) =>
                        onPatchSave({
                          script_vars_editable: {
                            ...scriptVars,
                            [String(kv.idx)]: parseInt(e.target.value, 10) || 0,
                          },
                        })
                      }
                      className="w-20 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 text-right font-mono text-[11px] text-amber-200"
                    />
                  </div>
                ))}
              </div>

              {/* Arbitrary $VAR editor */}
              <div className="flex gap-1.5 pt-1 border-t border-zinc-800">
                <input
                  type="number"
                  placeholder="Índice $VAR (ex: 452)"
                  value={customVarIdx}
                  onChange={(e) => setCustomVarIdx(e.target.value)}
                  className="flex-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 font-mono text-[11px] text-zinc-100"
                />
                <input
                  type="number"
                  placeholder="Valor"
                  value={customVarVal}
                  onChange={(e) => setCustomVarVal(e.target.value)}
                  className="w-20 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 font-mono text-[11px] text-zinc-100"
                />
                <button
                  type="button"
                  onClick={() => {
                    const idx = parseInt(customVarIdx, 10);
                    if (isNaN(idx) || idx < 0) return;
                    onPatchSave({
                      script_vars_editable: {
                        ...scriptVars,
                        [String(idx)]: parseInt(customVarVal, 10) || 0,
                      },
                    });
                    notify("ok", `Variável global $${idx} definida para ${customVarVal}!`);
                  }}
                  className="rounded border border-amber-500/40 bg-amber-500/15 px-2.5 py-1 text-[11px] font-semibold text-amber-200 hover:bg-amber-500/25"
                >
                  Aplicar
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
