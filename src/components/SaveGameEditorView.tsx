import { useCallback, useEffect, useMemo, useState } from "react";
import { uiLocale } from "../i18n";
import { open } from "../i18n/dialog";
import {
  ArchiveRestore,
  BarChart3,
  Car,
  CheckCircle2,
  Clock,
  CloudSun,
  Copy,
  Crosshair,
  DollarSign,
  FolderOpen,
  HardDrive,
  Heart,
  Home,
  MapPin,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  Shield,
  ShieldAlert,
  Shirt,
  Sparkles,
  Swords,
  Trash2,
  Trophy,
  User,
  Wrench,
} from "lucide-react";
import { SaveCompletionGuideView } from "./SaveCompletionGuideView";
import { GarageCarMiniThumb, SaveGarageCarPreview3D } from "./SaveGarageCarPreview3D";
import { SaveSafehousePreview3D } from "./SaveSafehousePreview3D";
import { SaveGangZonesView } from "./SaveGangZonesView";
import { SaveCjWardrobeView } from "./SaveCjWardrobeView";
import { SaveRawStatsView } from "./SaveRawStatsView";
import { SaveAdvancedBlocksView } from "./SaveAdvancedBlocksView";
import { dataApi, type VehicleIdeEntry } from "../api/dataApi";
import {
  SAFEHOUSE_GARAGE_NAMES,
  savegameApi,
  type SaveBackupEntry,
  garageSlotIndex,
  type SaveGameData,
  type SaveGameSummary,
  type SaveGarageCar,
  type SavePlayerStats,
} from "../api/savegameApi";

interface SaveGameEditorViewProps {
  isActive: boolean;
  notify: (kind: "ok" | "err", msg: string) => void;
}

type SaveEditorTab =
  | "general"
  | "player"
  | "clothes"
  | "weapons"
  | "stats"
  | "garages"
  | "gangs"
  | "advanced"
  | "completion"
  | "backups";

const FIGHTING_STYLES: Array<{ id: number; label: string }> = [
  { id: 15, label: "15 — Rua / Grab & Kick (Padrão do CJ)" },
  { id: 4, label: "4 — Padrão Básico (Standard)" },
  { id: 5, label: "5 — Boxe (Academia de Los Santos)" },
  { id: 6, label: "6 — Kung Fu (Academia de San Fierro)" },
  { id: 7, label: "7 — Muay Thai / Kickboxing (Las Venturas)" },
  { id: 16, label: "16 — Cotoveladas (Elbows)" },
];

const SAVE_VERSION_OPTIONS: Array<{ id: number; label: string }> = [
  { id: 0x35da8175, label: "PC v1.00 (Unmodified — Recomendado p/ Mods)" },
  { id: 0x86716254, label: "PC v1.00 (Modified)" },
  { id: 0x52171283, label: "PC v1.01 (Unmodified)" },
  { id: 0x53455650, label: "PC v2.00 (Steam / Rockstar)" },
];

const WEEKDAYS = ["Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado"];

const WEATHER_OPTIONS: Array<{ id: number; label: string }> = [
  { id: 0, label: "0 — Extra Ensolarado (Los Santos)" },
  { id: 1, label: "1 — Ensolarado (Los Santos)" },
  { id: 2, label: "2 — Extra Ensolarado c/ Poluição (LA)" },
  { id: 3, label: "3 — Ensolarado c/ Poluição (LA)" },
  { id: 4, label: "4 — Nublado (Los Santos)" },
  { id: 5, label: "5 — Ensolarado (San Fierro)" },
  { id: 6, label: "6 — Extra Ensolarado (San Fierro)" },
  { id: 7, label: "7 — Nublado (San Fierro)" },
  { id: 8, label: "8 — Chuvoso (San Fierro)" },
  { id: 9, label: "9 — Neblina (San Fierro)" },
  { id: 10, label: "10 — Ensolarado (Las Venturas)" },
  { id: 11, label: "11 — Extra Ensolarado (Las Venturas)" },
  { id: 12, label: "12 — Nublado (Las Venturas)" },
  { id: 13, label: "13 — Extra Ensolarado (Campo)" },
  { id: 14, label: "14 — Ensolarado (Campo)" },
  { id: 15, label: "15 — Nublado (Campo)" },
  { id: 16, label: "16 — Chuvoso (Campo)" },
  { id: 17, label: "17 — Extra Ensolarado (Deserto)" },
  { id: 18, label: "18 — Ensolarado (Deserto)" },
  { id: 19, label: "19 — Tempestade de Areia (Deserto)" },
  { id: 20, label: "20 — Subaquático" },
  { id: 21, label: "21 — Extra Escuro 1 (Interior)" },
  { id: 22, label: "22 — Extra Escuro 2 (Interior)" },
];

const TELEPORT_PRESETS: Array<{ label: string; x: number; y: number; z: number }> = [
  { label: "Grove Street (Casa do CJ)", x: 2495.2, y: -1686.5, z: 13.8 },
  { label: "Aeroporto de Los Santos", x: 1957.0, y: -2183.5, z: 13.6 },
  { label: "Garagem Doherty (San Fierro)", x: -2027.0, y: 156.5, z: 28.9 },
  { label: "Verdant Meadows (Pista Deserto)", x: 416.5, y: 2536.0, z: 16.5 },
  { label: "Cassino Four Dragons (LV)", x: 2022.0, y: 1007.5, z: 10.9 },
  { label: "Topo do Monte Chiliad", x: -2328.0, y: -1637.0, z: 484.0 },
  { label: "Área 69 (Entrada)", x: 134.0, y: 1941.0, z: 19.3 },
];

const SAFEHOUSE_SPAWNS: Array<{
  id: string;
  name: string;
  city: string;
  x: number;
  y: number;
  z: number;
  model: string;
  txd: string;
  /** Buildings made of several models: all of them, assembled as the map places them. */
  parts?: string[];
  /** Where CJ appears: the save disk (PICKUPSAVE in main.scm) inside the house's interior. */
  spawn: { x: number; y: number; z: number; interior: number };
}> = [
  // Coordinates: the exterior exit point of each safehouse's door (ENEX entries in the game's
  // IPLs). Models: the building that holds that door (checked by rendering each one).
  // Los Santos
  { id: "johnson", name: "Johnson House (Grove Street)", city: "Los Santos", x: 2495.3, y: -1690.2, z: 13.8, model: "carlshou1_LAe2", txd: "contachou1_lae2", spawn: { x: 2495.53, y: -1711.88, z: 1014.24, interior: 3 } },
  { id: "madddogg", name: "Mansão do Madd Dogg (Mulholland)", city: "Los Santos", x: 1255.9, y: -785.3, z: 91.0, model: "drg_nu_ext", txd: "docg01_lahills", spawn: { x: 1263.05, y: -773.67, z: 1091.39, interior: 5 } },
  { id: "willowfield", name: "Willowfield", city: "Los Santos", x: 2483.4, y: -1999.2, z: 12.9, model: "crlsafhus_LAS2", txd: "kbgarage_las2", spawn: { x: 2278.14, y: -1139.58, z: 1050.4, interior: 11 } },
  { id: "jefferson", name: "Jefferson", city: "Los Santos", x: 2111.2, y: -1281.2, z: 24.8, model: "laecompmedhos518", txd: "jeffers4_lae", spawn: { x: 2278.14, y: -1139.58, z: 1050.4, interior: 11 } },
  { id: "elcorona", name: "El Corona", city: "Los Santos", x: 1684.8, y: -2102.0, z: 12.9, model: "crlsafhus_LAS", txd: "kbgarage_las", spawn: { x: 2367.19, y: -1121.52, z: 1050.38, interior: 8 } },
  { id: "verona", name: "Verona Beach", city: "Los Santos", x: 893.7, y: -1637.5, z: 14.0, model: "wilshire6_law", txd: "lawwhitebuilds", spawn: { x: 2367.19, y: -1121.52, z: 1050.38, interior: 8 } },
  { id: "santamaria", name: "Santa Maria Beach", city: "Los Santos", x: 315.8, y: -1773.9, z: 3.6, model: "santahouse02_law2", txd: "bev_law2", spawn: { x: 2367.19, y: -1121.52, z: 1050.38, interior: 8 } },
  { id: "mulholland", name: "Mulholland Safehouse", city: "Los Santos", x: 1333.3, y: -628.9, z: 108.3, model: "CE_safeground", txd: "lahills_safe1", spawn: { x: 2186.01, y: -1203.83, z: 1048.52, interior: 6 } },
  // Red County & Whetstone
  { id: "palomino", name: "Palomino Creek", city: "Red County & Whetstone", x: 2237.6, y: 160.4, z: 26.6, model: "sw_bigburbsave", txd: "CE_burbhouse", spawn: { x: 2342.87, y: -1063.94, z: 1048.52, interior: 6 } },
  { id: "dillimore", name: "Dillimore", city: "Red County & Whetstone", x: 794.0, y: -514.3, z: 16.6, model: "sw_bigburbsave2", txd: "CE_burbhouse", spawn: { x: 2342.87, y: -1063.94, z: 1048.52, interior: 6 } },
  { id: "blueberry", name: "Blueberry", city: "Red County & Whetstone", x: 206.2, y: -109.4, z: 4.4, model: "sw_apartments02", txd: "sw_apartments", spawn: { x: 2342.87, y: -1063.94, z: 1048.52, interior: 6 } },
  { id: "whetstone", name: "Whetstone (Trailer)", city: "Red County & Whetstone", x: -1438.7, y: -1542.6, z: 100.7, model: "farmhouse02", txd: "farmhouse", spawn: { x: 2342.87, y: -1063.94, z: 1048.52, interior: 6 } },
  { id: "angelpine", name: "Angel Pine (Trailer Park)", city: "Red County & Whetstone", x: -2079.9, y: -2309.6, z: 29.7, model: "cxrf_savhus2_", txd: "cxref_savhus", spawn: { x: 2342.87, y: -1063.94, z: 1048.52, interior: 6 } },
  // San Fierro
  { id: "doherty", name: "Garagem Doherty", city: "San Fierro", x: -2028.0, y: 156.5, z: 29.0, model: "oldgarage_SFS", txd: "oldgarage_sfse", spawn: { x: -2026.48, y: 156.8, z: 28.54, interior: 0 } },
  { id: "hashbury", name: "Hashbury", city: "San Fierro", x: -2455.4, y: -135.9, z: 25.2, model: "hashbury_03_SFS", txd: "hashblock2_sfs", spawn: { x: 2249.4, y: -1209.45, z: 1048.52, interior: 10 } },
  { id: "vankhoff", name: "Vank Hoff in the Park", city: "San Fierro", x: -2424.9, y: 337.4, z: 36.0, model: "poshotel1_SFS", txd: "hotel1", spawn: { x: 2233.02, y: -1105.72, z: 1050.39, interior: 5 } },
  { id: "paradiso", name: "Paradiso", city: "San Fierro", x: -2700.3, y: 818.7, z: 49.0, model: "bigboxtmp03", txd: "boxybld2_sfw", spawn: { x: 2313.37, y: -1208.74, z: 1048.52, interior: 6 } },
  { id: "chinatown", name: "Chinatown", city: "San Fierro", x: -2214.1, y: 725.0, z: 48.4, model: "chinatown_sfe8", txd: "chinatownsfe", spawn: { x: 2313.37, y: -1208.74, z: 1048.52, interior: 6 } },
  { id: "calton", name: "Calton Heights", city: "San Fierro", x: -2103.8, y: 901.7, z: 75.7, model: "vicstuff_sfe33", txd: "sfvictorian", parts: ["vicstuff_sfe33", "vicstuff_sfe06", "sav1sfe"], spawn: { x: 2186.01, y: -1203.83, z: 1048.52, interior: 6 } },
  // Deserto & Tierra Robada
  { id: "verdant", name: "Verdant Meadows (Aeroporto Abandonado)", city: "Deserto & Tierra Robada", x: 416.5, y: 2536.0, z: 16.6, model: "des_byoffice", txd: "des_byoffice", spawn: { x: 416.95, y: 2538.81, z: 9.51, interior: 0 } },
  { id: "elquebrados", name: "El Quebrados", city: "Deserto & Tierra Robada", x: -1534.1, y: 2650.5, z: 54.9, model: "cxrf_savhus1_", txd: "cxref_savhus", spawn: { x: 2342.87, y: -1063.94, z: 1048.52, interior: 6 } },
  { id: "lasbarrancas", name: "Las Barrancas", city: "Deserto & Tierra Robada", x: -1046.5, y: 1552.6, z: 32.1, model: "cxrf_savhus1_", txd: "cxref_savhus", spawn: { x: 2342.87, y: -1063.94, z: 1048.52, interior: 6 } },
  { id: "fortcarson", name: "Fort Carson", city: "Deserto & Tierra Robada", x: -366.4, y: 1166.5, z: 18.9, model: "cxrf_savhus2_", txd: "cxref_savhus", spawn: { x: 2342.87, y: -1063.94, z: 1048.52, interior: 6 } },
  // Las Venturas
  { id: "fourdragons", name: "Cassino Four Dragons", city: "Las Venturas", x: 2022.5, y: 1007.5, z: 10.9, model: "triadcasno01_lvs", txd: "triadcasino", spawn: { x: 2024.56, y: 996.47, z: 10.32, interior: 0 } },
  { id: "rockshore", name: "Rockshore West", city: "Las Venturas", x: 2446.1, y: 689.8, z: 10.5, model: "vgsEsvhse01", txd: "vgesvhouse01", spawn: { x: 2367.19, y: -1121.52, z: 1050.38, interior: 8 } },
  { id: "camelstoe", name: "The Camel's Toe", city: "Las Venturas", x: 2236.0, y: 1284.9, z: 9.8, model: "vgEpyrmd_dy", txd: "pyramid", spawn: { x: 2205.38, y: -1074.59, z: 1049.98, interior: 1 } },
  { id: "pirates", name: "Pirates in Men's Pants", city: "Las Venturas", x: 1968.1, y: 1622.4, z: 11.9, model: "pirtehtl01_lvS", txd: "pirateland", parts: ["pirtehtl01_lvS", "pirtehtl02_lvS", "prthotelfnc01"], spawn: { x: 2244.53, y: -1077.66, z: 1048.52, interior: 2 } },
  { id: "clownspocket", name: "The Clown's Pocket", city: "Las Venturas", x: 2222.9, y: 1837.9, z: 10.0, model: "vgncircus1", txd: "vgncircir", spawn: { x: 2205.38, y: -1074.59, z: 1049.98, interior: 1 } },
  { id: "oldventuras", name: "Old Venturas Strip", city: "Las Venturas", x: 2370.1, y: 2164.1, z: 9.9, model: "casinoblock5", txd: "vgnfremnt2", spawn: { x: 2244.53, y: -1077.66, z: 1048.52, interior: 2 } },
  { id: "creek", name: "Creek", city: "Las Venturas", x: 2818.9, y: 2148.6, z: 9.9, model: "VgsN_safehse_res", txd: "vgnhseing1", spawn: { x: 2313.37, y: -1208.74, z: 1048.52, interior: 6 } },
  { id: "redsandswest", name: "Redsands West", city: "Las Venturas", x: 1405.9, y: 1897.1, z: 10.6, model: "shabbyhouse03_lvs", txd: "vegashse2", spawn: { x: 2367.19, y: -1121.52, z: 1050.38, interior: 8 } },
  { id: "whitewood", name: "Whitewood Estates", city: "Las Venturas", x: 926.0, y: 2006.4, z: 10.5, model: "vgsnotxrefhse02", txd: "vgwsavehses", spawn: { x: 2367.19, y: -1121.52, z: 1050.38, interior: 8 } },
  { id: "pricklepine", name: "Prickle Pine", city: "Las Venturas", x: 1277.4, y: 2522.5, z: 10.0, model: "vgwsavehse2", txd: "vegassvehse7", spawn: { x: 2320.1, y: -1009.12, z: 1049.72, interior: 9 } },
];

