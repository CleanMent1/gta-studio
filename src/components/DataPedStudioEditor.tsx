import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import {
  AlertTriangle,
  Brain,
  Car,
  Check,
  Compass,
  Copy,
  Crosshair,
  Flame,
  Footprints,
  Ghost,
  Headphones,
  Heart,
  HeartHandshake,
  Loader2,
  Package,
  Play,
  Plus,
  Radio,
  RefreshCw,
  Save,
  Scale,
  Search,
  Shield,
  ShieldAlert,
  Shuffle,
  SkipForward,
  Skull,
  Sparkles,
  Square,
  Swords,
  Trash2,
  Undo2,
  User,
  Users,
  Volume2,
  Zap,
} from "lucide-react";
import { audioApi, type AudioSfxSound } from "../api/audioApi";
import {
  dataApi,
  type PedIdeEntry,
  type PedIdeFile,
  type PedRelationsFile,
  type PedStatEntry,
  type PedStatsFile,
  type PedVoiceInfo,
} from "../api/dataApi";
import type { ModLoaderSaveResult } from "../api/modloaderApi";
import type { GameCatalog } from "../types/catalog";
import type { ImgState } from "../types/img";
import { DataPedRelationsPanel } from "./DataPedRelationsPanel";
import {
  adaptiveThumbBgClass,
  isometricThumbRenderer,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

export type PedStudioSubTab = "general" | "stats" | "voices" | "relations";

interface DataPedStudioEditorProps {
  initialSubTab?: PedStudioSubTab;
  catalog: GameCatalog | null;
  img: ImgState | null;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

const PED_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

interface DriveFlagDef {
  bit: number;
  hex: string;
  label: string;
  code: string;
  hint: string;
}

const CARS_CAN_DRIVE_FLAGS: DriveFlagDef[] = [
  {
    bit: 0x0001,
    hex: "0001",
    label: "Carros Normais",
    code: "NORMAL_CAR",
    hint: "Permite conduzir sedãs comuns e veículos urbanos convencionais (ex: Greenwood, Glendale, Oceanic).",
  },
  {
    bit: 0x0002,
    hex: "0002",
    label: "Carros Populares",
    code: "POOR_FAMILY",
    hint: "Permite conduzir carros baratos e populares de bairros periféricos (ex: Clover, Tampa, Esperanto).",
  },
  {
    bit: 0x0004,
    hex: "0004",
    label: "Carros de Luxo",
    code: "RICH_FAMILY",
    hint: "Permite conduzir carros esportivos e automóveis velozes de alta classe (ex: Infernus, Cheetah, Banshee).",
  },
  {
    bit: 0x0008,
    hex: "0008",
    label: "Executivos",
    code: "EXECUTIVE",
    hint: "Permite conduzir limusines e veículos executivos corporativos (ex: Stretch, Washington, Stafford).",
  },
  {
    bit: 0x0010,
    hex: "0010",
    label: "Trabalho / Utilitário",
    code: "WORKER_CAR",
    hint: "Permite conduzir furgões de entrega, picapes e veículos comerciais de serviços (ex: Bobcat, Sadler, Burrito).",
  },
  {
    bit: 0x0020,
    hex: "0020",
    label: "Caminhões / Grandes",
    code: "BIG_CAR",
    hint: "Permite conduzir veículos pesados, caminhões articulados, ônibus urbanos e tratores (ex: Linerunner, Bus, Coach).",
  },
  {
    bit: 0x0040,
    hex: "0040",
    label: "Táxis",
    code: "TAXI_CAR",
    hint: "Permite atuar como motorista de táxis urbanos e pegar passageiros nas ruas (ex: Taxi, Cabbie).",
  },
  {
    bit: 0x0080,
    hex: "0080",
    label: "Scooters / Ciclomotor",
    code: "MOPED",
    hint: "Permite pilotar scooters e ciclomotores leves como Faggio e Pizzaboy.",
  },
  {
    bit: 0x0100,
    hex: "0100",
    label: "Motos",
    code: "MOTORBIKE",
    hint: "Permite pilotar motocicletas esportivas, choppers e motos potentes (ex: NRG-500, PCJ-600, Sanchez, Freeway).",
  },
  {
    bit: 0x0200,
    hex: "0200",
    label: "Barcos de Lazer",
    code: "LEISURE_BOAT",
    hint: "Permite navegar em lanchas rápidas e barcos esportivos de recreação (ex: Squalo, Jetmax, Tropic).",
  },
  {
    bit: 0x0400,
    hex: "0400",
    label: "Barcos de Trabalho",
    code: "WORKER_BOAT",
    hint: "Permite navegar em rebocadores, pesqueiros e embarcações industriais (ex: Tug, Reefer, Coastguard).",
  },
  {
    bit: 0x0800,
    hex: "0800",
    label: "Bicicletas",
    code: "BICYCLE",
    hint: "Permite pedalar bicicletas nas ruas e parques (ex: BMX, Bike, Mountain Bike).",
  },
  {
    bit: 0x1000,
    hex: "1000",
    label: "A Pé (Calçadas)",
    code: "ON_FOOT",
    hint: "Permite caminhar e circular normalmente a pé pelas calçadas e travessias urbanas.",
  },
];

const DRIVE_MASK_PRESETS: { label: string; mask: number; hint: string }[] = [
  {
    label: "Todos (1FFF)",
    mask: 0x1fff,
    hint: "Todos os veículos: permite conduzir todos os tipos de carros, motos, barcos, bicicletas e circular a pé (0x1FFF).",
  },
  {
    label: "Urbano (1983)",
    mask: 0x1983,
    hint: "Perfil urbano civil: carros normais/populares, motos, bicicletas e circular a pé (0x1983).",
  },
  {
    label: "Ricos (120C)",
    mask: 0x120c,
    hint: "Perfil nobre: carros esportivos/luxo, executivos corporativos, barcos de lazer e circular a pé (0x120C).",
  },
  {
    label: "Gangue (110F)",
    mask: 0x110f,
    hint: "Perfil de facção: carros populares, sedãs, esportivos, motos e circular a pé (0x110F).",
  },
  {
    label: "Simples (1003)",
    mask: 0x1003,
    hint: "Perfil popular básico: apenas carros normais e populares e circular a pé (0x1003).",
  },
  {
    label: "Taxista (0040)",
    mask: 0x0040,
    hint: "Perfil taxista: opera estritamente frotas de táxi pelo trânsito da cidade (0x0040).",
  },
  {
    label: "Só a Pé (1000)",
    mask: 0x1000,
    hint: "Apenas pedestre: nunca entra ou dirige qualquer veículo motorizado ou bicicleta (0x1000).",
  },
  {
    label: "Nenhum (0)",
    mask: 0x0,
    hint: "Desabilitado: sem autorização para veículos ou circulação autônoma (0x0000).",
  },
];

const SA_RADIO_STATIONS: { id: number; name: string }[] = [
  { id: 0, name: "0 — Playback FM (Classic Hip-Hop)" },
  { id: 1, name: "1 — K-Rose (Country)" },
  { id: 2, name: "2 — K-DST (Classic Rock)" },
  { id: 3, name: "3 — Bounce FM (Funk)" },
  { id: 4, name: "4 — SF-UR (House / Eletrônica)" },
  { id: 5, name: "5 — Radio Los Santos (Hip-Hop)" },
  { id: 6, name: "6 — Radio X (Rock Alternativo)" },
  { id: 7, name: "7 — CSR 103.9 (R&B / New Jack Swing)" },
  { id: 8, name: "8 — K-Jah West (Reggae / Dub)" },
  { id: 9, name: "9 — Master Sounds 98.3 / Padrão NPC" },
  { id: 10, name: "10 — WCTR (Talk Radio)" },
  { id: 11, name: "11 — User Track / Rádio Desligado" },
];

const AUDIO_PED_TYPES: { value: string; label: string; archive: string }[] = [
  { value: "PED_TYPE_GEN", label: "PED_TYPE_GEN — Civil / Geral", archive: "SPC_GA" },
  { value: "PED_TYPE_GANG", label: "PED_TYPE_GANG — Gangues", archive: "SPC_NA" },
  { value: "PED_TYPE_EMG", label: "PED_TYPE_EMG — Polícia & Emergência", archive: "SPC_EA" },
  { value: "PED_TYPE_GFD", label: "PED_TYPE_GFD — Namoradas & Lojistas", archive: "SPC_FA" },
  { value: "PED_TYPE_PLAYER", label: "PED_TYPE_PLAYER — Protagonista (CJ)", archive: "SPC_PA" },
  { value: "PED_TYPE_SPC", label: "PED_TYPE_SPC — Especial / Missão", archive: "—" },
];

const DECISION_MAKERS: {
  id: number;
  label: string;
  code: string;
  hint: string;
  icon: "users" | "shield" | "user" | "flame" | "ghost" | "zap";
}[] = [
  {
    id: 0,
    label: "Membro de Grupo",
    code: "group_member",
    hint: "Segue ordens de esquadrão/grupo e ataca alvos marcados pelo líder (IA de gangue e aliados)",
    icon: "users",
  },
  {
    id: 1,
    label: "Policial",
    code: "cop",
    hint: "Reage a crimes, investiga disparos, persegue suspeitos com nível de procurado e efetua prisões",
    icon: "shield",
  },
  {
    id: 2,
    label: "Civil Normal",
    code: "rand_norm",
    hint: "Comportamento urbano padrão: caminha calmamente, foge de perigo e respeita leis de trânsito",
    icon: "user",
  },
  {
    id: 3,
    label: "Durão / Agressivo",
    code: "rand_tough",
    hint: "Pavio curto: revida brigas de rua, buzinas e empurrões partindo para confronto físico ou armado",
    icon: "flame",
  },
  {
    id: 4,
    label: "Fraco / Covarde",
    code: "rand_weak",
    hint: "Pânico imediato: foge correndo de qualquer estampido ou ameaça, grita e se agacha no chão",
    icon: "ghost",
  },
  {
    id: 5,
    label: "Bombeiro / Emergência",
    code: "fireman",
    hint: "Comportamento de serviço de emergência: apaga focos de fogo e socorre vítimas de acidentes",
    icon: "zap",
  },
];

interface PersonalityPreset {
  id: string;
  label: string;
  hint: string;
  colorClass: string;
  icon: "ghost" | "flame" | "skull" | "scale" | "shield" | "swords";
  patch: Partial<PedStatEntry>;
}

const PERSONALITY_PRESETS: PersonalityPreset[] = [
  {
    id: "coward",
    label: "Covarde",
    hint: "Foge de qualquer confusão",
    colorClass: "border-sky-500/40 bg-sky-500/10 text-sky-200 hover:bg-sky-500/20",
    icon: "ghost",
    patch: {
      fear: 90,
      temper: 10,
      lawfulness: 75,
      attack_strength: 0.4,
      defend_weakness: 1.8,
      shooting_rate: 20,
      flee_distance: 25.0,
      default_decision_maker: 4,
    },
  },
  {
    id: "angry",
    label: "Bravo / Brigão",
    hint: "Explode fácil e parte pra cima",
    colorClass: "border-orange-500/40 bg-orange-500/10 text-orange-200 hover:bg-orange-500/20",
    icon: "flame",
    patch: {
      fear: 15,
      temper: 90,
      lawfulness: 25,
      attack_strength: 1.3,
      defend_weakness: 1.0,
      shooting_rate: 55,
      flee_distance: 15.0,
      default_decision_maker: 3,
    },
  },
  {
    id: "psycho",
    label: "Psicopata",
    hint: "Sem medo algum, fúria máxima",
    colorClass: "border-rose-500/45 bg-rose-500/12 text-rose-200 hover:bg-rose-500/22",
    icon: "skull",
    patch: {
      fear: 0,
      temper: 100,
      lawfulness: 0,
      attack_strength: 1.6,
      defend_weakness: 0.8,
      shooting_rate: 75,
      flee_distance: 10.0,
      default_decision_maker: 3,
    },
  },
  {
    id: "citizen",
    label: "Cidadão Exemplar",
    hint: "Pacífico e respeitador das leis",
    colorClass: "border-emerald-500/40 bg-emerald-500/10 text-emerald-200 hover:bg-emerald-500/20",
    icon: "scale",
    patch: {
      fear: 60,
      temper: 15,
      lawfulness: 95,
      attack_strength: 0.7,
      defend_weakness: 1.2,
      shooting_rate: 30,
      flee_distance: 18.0,
      default_decision_maker: 2,
    },
  },
  {
    id: "tactical",
    label: "Policial / Tático",
    hint: "Corajoso, disciplinado e bom de mira",
    colorClass: "border-blue-500/40 bg-blue-500/10 text-blue-200 hover:bg-blue-500/20",
    icon: "shield",
    patch: {
      fear: 10,
      temper: 35,
      lawfulness: 100,
      attack_strength: 1.2,
      defend_weakness: 0.8,
      shooting_rate: 65,
      flee_distance: 20.0,
      default_decision_maker: 1,
    },
  },
  {
    id: "tank",
    label: "Tanque / Chefe",
    hint: "Bate muito forte e aguenta muito dano",
    colorClass: "border-purple-500/40 bg-purple-500/10 text-purple-200 hover:bg-purple-500/20",
    icon: "swords",
    patch: {
      fear: 5,
      temper: 80,
      lawfulness: 20,
      attack_strength: 2.2,
      defend_weakness: 0.4,
      shooting_rate: 80,
      flee_distance: 12.0,
      default_decision_maker: 3,
    },
  },
];

type PedListFilter = "all" | "civ" | "gang" | "emg" | "special";
type VoiceCategoryFilter =
  | "ALL"
  | "PED_TYPE_GEN"
  | "PED_TYPE_GANG"
  | "PED_TYPE_EMG"
  | "PED_TYPE_GFD"
  | "PED_TYPE_PLAYER";

interface TraitBadge {
  key: string;
  label: string;
  shortHint: string;
  icon:
    | "ghost"
    | "skull"
    | "flame"
    | "heart"
    | "scale"
    | "zap"
    | "swords"
    | "shield"
    | "shield_alert"
    | "crosshair"
    | "sparkles";
  colorClass: string;
}

function computeTraits(stat: PedStatEntry | null | undefined): TraitBadge[] {
  if (!stat) return [];
  const list: TraitBadge[] = [];

  if (stat.fear <= 15 && stat.temper >= 80) {
    list.push({
      key: "psycho",
      label: "Psicopata",
      shortHint: `Medo ${stat.fear} · Raiva ${stat.temper}`,
      icon: "skull",
      colorClass: "border-rose-500/45 bg-rose-500/15 text-rose-300",
    });
  } else {
    if (stat.fear >= 65) {
      list.push({
        key: "coward",
        label: "Covarde",
        shortHint: `Medo alto (${stat.fear}/100)`,
        icon: "ghost",
        colorClass: "border-sky-500/40 bg-sky-500/15 text-sky-300",
      });
    }
    if (stat.temper >= 65) {
      list.push({
        key: "angry",
        label: "Bravo",
        shortHint: `Temperamento explosivo (${stat.temper}/100)`,
        icon: "flame",
        colorClass: "border-orange-500/45 bg-orange-500/15 text-orange-300",
      });
    }
  }

  if (stat.temper <= 25 && stat.fear >= 40) {
    list.push({
      key: "calm",
      label: "Calmo",
      shortHint: `Baixa agressividade (${stat.temper}/100)`,
      icon: "heart",
      colorClass: "border-emerald-500/35 bg-emerald-500/12 text-emerald-300",
    });
  }
  if (stat.lawfulness >= 80) {
    list.push({
      key: "lawful",
      label: "Da Lei",
      shortHint: `Respeito à lei (${stat.lawfulness}/100)`,
      icon: "scale",
      colorClass: "border-blue-500/40 bg-blue-500/15 text-blue-300",
    });
  } else if (stat.lawfulness <= 20) {
    list.push({
      key: "outlaw",
      label: "Fora da Lei",
      shortHint: `Respeito à lei baixo (${stat.lawfulness}/100)`,
      icon: "zap",
      colorClass: "border-amber-500/40 bg-amber-500/15 text-amber-300",
    });
  }
  if (stat.attack_strength >= 1.2) {
    list.push({
      key: "strong",
      label: `Ataque ${stat.attack_strength.toFixed(1)}×`,
      shortHint: `Força de ataque elevada`,
      icon: "swords",
      colorClass: "border-rose-500/40 bg-rose-500/12 text-rose-300",
    });
  }
  if (stat.defend_weakness <= 0.75) {
    list.push({
      key: "tank",
      label: "Resistente",
      shortHint: `Recebe apenas ${(stat.defend_weakness * 100).toFixed(0)}% de dano`,
      icon: "shield",
      colorClass: "border-cyan-500/40 bg-cyan-500/15 text-cyan-300",
    });
  } else if (stat.defend_weakness >= 1.8) {
    list.push({
      key: "fragile",
      label: "Frágil",
      shortHint: `Recebe ${stat.defend_weakness.toFixed(1)}× de dano`,
      icon: "shield_alert",
      colorClass: "border-amber-500/40 bg-amber-500/12 text-amber-300",
    });
  }
  if (stat.shooting_rate >= 50) {
    list.push({
      key: "shooter",
      label: "Atirador",
      shortHint: `Taxa de tiro ${stat.shooting_rate}/100`,
      icon: "crosshair",
      colorClass: "border-red-500/40 bg-red-500/15 text-red-300",
    });
  }
  if (stat.sexiness >= 75) {
    list.push({
      key: "charisma",
      label: "Atraente",
      shortHint: `Atratividade ${stat.sexiness}/100`,
      icon: "sparkles",
      colorClass: "border-pink-500/40 bg-pink-500/15 text-pink-300",
    });
  }

  return list;
}

function TraitIcon({
  icon,
  className = "h-3 w-3",
}: {
  icon: TraitBadge["icon"];
  className?: string;
}) {
  switch (icon) {
    case "ghost":
      return <Ghost className={className} />;
    case "skull":
      return <Skull className={className} />;
    case "flame":
      return <Flame className={className} />;
    case "heart":
      return <Heart className={className} />;
    case "scale":
      return <Scale className={className} />;
    case "zap":
      return <Zap className={className} />;
    case "swords":
      return <Swords className={className} />;
    case "shield":
      return <Shield className={className} />;
    case "shield_alert":
      return <ShieldAlert className={className} />;
    case "crosshair":
      return <Crosshair className={className} />;
    case "sparkles":
      return <Sparkles className={className} />;
  }
}

function DecisionIcon({
  icon,
  className = "h-4 w-4",
}: {
  icon: (typeof DECISION_MAKERS)[number]["icon"];
  className?: string;
}) {
  switch (icon) {
    case "users":
      return <Users className={className} />;
    case "shield":
      return <Shield className={className} />;
    case "user":
      return <User className={className} />;
    case "flame":
      return <Flame className={className} />;
    case "ghost":
      return <Ghost className={className} />;
    case "zap":
      return <Zap className={className} />;
  }
}

function pedTypeBadgeClass(pedType: string): string {
  const u = pedType.toUpperCase();
  if (u.startsWith("GANG") || u === "DEALER") {
    return "border-purple-500/40 bg-purple-500/15 text-purple-300";
  }
  if (u === "COP" || u === "MEDIC" || u === "FIREMAN") {
    return "border-sky-500/40 bg-sky-500/15 text-sky-300";
  }
  if (u === "PLAYER1" || u === "SPECIAL" || u.startsWith("MISSION")) {
    return "border-amber-500/40 bg-amber-500/15 text-amber-300";
  }
  if (u === "CRIMINAL" || u === "PROSTITUTE" || u === "BUM") {
    return "border-rose-500/40 bg-rose-500/15 text-rose-300";
  }
  return "border-emerald-500/30 bg-emerald-500/10 text-emerald-300";
}

function matchesPedFilter(entry: PedIdeEntry, filter: PedListFilter): boolean {
  if (filter === "all") return true;
  const u = entry.default_ped_type.toUpperCase();
  if (filter === "gang") return u.startsWith("GANG") || u === "DEALER";
  if (filter === "emg") return u === "COP" || u === "MEDIC" || u === "FIREMAN";
  if (filter === "special") {
    return u === "PLAYER1" || u === "SPECIAL" || u.startsWith("MISSION");
  }
  return (
    u === "CIVMALE" ||
    u === "CIVFEMALE" ||
    u === "CRIMINAL" ||
    u === "BUM" ||
    u === "PROSTITUTE"
  );
}

interface PedMiniThumbProps {
  modelName: string;
  txdName: string;
  canRender3D: boolean;
  cacheEpoch: number;
  sizeClass: string;
  eager?: boolean;
}

function PedMiniThumb({
  modelName,
  txdName,
  canRender3D,
  cacheEpoch,
  sizeClass,
  eager = false,
}: PedMiniThumbProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(eager);

  const key = isometricThumbRenderer.makeKey(
    modelName,
    txdName,
    PED_THUMB_OPTS,
    cacheEpoch,
  );
  const cachedInit = canRender3D
    ? isometricThumbRenderer.getCachedResult(key) ?? null
    : null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle",
  );

  useEffect(() => {
    if (eager) {
      setInView(true);
      return;
    }
    const el = wrapRef.current;
    if (!el) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setInView(true);
          obs.disconnect();
        }
      },
      { rootMargin: "160px" },
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, [eager]);

  useEffect(() => {
    if (!canRender3D || !modelName.trim()) {
      setThumb(null);
      setStatus("missing");
      return;
    }
    const cached = isometricThumbRenderer.getCachedResult(key);
    if (cached) {
      setThumb(cached);
      setStatus("ready");
      return;
    }
    if (!inView) return;
    let cancelled = false;
    setStatus("loading");
    isometricThumbRenderer
      .requestThumbnailWithContrast(modelName, txdName, PED_THUMB_OPTS, cacheEpoch)
      .then((res) => {
        if (cancelled) return;
        if (res) {
          setThumb(res);
          setStatus("ready");
        } else {
          setThumb(null);
          setStatus("missing");
        }
      })
      .catch(() => {
        if (!cancelled) {
          setThumb(null);
          setStatus("missing");
        }
      });
    return () => {
      cancelled = true;
      isometricThumbRenderer.cancelQueued(key);
    };
  }, [canRender3D, modelName, txdName, key, inView, cacheEpoch]);

  return (
    <div
      ref={wrapRef}
      className={`relative flex shrink-0 items-center justify-center overflow-hidden rounded-md border ${sizeClass} ${adaptiveThumbBgClass(
        thumb?.bgTone ?? "neutral",
      )}`}
    >
      {thumb ? (
        <img
          src={thumb.dataUrl}
          alt={modelName}
          draggable={false}
          className="h-full w-full object-contain p-0.5"
        />
      ) : status === "loading" ? (
        <Loader2 className="h-4 w-4 animate-spin text-zinc-500" />
      ) : (
        <User className="h-4 w-4 text-zinc-500" />
      )}
    </div>
  );
}