/** Distance from CJ to a safehouse: to its save disk when CJ is in that interior, else to its door. */
function safehouseDistance(
  sh: (typeof SAFEHOUSE_SPAWNS)[number],
  pos: { pos_x: number; pos_y: number; interior_id?: number | null }
): number {
  const inside = (pos.interior_id ?? 0) === sh.spawn.interior && sh.spawn.interior !== 0;
  const t = inside ? sh.spawn : sh;
  return Math.hypot(t.x - pos.pos_x, t.y - pos.pos_y);
}

const WEAPON_CATALOG: Array<{ id: number; name: string; slot: number }> = [
  { id: 0, name: "0 — Desarmado / Nenhum", slot: 0 },
  { id: 1, name: "1 — Soco Inglês (Brass Knuckles)", slot: 0 },
  { id: 2, name: "2 — Taco de Golfe", slot: 1 },
  { id: 3, name: "3 — Cassetete", slot: 1 },
  { id: 4, name: "4 — Faca", slot: 1 },
  { id: 5, name: "5 — Taco de Beisebol", slot: 1 },
  { id: 6, name: "6 — Pá", slot: 1 },
  { id: 7, name: "7 — Taco de Sinuca", slot: 1 },
  { id: 8, name: "8 — Katana", slot: 1 },
  { id: 9, name: "9 — Motosserra", slot: 1 },
  { id: 22, name: "22 — Pistola 9mm", slot: 2 },
  { id: 23, name: "23 — Pistola Silenciada", slot: 2 },
  { id: 24, name: "24 — Desert Eagle", slot: 2 },
  { id: 25, name: "25 — Escopeta (Shotgun)", slot: 3 },
  { id: 26, name: "26 — Cano Cerrado (Sawn-Off)", slot: 3 },
  { id: 27, name: "27 — SPAS-12 (Combat Shotgun)", slot: 3 },
  { id: 28, name: "28 — Micro Uzi", slot: 4 },
  { id: 29, name: "29 — MP5", slot: 4 },
  { id: 32, name: "32 — Tec-9", slot: 4 },
  { id: 30, name: "30 — AK-47", slot: 5 },
  { id: 31, name: "31 — M4", slot: 5 },
  { id: 33, name: "33 — Country Rifle", slot: 6 },
  { id: 34, name: "34 — Sniper Rifle", slot: 6 },
  { id: 35, name: "35 — Lança-Foguetes (RPG)", slot: 7 },
  { id: 36, name: "36 — Lança-Mísseis Teleguiado", slot: 7 },
  { id: 37, name: "37 — Lança-Chamas", slot: 7 },
  { id: 38, name: "38 — Minigun", slot: 7 },
  { id: 16, name: "16 — Granada", slot: 8 },
  { id: 17, name: "17 — Gás Lacrimogêneo", slot: 8 },
  { id: 18, name: "18 — Coquetel Molotov", slot: 8 },
  { id: 39, name: "39 — Bomba C4 (Satchel)", slot: 8 },
  { id: 41, name: "41 — Lata de Spray", slot: 9 },
  { id: 42, name: "42 — Extintor de Incêndio", slot: 9 },
  { id: 43, name: "43 — Câmera Fotográfica", slot: 9 },
  { id: 10, name: "10 — Presente #1", slot: 10 },
  { id: 14, name: "14 — Flores", slot: 10 },
  { id: 15, name: "15 — Bengala", slot: 10 },
  { id: 44, name: "44 — Visão Noturna", slot: 11 },
  { id: 45, name: "45 — Visão Térmica", slot: 11 },
  { id: 46, name: "46 — Paraquedas", slot: 11 },
  { id: 40, name: "40 — Detonador", slot: 12 },
];

const SLOT_LABELS = [
  "Slot 0 (Punhos)",
  "Slot 1 (Corpo a Corpo)",
  "Slot 2 (Pistolas)",
  "Slot 3 (Escopetas)",
  "Slot 4 (Submetralhadoras)",
  "Slot 5 (Fuzis de Assalto)",
  "Slot 6 (Rifles / Sniper)",
  "Slot 7 (Armas Pesadas)",
  "Slot 8 (Arremessáveis)",
  "Slot 9 (Spray / Câmera)",
  "Slot 10 (Presentes)",
  "Slot 11 (Óculos / Paraquedas)",
  "Slot 12 (Detonador)",
];

const RADIO_STATIONS = [
  "Playback FM",
  "K-Rose",
  "K-DST",
  "Bounce FM",
  "SF-UR",
  "Radio Los Santos",
  "Radio X",
  "CSR 103.9",
  "K-JAH West",
  "Master Sounds 98.3",
  "WCTR",
  "User Track Player",
  "Radio Off",
];

function formatDate(epochSecs: number): string {
  if (!epochSecs) return "—";
  return new Date(epochSecs * 1000).toLocaleString(uiLocale(), {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function SaveGameEditorView({ isActive, notify }: SaveGameEditorViewProps) {
  const [savesDir, setSavesDir] = useState<string>("");
  const [dirExists, setDirExists] = useState<boolean>(true);
  const [saves, setSaves] = useState<SaveGameSummary[]>([]);
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [saveData, setSaveData] = useState<SaveGameData | null>(null);
  const [initialJson, setInitialJson] = useState<string>("");
  const [backups, setBackups] = useState<SaveBackupEntry[]>([]);
  const [activeSubTab, setActiveSubTab] = useState<SaveEditorTab>("general");
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [autoBackup, setAutoBackup] = useState(true);
  const [backupLabel, setBackupLabel] = useState("");
  const [cloneTargetSlot, setCloneTargetSlot] = useState<number>(8);
  const [vehiclesList, setVehiclesList] = useState<VehicleIdeEntry[]>([]);
  const [selectedGarageSlot, setSelectedGarageSlot] = useState<number | null>(null);
  const [newCarGarageIdx, setNewCarGarageIdx] = useState<number>(0);
  const [previewSafehouseId, setPreviewSafehouseId] = useState<string>("johnson");
  const [statsSubMode, setStatsSubMode] = useState<"main" | "raw">("main");

  const initialSaveParsed = useMemo<SaveGameData | null>(() => {
    if (!initialJson) return null;
    try {
      return JSON.parse(initialJson) as SaveGameData;
    } catch {
      return null;
    }
  }, [initialJson]);

  useEffect(() => {
    if (!saveData) return;
    let best = SAFEHOUSE_SPAWNS[0]!;
    let bestD = Infinity;
    for (const sh of SAFEHOUSE_SPAWNS) {
      const d = safehouseDistance(sh, saveData);
      if (d < bestD) {
        bestD = d;
        best = sh;
      }
    }
    setPreviewSafehouseId(best.id);
  }, [saveData?.file_path]);

  const vehiclesById = useMemo(() => {
    const map = new Map<number, VehicleIdeEntry>();
    for (const v of vehiclesList) map.set(v.id, v);
    return map;
  }, [vehiclesList]);

  useEffect(() => {
    if (activeSubTab !== "garages" || vehiclesList.length > 0) return;
    let alive = true;
    dataApi
      .loadVehiclesIde(true)
      .then((res) => {
        if (alive && res?.vehicles) {
          setVehiclesList([...res.vehicles].sort((a, b) => a.id - b.id));
        }
      })
      .catch(() => {
        // GTA folder might not be open yet
      });
    return () => {
      alive = false;
    };
  }, [activeSubTab, vehiclesList.length]);

  useEffect(() => {
    if (!saveData || saveData.garage_cars.length === 0) {
      setSelectedGarageSlot(null);
      return;
    }
    if (
      selectedGarageSlot === null ||
      !saveData.garage_cars.some((c) => c.slot_index === selectedGarageSlot)
    ) {
      setSelectedGarageSlot(saveData.garage_cars[0]!.slot_index);
    }
  }, [saveData, selectedGarageSlot]);

  const isDirty = useMemo(() => {
    if (!saveData) return false;
    return JSON.stringify(saveData) !== initialJson;
  }, [saveData, initialJson]);

  const refreshList = useCallback(
    async (overrideDir?: string, keepSelected = true) => {
      setLoading(true);
      try {
        const res = await savegameApi.list(overrideDir ?? (savesDir || undefined));
        setSavesDir(res.dir_path);
        setDirExists(res.exists);
        setSaves(res.saves);

        if (res.saves.length > 0) {
          const stillExists =
            keepSelected && selectedPath && res.saves.some((s) => s.file_path === selectedPath);
          const nextPath = stillExists ? selectedPath! : res.saves[0]!.file_path;
          setSelectedPath(nextPath);
        } else {
          setSelectedPath(null);
          setSaveData(null);
        }
      } catch (e) {
        notify("err", `Falha ao listar savegames: ${e}`);
      } finally {
        setLoading(false);
      }
    },
    [savesDir, selectedPath, notify]
  );

  // Auto-load default Documents\GTA San Andreas User Files when tab opens
  useEffect(() => {
    if (isActive && !savesDir) {
      void refreshList();
    }
  }, [isActive, savesDir, refreshList]);

  // Load selected save & its backups
  const loadSelectedSave = useCallback(
    async (filePath: string) => {
      try {
        setLoading(true);
        const loaded = await savegameApi.load(filePath);
        setSaveData(loaded);
        setInitialJson(JSON.stringify(loaded));
        if (savesDir) {
          const bks = await savegameApi.listBackups(savesDir, loaded.file_name);
          setBackups(bks);
        }
      } catch (e) {
        notify("err", `Falha ao carregar savegame: ${e}`);
      } finally {
        setLoading(false);
      }
    },
    [savesDir, notify]
  );

  useEffect(() => {
    if (selectedPath) {
      void loadSelectedSave(selectedPath);
    }
  }, [selectedPath, loadSelectedSave]);

  const handlePickFolder = async () => {
    const picked = await open({
      directory: true,
      multiple: false,
      title: "Selecionar pasta GTA San Andreas User Files",
    });
    if (picked && typeof picked === "string") {
      await refreshList(picked, false);
    }
  };

  const handleSave = async () => {
    if (!saveData) return;
    setSaving(true);
    try {
      const msg = await savegameApi.save(saveData.file_path, saveData, autoBackup);
      setInitialJson(JSON.stringify(saveData));
      notify("ok", msg);
      await refreshList(savesDir, true);
      const bks = await savegameApi.listBackups(savesDir, saveData.file_name);
      setBackups(bks);
    } catch (e) {
      notify("err", `Erro ao salvar: ${e}`);
    } finally {
      setSaving(false);
    }
  };

  const handleCreateManualBackup = async () => {
    if (!saveData) return;
    try {
      const msg = await savegameApi.createBackup(
        saveData.file_path,
        backupLabel.trim() || undefined
      );
      setBackupLabel("");
      notify("ok", msg);
      const bks = await savegameApi.listBackups(savesDir, saveData.file_name);
      setBackups(bks);
      await refreshList(savesDir, true);
    } catch (e) {
      notify("err", `Falha ao criar backup: ${e}`);
    }
  };

  const handleRestoreBackup = async (bk: SaveBackupEntry) => {
    if (!saveData) return;
    if (
      !confirm(
        `Restaurar o backup "${bk.backup_name}" sobre "${saveData.file_name}"?\n(Um backup automático do estado atual será criado antes.)`
      )
    ) {
      return;
    }
    try {
      const msg = await savegameApi.restoreBackup(bk.backup_path, saveData.file_path);
      notify("ok", msg);
      await loadSelectedSave(saveData.file_path);
      await refreshList(savesDir, true);
    } catch (e) {
      notify("err", `Falha ao restaurar backup: ${e}`);
    }
  };

  const handleDeleteBackup = async (bk: SaveBackupEntry) => {
    if (!saveData) return;
    try {
      await savegameApi.deleteBackup(bk.backup_path);
      notify("ok", `Backup ${bk.backup_name} excluído.`);
      const bks = await savegameApi.listBackups(savesDir, saveData.file_name);
      setBackups(bks);
      await refreshList(savesDir, true);
    } catch (e) {
      notify("err", `Falha ao excluir backup: ${e}`);
    }
  };

  const handleCloneSlot = async () => {
    if (!saveData) return;
    try {
      const msg = await savegameApi.cloneSlot(saveData.file_path, cloneTargetSlot);
      notify("ok", msg);
      await refreshList(savesDir, true);
    } catch (e) {
      notify("err", `Falha ao clonar slot: ${e}`);
    }
  };

  const updateField = <K extends keyof SaveGameData>(key: K, val: SaveGameData[K]) => {
    setSaveData((prev) => (prev ? { ...prev, [key]: val } : prev));
  };

  const updateStat = <K extends keyof SavePlayerStats>(key: K, val: SavePlayerStats[K]) => {
    setSaveData((prev) =>
      prev ? { ...prev, stats: { ...prev.stats, [key]: val } } : prev
    );
  };

  const updateGarageCar = (slotIndex: number, patch: Partial<SaveGarageCar>) => {
    setSaveData((prev) => {
      if (!prev) return prev;
      return {
        ...prev,
        garage_cars: prev.garage_cars.map((c) =>
          c.slot_index === slotIndex ? { ...c, ...patch } : c
        ),
      };
    });
  };

  const applyFullWeaponKit = () => {
    setSaveData((prev) => {
      if (!prev) return prev;
      const kit: Record<number, { id: number; clip: number; total: number }> = {
        0: { id: 1, clip: 1, total: 1 },
        1: { id: 8, clip: 1, total: 1 },
        2: { id: 24, clip: 7, total: 9999 },
        3: { id: 27, clip: 7, total: 9999 },
        4: { id: 29, clip: 30, total: 9999 },
        5: { id: 31, clip: 50, total: 9999 },
        6: { id: 34, clip: 1, total: 9999 },
        7: { id: 38, clip: 500, total: 9999 },
        8: { id: 16, clip: 1, total: 999 },
        9: { id: 41, clip: 500, total: 9999 },
        11: { id: 46, clip: 1, total: 1 },
      };
      return {
        ...prev,
        weapons: prev.weapons.map((w) => {
          const k = kit[w.slot];
          return k ? { ...w, weapon_id: k.id, ammo_in_clip: k.clip, total_ammo: k.total } : w;
        }),
      };
    });
    notify("ok", "Kit Completo de Armas (Desert Eagle, SPAS-12, MP5, M4, Sniper, Minigun, Paraquedas) aplicado!");
  };

  return (
    <div className="flex h-full flex-col bg-zinc-950 text-zinc-100 select-none">
      {/* Top Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/80 px-4 py-2">
        <div className="flex items-center gap-2.5 min-w-0">
          <HardDrive className="h-5 w-5 text-amber-400 shrink-0" />
          <span className="text-sm font-bold text-zinc-100 shrink-0">
            Editor de Savegame (GTA SA)
          </span>
          <span
            title={savesDir}
            className="truncate max-w-md rounded bg-zinc-950 border border-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-400"
          >
            {savesDir || "Documents\\GTA San Andreas User Files"}
          </span>
          {isDirty && (
            <span className="rounded bg-amber-500/20 border border-amber-500/40 px-2 py-0.5 text-[11px] font-semibold text-amber-300 animate-pulse">
              Modificado
            </span>
          )}
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => void handlePickFolder()}
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-700"
          >
            <FolderOpen className="h-3.5 w-3.5" />
            Trocar Pasta
          </button>

          <button
            onClick={() => void refreshList()}
            disabled={loading}
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-700 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Atualizar
          </button>

          <label className="flex items-center gap-1.5 text-[11px] text-zinc-400 px-1 cursor-pointer">
            <input
              type="checkbox"
              checked={autoBackup}
              onChange={(e) => setAutoBackup(e.target.checked)}
              className="accent-emerald-500"
            />
            Auto-Backup
          </label>

          {isDirty && saveData && (
            <button
              onClick={() => setSaveData(JSON.parse(initialJson))}
              className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-700"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Desfazer
            </button>
          )}

          <button
            onClick={() => void handleSave()}
            disabled={!saveData || !isDirty || saving}
            className="flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-600/20 px-3 py-1 text-xs font-semibold text-emerald-200 hover:bg-emerald-600/30 disabled:opacity-40"
          >
            <Save className="h-3.5 w-3.5" />
            {saving ? "Salvando..." : "Salvar Savegame"}
          </button>
        </div>
      </div>

      {/* Main Split: Left Saves List | Right Editor */}
      <div className="flex min-h-0 flex-1">
        {/* LEFT SIDEBAR: Saves List */}
        <div className="flex w-80 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/40">
          <div className="flex items-center justify-between border-b border-zinc-800 px-3 py-2">
            <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
              Saves Encontrados ({saves.length})
            </span>
            <span className="text-[10px] font-mono text-zinc-500">GTASAsf1–8.b</span>
          </div>

          <div className="flex-1 overflow-y-auto divide-y divide-zinc-800/40">
            {!dirExists ? (
              <div className="p-4 text-center text-xs text-zinc-500 space-y-2">
                <p>Pasta padrão de saves não encontrada.</p>
                <button
                  onClick={() => void handlePickFolder()}
                  className="rounded bg-amber-500/20 border border-amber-500/40 px-3 py-1.5 text-amber-300 font-semibold"
                >
                  Escolher pasta manualmente
                </button>
              </div>
            ) : saves.length === 0 ? (
              <div className="p-5 text-center text-xs text-zinc-500">
                Nenhum arquivo <code>.b</code> de GTA San Andreas encontrado nesta pasta.
              </div>
            ) : (
              saves.map((s) => {
                const isSel = s.file_path === selectedPath;
                return (
                  <button
                    key={s.file_path}
                    onClick={() => setSelectedPath(s.file_path)}
                    className={`flex w-full flex-col gap-1 px-3 py-2.5 text-left transition ${
                      isSel
                        ? "bg-amber-500/15 border-l-2 border-amber-400"
                        : "hover:bg-zinc-800/40"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5 min-w-0">
                        <span className="rounded bg-zinc-800 px-1.5 py-0.5 font-mono text-[10px] font-bold text-amber-300 border border-zinc-700 shrink-0">
                          {s.slot_number ? `SLOT ${s.slot_number}` : s.file_name}
                        </span>
                        <span className="truncate text-xs font-semibold text-zinc-100">
                          {s.save_name || "(Sem título)"}
                        </span>
                      </div>
                      {s.checksum_valid ? (
                        <CheckCircle2
                          className="h-3.5 w-3.5 text-emerald-400 shrink-0"
                          aria-label="Checksum válido"
                        />
                      ) : (
                        <ShieldAlert
                          className="h-3.5 w-3.5 text-red-400 shrink-0"
                          aria-label="Checksum inválido"
                        />
                      )}
                    </div>

                    <div className="flex items-center justify-between text-[11px] text-zinc-400">
                      <span className="font-mono text-emerald-400 font-semibold">
                        ${s.money.toLocaleString(uiLocale())}
                      </span>
                      <span>
                        {s.progress_pct.toFixed(1)}% ·{" "}
                        {String(s.game_hour).padStart(2, "0")}:
                        {String(s.game_minute).padStart(2, "0")}
                      </span>
                    </div>

                    <div className="flex items-center justify-between text-[10px] text-zinc-500">
                      <span>{formatDate(s.modified_epoch_secs)}</span>
                      <div className="flex items-center gap-1">
                        {s.cheated && (
                          <span className="rounded bg-red-500/15 border border-red-500/30 px-1 text-[9px] text-red-300">
                            Cheated
                          </span>
                        )}
                        {s.backup_count > 0 && (
                          <span className="rounded bg-sky-500/15 border border-sky-500/30 px-1 text-[9px] text-sky-300">
                            {s.backup_count} bkp
                          </span>
                        )}
                      </div>
                    </div>
                  </button>
                );
              })
            )}
          </div>
        </div>

        {/* RIGHT PANEL: Save Editor */}
        <div className="flex min-w-0 flex-1 flex-col bg-zinc-950">
          {!saveData ? (
            <div className="flex flex-1 flex-col items-center justify-center text-zinc-500 gap-2">
              <HardDrive className="h-10 w-10 opacity-30" />
              <p className="text-xs">Selecione um savegame à esquerda para editar.</p>
            </div>
          ) : (
            <>
              {/* Save Summary Banner + Sub-Tabs */}
              <div className="border-b border-zinc-800 bg-zinc-900/50 px-5 py-3 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2">
                      <h2 className="text-base font-bold text-zinc-100">
                        {saveData.save_name || saveData.file_name}
                      </h2>
                      <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-amber-300 border border-zinc-700">
                        {saveData.file_name}
                      </span>
                      <span className="rounded bg-zinc-800/80 px-2 py-0.5 text-[10px] text-zinc-400">
                        {saveData.version_label}
                      </span>
                    </div>
                    <p className="text-[11px] text-zinc-500 mt-0.5">
                      {saveData.block_count} blocos · {(saveData.file_size / 1024).toFixed(1)} KB ·
                      Checksum: {saveData.checksum_valid ? "✅ Válido" : "⚠️ Inválido (será corrigido ao salvar)"}
                    </p>
                  </div>

                  <button
                    onClick={() => void handleCreateManualBackup()}
                    className="flex items-center gap-1.5 rounded-lg border border-sky-500/40 bg-sky-500/15 px-3 py-1.5 text-xs font-semibold text-sky-200 hover:bg-sky-500/25"
                  >
                    <ArchiveRestore className="h-3.5 w-3.5" />
                    Fazer Backup Agora
                  </button>
                </div>

                {/* Sub-tabs */}
                <div className="flex flex-wrap gap-1.5">
                  {(
                    [
                      ["general", "Geral & Mundo", Clock],
                      ["player", "Jogador & Teleporte", User],
                      ["clothes", "Roupas & Visual 3D", Shirt],
                      ["weapons", "Armas (13 Slots)", Crosshair],
                      ["stats", "Stats & Namoradas", BarChart3],
                      ["garages", `Garagens (${saveData.garage_cars.length})`, Car],
                      ["gangs", "Territórios de Gangues", Swords],
                      ["advanced", "Avançado (12 Blocos)", Wrench],
                      ["completion", "Guia 100% & Mapa", Trophy],
                      ["backups", `Backups (${backups.length})`, ArchiveRestore],
                    ] as const
                  ).map(([id, label, Icon]) => (
                    <button
                      key={id}
                      onClick={() => setActiveSubTab(id)}
                      className={`flex items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-semibold transition ${
                        activeSubTab === id
                          ? "border-amber-400 bg-amber-500/20 text-amber-200"
                          : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      <Icon className="h-3.5 w-3.5" />
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              {/* Sub-tab Body */}
              <div className="flex-1 overflow-y-auto p-5">
                <div className="mx-auto max-w-4xl space-y-5">
                  {/* 1. GENERAL & WORLD */}
                  {activeSubTab === "general" && (
                    <div className="grid gap-4 md:grid-cols-2">
                      <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-3">
                        <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                          Identidade & Relógio
                        </h3>
                        <div>
                          <label className="block text-[11px] text-zinc-400 mb-1">
                            Nome do Save (exibido no menu Load Game)
                          </label>
                          <input
                            type="text"
                            maxLength={90}
                            value={saveData.save_name}
                            onChange={(e) => updateField("save_name", e.target.value)}
                            className="w-full rounded border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-sm text-zinc-100 focus:border-amber-500 focus:outline-none"
                          />
                        </div>

                        <div className="grid grid-cols-3 gap-2">
                          <div>
                            <label className="block text-[11px] text-zinc-400 mb-1">Hora</label>
                            <input
                              type="number"
                              min={0}
                              max={23}
                              value={saveData.game_hour}
                              onChange={(e) =>
                                updateField("game_hour", Math.max(0, Math.min(23, +e.target.value || 0)))
                              }
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100"
                            />
                          </div>
                          <div>
                            <label className="block text-[11px] text-zinc-400 mb-1">Minuto</label>
                            <input
                              type="number"
                              min={0}
                              max={59}
                              value={saveData.game_minute}
                              onChange={(e) =>
                                updateField("game_minute", Math.max(0, Math.min(59, +e.target.value || 0)))
                              }
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100"
                            />
                          </div>
                          <div>
                            <label className="block text-[11px] text-zinc-400 mb-1">Dia</label>
                            <select
                              value={saveData.game_weekday}
                              onChange={(e) => updateField("game_weekday", +e.target.value)}
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100"
                            >
                              {WEEKDAYS.map((d, idx) => (
                                <option key={d} value={idx}>
                                  {d}
                                </option>
                              ))}
                            </select>
                          </div>
                        </div>

                        <div>
                          <label className="block text-[11px] text-zinc-400 mb-1">
                            Nível Máximo de Procurado (0–6 estrelas)
                          </label>
                          <input
                            type="range"
                            min={0}
                            max={6}
                            value={saveData.max_wanted_level}
                            onChange={(e) => updateField("max_wanted_level", +e.target.value)}
                            className="w-full accent-amber-400"
                          />
                          <div className="text-right font-mono text-xs text-amber-300">
                            {saveData.max_wanted_level} estrelas
                          </div>
                        </div>

                        <div>
                          <label className="block text-[11px] text-zinc-400 mb-1">
                            Versão do Savegame (Conversor v1.00 ↔ v2.00)
                          </label>
                          <select
                            value={saveData.version_id}
                            onChange={(e) => {
                              const vid = Number(e.target.value);
                              const found = SAVE_VERSION_OPTIONS.find((v) => v.id === vid);
                              updateField("version_id", vid);
                              updateField(
                                "version_label",
                                found?.label ?? `0x${vid.toString(16).toUpperCase()}`
                              );
                            }}
                            className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 focus:border-amber-500 focus:outline-none"
                          >
                            {SAVE_VERSION_OPTIONS.map((v) => (
                              <option key={v.id} value={v.id}>
                                {v.label}
                              </option>
                            ))}
                          </select>
                        </div>
                      </div>

                      <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-2.5">
                        <h3 className="text-xs font-bold uppercase tracking-wider text-amber-400">
                          Flags do Mundo (Block 0)
                        </h3>
                        {(
                          [
                            ["cheated", "Flag de Trapaça (Cheated) — desmarque para limpar!"],
                            ["taxi_nitro", "Bônus de Táxi (Nitro e Pulo Hidráulico em Táxis)"],
                            ["pimp_bonus", "Bônus de Cafetão (Prostitutas pagam ao CJ)"],
                            ["lose_stuff_wasted", "Perder armas ao morrer (Wasted)"],
                            ["lose_stuff_busted", "Perder armas ao ser preso (Busted)"],
                          ] as const
                        ).map(([key, label]) => (
                          <label
                            key={key}
                            className="flex items-center gap-2.5 rounded-lg border border-zinc-800/80 bg-zinc-950/60 px-3 py-2 text-xs text-zinc-200 cursor-pointer hover:border-zinc-700"
                          >
                            <input
                              type="checkbox"
                              checked={saveData[key]}
                              onChange={(e) => updateField(key, e.target.checked)}
                              className="accent-amber-400"
                            />
                            <span>{label}</span>
                          </label>
                        ))}
                      </div>

                      <div className="md:col-span-2 rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-3">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <h3 className="text-xs font-bold uppercase tracking-wider text-sky-400 flex items-center gap-1.5">
                            <CloudSun className="h-3.5 w-3.5" />
                            Clima do Mundo (Block 0)
                          </h3>
                          <div className="flex flex-wrap gap-1.5">
                            {(
                              [
                                ["☀️ Sol (LA)", 0],
                                ["🌧️ Chuva", 8],
                                ["🌫️ Neblina", 9],
                                ["🏜️ Tempestade", 19],
                              ] as const
                            ).map(([label, wid]) => (
                              <button
                                key={wid}
                                type="button"
                                onClick={() => {
                                  updateField("old_weather", wid);
                                  updateField("new_weather", wid);
                                }}
                                className="rounded border border-sky-500/30 bg-sky-500/10 px-2 py-0.5 text-[10px] font-semibold text-sky-200 hover:bg-sky-500/20"
                              >
                                {label}
                              </button>
                            ))}
                          </div>
                        </div>

                        <div className="grid gap-3 md:grid-cols-3">
                          <div>
                            <label className="block text-[11px] text-zinc-400 mb-1">
                              Clima Atual (OldWeatherType)
                            </label>
                            <select
                              value={saveData.old_weather ?? 0}
                              onChange={(e) => updateField("old_weather", +e.target.value)}
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 focus:border-sky-500 focus:outline-none"
                            >
                              {WEATHER_OPTIONS.map((w) => (
                                <option key={w.id} value={w.id}>
                                  {w.label}
                                </option>
                              ))}
                            </select>
                          </div>

                          <div>
                            <label className="block text-[11px] text-zinc-400 mb-1">
                              Próximo Clima (NewWeatherType)
                            </label>
                            <select
                              value={saveData.new_weather ?? 0}
                              onChange={(e) => updateField("new_weather", +e.target.value)}
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 focus:border-sky-500 focus:outline-none"
                            >
                              {WEATHER_OPTIONS.map((w) => (
                                <option key={w.id} value={w.id}>
                                  {w.label}
                                </option>
                              ))}
                            </select>
                          </div>

                          <div>
                            <label className="block text-[11px] text-zinc-400 mb-1">
                              Clima Forçado (ForcedWeatherType)
                            </label>
                            <select
                              value={saveData.forced_weather ?? -1}
                              onChange={(e) => updateField("forced_weather", +e.target.value)}
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 focus:border-sky-500 focus:outline-none"
                            >
                              <option value={-1}>-1 — Automático (ciclo normal)</option>
                              {WEATHER_OPTIONS.map((w) => (
                                <option key={w.id} value={w.id}>
                                  {w.label}
                                </option>
                              ))}
                            </select>
                          </div>
                        </div>

                        <p className="text-[11px] text-zinc-500">
                          Dica: o jogo faz transição gradual do <strong>Clima Atual</strong> para o{" "}
                          <strong>Próximo Clima</strong>. Se quiser travar o clima permanentemente ao
                          carregar o save, defina também o <strong>Clima Forçado</strong>.
                        </p>
                      </div>
                    </div>
                  )}

                  {/* 2. PLAYER & TELEPORT */}
                  {activeSubTab === "player" && (
                    <div className="grid gap-4 md:grid-cols-2">
                      <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-3">
                        <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400 flex items-center gap-1.5">
                          <DollarSign className="h-3.5 w-3.5" />
                          Dinheiro, Vida & Colete
                        </h3>

                        <div>
                          <label className="block text-[11px] text-zinc-400 mb-1">
                            Dinheiro ($)
                          </label>
                          <div className="flex gap-2">
                            <input
                              type="number"
                              value={saveData.money}
                              onChange={(e) => {
                                const val = parseInt(e.target.value, 10) || 0;
                                updateField("money", val);
                                updateField("money_on_screen", val);
                              }}
                              className="flex-1 rounded border border-zinc-700 bg-zinc-950 px-3 py-1.5 font-mono text-sm font-bold text-emerald-400"
                            />
                            <button
                              onClick={() => {
                                updateField("money", 999999999);
                                updateField("money_on_screen", 999999999);
                              }}
                              className="rounded border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 text-xs font-semibold text-emerald-300 hover:bg-emerald-500/25"
                            >
                              MAX ($999M)
                            </button>
                          </div>
                        </div>

                        <div className="grid grid-cols-2 gap-3">
                          <div>
                            <label className="block text-[11px] text-zinc-400 mb-1 flex items-center gap-1">
                              <Heart className="h-3 w-3 text-red-400" /> Vida Atual
                            </label>
                            <input
                              type="number"
                              min={1}
                              max={255}
                              value={Math.round(saveData.health)}
                              onChange={(e) => updateField("health", +e.target.value || 100)}
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100"
                            />
                          </div>
                          <div>
                            <label className="block text-[11px] text-zinc-400 mb-1 flex items-center gap-1">
                              <Shield className="h-3 w-3 text-sky-400" /> Colete Atual
                            </label>
                            <input
                              type="number"
                              min={0}
                              max={255}
                              value={Math.round(saveData.armor)}
                              onChange={(e) => updateField("armor", +e.target.value || 0)}
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100"
                            />
                          </div>
                        </div>

                        <div>
                          <label className="block text-[11px] text-zinc-400 mb-1">
                            🥊 Estilo de Luta do CJ (Block 2 — m_nFightingStyle)
                          </label>
                          <select
                            value={saveData.fighting_style ?? 15}
                            onChange={(e) => {
                              updateField("fighting_style", Number(e.target.value));
                              updateField("allowed_attack_moves", 0x0f);
                            }}
                            className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 focus:border-amber-500 focus:outline-none"
                          >
                            {FIGHTING_STYLES.map((st) => (
                              <option key={st.id} value={st.id}>
                                {st.label}
                              </option>
                            ))}
                          </select>
                        </div>

                        <h4 className="pt-2 text-[11px] font-bold uppercase text-zinc-400">
                          Bônus Permanentes do Jogador (Block 15)
                        </h4>
                        <div className="space-y-1.5">
                          {(
                            [
                              ["infinite_run", "Corrida Infinita (Infinite Run)"],
                              ["fast_reload", "Recarga Instantânea (Fast Reload)"],
                              ["fireproof", "À Prova de Fogo (Bônus Bombeiro)"],
                              ["free_wasted_once", "Não perder armas ao morrer (1x)"],
                              ["free_busted_once", "Não perder armas ao ser preso (1x)"],
                              ["enable_driveby", "Habilitar Drive-By"],
                            ] as const
                          ).map(([key, label]) => (
                            <label
                              key={key}
                              className="flex items-center gap-2 rounded border border-zinc-800 bg-zinc-950/60 px-2.5 py-1.5 text-xs text-zinc-200 cursor-pointer"
                            >
                              <input
                                type="checkbox"
                                checked={saveData[key]}
                                onChange={(e) => updateField(key, e.target.checked)}
                                className="accent-emerald-400"
                              />
                              <span>{label}</span>
                            </label>
                          ))}
                        </div>
                      </div>

                      <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-3">
                        <h3 className="text-xs font-bold uppercase tracking-wider text-sky-400 flex items-center gap-1.5">
                          <MapPin className="h-3.5 w-3.5" />
                          Coordenadas & Teleporte Rápido
                        </h3>
                        <div className="grid grid-cols-3 gap-2">
                          {(
                            [
                              ["pos_x", "X"],
                              ["pos_y", "Y"],
                              ["pos_z", "Z"],
                            ] as const
                          ).map(([k, lbl]) => (
                            <div key={k}>
                              <label className="block text-[11px] text-zinc-400 mb-1">{lbl}</label>
                              <input
                                type="number"
                                step={0.5}
                                value={Number(saveData[k].toFixed(2))}
                                onChange={(e) => updateField(k, parseFloat(e.target.value) || 0)}
                                className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1.5 font-mono text-xs text-zinc-100"
                              />
                            </div>
                          ))}
                        </div>

                        {/* Safehouse Selector */}
                        <div className="rounded-lg border border-amber-500/30 bg-amber-500/5 p-3 space-y-2">
                          <div className="flex items-center justify-between gap-2">
                            <span className="text-[11px] font-bold text-amber-300 flex items-center gap-1.5">
                              <Home className="h-3.5 w-3.5" />
                              Escolher Casa / Safehouse onde o CJ nasce
                            </span>
                            <span className="font-mono text-[10px] text-zinc-400">
                              Interior: {saveData.interior_id ?? 0}
                              {(saveData.interior_id ?? 0) === 0 ? " (Exterior)" : " (Dentro)"}
                            </span>
                          </div>
                          {(() => {
                            let nearest = SAFEHOUSE_SPAWNS[0]!;
                            let bestD = Infinity;
                            for (const sh of SAFEHOUSE_SPAWNS) {
                              const d = safehouseDistance(sh, saveData);
                              if (d < bestD) {
                                bestD = d;
                                nearest = sh;
                              }
                            }
                            const cities = Array.from(new Set(SAFEHOUSE_SPAWNS.map((s) => s.city)));
                            const previewHouse =
                              SAFEHOUSE_SPAWNS.find((s) => s.id === previewSafehouseId) ?? nearest;
                            return (
                              <>
                                <select
                                  value={previewHouse.id}
                                  onChange={(e) => {
                                    const chosen = SAFEHOUSE_SPAWNS.find((s) => s.id === e.target.value);
                                    if (!chosen) return;
                                    setPreviewSafehouseId(chosen.id);
                                    setSaveData((prev) =>
                                      prev
                                        ? {
                                            ...prev,
                                            pos_x: chosen.spawn.x,
                                            pos_y: chosen.spawn.y,
                                            pos_z: chosen.spawn.z,
                                            interior_id: chosen.spawn.interior,
                                          }
                                        : prev
                                    );
                                    notify(
                                      "ok",
                                      `CJ movido para o disquete de save de "${chosen.name}", dentro do interior. Clique em "Salvar Savegame"!`
                                    );
                                  }}
                                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-amber-200"
                                >
                                  {cities.map((city) => (
                                    <optgroup key={city} label={city}>
                                      {SAFEHOUSE_SPAWNS.filter((s) => s.city === city).map((sh) => (
                                        <option key={sh.id} value={sh.id}>
                                          {sh.name}{bestD < 120 && sh.id === nearest.id ? " ★ (Atual)" : ""}
                                        </option>
                                      ))}
                                    </optgroup>
                                  ))}
                                </select>
                                <SaveSafehousePreview3D
                                  modelName={previewHouse.model}
                                  txdName={previewHouse.txd}
                                  houseName={previewHouse.name}
                                  city={previewHouse.city}
                                  parts={previewHouse.parts}
                                  anchor={[previewHouse.x, previewHouse.y, previewHouse.z]}
                                />
                                <p className="text-[10px] text-zinc-500">
                                  Ao escolher uma casa, o modelo 3D é exibido acima e o editor coloca o CJ no disquete de save dentro do interior da casa, com o Interior certo.
                                </p>
                              </>
                            );
                          })()}
                        </div>

                        <div className="space-y-1.5 pt-2">
                          <div className="text-[11px] font-semibold text-zinc-400">
                            Teleportar CJ com 1 clique:
                          </div>
                          <div className="grid gap-1.5">
                            {TELEPORT_PRESETS.map((tp) => (
                              <button
                                key={tp.label}
                                onClick={() => {
                                  setSaveData((prev) =>
                                    prev
                                      ? {
                                          ...prev,
                                          pos_x: tp.x,
                                          pos_y: tp.y,
                                          pos_z: tp.z,
                                          interior_id: 0,
                                        }
                                      : prev
                                  );
                                  notify("ok", `Coordenadas ajustadas para ${tp.label}!`);
                                }}
                                className="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-1.5 text-left text-xs text-zinc-200 hover:border-sky-500/50 hover:text-sky-200 transition"
                              >
                                <span>{tp.label}</span>
                                <span className="font-mono text-[10px] text-zinc-500">
                                  {tp.x.toFixed(0)}, {tp.y.toFixed(0)}
                                </span>
                              </button>
                            ))}
                          </div>
                        </div>
                      </div>
                    </div>
                  )}

                  {/* 3. WEAPONS (13 SLOTS) */}
                  {activeSubTab === "weapons" && (
                    <div className="space-y-3">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="text-xs text-zinc-400">
                          Edite os 13 slots de armas equipados no CJ (Block 2):
                        </span>
                        <button
                          onClick={applyFullWeaponKit}
                          className="flex items-center gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/15 px-3 py-1.5 text-xs font-semibold text-amber-200 hover:bg-amber-500/25"
                        >
                          <Sparkles className="h-3.5 w-3.5" />
                          Aplicar Kit Completo (9999 Munição)
                        </button>
                      </div>

                      <div className="grid gap-2 md:grid-cols-2">
                        {saveData.weapons.map((w) => {
                          const slotOptions = WEAPON_CATALOG.filter(
                            (wc) => wc.id === 0 || wc.slot === w.slot || wc.id === w.weapon_id
                          );
                          return (
                            <div
                              key={w.slot}
                              className="rounded-lg border border-zinc-800 bg-zinc-900/50 p-3 space-y-2"
                            >
                              <div className="text-[11px] font-bold text-amber-300">
                                {SLOT_LABELS[w.slot] ?? `Slot ${w.slot}`}
                              </div>
                              <div className="flex items-center gap-2">
                                <select
                                  value={w.weapon_id}
                                  onChange={(e) => {
                                    const newId = +e.target.value;
                                    setSaveData((prev) =>
                                      prev
                                        ? {
                                            ...prev,
                                            weapons: prev.weapons.map((item) =>
                                              item.slot === w.slot
                                                ? {
                                                    ...item,
                                                    weapon_id: newId,
                                                    total_ammo:
                                                      newId > 0 && item.total_ammo === 0
                                                        ? 500
                                                        : item.total_ammo,
                                                  }
                                                : item
                                            ),
                                          }
                                        : prev
                                    );
                                  }}
                                  className="flex-1 rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs text-zinc-100"
                                >
                                  {slotOptions.map((opt) => (
                                    <option key={opt.id} value={opt.id}>
                                      {opt.name}
                                    </option>
                                  ))}
                                </select>
                                <input
                                  type="number"
                                  min={0}
                                  max={99999}
                                  title="Munição Total"
                                  value={w.total_ammo}
                                  onChange={(e) => {
                                    const ammo = Math.max(0, +e.target.value || 0);
                                    setSaveData((prev) =>
                                      prev
                                        ? {
                                            ...prev,
                                            weapons: prev.weapons.map((item) =>
                                              item.slot === w.slot
                                                ? { ...item, total_ammo: ammo }
                                                : item
                                            ),
                                          }
                                        : prev
                                    );
                                  }}
                                  className="w-24 rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs text-emerald-300 text-right"
                                />
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    </div>
                  )}

                  {/* 4. STATS & GIRLFRIENDS + RAW STATS TABLE (stats.dat) */}
                  {activeSubTab === "stats" && (
                    <div className="space-y-4">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-1 rounded-lg border border-zinc-800 bg-zinc-900 p-1">
                          <button
                            type="button"
                            onClick={() => setStatsSubMode("main")}
                            className={`rounded-md px-3 py-1 text-xs font-semibold transition ${
                              statsSubMode === "main"
                                ? "bg-amber-500 text-zinc-950"
                                : "text-zinc-400 hover:text-zinc-200"
                            }`}
                          >
                            Sliders Principais & Namoradas
                          </button>
                          <button
                            type="button"
                            onClick={() => setStatsSubMode("raw")}
                            className={`rounded-md px-3 py-1 text-xs font-semibold transition ${
                              statsSubMode === "raw"
                                ? "bg-amber-500 text-zinc-950"
                                : "text-zinc-400 hover:text-zinc-200"
                            }`}
                          >
                            Todos os 300 Stats Brutos (stats.dat)
                          </button>
                        </div>

                        {statsSubMode === "main" && (
                          <div className="flex flex-wrap items-center gap-2">
                            <button
                              onClick={() => {
                                setSaveData((prev) =>
                                  prev
                                    ? {
                                        ...prev,
                                        stats: {
                                          ...prev.stats,
                                          stamina: 1000,
                                          muscle: 1000,
                                          fat: 0,
                                          max_health_stat: 1000,
                                      sex_appeal: 1000,
                                      respect: 1000,
                                      driving_skill: 1000,
                                      flying_skill: 1000,
                                      bike_skill: 1000,
                                      cycling_skill: 1000,
                                      lung_capacity: 1000,
                                    },
                                  }
                                : prev
                            );
                            notify("ok", "Atributos físicos e habilidades no MÁXIMO (1000)!");
                          }}
                          className="rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-3 py-1.5 text-xs font-semibold text-emerald-200 hover:bg-emerald-500/25"
                        >
                          ⚡ Máximo em Físico & Veículos
                        </button>
                        <button
                          onClick={() => {
                            setSaveData((prev) =>
                              prev
                                ? {
                                    ...prev,
                                    stats: {
                                      ...prev.stats,
                                      weapon_pistol: 1000,
                                      weapon_silenced: 1000,
                                      weapon_deagle: 1000,
                                      weapon_shotgun: 1000,
                                      weapon_sawnoff: 1000,
                                      weapon_spas12: 1000,
                                      weapon_uzi: 1000,
                                      weapon_mp5: 1000,
                                      weapon_ak47: 1000,
                                      weapon_m4: 1000,
                                      weapon_rifle: 1000,
                                    },
                                  }
                                : prev
                            );
                            notify("ok", "Nível HITMAN (1000) em todas as armas!");
                          }}
                          className="rounded-lg border border-amber-500/40 bg-amber-500/15 px-3 py-1.5 text-xs font-semibold text-amber-200 hover:bg-amber-500/25"
                        >
                          🎯 Hitman (1000) em Todas as Armas
                        </button>
                          </div>
                        )}
                      </div>

                      {statsSubMode === "raw" ? (
                        <SaveRawStatsView
                          data={saveData}
                          initialData={initialSaveParsed}
                          onChangeRawStat={(kind, statId, value, namedKey) => {
                            setSaveData((prev) => {
                              if (!prev) return prev;
                              const nextFloats = [...(prev.raw_float_stats ?? [])];
                              const nextInts = [...(prev.raw_int_stats ?? [])];
                              if (kind === "float") {
                                while (nextFloats.length < 82) nextFloats.push(0);
                                nextFloats[statId] = value;
                              } else {
                                while (nextInts.length < 218) nextInts.push(0);
                                nextInts[statId - 120] = Math.trunc(value);
                              }
                              const nextStats = namedKey
                                ? { ...prev.stats, [namedKey]: value }
                                : prev.stats;
                              return {
                                ...prev,
                                stats: nextStats,
                                raw_float_stats: nextFloats,
                                raw_int_stats: nextInts,
                              };
                            });
                          }}
                        />
                      ) : (
                        <div className="grid gap-4 md:grid-cols-2">
                        <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-2.5">
                          <h3 className="text-xs font-bold uppercase text-amber-400">
                            Físico & Veículos
                          </h3>
                          {(
                            [
                              ["muscle", "Músculo", 1000],
                              ["fat", "Gordura", 1000],
                              ["stamina", "Stamina / Fôlego", 1000],
                              ["max_health_stat", "Vida Máxima", 1000],
                              ["respect", "Respeito", 1000],
                              ["sex_appeal", "Sex Appeal", 1000],
                              ["driving_skill", "Habilidade Direção", 1000],
                              ["flying_skill", "Habilidade Voo", 1000],
                              ["bike_skill", "Habilidade Moto", 1000],
                              ["cycling_skill", "Habilidade Bicicleta", 1000],
                              ["lung_capacity", "Capacidade Pulmonar", 1000],
                            ] as const
                          ).map(([key, label, max]) => (
                            <div key={key} className="space-y-0.5">
                              <div className="flex justify-between text-xs">
                                <span className="text-zinc-300">{label}</span>
                                <span className="font-mono text-amber-300">
                                  {Math.round(saveData.stats[key])}
                                </span>
                              </div>
                              <input
                                type="range"
                                min={0}
                                max={max}
                                value={Math.round(saveData.stats[key])}
                                onChange={(e) => updateStat(key, +e.target.value)}
                                className="w-full accent-amber-400"
                              />
                            </div>
                          ))}
                        </div>

                        <div className="space-y-4">
                          <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-2">
                            <h3 className="text-xs font-bold uppercase text-amber-400">
                              Habilidades com Armas (0–1000)
                            </h3>
                            {(
                              [
                                ["weapon_pistol", "Pistola 9mm"],
                                ["weapon_silenced", "Pistola Silenciada"],
                                ["weapon_deagle", "Desert Eagle"],
                                ["weapon_shotgun", "Shotgun"],
                                ["weapon_sawnoff", "Sawn-Off"],
                                ["weapon_spas12", "SPAS-12"],
                                ["weapon_uzi", "Micro Uzi / Tec-9"],
                                ["weapon_mp5", "MP5"],
                                ["weapon_ak47", "AK-47"],
                                ["weapon_m4", "M4"],
                                ["weapon_rifle", "Rifle / Sniper"],
                              ] as const
                            ).map(([key, label]) => (
                              <div key={key} className="flex items-center gap-2 text-xs">
                                <span className="w-32 text-zinc-300 truncate">{label}</span>
                                <input
                                  type="range"
                                  min={0}
                                  max={1000}
                                  value={Math.round(saveData.stats[key])}
                                  onChange={(e) => updateStat(key, +e.target.value)}
                                  className="flex-1 accent-emerald-400"
                                />
                                <span className="w-10 text-right font-mono text-emerald-300">
                                  {Math.round(saveData.stats[key])}
                                </span>
                              </div>
                            ))}
                          </div>

                          <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-2">
                            <h3 className="text-xs font-bold uppercase text-pink-400">
                              Namoradas (0–100%)
                            </h3>
                            {(
                              [
                                ["gf_denise", "Denise Robinson"],
                                ["gf_michelle", "Michelle Cannes"],
                                ["gf_helena", "Helena Wankstein"],
                                ["gf_barbara", "Barbara Schternvart"],
                                ["gf_katie", "Katie Zhan"],
                                ["gf_millie", "Millie Perkins"],
                              ] as const
                            ).map(([key, label]) => (
                              <div key={key} className="flex items-center gap-2 text-xs">
                                <span className="w-36 text-zinc-300 truncate">{label}</span>
                                <input
                                  type="range"
                                  min={0}
                                  max={100}
                                  value={saveData.stats[key]}
                                  onChange={(e) => updateStat(key, +e.target.value)}
                                  className="flex-1 accent-pink-400"
                                />
                                <span className="w-10 text-right font-mono text-pink-300">
                                  {saveData.stats[key]}%
                                </span>
                              </div>
                            ))}
                          </div>
                        </div>
                      </div>
                      )}
                    </div>
                  )}

                  {/* 5. GARAGES (BLOCK 3) WITH 3D VEHICLE PREVIEW, CREATE/DELETE, PAINTJOB & 15 MOD SLOTS */}
                  {activeSubTab === "garages" && (
                    <div className="space-y-4">
                      {/* Top Bar: Create new car in any empty garage slot */}
                      <div className="rounded-xl border border-zinc-800 bg-zinc-900/70 p-3 flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2 text-xs text-zinc-300">
                          <Car className="w-4 h-4 text-amber-400" />
                          <span className="font-semibold">
                            Adicionar veículo em vaga livre:
                          </span>
                        </div>
                        <div className="flex flex-wrap items-center gap-2">
                          <select
                            value={newCarGarageIdx}
                            onChange={(e) => setNewCarGarageIdx(Number(e.target.value))}
                            className="rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200"
                          >
                            {SAFEHOUSE_GARAGE_NAMES.map((gName, idx) => {
                              const used = saveData.garage_cars.filter(
                                (c) => c.garage_index === idx
                              ).length;
                              return (
                                <option key={gName} value={idx}>
                                  {gName} ({used}/4)
                                </option>
                              );
                            })}
                          </select>
                          <button
                            type="button"
                            onClick={() => {
                              const occupied = new Set(
                                saveData.garage_cars.map((c) => c.slot_index)
                              );
                              let freeSlot: number | null = null;
                              for (let s = 0; s < 4; s++) {
                                const candidate = garageSlotIndex(newCarGarageIdx, s);
                                if (!occupied.has(candidate)) {
                                  freeSlot = candidate;
                                  break;
                                }
                              }
                              if (freeSlot === null) {
                                notify(
                                  "err",
                                  `A garagem "${SAFEHOUSE_GARAGE_NAMES[newCarGarageIdx]}" já está lotada (4/4). Exclua um carro ou escolha outra garagem.`
                                );
                                return;
                              }
                              const newCar: SaveGarageCar = {
                                slot_index: freeSlot,
                                garage_index: newCarGarageIdx,
                                garage_name:
                                  SAFEHOUSE_GARAGE_NAMES[newCarGarageIdx] ??
                                  `Garagem #${newCarGarageIdx + 1}`,
                                pos_x: 0,
                                pos_y: 0,
                                pos_z: 0,
                                model_id: 411, // Infernus
                                handling_flags: 0,
                                flags: 0,
                                bulletproof: false,
                                fireproof: false,
                                explosion_proof: false,
                                collision_proof: false,
                                player_proof: false,
                                hydraulics: false,
                                mods: new Array(15).fill(65535),
                                color1: 0,
                                color2: 0,
                                color3: 0,
                                color4: 0,
                                radio: 5,
                                paintjob: 255, // 255 = sem paintjob
                                nitros: 0,
                              };
                              setSaveData((prev) =>
                                prev
                                  ? {
                                      ...prev,
                                      garage_cars: [...prev.garage_cars, newCar].sort(
                                        (a, b) => a.slot_index - b.slot_index
                                      ),
                                    }
                                  : prev
                              );
                              setSelectedGarageSlot(freeSlot);
                              notify(
                                "ok",
                                `Veículo criado em "${newCar.garage_name}" (Slot #${freeSlot + 1}). Escolha o modelo/tuning e clique em "Salvar Savegame"!`
                              );
                            }}
                            className="flex items-center gap-1.5 rounded-lg bg-emerald-600/25 border border-emerald-500/40 px-3 py-1.5 text-xs font-semibold text-emerald-200 hover:bg-emerald-600/35 transition"
                          >
                            <Plus className="w-3.5 h-3.5" /> Criar Carro na Vaga Livre
                          </button>
                        </div>
                      </div>

                      {saveData.garage_cars.length === 0 ? (
                        <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-6 text-center text-xs text-zinc-500">
                          Nenhum veículo guardado nas garagens deste savegame. Use o botão acima para criar um!
                        </div>
                      ) : (() => {
                        const activeCar =
                          saveData.garage_cars.find((c) => c.slot_index === selectedGarageSlot) ??
                          saveData.garage_cars[0]!;
                        const activeVehInfo = vehiclesById.get(activeCar.model_id);
                        const activeLabel = activeVehInfo
                          ? `${activeVehInfo.game_name || activeVehInfo.model_name} (ID ${activeCar.model_id})`
                          : `Veículo ID ${activeCar.model_id}`;
                        const activeModsCount = activeCar.mods.filter(
                          (m) => m >= 1000 && m <= 1193
                        ).length;

                        const setModSlot = (idx: number, val: number) => {
                          const nextMods = [...activeCar.mods];
                          while (nextMods.length < 15) nextMods.push(65535);
                          nextMods[idx] = val;
                          updateGarageCar(activeCar.slot_index, { mods: nextMods });
                        };

                        const addQuickMod = (modId: number) => {
                          const nextMods = [...activeCar.mods];
                          while (nextMods.length < 15) nextMods.push(65535);
                          if (nextMods.includes(modId)) return;
                          const emptyIdx = nextMods.findIndex((m) => m < 1000 || m > 1193);
                          if (emptyIdx === -1) {
                            notify("err", "Todos os 15 slots de peças de tuning já estão ocupados.");
                            return;
                          }
                          nextMods[emptyIdx] = modId;
                          updateGarageCar(activeCar.slot_index, { mods: nextMods });
                        };

                        return (
                          <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
                            {/* Left: Saved Garage Cars List with 3D Mini Thumbnails */}
                            <div className="lg:col-span-5 space-y-2 max-h-[680px] overflow-y-auto pr-1">
                              {saveData.garage_cars.map((car) => {
                                const info = vehiclesById.get(car.model_id);
                                const isSel = car.slot_index === activeCar.slot_index;
                                return (
                                  <button
                                    key={car.slot_index}
                                    type="button"
                                    onClick={() => setSelectedGarageSlot(car.slot_index)}
                                    className={`w-full text-left rounded-xl border p-2.5 flex items-center gap-3 transition ${
                                      isSel
                                        ? "border-amber-400/70 bg-amber-500/10 shadow"
                                        : "border-zinc-800 bg-zinc-900/50 hover:bg-zinc-800/50"
                                    }`}
                                  >
                                    <GarageCarMiniThumb
                                      modelName={info?.model_name ?? null}
                                      txdName={info?.txd_name ?? null}
                                    />
                                    <div className="min-w-0 flex-1">
                                      <div className="flex items-center justify-between gap-1">
                                        <span className="text-xs font-bold text-zinc-100 truncate">
                                          {info?.game_name || info?.model_name || `Model ID ${car.model_id}`}
                                        </span>
                                        <span className="rounded bg-zinc-800 px-1.5 py-0.5 font-mono text-[10px] text-amber-300 shrink-0">
                                          #{car.model_id}
                                        </span>
                                      </div>
                                      <div className="text-[11px] text-zinc-400 truncate">
                                        {car.garage_name} · Slot #{Math.floor(car.slot_index / 20) + 1}
                                      </div>
                                      <div className="text-[10px] text-zinc-500 flex items-center gap-2 mt-0.5">
                                        <span>Cores: {car.color1}/{car.color2}</span>
                                        {car.paintjob !== 255 && (
                                          <span className="text-amber-300">PJ {car.paintjob + 1}</span>
                                        )}
                                        {car.nitros > 0 && (
                                          <span className="text-sky-400">Nitro {car.nitros}x</span>
                                        )}
                                        {car.hydraulics && (
                                          <span className="text-purple-400">Hidráulica</span>
                                        )}
                                      </div>
                                    </div>
                                  </button>
                                );
                              })}
                            </div>

                            {/* Right: 3D Interactive Preview + Full Vehicle Editor */}
                            <div className="lg:col-span-7 space-y-3">
                              <SaveGarageCarPreview3D
                                modelName={activeVehInfo?.model_name ?? null}
                                txdName={activeVehInfo?.txd_name ?? null}
                                displayLabel={activeLabel}
                                color1={activeCar.color1}
                                color2={activeCar.color2}
                                color3={activeCar.color3}
                                color4={activeCar.color4}
                              />

                              <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-3">
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <Car className="h-4 w-4 text-amber-400" />
                                    <span className="text-sm font-bold text-zinc-100">
                                      {activeCar.garage_name}
                                    </span>
                                    <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[10px] text-zinc-400">
                                      Slot #{Math.floor(activeCar.slot_index / 20) + 1}
                                    </span>
                                  </div>
                                  <button
                                    type="button"
                                    onClick={() => {
                                      setSaveData((prev) =>
                                        prev
                                          ? {
                                              ...prev,
                                              garage_cars: prev.garage_cars.filter(
                                                (c) => c.slot_index !== activeCar.slot_index
                                              ),
                                            }
                                          : prev
                                      );
                                      notify(
                                        "ok",
                                        `Veículo removido da vaga #${Math.floor(activeCar.slot_index / 20) + 1} (${activeCar.garage_name}). Clique em "Salvar Savegame" para gravar!`
                                      );
                                    }}
                                    className="flex items-center gap-1 rounded-lg border border-red-500/40 bg-red-500/10 px-2.5 py-1 text-[11px] font-semibold text-red-300 hover:bg-red-500/20 transition"
                                  >
                                    <Trash2 className="w-3.5 h-3.5" /> Excluir Carro
                                  </button>
                                </div>

                                <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                                  {vehiclesList.length > 0 && (
                                    <div className="col-span-2 sm:col-span-3">
                                      <label className="block text-[10px] text-zinc-400 mb-0.5">
                                        Trocar Veículo (vehicles.ide)
                                      </label>
                                      <select
                                        value={activeCar.model_id}
                                        onChange={(e) =>
                                          updateGarageCar(activeCar.slot_index, {
                                            model_id: Math.max(400, Math.min(611, +e.target.value || 411)),
                                          })
                                        }
                                        className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs text-amber-200"
                                      >
                                        {vehiclesList.map((v) => (
                                          <option key={v.id} value={v.id}>
                                            {v.id} — {v.game_name || v.model_name} ({v.model_name})
                                          </option>
                                        ))}
                                      </select>
                                    </div>
                                  )}
                                  <div>
                                    <label className="block text-[10px] text-zinc-400 mb-0.5">
                                      Model ID (400–611)
                                    </label>
                                    <input
                                      type="number"
                                      min={400}
                                      max={611}
                                      value={activeCar.model_id}
                                      onChange={(e) =>
                                        updateGarageCar(activeCar.slot_index, {
                                          model_id: Math.max(400, Math.min(611, +e.target.value || 411)),
                                        })
                                      }
                                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs text-amber-300"
                                    />
                                  </div>
                                  <div>
                                    <label className="block text-[10px] text-zinc-400 mb-0.5">Cor 1</label>
                                    <input
                                      type="number"
                                      min={0}
                                      max={255}
                                      value={activeCar.color1}
                                      onChange={(e) =>
                                        updateGarageCar(activeCar.slot_index, { color1: +e.target.value || 0 })
                                      }
                                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs text-zinc-100"
                                    />
                                  </div>
                                  <div>
                                    <label className="block text-[10px] text-zinc-400 mb-0.5">Cor 2</label>
                                    <input
                                      type="number"
                                      min={0}
                                      max={255}
                                      value={activeCar.color2}
                                      onChange={(e) =>
                                        updateGarageCar(activeCar.slot_index, { color2: +e.target.value || 0 })
                                      }
                                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs text-zinc-100"
                                    />
                                  </div>
                                  <div>
                                    <label className="block text-[10px] text-zinc-400 mb-0.5">
                                      Paintjob
                                    </label>
                                    <select
                                      value={activeCar.paintjob <= 2 ? activeCar.paintjob : 255}
                                      onChange={(e) =>
                                        updateGarageCar(activeCar.slot_index, {
                                          paintjob: Number(e.target.value),
                                        })
                                      }
                                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-1 text-xs text-amber-200"
                                    >
                                      <option value={255}>Original</option>
                                      <option value={0}>Paintjob 1</option>
                                      <option value={1}>Paintjob 2</option>
                                      <option value={2}>Paintjob 3</option>
                                    </select>
                                  </div>
                                  <div>
                                    <label className="block text-[10px] text-zinc-400 mb-0.5">
                                      Nitro (0–10)
                                    </label>
                                    <input
                                      type="number"
                                      min={0}
                                      max={10}
                                      value={activeCar.nitros}
                                      onChange={(e) =>
                                        updateGarageCar(activeCar.slot_index, {
                                          nitros: Math.max(0, Math.min(10, +e.target.value || 0)),
                                        })
                                      }
                                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs text-sky-300"
                                    />
                                  </div>
                                  <div className="col-span-2 sm:col-span-4">
                                    <label className="block text-[10px] text-zinc-400 mb-0.5">Rádio</label>
                                    <select
                                      value={Math.min(activeCar.radio, RADIO_STATIONS.length - 1)}
                                      onChange={(e) =>
                                        updateGarageCar(activeCar.slot_index, { radio: +e.target.value })
                                      }
                                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-1.5 py-1 text-[11px] text-zinc-200"
                                    >
                                      {RADIO_STATIONS.map((r, i) => (
                                        <option key={r} value={i}>
                                          {r}
                                        </option>
                                      ))}
                                    </select>
                                  </div>
                                </div>

                                <div className="flex flex-wrap gap-2 pt-1">
                                  {(
                                    [
                                      ["bulletproof", "À Prova de Balas"],
                                      ["fireproof", "À Prova de Fogo"],
                                      ["explosion_proof", "À Prova de Explosão"],
                                      ["collision_proof", "À Prova de Colisão"],
                                      ["hydraulics", "Hidráulica"],
                                    ] as const
                                  ).map(([flagKey, lbl]) => (
                                    <label
                                      key={flagKey}
                                      className="inline-flex items-center gap-1.5 rounded border border-zinc-800 bg-zinc-950 px-2.5 py-1 text-[11px] text-zinc-300 cursor-pointer"
                                    >
                                      <input
                                        type="checkbox"
                                        checked={activeCar[flagKey]}
                                        onChange={(e) =>
                                          updateGarageCar(activeCar.slot_index, { [flagKey]: e.target.checked })
                                        }
                                        className="accent-amber-400"
                                      />
                                      <span>{lbl}</span>
                                    </label>
                                  ))}
                                </div>

                                {/* 15 Tuning Mods Slots (veh_mods.ide IDs 1000..1193, 65535 = empty) */}
                                <div className="pt-3 border-t border-zinc-800 space-y-2">
                                  <div className="flex flex-wrap items-center justify-between gap-2">
                                    <span className="text-[11px] font-bold text-sky-300 flex items-center gap-1.5">
                                      <Wrench className="w-3.5 h-3.5" />
                                      15 Slots de Peças de Tuning (mods: {activeModsCount}/15)
                                    </span>
                                    {activeModsCount > 0 && (
                                      <button
                                        type="button"
                                        onClick={() =>
                                          updateGarageCar(activeCar.slot_index, {
                                            mods: new Array(15).fill(65535),
                                          })
                                        }
                                        className="text-[10px] text-red-400 hover:text-red-300"
                                      >
                                        Limpar todas as peças
                                      </button>
                                    )}
                                  </div>

                                  <div className="flex flex-wrap gap-1">
                                    {(
                                      [
                                        [1010, "+ Nitro 10x"],
                                        [1087, "+ Hidráulica"],
                                        [1074, "+ Rodas Mega"],
                                        [1075, "+ Rodas Rimshine"],
                                        [1079, "+ Rodas Cutter"],
                                        [1081, "+ Rodas Grove"],
                                        [1082, "+ Rodas Import"],
                                        [1085, "+ Rodas Atomic"],
                                      ] as const
                                    ).map(([mid, lbl]) => (
                                      <button
                                        key={mid}
                                        type="button"
                                        onClick={() => addQuickMod(mid)}
                                        className="rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 text-[10px] text-zinc-300 hover:border-sky-500/50 hover:text-sky-200"
                                      >
                                        {lbl} ({mid})
                                      </button>
                                    ))}
                                  </div>

                                  <div className="grid grid-cols-3 sm:grid-cols-5 gap-1.5">
                                    {Array.from({ length: 15 }, (_, idx) => {
                                      const val = activeCar.mods[idx] ?? 65535;
                                      const isFilled = val >= 1000 && val <= 1193;
                                      return (
                                        <div
                                          key={idx}
                                          className={`flex items-center gap-1 rounded border px-1.5 py-1 ${
                                            isFilled
                                              ? "border-sky-500/40 bg-sky-500/10"
                                              : "border-zinc-800 bg-zinc-950/60"
                                          }`}
                                        >
                                          <span className="text-[9px] font-mono text-zinc-500 w-4">
                                            {idx + 1}.
                                          </span>
                                          <input
                                            type="number"
                                            min={1000}
                                            max={1193}
                                            placeholder="—"
                                            value={isFilled ? val : ""}
                                            onChange={(e) => {
                                              const v = parseInt(e.target.value, 10);
                                              setModSlot(
                                                idx,
                                                Number.isFinite(v) && v >= 1000 && v <= 1193
                                                  ? v
                                                  : 65535
                                              );
                                            }}
                                            className="w-full bg-transparent font-mono text-[11px] text-zinc-100 focus:outline-none"
                                          />
                                          {isFilled && (
                                            <button
                                              type="button"
                                              onClick={() => setModSlot(idx, 65535)}
                                              className="text-zinc-500 hover:text-red-400 text-xs leading-none"
                                              title="Remover peça"
                                            >
                                              ×
                                            </button>
                                          )}
                                        </div>
                                      );
                                    })}
                                  </div>
                                </div>
                              </div>
                            </div>
                          </div>
                        );
                      })()}
                    </div>
                  )}

                  {/* 6. BACKUPS & CLONING */}
                  {activeSubTab === "backups" && (
                    <div className="space-y-4">
                      <div className="grid gap-4 md:grid-cols-2">
                        <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-2.5">
                          <h3 className="text-xs font-bold uppercase text-sky-400">
                            Criar Novo Backup Manual
                          </h3>
                          <div className="flex gap-2">
                            <input
                              type="text"
                              placeholder="Etiqueta opcional (ex: antes-end-of-line)"
                              value={backupLabel}
                              onChange={(e) => setBackupLabel(e.target.value)}
                              className="flex-1 rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100"
                            />
                            <button
                              onClick={() => void handleCreateManualBackup()}
                              className="rounded border border-sky-500/40 bg-sky-500/20 px-3 py-1.5 text-xs font-semibold text-sky-200 hover:bg-sky-500/30"
                            >
                              Criar Backup
                            </button>
                          </div>
                        </div>

                        <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-2.5">
                          <h3 className="text-xs font-bold uppercase text-purple-400">
                            Clonar Save para Outro Slot
                          </h3>
                          <div className="flex gap-2">
                            <select
                              value={cloneTargetSlot}
                              onChange={(e) => setCloneTargetSlot(+e.target.value)}
                              className="flex-1 rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100"
                            >
                              {[1, 2, 3, 4, 5, 6, 7, 8].map((slot) => (
                                <option key={slot} value={slot}>
                                  Slot {slot} (GTASAsf{slot}.b)
                                </option>
                              ))}
                            </select>
                            <button
                              onClick={() => void handleCloneSlot()}
                              className="flex items-center gap-1 rounded border border-purple-500/40 bg-purple-500/20 px-3 py-1.5 text-xs font-semibold text-purple-200 hover:bg-purple-500/30"
                            >
                              <Copy className="h-3.5 w-3.5" />
                              Clonar
                            </button>
                          </div>
                        </div>
                      </div>

                      <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 space-y-2.5">
                        <h3 className="text-xs font-bold uppercase text-zinc-400">
                          Histórico de Backups de {saveData.file_name} ({backups.length})
                        </h3>
                        {backups.length === 0 ? (
                          <p className="text-xs text-zinc-500 py-3">
                            Nenhum backup salvo ainda para este slot. Um backup automático é criado sempre que você salva com "Auto-Backup" ativo.
                          </p>
                        ) : (
                          <div className="divide-y divide-zinc-800/60">
                            {backups.map((bk) => (
                              <div
                                key={bk.backup_path}
                                className="flex flex-wrap items-center justify-between gap-2 py-2.5"
                              >
                                <div className="min-w-0">
                                  <div className="flex items-center gap-2">
                                    <span className="font-mono text-xs font-semibold text-zinc-200 truncate">
                                      {bk.backup_name}
                                    </span>
                                    {bk.label && (
                                      <span className="rounded bg-sky-500/15 border border-sky-500/30 px-1.5 py-0.2 text-[10px] text-sky-300">
                                        {bk.label}
                                      </span>
                                    )}
                                  </div>
                                  <div className="text-[11px] text-zinc-500">
                                    {bk.save_name} · ${bk.money.toLocaleString(uiLocale())} ·{" "}
                                    {formatDate(bk.created_epoch_secs)}
                                  </div>
                                </div>
                                <div className="flex items-center gap-1.5">
                                  <button
                                    onClick={() => void handleRestoreBackup(bk)}
                                    className="flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 text-xs font-semibold text-emerald-200 hover:bg-emerald-500/25"
                                  >
                                    <ArchiveRestore className="h-3.5 w-3.5" />
                                    Restaurar
                                  </button>
                                  <button
                                    onClick={() => void handleDeleteBackup(bk)}
                                    className="rounded border border-red-500/30 bg-red-500/10 p-1 text-red-300 hover:bg-red-500/20"
                                    title="Excluir backup"
                                  >
                                    <Trash2 className="h-3.5 w-3.5" />
                                  </button>
                                </div>
                              </div>
                            ))}
                          </div>
                        )}
                      </div>
                    </div>
                  )}

                  {/* SUB-TAB: CJ 3D WARDROBE, BARBERS & TATTOOS (BLOCK 2 CPedClothesDesc) */}
                  {activeSubTab === "clothes" && (
                    <SaveCjWardrobeView
                      data={saveData}
                      onUpdateClothes={(nextClothes) =>
                        setSaveData((prev) => (prev ? { ...prev, clothes: nextClothes } : prev))
                      }
                      notify={notify}
                    />
                  )}

                  {/* SUB-TAB: GANG TERRITORIES / ZONES (BLOCK 10) */}
                  {activeSubTab === "gangs" && (
                    <SaveGangZonesView
                      data={saveData}
                      onUpdateZones={(nextZones) =>
                        setSaveData((prev) => (prev ? { ...prev, gang_zones: nextZones } : prev))
                      }
                      notify={notify}
                    />
                  )}

                  {/* SUB-TAB: ADVANCED 12 BLOCKS (BEYOND RYOSUKE839) */}
                  {activeSubTab === "advanced" && (
                    <SaveAdvancedBlocksView
                      data={saveData}
                      vehicles={vehiclesList}
                      onPatchSave={(patch) =>
                        setSaveData((prev) => (prev ? { ...prev, ...patch } : prev))
                      }
                      onTeleportCj={(x, y, z, label) => {
                        setSaveData((prev) =>
                          prev ? { ...prev, pos_x: x, pos_y: y, pos_z: z, interior_id: 0 } : prev
                        );
                        notify(
                          "ok",
                          `CJ teleportado para ${label} (${x.toFixed(1)}, ${y.toFixed(1)}, ${z.toFixed(1)})! Clique em "Salvar Savegame".`
                        );
                      }}
                      notify={notify}
                    />
                  )}

                  {/* SUB-TAB: 100% COMPLETION GUIDE & INTERACTIVE RADAR MAP */}
                  {activeSubTab === "completion" && (
                    <SaveCompletionGuideView
                      data={saveData}
                      onTeleportCj={(x, y, z) => {
                        setSaveData((prev) =>
                          prev
                            ? {
                                ...prev,
                                pos_x: Number(x.toFixed(2)),
                                pos_y: Number(y.toFixed(2)),
                                pos_z: z !== undefined ? Number(z.toFixed(2)) : prev.pos_z,
                                interior_id: 0,
                              }
                            : prev
                        );
                        notify(
                          "ok",
                          `Posição do CJ atualizada para X=${x.toFixed(1)}, Y=${y.toFixed(1)}${
                            z !== undefined ? `, Z=${z.toFixed(1)}` : ""
                          } (Interior=0). Clique em "Salvar Savegame" para gravar!`
                        );
                      }}
                      onToggleTag={(block20Index) => {
                        setSaveData((prev) => {
                          if (!prev?.completion) return prev;
                          const nextTags = [...prev.completion.tags_sprayed];
                          while (nextTags.length < 100) nextTags.push(false);
                          nextTags[block20Index] = !nextTags[block20Index];
                          const tagsCount = nextTags.filter(Boolean).length;
                          return {
                            ...prev,
                            completion: {
                              ...prev.completion,
                              tags_sprayed: nextTags,
                              tags_count: tagsCount,
                            },
                          };
                        });
                      }}
                      onTogglePickup={(pickupIndex) => {
                        setSaveData((prev) => {
                          if (!prev?.completion) return prev;
                          const nextCols = prev.completion.collectibles.map((c) =>
                            c.index === pickupIndex ? { ...c, collected: !c.collected } : c
                          );
                          return {
                            ...prev,
                            completion: {
                              ...prev.completion,
                              collectibles: nextCols,
                            },
                          };
                        });
                      }}
                    />
                  )}
                </div>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