export function DataPedStudioEditor({
  initialSubTab = "general",
  catalog,
  img,
  onModLoaderSaved,
  notify,
}: DataPedStudioEditorProps) {
  const [pedsIde, setPedsIde] = useState<PedIdeFile | null>(null);
  const [pedStats, setPedStats] = useState<PedStatsFile | null>(null);
  const [pedRelations, setPedRelations] = useState<PedRelationsFile | null>(null);

  const [snapIde, setSnapIde] = useState("");
  const [snapStats, setSnapStats] = useState("");
  const [snapRel, setSnapRel] = useState("");

  const [voices, setVoices] = useState<PedVoiceInfo[]>([]);
  const [pedTypes, setPedTypes] = useState<string[]>([]);
  const [behaviors, setBehaviors] = useState<string[]>([]);
  const [animGroups, setAnimGroups] = useState<string[]>([]);
  const [animFiles, setAnimFiles] = useState<string[]>([]);

  const [loading, setLoading] = useState(false);
  const [savingDirect, setSavingDirect] = useState(false);
  const [savingMl, setSavingMl] = useState(false);
  const [preferModloader, setPreferModloader] = useState(true);

  const [selectedIndex, setSelectedIndex] = useState<number>(0);
  const [subTab, setSubTab] = useState<PedStudioSubTab>(initialSubTab);
  const [listSearch, setListSearch] = useState("");
  const [listFilter, setListFilter] = useState<PedListFilter>("all");
  const [showAllStatsProfiles, setShowAllStatsProfiles] = useState(false);

  // Sync sub-tab when clicked from sidebar (e.g. clicking pedstats.dat jumps straight to stats)
  useEffect(() => {
    setSubTab(initialSubTab);
  }, [initialSubTab]);

  // Voice Browser / Audition state
  const [voiceSearch, setVoiceSearch] = useState("");
  const [voiceCatFilter, setVoiceCatFilter] = useState<VoiceCategoryFilter>("ALL");
  const [showVoiceBrowser, setShowVoiceBrowser] = useState(true);
  const [activeVoiceSlot, setActiveVoiceSlot] = useState<"voice1" | "voice2">("voice1");

  // Live audio playback & bank cache
  const bankCacheRef = useRef<Map<string, AudioSfxSound[]>>(new Map());
  const audioElRef = useRef<HTMLAudioElement | null>(null);
  const audioUrlRef = useRef<string | null>(null);
  const [selectedVoiceSounds, setSelectedVoiceSounds] = useState<AudioSfxSound[]>([]);
  const [loadingBankFor, setLoadingBankFor] = useState<string | null>(null);
  const [playingVoiceKey, setPlayingVoiceKey] = useState<string | null>(null);
  const [playingSoundIdx, setPlayingSoundIdx] = useState<number | null>(null);
  const [playingLabel, setPlayingLabel] = useState<string | null>(null);
  const [loadingClip, setLoadingClip] = useState(false);
  const lastPlayedCursorRef = useRef<Map<string, number>>(new Map());

  const canRender3D = Boolean(img || (catalog && catalog.img_paths.length > 0));
  const cacheEpoch = useMemo(
    () => (catalog?.root_dir?.length ?? 0) * 1000 + (img?.entries.length ?? 0),
    [catalog?.root_dir, img?.entries.length],
  );

  const voiceByName = useMemo(() => {
    const map = new Map<string, PedVoiceInfo>();
    for (const v of voices) {
      map.set(v.voice_name.toUpperCase(), v);
    }
    return map;
  }, [voices]);

  const statByName = useMemo(() => {
    const map = new Map<string, { entry: PedStatEntry; index: number }>();
    if (!pedStats) return map;
    pedStats.entries.forEach((entry, index) => {
      map.set(entry.name.toUpperCase(), { entry, index });
    });
    return map;
  }, [pedStats]);

  const statUsageCounts = useMemo(() => {
    const counts = new Map<string, number>();
    if (!pedsIde) return counts;
    for (const e of pedsIde.entries) {
      const k = e.behavior.toUpperCase();
      counts.set(k, (counts.get(k) ?? 0) + 1);
    }
    return counts;
  }, [pedsIde]);

  const stopAudio = useCallback(() => {
    if (audioElRef.current) {
      audioElRef.current.pause();
      audioElRef.current.src = "";
      audioElRef.current = null;
    }
    if (audioUrlRef.current) {
      URL.revokeObjectURL(audioUrlRef.current);
      audioUrlRef.current = null;
    }
    setPlayingVoiceKey(null);
    setPlayingSoundIdx(null);
    setPlayingLabel(null);
  }, []);

  useEffect(() => {
    return () => {
      stopAudio();
    };
  }, [stopAudio]);

  const loadStudio = useCallback(
    async (useModloader: boolean) => {
      setLoading(true);
      setPreferModloader(useModloader);
      stopAudio();
      try {
        const res = await dataApi.loadPedStudio(useModloader);
        setPedsIde(res.peds_ide);
        setPedStats(res.ped_stats);
        setPedRelations(res.ped_relations);
        setSnapIde(JSON.stringify(res.peds_ide.entries));
        setSnapStats(res.ped_stats ? JSON.stringify(res.ped_stats.entries) : "");
        setSnapRel(res.ped_relations ? JSON.stringify(res.ped_relations.groups) : "");
        setVoices(res.voices);
        setPedTypes(res.ped_types);
        setBehaviors(res.behaviors);
        setAnimGroups(res.anim_groups);
        setAnimFiles(res.anim_files);
        setSelectedIndex((prev) =>
          prev < res.peds_ide.entries.length ? prev : 0,
        );
      } catch (e) {
        notify("err", String(e));
      } finally {
        setLoading(false);
      }
    },
    [notify, stopAudio],
  );

  useEffect(() => {
    if (catalog?.root_dir) {
      loadStudio(true);
    }
  }, [catalog?.root_dir, loadStudio]);

  const dirtyIde = useMemo(
    () => Boolean(pedsIde && JSON.stringify(pedsIde.entries) !== snapIde),
    [pedsIde, snapIde],
  );
  const dirtyStats = useMemo(
    () => Boolean(pedStats && JSON.stringify(pedStats.entries) !== snapStats),
    [pedStats, snapStats],
  );
  const dirtyRel = useMemo(
    () => Boolean(pedRelations && JSON.stringify(pedRelations.groups) !== snapRel),
    [pedRelations, snapRel],
  );
  const anyDirty = dirtyIde || dirtyStats || dirtyRel;

  const hasAnyModLoaderOverride = Boolean(
    pedsIde?.modloader_path ||
      pedStats?.modloader_path ||
      pedRelations?.modloader_path,
  );

  const selectedEntry: PedIdeEntry | null =
    pedsIde && selectedIndex >= 0 && selectedIndex < pedsIde.entries.length
      ? pedsIde.entries[selectedIndex]
      : null;

  const selectedStatMatch = useMemo(() => {
    if (!selectedEntry) return null;
    return statByName.get(selectedEntry.behavior.trim().toUpperCase()) ?? null;
  }, [selectedEntry, statByName]);

  const selectedTraits = useMemo(
    () => computeTraits(selectedStatMatch?.entry),
    [selectedStatMatch],
  );

  const duplicateIds = useMemo(() => {
    const counts = new Map<number, number>();
    if (!pedsIde) return new Set<number>();
    for (const e of pedsIde.entries) {
      counts.set(e.id, (counts.get(e.id) ?? 0) + 1);
    }
    const dups = new Set<number>();
    for (const [id, c] of counts) {
      if (c > 1) dups.add(id);
    }
    return dups;
  }, [pedsIde]);

  const filteredEntries = useMemo(() => {
    if (!pedsIde) return [];
    const q = listSearch.trim().toLowerCase();
    return pedsIde.entries
      .map((entry, idx) => ({ entry, idx }))
      .filter(({ entry }) => {
        if (!matchesPedFilter(entry, listFilter)) return false;
        if (!q) return true;
        return (
          String(entry.id).includes(q) ||
          entry.model_name.toLowerCase().includes(q) ||
          entry.txd_name.toLowerCase().includes(q) ||
          entry.default_ped_type.toLowerCase().includes(q) ||
          entry.behavior.toLowerCase().includes(q) ||
          entry.voice1.toLowerCase().includes(q) ||
          entry.voice2.toLowerCase().includes(q)
        );
      });
  }, [pedsIde, listSearch, listFilter]);

  // Voice lookup & live playback
  const activeVoiceName = selectedEntry
    ? activeVoiceSlot === "voice1"
      ? selectedEntry.voice1
      : selectedEntry.voice2
    : "";

  const activeVoiceInfo = useMemo(() => {
    if (!activeVoiceName) return null;
    return voiceByName.get(activeVoiceName.trim().toUpperCase()) ?? null;
  }, [activeVoiceName, voiceByName]);

  const voice1Info = useMemo(() => {
    if (!selectedEntry) return null;
    return voiceByName.get(selectedEntry.voice1.trim().toUpperCase()) ?? null;
  }, [selectedEntry, voiceByName]);

  const voice2Info = useMemo(() => {
    if (!selectedEntry) return null;
    return voiceByName.get(selectedEntry.voice2.trim().toUpperCase()) ?? null;
  }, [selectedEntry, voiceByName]);

  const fetchVoiceSounds = useCallback(
    async (voice: PedVoiceInfo): Promise<AudioSfxSound[]> => {
      const cacheKey = `${voice.sfx_archive}#${voice.bank_1based}`;
      const cached = bankCacheRef.current.get(cacheKey);
      if (cached) return cached;
      const sounds = await audioApi.listSfxBank(voice.sfx_archive, voice.bank_1based);
      bankCacheRef.current.set(cacheKey, sounds);
      return sounds;
    },
    [],
  );

  useEffect(() => {
    if (!activeVoiceInfo) {
      setSelectedVoiceSounds([]);
      return;
    }
    const cacheKey = `${activeVoiceInfo.sfx_archive}#${activeVoiceInfo.bank_1based}`;
    const cached = bankCacheRef.current.get(cacheKey);
    if (cached) {
      setSelectedVoiceSounds(cached);
      return;
    }
    let cancelled = false;
    setLoadingBankFor(activeVoiceInfo.voice_name);
    fetchVoiceSounds(activeVoiceInfo)
      .then((sounds) => {
        if (!cancelled) setSelectedVoiceSounds(sounds);
      })
      .catch(() => {
        if (!cancelled) setSelectedVoiceSounds([]);
      })
      .finally(() => {
        if (!cancelled) setLoadingBankFor(null);
      });
    return () => {
      cancelled = true;
    };
  }, [activeVoiceInfo, fetchVoiceSounds]);

  const playVoiceSample = useCallback(
    async (
      voice: PedVoiceInfo,
      mode: { kind: "index"; sound1Based: number } | { kind: "random" } | { kind: "next" },
    ) => {
      setLoadingClip(true);
      try {
        const sounds = await fetchVoiceSounds(voice);
        if (sounds.length === 0) {
          notify("err", `O banco ${voice.sfx_archive} Bank_${voice.bank_1based} não possui falas.`);
          return;
        }
        let targetIdx: number;
        if (mode.kind === "index") {
          targetIdx = mode.sound1Based;
        } else if (mode.kind === "random") {
          const spoken = sounds.filter((s) => s.duration_secs >= 0.45);
          const pool = spoken.length > 0 ? spoken : sounds;
          const prev = lastPlayedCursorRef.current.get(voice.voice_name);
          let pick = pool[Math.floor(Math.random() * pool.length)];
          if (pool.length > 1 && pick.sound_index_1based === prev) {
            pick = pool[(pool.indexOf(pick) + 1) % pool.length];
          }
          targetIdx = pick.sound_index_1based;
        } else {
          const prev = lastPlayedCursorRef.current.get(voice.voice_name) ?? 0;
          const nextPos = sounds.findIndex((s) => s.sound_index_1based > prev);
          targetIdx =
            nextPos >= 0
              ? sounds[nextPos].sound_index_1based
              : sounds[0].sound_index_1based;
        }

        const wavBuf = await audioApi.getSfxSoundWav(
          voice.sfx_archive,
          voice.bank_1based,
          targetIdx,
        );

        stopAudio();
        const blob = new Blob([wavBuf], { type: "audio/wav" });
        const url = URL.createObjectURL(blob);
        audioUrlRef.current = url;
        const audio = new Audio(url);
        audioElRef.current = audio;

        lastPlayedCursorRef.current.set(voice.voice_name, targetIdx);
        setPlayingVoiceKey(voice.voice_name);
        setPlayingSoundIdx(targetIdx);
        setPlayingLabel(
          `${voice.voice_name} · ${voice.sfx_archive} Bank_${String(voice.bank_1based).padStart(
            3,
            "0",
          )} · Fala #${targetIdx}/${sounds.length}`,
        );

        audio.onended = () => {
          setPlayingVoiceKey(null);
          setPlayingSoundIdx(null);
        };
        audio.onerror = () => {
          setPlayingVoiceKey(null);
          setPlayingSoundIdx(null);
        };
        await audio.play();
      } catch (e) {
        notify("err", `Falha ao reproduzir voz ${voice.voice_name}: ${String(e)}`);
      } finally {
        setLoadingClip(false);
      }
    },
    [fetchVoiceSounds, notify, stopAudio],
  );

  const filteredVoices = useMemo(() => {
    const q = voiceSearch.trim().toLowerCase();
    return voices.filter((v) => {
      if (voiceCatFilter !== "ALL" && v.audio_ped_type !== voiceCatFilter) {
        return false;
      }
      if (!q) return true;
      return (
        v.voice_name.toLowerCase().includes(q) ||
        v.sfx_archive.toLowerCase().includes(q) ||
        v.category_label.toLowerCase().includes(q) ||
        `bank_${String(v.bank_1based).padStart(3, "0")}`.includes(q)
      );
    });
  }, [voices, voiceSearch, voiceCatFilter]);

  // Mutators
  const updateSelectedPed = useCallback(
    (patch: Partial<PedIdeEntry>) => {
      setPedsIde((prev) => {
        if (!prev || selectedIndex < 0 || selectedIndex >= prev.entries.length) {
          return prev;
        }
        const entries = prev.entries.slice();
        entries[selectedIndex] = { ...entries[selectedIndex], ...patch };
        return { ...prev, entries };
      });
    },
    [selectedIndex],
  );

  const updateSelectedStat = useCallback(
    (patch: Partial<PedStatEntry>) => {
      if (!selectedStatMatch) return;
      const idx = selectedStatMatch.index;
      setPedStats((prev) => {
        if (!prev || idx < 0 || idx >= prev.entries.length) return prev;
        const entries = prev.entries.slice();
        entries[idx] = { ...entries[idx], ...patch };
        return { ...prev, entries };
      });
    },
    [selectedStatMatch],
  );

  const selectedRelationSummary = useMemo(() => {
    if (!pedRelations || !selectedEntry) return null;
    const key = selectedEntry.default_ped_type.trim().toUpperCase();
    const g = pedRelations.groups.find((x) => x.ped_type.toUpperCase() === key);
    if (!g) return { hateCount: 0, respectCount: 0 };
    return {
      hateCount: g.hate.length,
      respectCount: g.respect.length,
    };
  }, [pedRelations, selectedEntry]);

  const toggleDriveBit = useCallback(
    (bit: number) => {
      if (!selectedEntry) return;
      updateSelectedPed({ cars_can_drive_mask: selectedEntry.cars_can_drive_mask ^ bit });
    },
    [selectedEntry, updateSelectedPed],
  );

  const applyVoiceChoice = useCallback(
    (voice: PedVoiceInfo, target: "both" | "voice1" | "voice2") => {
      if (!selectedEntry) return;
      const patch: Partial<PedIdeEntry> = {
        audio_ped_type: voice.audio_ped_type,
      };
      if (target === "both") {
        patch.voice1 = voice.voice_name;
        patch.voice2 = voice.voice_name;
        setActiveVoiceSlot("voice1");
      } else if (target === "voice1") {
        patch.voice1 = voice.voice_name;
        setActiveVoiceSlot("voice1");
      } else {
        patch.voice2 = voice.voice_name;
        setActiveVoiceSlot("voice2");
      }
      updateSelectedPed(patch);
    },
    [selectedEntry, updateSelectedPed],
  );

  const handleAddPed = useCallback(() => {
    if (!pedsIde) return;
    const maxId = pedsIde.entries.reduce((acc, e) => Math.max(acc, e.id), 299);
    const nextId = maxId + 1;
    const newEntry: PedIdeEntry = {
      id: nextId,
      model_name: `custom_ped_${nextId}`,
      txd_name: `custom_ped_${nextId}`,
      default_ped_type: "CIVMALE",
      behavior: "STAT_SENSIBLE_GUY",
      anim_group: "man",
      cars_can_drive_mask: 0x1983,
      flags: 0,
      anim_file: "man",
      radio1: 5,
      radio2: 2,
      audio_ped_type: "PED_TYPE_GEN",
      voice1: "VOICE_GEN_MALE01",
      voice2: "VOICE_GEN_MALE01",
      comments_before: [],
      inline_comment: null,
    };
    const nextEntries = [...pedsIde.entries, newEntry];
    setPedsIde({ ...pedsIde, entries: nextEntries });
    setSelectedIndex(nextEntries.length - 1);
    setListFilter("all");
    setListSearch("");
    notify("ok", `Novo pedestre #${nextId} adicionado ao peds.ide.`);
  }, [pedsIde, notify]);

  const handleDuplicatePed = useCallback(() => {
    if (!pedsIde || !selectedEntry) return;
    const maxId = pedsIde.entries.reduce((acc, e) => Math.max(acc, e.id), 299);
    const clone: PedIdeEntry = {
      ...selectedEntry,
      id: maxId + 1,
      comments_before: [],
    };
    const insertAt = selectedIndex + 1;
    const nextEntries = pedsIde.entries.slice();
    nextEntries.splice(insertAt, 0, clone);
    setPedsIde({ ...pedsIde, entries: nextEntries });
    setSelectedIndex(insertAt);
    notify("ok", `Pedestre duplicado com novo ID #${clone.id}.`);
  }, [pedsIde, selectedEntry, selectedIndex, notify]);

  const handleDeletePed = useCallback(() => {
    if (!pedsIde || !selectedEntry) return;
    if (pedsIde.entries.length <= 1) {
      notify("err", "peds.ide precisa manter ao menos 1 pedestre.");
      return;
    }
    const removed = selectedEntry;
    const nextEntries = pedsIde.entries.filter((_, i) => i !== selectedIndex);
    setPedsIde({ ...pedsIde, entries: nextEntries });
    setSelectedIndex(Math.min(selectedIndex, nextEntries.length - 1));
    notify("ok", `Pedestre #${removed.id} (${removed.model_name}) removido.`);
  }, [pedsIde, selectedEntry, selectedIndex, notify]);

  const handleSaveDirect = useCallback(async () => {
    if (!pedsIde) return;
    if (!(await confirmGameWrite("data/peds.ide / pedstats.dat / ped.dat"))) return;
    // If nothing is dirty, still allow saving the active sub-tab's file explicitly
    const sendIde = dirtyIde || (!anyDirty && (subTab === "general" || subTab === "voices")) ? pedsIde : null;
    const sendStats = dirtyStats || (!anyDirty && subTab === "stats") ? pedStats : null;
    const sendRel = dirtyRel || (!anyDirty && subTab === "relations") ? pedRelations : null;

    setSavingDirect(true);
    try {
      const msg = await dataApi.savePedStudioDirect({
        pedsIde: sendIde,
        pedStats: sendStats,
        pedRelations: sendRel,
      });
      if (sendIde) setSnapIde(JSON.stringify(sendIde.entries));
      if (sendStats) setSnapStats(JSON.stringify(sendStats.entries));
      if (sendRel) setSnapRel(JSON.stringify(sendRel.groups));
      notify("ok", msg);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSavingDirect(false);
    }
  }, [pedsIde, pedStats, pedRelations, dirtyIde, dirtyStats, dirtyRel, anyDirty, subTab, notify]);

  const handleSaveModLoader = useCallback(async () => {
    if (!pedsIde) return;
    const sendIde = dirtyIde || (!anyDirty && (subTab === "general" || subTab === "voices")) ? pedsIde : null;
    const sendStats = dirtyStats || (!anyDirty && subTab === "stats") ? pedStats : null;
    const sendRel = dirtyRel || (!anyDirty && subTab === "relations") ? pedRelations : null;

    setSavingMl(true);
    try {
      const res = await dataApi.savePedStudioModLoader({
        pedsIde: sendIde,
        pedStats: sendStats,
        pedRelations: sendRel,
      });
      onModLoaderSaved(res);
      notify("ok", res.summary);
      await loadStudio(true);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSavingMl(false);
    }
  }, [
    pedsIde,
    pedStats,
    pedRelations,
    dirtyIde,
    dirtyStats,
    dirtyRel,
    anyDirty,
    subTab,
    notify,
    onModLoaderSaved,
    loadStudio,
  ]);

  if (loading && !pedsIde) {
    return (
      <div className="flex flex-1 items-center justify-center gap-2 text-xs text-zinc-400">
        <Loader2 className="h-4 w-4 animate-spin text-amber-400" />
        Carregando Editor Unificado de Pedestres (peds.ide + pedstats.dat + ped.dat)...
      </div>
    );
  }

  if (!pedsIde) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-2 text-xs text-zinc-400">
        <p>Não foi possível carregar os arquivos de pedestres em data/.</p>
        <button
          onClick={() => loadStudio(true)}
          className="rounded bg-amber-500 px-3 py-1.5 font-bold text-zinc-950 hover:bg-amber-400"
        >
          Tentar novamente
        </button>
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden bg-zinc-950">
      {/* Top Unified Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/75 px-3 py-2">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-purple-500/40 bg-purple-500/15 text-purple-300">
            <Users className="h-4 w-4" />
          </div>
          <div>
            <div className="flex flex-wrap items-center gap-1.5">
              <h2 className="text-sm font-bold text-zinc-100">
                Editor Unificado de Pedestres
              </h2>
              <span
                className={`rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold ${
                  dirtyIde
                    ? "border-amber-500/60 bg-amber-500/20 text-amber-200"
                    : "border-zinc-700 bg-zinc-800/80 text-zinc-300"
                }`}
              >
                peds.ide{dirtyIde ? " *" : ""}
              </span>
              {pedStats && (
                <span
                  className={`rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold ${
                    dirtyStats
                      ? "border-amber-500/60 bg-amber-500/20 text-amber-200"
                      : "border-zinc-700 bg-zinc-800/80 text-zinc-300"
                  }`}
                >
                  pedstats.dat{dirtyStats ? " *" : ""}
                </span>
              )}
              {pedRelations && (
                <span
                  className={`rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold ${
                    dirtyRel
                      ? "border-amber-500/60 bg-amber-500/20 text-amber-200"
                      : "border-zinc-700 bg-zinc-800/80 text-zinc-300"
                  }`}
                >
                  ped.dat{dirtyRel ? " *" : ""}
                </span>
              )}
            </div>
            <p className="text-[10px] text-zinc-400">
              {pedsIde.entries.length} pedestres · {pedStats?.entries.length ?? 0} perfis de
              personalidade · {voices.length} vozes SFX com prévia real
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {hasAnyModLoaderOverride && (
            <div className="flex overflow-hidden rounded border border-zinc-700 text-[10px]">
              <button
                onClick={() => loadStudio(false)}
                className={`px-2 py-1 font-semibold ${
                  !preferModloader
                    ? "bg-amber-500/25 text-amber-200"
                    : "bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                Originais
              </button>
              <button
                onClick={() => loadStudio(true)}
                className={`px-2 py-1 font-semibold ${
                  preferModloader
                    ? "bg-emerald-500/25 text-emerald-200"
                    : "bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                ModLoader
              </button>
            </div>
          )}

          {playingLabel && (
            <button
              onClick={stopAudio}
              title="Parar áudio atual"
              className="flex items-center gap-1.5 rounded border border-sky-500/50 bg-sky-500/15 px-2 py-1 text-[10px] font-semibold text-sky-200 hover:bg-sky-500/25"
            >
              <Square className="h-3 w-3 fill-current" />
              <span className="max-w-[160px] truncate">{playingLabel}</span>
            </button>
          )}

          <button
            onClick={() => loadStudio(preferModloader)}
            disabled={!anyDirty || loading}
            title="Descartar todas as alterações não salvas"
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-[11px] font-medium text-zinc-300 hover:bg-zinc-800 disabled:opacity-40"
          >
            <Undo2 className="h-3.5 w-3.5" />
            Desfazer
          </button>

          <button
            onClick={() => loadStudio(preferModloader)}
            disabled={loading}
            title="Recarregar arquivos do disco"
            className="rounded border border-zinc-700 bg-zinc-900 p-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          </button>

          <button
            onClick={handleSaveModLoader}
            disabled={savingMl || savingDirect}
            className="flex items-center gap-1.5 rounded bg-emerald-500 px-2.5 py-1 text-[11px] font-bold text-zinc-950 hover:bg-emerald-400 disabled:opacity-50"
          >
            {savingMl ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Package className="h-3.5 w-3.5" />
            )}
            Salvar no ModLoader
          </button>

          <button
            onClick={handleSaveDirect}
            disabled={savingDirect || savingMl}
            className="flex items-center gap-1.5 rounded bg-amber-500 px-2.5 py-1 text-[11px] font-bold text-zinc-950 hover:bg-amber-400 disabled:opacity-50"
          >
            {savingDirect ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Save className="h-3.5 w-3.5" />
            )}
            Salvar no jogo
          </button>
        </div>
      </div>

      {/* Main Split Body */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Left Column: All Pedestrians with 3D Thumbnails + Live Personality Trait Icons */}
        <div className="flex w-76 shrink-0 flex-col border-r border-zinc-800 bg-zinc-950">
          <div className="space-y-2 border-b border-zinc-800 bg-zinc-900/40 p-2">
            <div className="flex items-center gap-1.5">
              <div className="relative flex-1">
                <Search className="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
                <input
                  value={listSearch}
                  onChange={(e) => setListSearch(e.target.value)}
                  placeholder="ID, modelo, STAT ou voz..."
                  className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500"
                />
              </div>
              <button
                onClick={handleAddPed}
                title="Adicionar novo pedestre ao peds.ide"
                className="flex items-center gap-1 rounded border border-purple-500/40 bg-purple-500/20 px-2 py-1 text-[11px] font-bold text-purple-200 hover:bg-purple-500/30"
              >
                <Plus className="h-3.5 w-3.5" />
                Novo
              </button>
            </div>

            <div className="flex flex-wrap gap-1 text-[10px]">
              {(
                [
                  ["all", "Todos"],
                  ["civ", "Civis"],
                  ["gang", "Gangues"],
                  ["emg", "Emerg."],
                  ["special", "Especiais"],
                ] as [PedListFilter, string][]
              ).map(([fKey, label]) => (
                <button
                  key={fKey}
                  onClick={() => setListFilter(fKey)}
                  className={`rounded border px-2 py-0.5 font-semibold transition ${
                    listFilter === fKey
                      ? "border-amber-500/40 bg-amber-500/25 text-amber-200"
                      : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {label}
                </button>
              ))}
              <span className="ml-auto self-center font-mono text-[10px] text-zinc-500">
                {filteredEntries.length}
              </span>
            </div>
          </div>

          <div className="min-h-0 flex-1 overflow-y-auto p-1.5 space-y-1">
            {filteredEntries.map(({ entry, idx }) => {
              const isSelected = idx === selectedIndex;
              const isDupId = duplicateIds.has(entry.id);
              const entryStat = statByName.get(entry.behavior.toUpperCase())?.entry;
              const traits = computeTraits(entryStat).slice(0, 4);
              return (
                <button
                  key={`${entry.id}-${idx}`}
                  onClick={() => {
                    setSelectedIndex(idx);
                    setActiveVoiceSlot("voice1");
                  }}
                  className={`flex w-full items-center gap-2.5 rounded-lg border p-1.5 text-left transition ${
                    isSelected
                      ? "border-amber-500/60 bg-amber-500/12"
                      : "border-zinc-800/80 bg-zinc-900/40 hover:border-zinc-700 hover:bg-zinc-900"
                  }`}
                >
                  <PedMiniThumb
                    modelName={entry.model_name}
                    txdName={entry.txd_name}
                    canRender3D={canRender3D}
                    cacheEpoch={cacheEpoch}
                    sizeClass="h-11 w-11"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <span
                        className={`font-mono text-[10px] font-bold ${
                          isDupId ? "text-rose-400" : "text-amber-300"
                        }`}
                      >
                        #{entry.id}
                      </span>
                      <span className="truncate font-mono text-xs font-bold text-zinc-100">
                        {entry.model_name}
                      </span>
                    </div>
                    <div className="mt-0.5 flex items-center gap-1">
                      <span
                        className={`rounded border px-1 py-px text-[9px] font-bold ${pedTypeBadgeClass(
                          entry.default_ped_type,
                        )}`}
                      >
                        {entry.default_ped_type}
                      </span>
                      {traits.length > 0 && (
                        <div className="flex items-center gap-0.5">
                          {traits.map((t) => (
                            <span
                              key={t.key}
                              title={`${t.label}: ${t.shortHint}`}
                              className={`flex h-4 w-4 items-center justify-center rounded border ${t.colorClass}`}
                            >
                              <TraitIcon icon={t.icon} className="h-2.5 w-2.5" />
                            </span>
                          ))}
                        </div>
                      )}
                    </div>
                    <div className="mt-0.5 truncate font-mono text-[9px] text-zinc-500">
                      {entry.behavior}
                    </div>
                  </div>
                </button>
              );
            })}
            {filteredEntries.length === 0 && (
              <div className="p-4 text-center text-xs text-zinc-500">
                Nenhum pedestre encontrado para esse filtro.
              </div>
            )}
          </div>
        </div>

        {/* Right Column: Persistent Ped Header + Unified 4-Tab Workspace */}
        {selectedEntry ? (
          <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
            {/* Persistent Selected Ped Header */}
            <div className="border-b border-zinc-800 bg-zinc-900/55 px-4 py-3 space-y-2.5">
              <div className="flex flex-wrap items-center gap-3.5">
                <PedMiniThumb
                  modelName={selectedEntry.model_name}
                  txdName={selectedEntry.txd_name}
                  canRender3D={canRender3D}
                  cacheEpoch={cacheEpoch}
                  sizeClass="h-20 w-20"
                  eager
                />
                <div className="min-w-0 flex-1 space-y-1.5">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="rounded bg-amber-500/20 px-2 py-0.5 font-mono text-xs font-bold text-amber-300">
                      ID {selectedEntry.id}
                    </span>
                    <h3 className="font-mono text-base font-bold text-zinc-100">
                      {selectedEntry.model_name}
                    </h3>
                    <span
                      className={`rounded border px-2 py-0.5 text-[10px] font-bold ${pedTypeBadgeClass(
                        selectedEntry.default_ped_type,
                      )}`}
                    >
                      {selectedEntry.default_ped_type}
                    </span>
                    <span className="rounded border border-zinc-700 bg-zinc-900 px-2 py-0.5 font-mono text-[10px] text-zinc-300">
                      {selectedEntry.behavior}
                    </span>
                    {duplicateIds.has(selectedEntry.id) && (
                      <span className="flex items-center gap-1 rounded border border-rose-500/50 bg-rose-500/15 px-2 py-0.5 text-[10px] font-bold text-rose-300">
                        <AlertTriangle className="h-3 w-3" />
                        ID duplicado!
                      </span>
                    )}
                  </div>

                  {/* Live Personality Badges with Icons from pedstats.dat + Diplomacy pills from ped.dat */}
                  {(selectedTraits.length > 0 ||
                    (selectedRelationSummary &&
                      (selectedRelationSummary.hateCount > 0 ||
                        selectedRelationSummary.respectCount > 0))) && (
                    <div className="flex flex-wrap items-center gap-1.5">
                      {selectedTraits.map((t) => (
                        <span
                          key={t.key}
                          title={t.shortHint}
                          className={`flex items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-bold ${t.colorClass}`}
                        >
                          <TraitIcon icon={t.icon} className="h-3 w-3" />
                          {t.label}
                        </span>
                      ))}
                      {selectedRelationSummary && selectedRelationSummary.hateCount > 0 && (
                        <button
                          type="button"
                          onClick={() => setSubTab("relations")}
                          title="Clique para editar inimigos em data/ped.dat"
                          className="flex items-center gap-1 rounded-full border border-rose-500/45 bg-rose-500/15 px-2 py-0.5 text-[10px] font-bold text-rose-300 hover:bg-rose-500/25"
                        >
                          <Skull className="h-3 w-3" />
                          {selectedRelationSummary.hateCount} inimigo(s)
                        </button>
                      )}
                      {selectedRelationSummary && selectedRelationSummary.respectCount > 0 && (
                        <button
                          type="button"
                          onClick={() => setSubTab("relations")}
                          title="Clique para editar aliados em data/ped.dat"
                          className="flex items-center gap-1 rounded-full border border-emerald-500/40 bg-emerald-500/12 px-2 py-0.5 text-[10px] font-bold text-emerald-300 hover:bg-emerald-500/22"
                        >
                          <Shield className="h-3 w-3" />
                          {selectedRelationSummary.respectCount} aliado(s)
                        </button>
                      )}
                    </div>
                  )}

                  <div className="flex flex-wrap items-center gap-2 pt-0.5">
                    {voice1Info && (
                      <button
                        onClick={() => playVoiceSample(voice1Info, { kind: "random" })}
                        disabled={loadingClip}
                        className="flex items-center gap-1.5 rounded-md bg-sky-500 px-2.5 py-1 text-[11px] font-bold text-zinc-950 hover:bg-sky-400 disabled:opacity-50"
                      >
                        {loadingClip ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : (
                          <Volume2 className="h-3.5 w-3.5" />
                        )}
                        Ouvir Voz ({selectedEntry.voice1})
                      </button>
                    )}
                    <button
                      onClick={handleDuplicatePed}
                      className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2 py-1 text-[11px] font-semibold text-zinc-200 hover:bg-zinc-800"
                    >
                      <Copy className="h-3.5 w-3.5" />
                      Duplicar
                    </button>
                    <button
                      onClick={handleDeletePed}
                      className="flex items-center gap-1 rounded-md border border-rose-500/40 bg-rose-500/10 px-2 py-1 text-[11px] font-semibold text-rose-300 hover:bg-rose-500/20"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      Remover
                    </button>
                  </div>
                </div>
              </div>

              {/* Unified Sub-Tabs */}
              <div className="flex flex-wrap gap-1.5 pt-1">
                <button
                  onClick={() => setSubTab("general")}
                  title="Identidade, modelo .dff, textura .txd, classe de pedestre, animações e tipos de veículos que pode dirigir (peds.ide)"
                  className={`flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-bold transition ${
                    subTab === "general"
                      ? "border-amber-500/60 bg-amber-500/20 text-amber-200"
                      : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                  }`}
                >
                  <User className="h-3.5 w-3.5" />
                  Geral, Veículos &amp; Rádios
                  <span className="font-mono text-[9px] opacity-75">peds.ide</span>
                  {dirtyIde && <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />}
                </button>

                <button
                  onClick={() => setSubTab("stats")}
                  title="Perfil de personalidade em pedstats.dat: medo, covardia, raiva, respeito às leis, força de ataque, fragilidade e cadência de tiros"
                  className={`flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-bold transition ${
                    subTab === "stats"
                      ? "border-orange-500/60 bg-orange-500/20 text-orange-200"
                      : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                  }`}
                >
                  <Flame className="h-3.5 w-3.5" />
                  Personalidade &amp; Combate
                  <span className="font-mono text-[9px] opacity-75">pedstats.dat</span>
                  {dirtyStats && <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />}
                </button>

                <button
                  onClick={() => setSubTab("voices")}
                  title="Bancos de vozes, reações sonoras e arquivos de áudio SFX em audio/sfx/ (falas de dor, xingamentos, saudações)"
                  className={`flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-bold transition ${
                    subTab === "voices"
                      ? "border-sky-500/60 bg-sky-500/20 text-sky-200"
                      : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                  }`}
                >
                  <Headphones className="h-3.5 w-3.5" />
                  Vozes &amp; Áudio SFX
                  <span className="font-mono text-[9px] opacity-75">SPC_*</span>
                </button>

                <button
                  onClick={() => setSubTab("relations")}
                  title="Matriz de diplomacia e relações em ped.dat: alianças, ódio, respeito, perseguição e conflitos entre facções"
                  className={`flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-bold transition ${
                    subTab === "relations"
                      ? "border-purple-500/60 bg-purple-500/20 text-purple-200"
                      : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                  }`}
                >
                  <HeartHandshake className="h-3.5 w-3.5" />
                  Relações &amp; Gangues
                  <span className="font-mono text-[9px] opacity-75">ped.dat</span>
                  {dirtyRel && <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />}
                </button>
              </div>
            </div>

            {/* Scrollable Sub-Tab Content */}
            <div className="min-h-0 flex-1 overflow-y-auto p-4 space-y-4">
              {/* SUB-TAB 1: GENERAL, VEHICLES & RADIOS (peds.ide) */}
              {subTab === "general" && (
                <>
                  <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3">
                    <div className="flex items-center justify-between">
                      <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-amber-400">
                        <User className="h-3.5 w-3.5" />
                        Identidade, Tipo, Comportamento &amp; Animação (peds.ide)
                      </h4>
                      <span className="font-mono text-[10px] text-zinc-500">
                        Colunas 1–6, 8–9
                      </span>
                    </div>

                    <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
                      <label
                        className="space-y-1"
                        title="ID numérico único do pedestre no GTA San Andreas (coluna 1 do peds.ide). Faixa de civis: 7 a 312; protagonista CJ: 0."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          ID do Modelo
                        </span>
                        <input
                          type="number"
                          min={0}
                          max={65535}
                          value={selectedEntry.id}
                          onChange={(e) => {
                            const val = Number.parseInt(e.target.value, 10);
                            if (!Number.isNaN(val) && val >= 0) {
                              updateSelectedPed({ id: val });
                            }
                          }}
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
                        />
                      </label>

                      <label
                        className="space-y-1"
                        title="Nome do modelo 3D (.dff) dentro dos arquivos .img (sem a extensão .dff). Ex.: fam1, bmyri, bmycr."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          ModelName (.dff)
                        </span>
                        <input
                          value={selectedEntry.model_name}
                          onChange={(e) =>
                            updateSelectedPed({ model_name: e.target.value })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
                        />
                      </label>

                      <label
                        className="space-y-1"
                        title="Nome do dicionário de texturas (.txd) associado ao modelo. Geralmente é o mesmo nome do modelo 3D."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          TxdName (.txd)
                        </span>
                        <input
                          value={selectedEntry.txd_name}
                          onChange={(e) =>
                            updateSelectedPed({ txd_name: e.target.value })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
                        />
                      </label>

                      <label
                        className="space-y-1"
                        title="Classe de IA do pedestre (coluna 4 do peds.ide). Define o papel e os relacionamentos de facção em ped.dat (CIVMALE, CIVFEMALE, COP, GANG1..GANG10, DEALER, etc.)."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          DefaultPedType (Classe / Relações)
                        </span>
                        <input
                          list="peds-studio-ped-types"
                          value={selectedEntry.default_ped_type}
                          onChange={(e) =>
                            updateSelectedPed({ default_ped_type: e.target.value })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
                        />
                        <datalist id="peds-studio-ped-types">
                          {pedTypes.map((pt) => (
                            <option key={pt} value={pt} />
                          ))}
                        </datalist>
                      </label>

                      <label
                        className="space-y-1"
                        title="Nome do perfil de personalidade em data/pedstats.dat (coluna 5). Define covardia, agressividade, precisão de tiro e força de ataque."
                      >
                        <div className="flex items-center justify-between">
                          <span className="text-[11px] font-semibold text-zinc-300">
                            Behavior (Perfil pedstats.dat)
                          </span>
                          <button
                            type="button"
                            onClick={() => setSubTab("stats")}
                            className="text-[10px] font-semibold text-orange-300 hover:underline"
                          >
                            Editar atributos →
                          </button>
                        </div>
                        <input
                          list="peds-studio-behaviors"
                          value={selectedEntry.behavior}
                          onChange={(e) =>
                            updateSelectedPed({ behavior: e.target.value })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
                        />
                        <datalist id="peds-studio-behaviors">
                          {behaviors.map((b) => (
                            <option key={b} value={b} />
                          ))}
                        </datalist>
                      </label>

                      <label
                        className="space-y-1"
                        title="Grupo de animação de postura e estilo de andar (coluna 6 do peds.ide). Ex.: man, woman, fatman, gang1, gang2, rollergirl, jogger."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          AnimGroup (Andar / Postura)
                        </span>
                        <input
                          list="peds-studio-anim-groups"
                          value={selectedEntry.anim_group}
                          onChange={(e) =>
                            updateSelectedPed({ anim_group: e.target.value })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
                        />
                        <datalist id="peds-studio-anim-groups">
                          {animGroups.map((ag) => (
                            <option key={ag} value={ag} />
                          ))}
                        </datalist>
                      </label>

                      <label
                        className="space-y-1"
                        title="Arquivo .ifp de animações secundárias específicas (coluna 8 do peds.ide). Defina 'null' para usar o arquivo padrão ped.ifp."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          AnimFile (.ifp secundário)
                        </span>
                        <input
                          list="peds-studio-anim-files"
                          value={selectedEntry.anim_file}
                          onChange={(e) =>
                            updateSelectedPed({ anim_file: e.target.value })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
                        />
                        <datalist id="peds-studio-anim-files">
                          {animFiles.map((af) => (
                            <option key={af} value={af} />
                          ))}
                        </datalist>
                      </label>

                      <div className="space-y-1">
                        <span
                          className="text-[11px] font-semibold text-zinc-300"
                          title="Máscara de flags de comportamento especial (coluna 9 do peds.ide)."
                        >
                          Flags do Pedestre
                        </span>
                        <div className="flex items-center gap-2">
                          <label
                            title="Flag bit 0x1 (BuysDrugs): quando ativo, este pedestre aceita interagir e comprar drogas de traficantes (DEALER) nas esquinas."
                            className="flex flex-1 cursor-pointer items-center gap-2 rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200 hover:border-zinc-600"
                          >
                            <input
                              type="checkbox"
                              checked={(selectedEntry.flags & 1) !== 0}
                              onChange={(e) =>
                                updateSelectedPed({
                                  flags: e.target.checked
                                    ? selectedEntry.flags | 1
                                    : selectedEntry.flags & ~1,
                                })
                              }
                              className="accent-amber-500"
                            />
                            <span>Compra drogas (BuysDrugs)</span>
                          </label>
                          <input
                            type="number"
                            min={0}
                            value={selectedEntry.flags}
                            onChange={(e) => {
                              const val = Number.parseInt(e.target.value, 10);
                              if (!Number.isNaN(val) && val >= 0) {
                                updateSelectedPed({ flags: val });
                              }
                            }}
                            title="Valor decimal bruto da coluna Flags do peds.ide (ex: 0 para padrão, 1 para BuysDrugs)."
                            className="w-16 rounded border border-zinc-700 bg-zinc-950 px-2 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
                          />
                        </div>
                      </div>

                      <label
                        className="space-y-1"
                        title="Comentário descritivo opcional preservado após o caractere '#' na linha do peds.ide."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          Comentário Inline (# opcional)
                        </span>
                        <input
                          value={selectedEntry.inline_comment ?? ""}
                          placeholder="# observação..."
                          onChange={(e) => {
                            const v = e.target.value;
                            updateSelectedPed({
                              inline_comment: v.trim()
                                ? v.startsWith("#")
                                  ? v
                                  : `# ${v}`
                                : null,
                            });
                          }}
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-300 placeholder-zinc-600 outline-none focus:border-amber-500"
                        />
                      </label>
                    </div>
                  </section>

                  {/* CarsCanDriveMask */}
                  <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-amber-400">
                        <Car className="h-3.5 w-3.5" />
                        Veículos que Pode Dirigir (CarsCanDriveMask)
                      </h4>
                      <div className="flex items-center gap-2">
                        <span className="text-[11px] text-zinc-400">Hex:</span>
                        <input
                          value={selectedEntry.cars_can_drive_mask
                            .toString(16)
                            .toUpperCase()}
                          title="Máscara hexadecimal de 16 bits (coluna 7 do peds.ide). Define as categorias de veículos que este pedestre tem permissão e código para dirigir."
                          onChange={(e) => {
                            const clean = e.target.value.replace(/[^0-9a-fA-F]/g, "");
                            const parsed = clean ? Number.parseInt(clean, 16) : 0;
                            if (!Number.isNaN(parsed)) {
                              updateSelectedPed({
                                cars_can_drive_mask: parsed & 0xffff,
                              });
                            }
                          }}
                          className="w-20 rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-center font-mono text-xs font-bold text-amber-300 outline-none focus:border-amber-500"
                        />
                      </div>
                    </div>

                    <div className="flex flex-wrap gap-1.5">
                      {DRIVE_MASK_PRESETS.map((p) => (
                        <button
                          key={p.label}
                          title={p.hint}
                          onClick={() =>
                            updateSelectedPed({ cars_can_drive_mask: p.mask })
                          }
                          className={`rounded border px-2 py-0.5 text-[10px] font-semibold transition ${
                            selectedEntry.cars_can_drive_mask === p.mask
                              ? "border-amber-500/60 bg-amber-500/20 text-amber-200"
                              : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                          }`}
                        >
                          {p.label}
                        </button>
                      ))}
                    </div>

                    <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-3 lg:grid-cols-4">
                      {CARS_CAN_DRIVE_FLAGS.map((flag) => {
                        const active =
                          (selectedEntry.cars_can_drive_mask & flag.bit) !== 0;
                        return (
                          <label
                            key={flag.hex}
                            title={`${flag.label} (${flag.code} - 0x${flag.hex}): ${flag.hint}`}
                            className={`flex cursor-pointer items-center gap-2 rounded-lg border px-2.5 py-1.5 text-[11px] transition ${
                              active
                                ? "border-emerald-500/45 bg-emerald-500/12 text-emerald-200"
                                : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700"
                            }`}
                          >
                            <input
                              type="checkbox"
                              checked={active}
                              onChange={() => toggleDriveBit(flag.bit)}
                              className="accent-emerald-500"
                            />
                            <div className="min-w-0">
                              <div className="truncate font-semibold">{flag.label}</div>
                              <div className="font-mono text-[9px] text-zinc-500">
                                0x{flag.hex} · {flag.code}
                              </div>
                            </div>
                          </label>
                        );
                      })}
                    </div>
                  </section>

                  {/* Radio Stations */}
                  <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3">
                    <div className="flex items-center justify-between">
                      <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-amber-400">
                        <Radio className="h-3.5 w-3.5" />
                        Estações de Rádio Preferidas (Ao Entrar no Carro)
                      </h4>
                      <span className="font-mono text-[10px] text-zinc-500">
                        Colunas 10–11
                      </span>
                    </div>
                    <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                      <label
                        className="space-y-1"
                        title="Primeira rádio preferida do pedestre (coluna 10 do peds.ide). Ao entrar em um carro como motorista, sintonizará automaticamente nesta estação caso o rádio esteja ligado."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          Radio 1 (Preferência Principal)
                        </span>
                        <select
                          value={selectedEntry.radio1}
                          onChange={(e) =>
                            updateSelectedPed({
                              radio1: Number.parseInt(e.target.value, 10),
                            })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 outline-none focus:border-amber-500"
                        >
                          {SA_RADIO_STATIONS.map((r) => (
                            <option key={r.id} value={r.id}>
                              {r.name}
                            </option>
                          ))}
                          {!SA_RADIO_STATIONS.some(
                            (r) => r.id === selectedEntry.radio1,
                          ) && (
                            <option value={selectedEntry.radio1}>
                              {selectedEntry.radio1} — Personalizado
                            </option>
                          )}
                        </select>
                      </label>

                      <label
                        className="space-y-1"
                        title="Segunda rádio preferida alternativa (coluna 11 do peds.ide). Usada se a rádio primária não estiver disponível ou for trocada."
                      >
                        <span className="text-[11px] font-semibold text-zinc-300">
                          Radio 2 (Preferência Secundária)
                        </span>
                        <select
                          value={selectedEntry.radio2}
                          onChange={(e) =>
                            updateSelectedPed({
                              radio2: Number.parseInt(e.target.value, 10),
                            })
                          }
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 outline-none focus:border-amber-500"
                        >
                          {SA_RADIO_STATIONS.map((r) => (
                            <option key={r.id} value={r.id}>
                              {r.name}
                            </option>
                          ))}
                          {!SA_RADIO_STATIONS.some(
                            (r) => r.id === selectedEntry.radio2,
                          ) && (
                            <option value={selectedEntry.radio2}>
                              {selectedEntry.radio2} — Personalizado
                            </option>
                          )}
                        </select>
                      </label>
                    </div>
                  </section>
                </>
              )}

              {/* SUB-TAB 2: PERSONALITY & COMBAT (pedstats.dat) WITH ICONS */}
              {subTab === "stats" && (
                <>
                  {!pedStats ? (
                    <div className="rounded-xl border border-amber-500/40 bg-amber-500/10 p-4 text-xs text-amber-200">
                      Arquivo <code>data/pedstats.dat</code> não encontrado nesta
                      instalação do GTA.
                    </div>
                  ) : (
                    <>
                      {/* Linked STAT_* Profile Selector & Sharing Info */}
                      <section className="rounded-xl border border-orange-500/35 bg-gradient-to-b from-orange-950/20 to-zinc-900/50 p-3.5 space-y-3">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div>
                            <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-orange-300">
                              <Flame className="h-4 w-4" />
                              Perfil de Personalidade (data/pedstats.dat)
                            </h4>
                            <p className="mt-0.5 text-[11px] text-zinc-400">
                              Este pedestre usa o perfil{" "}
                              <strong className="font-mono text-orange-200">
                                {selectedEntry.behavior}
                              </strong>{" "}
                              (usado por{" "}
                              <strong className="text-zinc-200">
                                {statUsageCounts.get(
                                  selectedEntry.behavior.toUpperCase(),
                                ) ?? 0}{" "}
                                pedestre(s)
                              </strong>{" "}
                              no peds.ide). Você pode trocar o perfil deste pedestre
                              ou ajustar os valores abaixo.
                            </p>
                          </div>

                          <div className="flex items-center gap-2">
                            <select
                              value={selectedEntry.behavior}
                              onChange={(e) =>
                                updateSelectedPed({ behavior: e.target.value })
                              }
                              title="Trocar o perfil STAT_* deste pedestre no peds.ide"
                              className="rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-orange-200 outline-none focus:border-orange-500"
                            >
                              {pedStats.entries.map((st) => (
                                <option key={st.name} value={st.name}>
                                  #{st.index} {st.name} (Medo {st.fear} · Raiva{" "}
                                  {st.temper})
                                </option>
                              ))}
                              {!selectedStatMatch && (
                                <option value={selectedEntry.behavior}>
                                  {selectedEntry.behavior} (não encontrado)
                                </option>
                              )}
                            </select>

                            <button
                              onClick={() => setShowAllStatsProfiles((v) => !v)}
                              className="rounded border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-[11px] font-semibold text-zinc-200 hover:bg-zinc-800"
                            >
                              {showAllStatsProfiles
                                ? "Ocultar Tabela (42)"
                                : "Ver Todos os 42 Perfis"}
                            </button>
                          </div>
                        </div>

                        {/* Quick Archetype Presets with Icons */}
                        {selectedStatMatch && (
                          <div className="space-y-1.5">
                            <div className="text-[10px] font-bold uppercase tracking-wider text-zinc-400">
                              Arquétipos Rápidos (Aplica ao perfil{" "}
                              <code className="text-orange-300">
                                {selectedStatMatch.entry.name}
                              </code>
                              ):
                            </div>
                            <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6">
                              {PERSONALITY_PRESETS.map((preset) => (
                                <button
                                  key={preset.id}
                                  onClick={() => updateSelectedStat(preset.patch)}
                                  title={preset.hint}
                                  className={`flex flex-col items-center gap-1 rounded-lg border p-2 text-center transition ${preset.colorClass}`}
                                >
                                  <TraitIcon icon={preset.icon} className="h-5 w-5" />
                                  <span className="text-[11px] font-bold leading-tight">
                                    {preset.label}
                                  </span>
                                  <span className="text-[9px] opacity-75 leading-tight">
                                    {preset.hint}
                                  </span>
                                </button>
                              ))}
                            </div>
                          </div>
                        )}
                      </section>

                      {!selectedStatMatch ? (
                        <div className="rounded-xl border border-amber-500/40 bg-amber-500/10 p-4 text-xs text-amber-200">
                          O comportamento{" "}
                          <code className="font-bold">{selectedEntry.behavior}</code>{" "}
                          não existe em <code>pedstats.dat</code>. Selecione um dos{" "}
                          {pedStats.entries.length} perfis válidos no seletor acima.
                        </div>
                      ) : (
                        <>
                          {/* Core Emotional & Social Traits (0–100) with Big Expressive Icons */}
                          <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3">
                            <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-amber-400">
                              <Sparkles className="h-3.5 w-3.5" />
                              Temperamento, Coragem &amp; Comportamento Social (0–100)
                            </h4>

                            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                              {/* Fear / Cowardice */}
                              <div
                                title="Medo / Covardia (0 a 100): Define a propensão a fugir em pânico, gritar ou se agachar ao ouvir tiros ou ver o jogador armado."
                                className="rounded-lg border border-sky-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-sky-500/40 bg-sky-500/15 text-sky-300">
                                      <Ghost className="h-4 w-4" />
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Medo / Covardia (Fear)
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        0 = Destemido · 100 = Foge de tudo
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    min={0}
                                    max={100}
                                    value={selectedStatMatch.entry.fear}
                                    onChange={(e) => {
                                      const v = Number.parseInt(e.target.value, 10);
                                      if (!Number.isNaN(v)) {
                                        updateSelectedStat({
                                          fear: Math.max(0, Math.min(100, v)),
                                        });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-center font-mono text-xs font-bold text-sky-300 outline-none focus:border-sky-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={0}
                                  max={100}
                                  value={selectedStatMatch.entry.fear}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      fear: Number.parseInt(e.target.value, 10),
                                    })
                                  }
                                  className="w-full accent-sky-400"
                                />
                                <div className="flex justify-between text-[9px] text-zinc-500">
                                  <span>Sem medo</span>
                                  <span>Cauteloso</span>
                                  <span>Muito covarde</span>
                                </div>
                              </div>

                              {/* Temper / Anger */}
                              <div
                                title="Raiva / Temperamento (0 a 100): Determina o pavio curto do pedestre ao sofrer colisões, buzinas ou empurrões nas ruas."
                                className="rounded-lg border border-orange-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-orange-500/40 bg-orange-500/15 text-orange-300">
                                      <Flame className="h-4 w-4" />
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Raiva / Temperamento (Temper)
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        0 = Calmo · 100 = Muito bravo / explode fácil
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    min={0}
                                    max={100}
                                    value={selectedStatMatch.entry.temper}
                                    onChange={(e) => {
                                      const v = Number.parseInt(e.target.value, 10);
                                      if (!Number.isNaN(v)) {
                                        updateSelectedStat({
                                          temper: Math.max(0, Math.min(100, v)),
                                        });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-center font-mono text-xs font-bold text-orange-300 outline-none focus:border-orange-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={0}
                                  max={100}
                                  value={selectedStatMatch.entry.temper}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      temper: Number.parseInt(e.target.value, 10),
                                    })
                                  }
                                  className="w-full accent-orange-500"
                                />
                                <div className="flex justify-between text-[9px] text-zinc-500">
                                  <span>Pacífico</span>
                                  <span>Irritadiço</span>
                                  <span>Furioso</span>
                                </div>
                              </div>

                              {/* Lawfulness */}
                              <div
                                title="Respeito à Lei (0 a 100): Cidadãos exemplares evitam brigas e chamam a polícia. Criminosos possuem valores baixos e ignoram autoridades."
                                className="rounded-lg border border-emerald-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-emerald-500/40 bg-emerald-500/15 text-emerald-300">
                                      <Scale className="h-4 w-4" />
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Respeito à Lei (Lawfulness)
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        0 = Fora da lei · 100 = Escoteiro / certinho
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    min={0}
                                    max={100}
                                    value={selectedStatMatch.entry.lawfulness}
                                    onChange={(e) => {
                                      const v = Number.parseInt(e.target.value, 10);
                                      if (!Number.isNaN(v)) {
                                        updateSelectedStat({
                                          lawfulness: Math.max(0, Math.min(100, v)),
                                        });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-center font-mono text-xs font-bold text-emerald-300 outline-none focus:border-emerald-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={0}
                                  max={100}
                                  value={selectedStatMatch.entry.lawfulness}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      lawfulness: Number.parseInt(e.target.value, 10),
                                    })
                                  }
                                  className="w-full accent-emerald-500"
                                />
                                <div className="flex justify-between text-[9px] text-zinc-500">
                                  <span>Criminoso</span>
                                  <span>Comum</span>
                                  <span>Exemplar</span>
                                </div>
                              </div>

                              {/* Sexiness */}
                              <div
                                title="Atratividade / Carisma (0 a 100): Valores elevados fazem pedestres do sexo oposto pararem para elogiar e olhar nas calçadas."
                                className="rounded-lg border border-pink-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-pink-500/40 bg-pink-500/15 text-pink-300">
                                      <Sparkles className="h-4 w-4" />
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Atratividade / Carisma (Sexiness)
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        0 = Mínima · 100 = Máxima (chama atenção na rua)
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    min={0}
                                    max={100}
                                    value={selectedStatMatch.entry.sexiness}
                                    onChange={(e) => {
                                      const v = Number.parseInt(e.target.value, 10);
                                      if (!Number.isNaN(v)) {
                                        updateSelectedStat({
                                          sexiness: Math.max(0, Math.min(100, v)),
                                        });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-center font-mono text-xs font-bold text-pink-300 outline-none focus:border-pink-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={0}
                                  max={100}
                                  value={selectedStatMatch.entry.sexiness}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      sexiness: Number.parseInt(e.target.value, 10),
                                    })
                                  }
                                  className="w-full accent-pink-500"
                                />
                                <div className="flex justify-between text-[9px] text-zinc-500">
                                  <span>Discreto</span>
                                  <span>Médio</span>
                                  <span>Chamativo</span>
                                </div>
                              </div>
                            </div>
                          </section>

                          {/* Combat, Movement & Reflexes with Icons */}
                          <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3">
                            <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-rose-300">
                              <Swords className="h-3.5 w-3.5" />
                              Combate, Resistência &amp; Fuga
                            </h4>

                            <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
                              {/* Attack Strength */}
                              <div
                                title="Força de Ataque: Multiplicador de dano aplicado aos socos e chutes corporais deste pedestre (1.0 = dano padrão)."
                                className="rounded-lg border border-rose-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-rose-500/40 bg-rose-500/15 text-rose-300">
                                      <Swords className="h-4 w-4" />
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Força de Ataque
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        Multiplicador de dano causado
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    step={0.1}
                                    min={0.1}
                                    max={10}
                                    value={selectedStatMatch.entry.attack_strength}
                                    onChange={(e) => {
                                      const v = Number.parseFloat(e.target.value);
                                      if (!Number.isNaN(v) && v >= 0) {
                                        updateSelectedStat({ attack_strength: v });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-1 text-center font-mono text-xs font-bold text-rose-300 outline-none focus:border-rose-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={0.1}
                                  max={4.0}
                                  step={0.1}
                                  value={Math.min(
                                    4.0,
                                    selectedStatMatch.entry.attack_strength,
                                  )}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      attack_strength: Number.parseFloat(
                                        e.target.value,
                                      ),
                                    })
                                  }
                                  className="w-full accent-rose-500"
                                />
                              </div>

                              {/* Defend Weakness */}
                              <div
                                title="Fragilidade (DefendWeakness): Multiplicador de dano recebido. Valores baixos (<0.7) criam pedestres resistentes como tanques; valores altos (>1.5) tornam muito frágeis."
                                className="rounded-lg border border-amber-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-amber-500/40 bg-amber-500/15 text-amber-300">
                                      {selectedStatMatch.entry.defend_weakness <= 0.8 ? (
                                        <Shield className="h-4 w-4 text-cyan-300" />
                                      ) : (
                                        <ShieldAlert className="h-4 w-4" />
                                      )}
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Fragilidade (DefendWeakness)
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        {selectedStatMatch.entry.defend_weakness <= 0.75
                                          ? "Tanque (recebe pouco dano)"
                                          : selectedStatMatch.entry.defend_weakness >= 1.6
                                            ? "Frágil (recebe muito dano)"
                                            : "Dano recebido normal"}
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    step={0.1}
                                    min={0.1}
                                    max={10}
                                    value={selectedStatMatch.entry.defend_weakness}
                                    onChange={(e) => {
                                      const v = Number.parseFloat(e.target.value);
                                      if (!Number.isNaN(v) && v >= 0) {
                                        updateSelectedStat({ defend_weakness: v });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-1 text-center font-mono text-xs font-bold text-amber-300 outline-none focus:border-amber-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={0.1}
                                  max={4.0}
                                  step={0.1}
                                  value={Math.min(
                                    4.0,
                                    selectedStatMatch.entry.defend_weakness,
                                  )}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      defend_weakness: Number.parseFloat(
                                        e.target.value,
                                      ),
                                    })
                                  }
                                  className="w-full accent-amber-500"
                                />
                              </div>

                              {/* Shooting Rate */}
                              <div
                                title="Taxa de Disparo (0 a 100): Cadência e frequência de tiros disparados quando este pedestre está empunhando armas de fogo em combate."
                                className="rounded-lg border border-red-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-red-500/40 bg-red-500/15 text-red-300">
                                      <Crosshair className="h-4 w-4" />
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Taxa de Disparo
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        Frequência de tiros (0–100)
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    min={0}
                                    max={100}
                                    value={selectedStatMatch.entry.shooting_rate}
                                    onChange={(e) => {
                                      const v = Number.parseInt(e.target.value, 10);
                                      if (!Number.isNaN(v)) {
                                        updateSelectedStat({
                                          shooting_rate: Math.max(0, Math.min(100, v)),
                                        });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-1 text-center font-mono text-xs font-bold text-red-300 outline-none focus:border-red-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={0}
                                  max={100}
                                  value={selectedStatMatch.entry.shooting_rate}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      shooting_rate: Number.parseInt(
                                        e.target.value,
                                        10,
                                      ),
                                    })
                                  }
                                  className="w-full accent-red-500"
                                />
                              </div>

                              {/* Flee Distance */}
                              <div
                                title="Distância de Fuga (em metros): Distância que o pedestre corre em disparada antes de parar e verificar se a ameaça passou."
                                className="rounded-lg border border-cyan-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-cyan-500/40 bg-cyan-500/15 text-cyan-300">
                                      <Footprints className="h-4 w-4" />
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Distância de Fuga
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        Metros que corre ao fugir
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    step={0.5}
                                    min={0}
                                    max={100}
                                    value={selectedStatMatch.entry.flee_distance}
                                    onChange={(e) => {
                                      const v = Number.parseFloat(e.target.value);
                                      if (!Number.isNaN(v) && v >= 0) {
                                        updateSelectedStat({ flee_distance: v });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-1 text-center font-mono text-xs font-bold text-cyan-300 outline-none focus:border-cyan-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={0}
                                  max={50}
                                  step={1}
                                  value={Math.min(
                                    50,
                                    selectedStatMatch.entry.flee_distance,
                                  )}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      flee_distance: Number.parseFloat(e.target.value),
                                    })
                                  }
                                  className="w-full accent-cyan-400"
                                />
                              </div>

                              {/* Heading Change Rate */}
                              <div
                                title="Velocidade de Giro (graus por frame): Velocidade com que o pedestre altera sua orientação ao fazer curvas correndo ou perseguindo um inimigo."
                                className="rounded-lg border border-violet-500/30 bg-zinc-950/80 p-3 space-y-2"
                              >
                                <div className="flex items-center justify-between gap-2">
                                  <div className="flex items-center gap-2">
                                    <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-violet-500/40 bg-violet-500/15 text-violet-300">
                                      <Compass className="h-4 w-4" />
                                    </div>
                                    <div>
                                      <div className="text-xs font-bold text-zinc-100">
                                        Velocidade de Giro
                                      </div>
                                      <div className="text-[10px] text-zinc-400">
                                        Graus por frame (HeadingChangeRate)
                                      </div>
                                    </div>
                                  </div>
                                  <input
                                    type="number"
                                    step={0.5}
                                    min={1}
                                    max={45}
                                    value={selectedStatMatch.entry.heading_change_rate}
                                    onChange={(e) => {
                                      const v = Number.parseFloat(e.target.value);
                                      if (!Number.isNaN(v) && v >= 0) {
                                        updateSelectedStat({ heading_change_rate: v });
                                      }
                                    }}
                                    className="w-16 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-1 text-center font-mono text-xs font-bold text-violet-300 outline-none focus:border-violet-500"
                                  />
                                </div>
                                <input
                                  type="range"
                                  min={1}
                                  max={25}
                                  step={0.5}
                                  value={Math.min(
                                    25,
                                    selectedStatMatch.entry.heading_change_rate,
                                  )}
                                  onChange={(e) =>
                                    updateSelectedStat({
                                      heading_change_rate: Number.parseFloat(
                                        e.target.value,
                                      ),
                                    })
                                  }
                                  className="w-full accent-violet-400"
                                />
                              </div>
                            </div>
                          </section>

                          {/* AI Decision Maker with Icons */}
                          <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3">
                            <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-purple-300">
                              <Brain className="h-3.5 w-3.5" />
                              IA / Tomador de Decisão Padrão (DefaultDecisionMaker)
                            </h4>
                            <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6">
                              {DECISION_MAKERS.map((dm) => {
                                const isSel =
                                  selectedStatMatch.entry.default_decision_maker ===
                                  dm.id;
                                return (
                                  <button
                                    key={dm.id}
                                    onClick={() =>
                                      updateSelectedStat({
                                        default_decision_maker: dm.id,
                                      })
                                    }
                                    title={`${dm.label} (ID ${dm.id} - ${dm.code}): ${dm.hint}`}
                                    className={`flex flex-col items-center gap-1 rounded-lg border p-2.5 text-center transition ${
                                      isSel
                                        ? "border-purple-400 bg-purple-500/20 text-purple-100"
                                        : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                                    }`}
                                  >
                                    <DecisionIcon icon={dm.icon} className="h-5 w-5" />
                                    <span className="text-[11px] font-bold leading-tight">
                                      {dm.id} · {dm.label}
                                    </span>
                                    <span className="text-[9px] opacity-75 leading-tight">
                                      {dm.hint}
                                    </span>
                                  </button>
                                );
                              })}
                            </div>
                          </section>
                        </>
                      )}

                      {/* Optional Full 42-profile overview table */}
                      {showAllStatsProfiles && (
                        <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-2">
                          <div className="flex items-center justify-between">
                            <h4 className="text-xs font-bold uppercase tracking-wider text-zinc-300">
                              Todos os {pedStats.entries.length} Perfis do pedstats.dat
                            </h4>
                            <span className="text-[10px] text-amber-300">
                              Ordem fixa exigida pelo motor do GTA SA (clique para atribuir ao pedestre)
                            </span>
                          </div>
                          <div className="max-h-64 overflow-y-auto rounded border border-zinc-800">
                            <table className="w-full text-left font-mono text-[11px]">
                              <thead className="sticky top-0 bg-zinc-900 text-[10px] text-zinc-400">
                                <tr>
                                  <th className="px-2 py-1">#</th>
                                  <th className="px-2 py-1">Perfil</th>
                                  <th className="px-2 py-1">Traços</th>
                                  <th className="px-2 py-1">Medo</th>
                                  <th className="px-2 py-1">Raiva</th>
                                  <th className="px-2 py-1">Lei</th>
                                  <th className="px-2 py-1">Atq</th>
                                  <th className="px-2 py-1">Frag</th>
                                  <th className="px-2 py-1">Tiro</th>
                                </tr>
                              </thead>
                              <tbody className="divide-y divide-zinc-800/70">
                                {pedStats.entries.map((st) => {
                                  const isCur =
                                    st.name.toUpperCase() ===
                                    selectedEntry.behavior.toUpperCase();
                                  const tList = computeTraits(st).slice(0, 3);
                                  return (
                                    <tr
                                      key={st.name}
                                      onClick={() =>
                                        updateSelectedPed({ behavior: st.name })
                                      }
                                      className={`cursor-pointer transition ${
                                        isCur
                                          ? "bg-orange-500/15 text-orange-200"
                                          : "hover:bg-zinc-900/80 text-zinc-300"
                                      }`}
                                    >
                                      <td className="px-2 py-1 text-zinc-500">
                                        {st.index}
                                      </td>
                                      <td className="px-2 py-1 font-bold">{st.name}</td>
                                      <td className="px-2 py-1">
                                        <div className="flex items-center gap-1">
                                          {tList.map((t) => (
                                            <span
                                              key={t.key}
                                              title={t.label}
                                              className={`flex h-4 w-4 items-center justify-center rounded border ${t.colorClass}`}
                                            >
                                              <TraitIcon
                                                icon={t.icon}
                                                className="h-2.5 w-2.5"
                                              />
                                            </span>
                                          ))}
                                        </div>
                                      </td>
                                      <td className="px-2 py-1 text-sky-300">{st.fear}</td>
                                      <td className="px-2 py-1 text-orange-300">
                                        {st.temper}
                                      </td>
                                      <td className="px-2 py-1 text-emerald-300">
                                        {st.lawfulness}
                                      </td>
                                      <td className="px-2 py-1 text-rose-300">
                                        {st.attack_strength.toFixed(1)}
                                      </td>
                                      <td className="px-2 py-1 text-amber-300">
                                        {st.defend_weakness.toFixed(1)}
                                      </td>
                                      <td className="px-2 py-1 text-red-300">
                                        {st.shooting_rate}
                                      </td>
                                    </tr>
                                  );
                                })}
                              </tbody>
                            </table>
                          </div>
                        </section>
                      )}
                    </>
                  )}
                </>
              )}

              {/* SUB-TAB 3: VOICES & LIVE SFX PREVIEW */}
              {subTab === "voices" && (
                <section className="rounded-xl border border-sky-500/35 bg-gradient-to-b from-sky-950/20 to-zinc-900/50 p-3.5 space-y-3.5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-sky-300">
                      <Headphones className="h-4 w-4" />
                      Voz do Pedestre &amp; Prévia Real de Áudio (SFX)
                    </h4>
                    <button
                      onClick={() => setShowVoiceBrowser((v) => !v)}
                      className="rounded border border-sky-500/40 bg-sky-500/15 px-2.5 py-1 text-[11px] font-semibold text-sky-200 hover:bg-sky-500/25"
                    >
                      {showVoiceBrowser
                        ? "Ocultar Catálogo de Vozes"
                        : `Explorar & Ouvir Outras Vozes (${voices.length})`}
                    </button>
                  </div>

                  <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
                    <label
                      className="space-y-1"
                      title="Tipo de voz de áudio (coluna 12 do peds.ide). Determina o arquivo .sfx do qual os bancos de voz do pedestre serão carregados (SPC_GA civis gerais, SPC_NA gangues, SPC_EA emergência, etc.)."
                    >
                      <span className="text-[11px] font-semibold text-zinc-300">
                        AudioPedType (Arquivo SFX)
                      </span>
                      <select
                        value={selectedEntry.audio_ped_type}
                        onChange={(e) =>
                          updateSelectedPed({ audio_ped_type: e.target.value })
                        }
                        className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-sky-500"
                      >
                        {AUDIO_PED_TYPES.map((t) => (
                          <option key={t.value} value={t.value}>
                            {t.label} ({t.archive})
                          </option>
                        ))}
                        {!AUDIO_PED_TYPES.some(
                          (t) => t.value === selectedEntry.audio_ped_type,
                        ) && (
                          <option value={selectedEntry.audio_ped_type}>
                            {selectedEntry.audio_ped_type}
                          </option>
                        )}
                      </select>
                    </label>

                    <div
                      className="space-y-1"
                      title="Identificador do banco de voz primário (coluna 13 do peds.ide). Contém falas de cumprimento, reação a sustos, buzinas e dor física."
                    >
                      <div className="flex items-center justify-between">
                        <span className="text-[11px] font-semibold text-zinc-300">
                          Voice 1 (Início do intervalo)
                        </span>
                        <button
                          onClick={() => setActiveVoiceSlot("voice1")}
                          title="Carregar faixas sonoras do banco de voz 1 para reprodução imediata"
                          className={`rounded px-1.5 py-px text-[9px] font-bold ${
                            activeVoiceSlot === "voice1"
                              ? "bg-sky-500 text-zinc-950"
                              : "bg-zinc-800 text-zinc-400 hover:text-zinc-200"
                          }`}
                        >
                          Ouvir Voz 1
                        </button>
                      </div>
                      <input
                        value={selectedEntry.voice1}
                        onChange={(e) =>
                          updateSelectedPed({ voice1: e.target.value })
                        }
                        className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-sky-200 outline-none focus:border-sky-500"
                      />
                      {voice1Info ? (
                        <div className="font-mono text-[10px] text-emerald-400">
                          {voice1Info.sfx_archive} · Bank_
                          {String(voice1Info.bank_1based).padStart(3, "0")} (
                          {voice1Info.category_label})
                        </div>
                      ) : selectedEntry.voice1 !== "0" ? (
                        <div className="text-[10px] text-amber-400">
                          Voz não encontrada no executável vanilla (typo/custom)
                        </div>
                      ) : (
                        <div className="text-[10px] text-zinc-500">
                          0 = sem voz (especial/cutscene)
                        </div>
                      )}
                    </div>

                    <div
                      className="space-y-1"
                      title="Identificador do banco de voz secundário ou limite do intervalo (coluna 14 do peds.ide). Se diferente da voz 1, o jogo sorteia variações de falas."
                    >
                      <div className="flex items-center justify-between">
                        <span className="text-[11px] font-semibold text-zinc-300">
                          Voice 2 (Fim do intervalo)
                        </span>
                        <button
                          onClick={() => setActiveVoiceSlot("voice2")}
                          title="Carregar faixas sonoras do banco de voz 2 para reprodução imediata"
                          className={`rounded px-1.5 py-px text-[9px] font-bold ${
                            activeVoiceSlot === "voice2"
                              ? "bg-sky-500 text-zinc-950"
                              : "bg-zinc-800 text-zinc-400 hover:text-zinc-200"
                          }`}
                        >
                          Ouvir Voz 2
                        </button>
                      </div>
                      <input
                        value={selectedEntry.voice2}
                        onChange={(e) =>
                          updateSelectedPed({ voice2: e.target.value })
                        }
                        className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-sky-200 outline-none focus:border-sky-500"
                      />
                      {voice2Info ? (
                        <div className="font-mono text-[10px] text-emerald-400">
                          {voice2Info.sfx_archive} · Bank_
                          {String(voice2Info.bank_1based).padStart(3, "0")}
                        </div>
                      ) : selectedEntry.voice2 !== "0" ? (
                        <div className="text-[10px] text-amber-400">
                          Voz não encontrada no executável vanilla
                        </div>
                      ) : (
                        <div className="text-[10px] text-zinc-500">0 = sem voz</div>
                      )}
                    </div>
                  </div>

                  {voice1Info &&
                    voice1Info.audio_ped_type !== selectedEntry.audio_ped_type && (
                      <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-500/45 bg-amber-500/12 px-3 py-2 text-[11px] text-amber-200">
                        <div className="flex items-center gap-2">
                          <AlertTriangle className="h-4 w-4 shrink-0 text-amber-400" />
                          <span>
                            <strong>{voice1Info.voice_name}</strong> pertence a{" "}
                            <code className="font-bold">
                              {voice1Info.audio_ped_type}
                            </code>{" "}
                            ({voice1Info.sfx_archive}), mas o pedestre está com{" "}
                            <code className="font-bold">
                              {selectedEntry.audio_ped_type}
                            </code>
                            .
                          </span>
                        </div>
                        <button
                          onClick={() =>
                            updateSelectedPed({
                              audio_ped_type: voice1Info.audio_ped_type,
                            })
                          }
                          className="rounded bg-amber-500 px-2 py-0.5 text-[10px] font-bold text-zinc-950 hover:bg-amber-400"
                        >
                          Corrigir para {voice1Info.audio_ped_type}
                        </button>
                      </div>
                    )}

                  {/* Selected Voice Clip Player */}
                  <div className="rounded-lg border border-zinc-800 bg-zinc-950/80 p-3 space-y-2.5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <div className="text-[11px] font-bold text-zinc-100">
                          Prévia da Voz Selecionada (
                          {activeVoiceSlot === "voice1" ? "Voice 1" : "Voice 2"}):{" "}
                          <span className="font-mono text-sky-300">
                            {activeVoiceName || "—"}
                          </span>
                        </div>
                        <div className="text-[10px] text-zinc-400">
                          {activeVoiceInfo
                            ? `${activeVoiceInfo.sfx_archive} · Bank_${String(
                                activeVoiceInfo.bank_1based,
                              ).padStart(3, "0")} · ${
                                loadingBankFor === activeVoiceInfo.voice_name
                                  ? "carregando falas..."
                                  : `${selectedVoiceSounds.length} falas disponíveis no jogo`
                              }`
                            : "Selecione uma voz válida abaixo para ouvir as falas."}
                        </div>
                      </div>

                      {activeVoiceInfo && (
                        <div className="flex items-center gap-1.5">
                          <button
                            onClick={() =>
                              playVoiceSample(activeVoiceInfo, { kind: "random" })
                            }
                            disabled={loadingClip}
                            className="flex items-center gap-1 rounded bg-sky-500 px-2.5 py-1 text-[11px] font-bold text-zinc-950 hover:bg-sky-400 disabled:opacity-50"
                          >
                            <Shuffle className="h-3.5 w-3.5" />
                            Fala Aleatória
                          </button>
                          <button
                            onClick={() =>
                              playVoiceSample(activeVoiceInfo, { kind: "next" })
                            }
                            disabled={loadingClip}
                            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-[11px] font-semibold text-zinc-200 hover:bg-zinc-800 disabled:opacity-50"
                          >
                            <SkipForward className="h-3.5 w-3.5" />
                            Próxima
                          </button>
                          {playingVoiceKey && (
                            <button
                              onClick={stopAudio}
                              className="flex items-center gap-1 rounded border border-rose-500/40 bg-rose-500/15 px-2 py-1 text-[11px] font-semibold text-rose-200 hover:bg-rose-500/25"
                            >
                              <Square className="h-3 w-3 fill-current" />
                              Parar
                            </button>
                          )}
                        </div>
                      )}
                    </div>

                    {activeVoiceInfo && selectedVoiceSounds.length > 0 && (
                      <div className="flex max-h-24 flex-wrap gap-1 overflow-y-auto pt-1">
                        {selectedVoiceSounds.slice(0, 60).map((snd) => {
                          const isPlayingThis =
                            playingVoiceKey === activeVoiceInfo.voice_name &&
                            playingSoundIdx === snd.sound_index_1based;
                          return (
                            <button
                              key={snd.sound_index_1based}
                              onClick={() =>
                                playVoiceSample(activeVoiceInfo, {
                                  kind: "index",
                                  sound1Based: snd.sound_index_1based,
                                })
                              }
                              title={`Ouvir ${snd.official_name} (${snd.duration_secs.toFixed(2)}s · ${snd.sample_rate}Hz)`}
                              className={`flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono text-[10px] transition ${
                                isPlayingThis
                                  ? "border-sky-400 bg-sky-500 font-bold text-zinc-950"
                                  : "border-zinc-800 bg-zinc-900 text-zinc-300 hover:border-sky-500/50 hover:text-sky-200"
                              }`}
                            >
                              <Play className="h-2.5 w-2.5 fill-current" />#
                              {snd.sound_index_1based}
                              <span
                                className={`text-[9px] ${
                                  isPlayingThis ? "text-zinc-900" : "text-zinc-500"
                                }`}
                              >
                                {snd.duration_secs.toFixed(1)}s
                              </span>
                            </button>
                          );
                        })}
                        {selectedVoiceSounds.length > 60 && (
                          <span className="self-center px-1.5 text-[10px] text-zinc-500">
                            +{selectedVoiceSounds.length - 60} falas
                          </span>
                        )}
                      </div>
                    )}
                  </div>

                  {/* Full Audition Voice Browser */}
                  {showVoiceBrowser && (
                    <div className="rounded-lg border border-zinc-800 bg-zinc-950/90 p-3 space-y-2.5">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="text-[11px] font-bold text-zinc-200">
                          Catálogo Completo de Vozes — Clique em{" "}
                          <span className="text-sky-300">▶ Ouvir</span> antes de
                          escolher!
                        </div>
                        <span className="font-mono text-[10px] text-zinc-500">
                          {filteredVoices.length} de {voices.length} vozes
                        </span>
                      </div>

                      <div className="flex flex-wrap items-center gap-2">
                        <div className="relative min-w-[200px] flex-1">
                          <Search className="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
                          <input
                            value={voiceSearch}
                            onChange={(e) => setVoiceSearch(e.target.value)}
                            placeholder="Buscar voz (ex: LAPD, BALLAS, GROVE, FAM, BFORI)..."
                            className="w-full rounded border border-zinc-800 bg-zinc-900 py-1 pl-7 pr-2 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-sky-500"
                          />
                        </div>
                        <div className="flex flex-wrap gap-1 text-[10px]">
                          {(
                            [
                              ["ALL", "Todas"],
                              ["PED_TYPE_GEN", "Civis (GA)"],
                              ["PED_TYPE_GANG", "Gangues (NA)"],
                              ["PED_TYPE_EMG", "Polícia/Emerg (EA)"],
                              ["PED_TYPE_GFD", "Lojas/Namor. (FA)"],
                              ["PED_TYPE_PLAYER", "CJ (PA)"],
                            ] as [VoiceCategoryFilter, string][]
                          ).map(([catKey, label]) => (
                            <button
                              key={catKey}
                              onClick={() => setVoiceCatFilter(catKey)}
                              className={`rounded border px-2 py-0.5 font-semibold transition ${
                                voiceCatFilter === catKey
                                  ? "border-sky-500/60 bg-sky-500/20 text-sky-200"
                                  : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                              }`}
                            >
                              {label}
                            </button>
                          ))}
                        </div>
                      </div>

                      <div className="max-h-72 overflow-y-auto divide-y divide-zinc-800/60 rounded border border-zinc-800/80">
                        {filteredVoices.map((v) => {
                          const isV1 =
                            selectedEntry.voice1.toUpperCase() ===
                            v.voice_name.toUpperCase();
                          const isV2 =
                            selectedEntry.voice2.toUpperCase() ===
                            v.voice_name.toUpperCase();
                          const isPlaying = playingVoiceKey === v.voice_name;

                          return (
                            <div
                              key={v.voice_name}
                              className={`flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5 text-xs transition ${
                                isPlaying
                                  ? "bg-sky-500/15"
                                  : isV1 || isV2
                                    ? "bg-emerald-500/10"
                                    : "hover:bg-zinc-900/80"
                              }`}
                            >
                              <div className="flex min-w-0 items-center gap-2">
                                <button
                                  onClick={() =>
                                    isPlaying
                                      ? stopAudio()
                                      : playVoiceSample(v, { kind: "random" })
                                  }
                                  title={`Ouvir prévia de ${v.voice_name}`}
                                  className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-full border transition ${
                                    isPlaying
                                      ? "border-sky-400 bg-sky-500 text-zinc-950"
                                      : "border-sky-500/40 bg-sky-500/15 text-sky-300 hover:bg-sky-500 hover:text-zinc-950"
                                  }`}
                                >
                                  {isPlaying ? (
                                    <Square className="h-3 w-3 fill-current" />
                                  ) : (
                                    <Play className="h-3 w-3 fill-current" />
                                  )}
                                </button>

                                <div className="min-w-0">
                                  <div className="flex items-center gap-1.5">
                                    <span className="font-mono text-xs font-bold text-zinc-100">
                                      {v.voice_name}
                                    </span>
                                    {(isV1 || isV2) && (
                                      <span className="flex items-center gap-0.5 rounded bg-emerald-500/20 px-1.5 py-px text-[9px] font-bold text-emerald-300">
                                        <Check className="h-2.5 w-2.5" />
                                        {isV1 && isV2
                                          ? "Atual"
                                          : isV1
                                            ? "Voz 1"
                                            : "Voz 2"}
                                      </span>
                                    )}
                                  </div>
                                  <div className="font-mono text-[10px] text-zinc-500">
                                    {v.sfx_archive} · Bank_
                                    {String(v.bank_1based).padStart(3, "0")} ·{" "}
                                    {v.category_label}
                                  </div>
                                </div>
                              </div>

                              <div className="flex items-center gap-1">
                                <button
                                  onClick={() =>
                                    playVoiceSample(v, { kind: "next" })
                                  }
                                  title="Ouvir outra fala desta voz"
                                  className="rounded border border-zinc-700 bg-zinc-900 px-1.5 py-1 text-[10px] text-zinc-300 hover:border-sky-500/50 hover:text-sky-200"
                                >
                                  <SkipForward className="h-3 w-3" />
                                </button>
                                <button
                                  onClick={() => applyVoiceChoice(v, "both")}
                                  className="rounded border border-emerald-500/40 bg-emerald-500/20 px-2 py-0.5 text-[10px] font-bold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
                                >
                                  Usar Voz
                                </button>
                                <button
                                  onClick={() => applyVoiceChoice(v, "voice1")}
                                  className="rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-300 hover:border-zinc-500 hover:text-zinc-100"
                                >
                                  V1
                                </button>
                                <button
                                  onClick={() => applyVoiceChoice(v, "voice2")}
                                  className="rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-300 hover:border-zinc-500 hover:text-zinc-100"
                                >
                                  V2
                                </button>
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    </div>
                  )}
                </section>
              )}

              {/* SUB-TAB 4: RELATIONS & GANGS (ped.dat) */}
              {subTab === "relations" && (
                <>
                  {!pedRelations ? (
                    <div className="rounded-xl border border-amber-500/40 bg-amber-500/10 p-4 text-xs text-amber-200">
                      Arquivo <code>data/ped.dat</code> não encontrado nesta instalação.
                    </div>
                  ) : (
                    <DataPedRelationsPanel
                      selectedPedType={selectedEntry.default_ped_type}
                      pedRelations={pedRelations}
                      onChangeRelations={(updater) =>
                        setPedRelations((prev) => (prev ? updater(prev) : prev))
                      }
                      notify={notify}
                    />
                  )}
                </>
              )}
            </div>
          </div>
        ) : (
          <div className="flex flex-1 items-center justify-center text-xs text-zinc-500">
            Selecione um pedestre na lista à esquerda para editar.
          </div>
        )}
      </div>
    </div>
  );
}
