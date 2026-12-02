import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  Loader2,
  Search,
  Shirt,
  Sparkles,
  Store,
  Trash2,
  X,
} from "lucide-react";
import {
  dataApi,
  type ShoppingDatDto,
  type ShoppingItem,
} from "../api/dataApi";
import {
  DEFAULT_CJ_OUTFIT,
  type DirectorCjOutfit,
  type DirectorCjSlotKey,
} from "../types/director";
import {
  adaptiveThumbBgClass,
  isometricThumbRenderer,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

export interface DirectorCjPresetDef {
  id: string;
  label: string;
  emoji: string;
  outfit: DirectorCjOutfit;
}

export const DIRECTOR_CJ_OUTFIT_PRESETS: DirectorCjPresetDef[] = [
  {
    id: "classic_grove",
    label: "CJ Clássico",
    emoji: "🟢",
    outfit: { ...DEFAULT_CJ_OUTFIT },
  },
  {
    id: "grove_gangster",
    label: "Grove Gangster",
    emoji: "💚",
    outfit: {
      torso: { dff: "hoodyA", txd: "hoodyAgreen" },
      head: { dff: "head", txd: "player_face" },
      legs: { dff: "jeans", txd: "jeansdenim" },
      feet: { dff: "sneaker", txd: "sneakerbincblk" },
      hat: { dff: "cap", txd: "capgang" },
      glasses: { dff: "glasses04", txd: "glasses04dark" },
      necklace: null,
      watch: null,
      special: null,
    },
  },
  {
    id: "didier_suit",
    label: "Terno Mafioso",
    emoji: "🤵",
    outfit: {
      torso: { dff: "suit1", txd: "suit1blk" },
      head: { dff: "head", txd: "player_face" },
      legs: { dff: "suit1tr", txd: "suit1trblk" },
      feet: { dff: "shoe", txd: "shoedressblk" },
      glasses: { dff: "glasses03", txd: "glasses03dark" },
      hat: null,
      necklace: null,
      watch: null,
      special: null,
    },
  },
  {
    id: "shirtless_gym",
    label: "Sem Camisa",
    emoji: "🏋️",
    outfit: {
      torso: { dff: "torso", txd: "player_torso" },
      head: { dff: "head", txd: "player_face" },
      legs: { dff: "jeans", txd: "jeansdenim" },
      feet: { dff: "sneaker", txd: "sneakerbincblk" },
      hat: null,
      glasses: null,
      necklace: null,
      watch: null,
      special: null,
    },
  },
  {
    id: "cop_uniform",
    label: "Policial LSPD",
    emoji: "👮",
    outfit: {
      head: { dff: "head", txd: "player_face" },
      special: { dff: "policetr", txd: "policetr" },
    },
  },
];

const BODY_PART_TO_SLOT: Record<number, DirectorCjSlotKey> = {
  0: "torso",
  1: "head",
  2: "legs",
  3: "feet",
  13: "necklace",
  14: "watch",
  15: "glasses",
  16: "hat",
  17: "special",
};

const SLOT_LABELS: Record<DirectorCjSlotKey, string> = {
  torso: "Camisa / Torso",
  head: "Cabelo / Cabeça",
  legs: "Calça / Pernas",
  feet: "Tênis / Pés",
  necklace: "Corrente / Colar",
  watch: "Relógio",
  glasses: "Óculos",
  hat: "Chapéu / Boné",
  special: "Roupa Especial",
};

const SLOT_ORDER: DirectorCjSlotKey[] = [
  "torso",
  "head",
  "legs",
  "feet",
  "hat",
  "glasses",
  "necklace",
  "watch",
  "special",
];

const SHOP_TABS: Array<{
  id: string;
  label: string;
  match: (shopName: string, kind: string) => boolean;
}> = [
  { id: "all", label: "Todas", match: () => true },
  {
    id: "binco",
    label: "Binco",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "cschp" || l.includes("binco");
    },
  },
  {
    id: "prolaps",
    label: "ProLaps",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "cssprt" || l.includes("prolaps");
    },
  },
  {
    id: "suburban",
    label: "Sub Urban",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "lacs1" || l.includes("suburb");
    },
  },
  {
    id: "zip",
    label: "ZIP",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "clothgp" || l.includes("zip");
    },
  },
  {
    id: "victim",
    label: "Victim",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "csdesgn" || l.includes("victim");
    },
  },
  {
    id: "ds",
    label: "Didier Sachs",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "csexl" || l.includes("didier") || l.includes("sachs");
    },
  },
  {
    id: "uniform",
    label: "Uniformes",
    match: (s) => s.toLowerCase().includes("uniform"),
  },
  {
    id: "barber",
    label: "Barbearias",
    match: (s, k) =>
      k === "haircut" ||
      s.toLowerCase().includes("barber") ||
      s.toLowerCase().includes("hair"),
  },
];

const CLOTH_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
  // Clothes live in player.img; names like `coach` also exist in gta3.img (the bus).
  sourceImg: "player.img",
};

const DirectorClothThumb: React.FC<{ dff: string; txd: string }> = ({ dff, txd }) => {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);
  const key = isometricThumbRenderer.makeKey(
    dff.toLowerCase(),
    txd.toLowerCase(),
    CLOTH_THUMB_OPTS,
    0,
  );
  const cachedInit = isometricThumbRenderer.getCachedResult(key) ?? null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle",
  );

  useEffect(() => {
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
  }, []);

  useEffect(() => {
    const hit = isometricThumbRenderer.getCachedResult(key);
    if (hit) {
      setThumb(hit);
      setStatus("ready");
      return;
    }
    if (!inView) return;
    let cancelled = false;
    setStatus("loading");
    isometricThumbRenderer
      .requestThumbnailWithContrast(
        dff.toLowerCase(),
        txd.toLowerCase(),
        CLOTH_THUMB_OPTS,
        0,
      )
      .then((res) => {
        if (!cancelled) {
          setThumb(res);
          setStatus("ready");
        }
      })
      .catch(() => {
        if (!cancelled) setStatus("missing");
      });
    return () => {
      cancelled = true;
      isometricThumbRenderer.cancelQueued(key);
    };
  }, [dff, txd, key, inView]);

  const bgClass = adaptiveThumbBgClass(thumb?.bgTone ?? "neutral");
  return (
    <div
      ref={wrapRef}
      className={`w-full h-20 rounded-lg border border-zinc-800 overflow-hidden flex items-center justify-center ${bgClass}`}
    >
      {thumb?.dataUrl ? (
        <img
          src={thumb.dataUrl}
          alt={txd}
          className="w-full h-full object-contain"
          draggable={false}
        />
      ) : status === "loading" ? (
        <Loader2 className="w-4 h-4 animate-spin text-zinc-500" />
      ) : (
        <Shirt className="w-5 h-5 text-zinc-600" />
      )}
    </div>
  );
};

interface DirectorCjWardrobeModalProps {
  open: boolean;
  actorName: string;
  outfit: DirectorCjOutfit;
  onChangeOutfit: (next: DirectorCjOutfit) => void;
  onClose: () => void;
}

export const DirectorCjWardrobeModal: React.FC<DirectorCjWardrobeModalProps> = ({
  open,
  actorName,
  outfit,
  onChangeOutfit,
  onClose,
}) => {
  const [shoppingDto, setShoppingDto] = useState<ShoppingDatDto | null>(null);
  const [loadingShop, setLoadingShop] = useState(false);
  const [shopError, setShopError] = useState<string | null>(null);
  const [activeShopTab, setActiveShopTab] = useState("all");
  const [slotFilter, setSlotFilter] = useState<string>("all");
  const [search, setSearch] = useState("");

  useEffect(() => {
    if (!open || shoppingDto) return;
    let alive = true;
    setLoadingShop(true);
    setShopError(null);
    dataApi
      .loadShoppingDat(true)
      .then((dto) => {
        if (alive) {
          setShoppingDto(dto);
          setLoadingShop(false);
        }
      })
      .catch((e) => {
        if (alive) {
          setShopError(String(e));
          setLoadingShop(false);
        }
      });
    return () => {
      alive = false;
    };
  }, [open, shoppingDto]);

  const { wearableItems, shopMembership } = useMemo(() => {
    const items: Array<ShoppingItem & { slot: DirectorCjSlotKey }> = [];
    const shopMap = new Map<string, string[]>();
    if (shoppingDto?.file) {
      for (const sh of shoppingDto.file.shops) {
        for (const itName of sh.items) {
          const low = itName.toLowerCase();
          const list = shopMap.get(low) ?? [];
          list.push(sh.name);
          shopMap.set(low, list);
        }
      }
      for (const it of shoppingDto.file.prices) {
        if (it.kind !== "cloth" && it.kind !== "haircut") continue;
        const bp = it.item_type_id ?? (it.kind === "haircut" ? 1 : 0);
        const slot = BODY_PART_TO_SLOT[bp];
        if (!slot) continue;
        items.push({ ...it, slot });
      }
    }
    return { wearableItems: items, shopMembership: shopMap };
  }, [shoppingDto]);

  const filteredItems = useMemo(() => {
    const q = search.trim().toLowerCase();
    const shopTab = SHOP_TABS.find((t) => t.id === activeShopTab) ?? SHOP_TABS[0]!;
    return wearableItems.filter((it) => {
      const shops = shopMembership.get(it.name.toLowerCase()) ?? [];
      if (activeShopTab !== "all") {
        const matchesShop =
          shops.some((s) => shopTab.match(s, it.kind)) || shopTab.match("", it.kind);
        if (!matchesShop) return false;
      }
      if (slotFilter !== "all" && it.slot !== slotFilter) return false;
      if (q) {
        const hay = `${it.name} ${it.model_name ?? ""} ${it.nametag} ${SLOT_LABELS[it.slot]}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [wearableItems, shopMembership, activeShopTab, slotFilter, search]);

  if (!open) return null;

  const equipItem = (item: ShoppingItem & { slot: DirectorCjSlotKey }) => {
    const next: DirectorCjOutfit = { ...outfit };
    if (item.slot === "special") {
      next.special = { dff: item.model_name || item.name, txd: item.name };
    } else {
      if (
        item.slot === "torso" ||
        item.slot === "legs" ||
        item.slot === "feet"
      ) {
        next.special = null;
      }
      next[item.slot] = { dff: item.model_name || item.name, txd: item.name };
    }
    onChangeOutfit(next);
  };

  const clearSlot = (slot: DirectorCjSlotKey) => {
    const next: DirectorCjOutfit = { ...outfit };
    if (slot === "torso") next.torso = { dff: "torso", txd: "player_torso" };
    else if (slot === "head") next.head = { dff: "head", txd: "player_face" };
    else if (slot === "legs") next.legs = { dff: "legs", txd: "player_legs" };
    else if (slot === "feet") next.feet = { dff: "feet", txd: "feet" };
    else next[slot] = null;
    onChangeOutfit(next);
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm">
      <div className="flex max-h-[88vh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-amber-500/30 bg-zinc-950 text-zinc-100 shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-zinc-800 bg-zinc-900/90 px-4 py-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-amber-500/40 bg-amber-500/15 text-amber-300">
              <Shirt className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-zinc-100">
                Guarda-Roupa do CJ — {actorName}
              </h2>
              <p className="text-[10px] text-zinc-400">
                Clique em qualquer roupa, cabelo ou acessório de <code>shopping.dat</code> / <code>player.img</code> para vestir o CJ ao vivo na cena 3D!
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-zinc-800 bg-zinc-900 p-1.5 text-zinc-400 hover:border-zinc-600 hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Body */}
        <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden p-4 lg:grid-cols-12">
          {/* LEFT: Equipped Slots & Quick Presets */}
          <div className="flex flex-col gap-3 overflow-y-auto pr-1 lg:col-span-4">
            <div className="space-y-1.5 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3">
              <div className="flex items-center gap-1.5 text-[11px] font-bold text-amber-300">
                <Sparkles className="h-3.5 w-3.5" /> Visuais Prontos (1 Clique)
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                {DIRECTOR_CJ_OUTFIT_PRESETS.map((p) => (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() => onChangeOutfit({ ...p.outfit })}
                    className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-left text-[11px] font-medium text-zinc-200 hover:border-amber-400 hover:bg-amber-500/10 hover:text-amber-200"
                  >
                    <span>{p.emoji}</span>
                    <span className="truncate">{p.label}</span>
                  </button>
                ))}
              </div>
            </div>

            <div className="space-y-1.5 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3">
              <div className="text-[11px] font-bold text-zinc-200">
                Peças Vestidas Agora
              </div>
              <div className="space-y-1">
                {SLOT_ORDER.map((slot) => {
                  const val = outfit[slot];
                  const isBase =
                    slot === "torso" ||
                    slot === "head" ||
                    slot === "legs" ||
                    slot === "feet";
                  return (
                    <div
                      key={slot}
                      className="flex items-center justify-between gap-2 rounded-lg border border-zinc-800 bg-zinc-950/80 px-2.5 py-1.5 text-[11px]"
                    >
                      <div className="min-w-0">
                        <div className="text-[9px] uppercase text-zinc-500">
                          {SLOT_LABELS[slot]}
                        </div>
                        <div className="truncate font-mono text-zinc-200">
                          {val ? `${val.txd}` : isBase ? "Padrão (Nu/Base)" : "Nenhum"}
                        </div>
                      </div>
                      {val && (
                        <button
                          type="button"
                          onClick={() => clearSlot(slot)}
                          className="shrink-0 rounded p-1 text-zinc-500 hover:bg-zinc-800 hover:text-red-400"
                          title={isBase ? "Voltar ao corpo base do CJ" : "Remover acessório"}
                        >
                          <Trash2 className="h-3 w-3" />
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          </div>

          {/* RIGHT: Store Catalog */}
          <div className="flex min-h-0 flex-col space-y-2.5 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3 lg:col-span-8">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-1.5 text-xs font-bold text-zinc-100">
                <Store className="h-4 w-4 text-amber-400" />
                Lojas & Barbearias (shopping.dat)
              </div>
              <span className="font-mono text-[11px] text-zinc-400">
                {filteredItems.length} itens
              </span>
            </div>

            <div className="flex flex-wrap gap-1">
              {SHOP_TABS.map((tab) => (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setActiveShopTab(tab.id)}
                  className={`rounded-md border px-2 py-1 text-[10px] font-semibold transition ${
                    activeShopTab === tab.id
                      ? "border-amber-400 bg-amber-500/20 text-amber-200"
                      : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {tab.label}
                </button>
              ))}
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <div className="relative min-w-[180px] flex-1">
                <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
                <input
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Buscar camisa, terno, boné, óculos, tênis, cabelo..."
                  className="w-full rounded-lg border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-3 text-xs text-zinc-100 focus:border-amber-500/60 focus:outline-none"
                />
              </div>
              <select
                value={slotFilter}
                onChange={(e) => setSlotFilter(e.target.value)}
                className="rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200"
              >
                <option value="all">Todas as peças</option>
                {SLOT_ORDER.map((s) => (
                  <option key={s} value={s}>
                    {SLOT_LABELS[s]}
                  </option>
                ))}
              </select>
            </div>

            <div className="min-h-0 flex-1 overflow-y-auto pr-1">
              {loadingShop ? (
                <div className="flex items-center justify-center gap-2 py-12 text-xs text-zinc-400">
                  <Loader2 className="h-5 w-5 animate-spin text-amber-400" />
                  Carregando catálogo de roupas do GTA SA...
                </div>
              ) : shopError ? (
                <div className="rounded-xl border border-red-500/30 bg-red-500/10 p-4 text-center text-xs text-red-300">
                  Não foi possível ler <code>data/shopping.dat</code>: {shopError}
                </div>
              ) : (
                <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 md:grid-cols-4">
                  {filteredItems.slice(0, 120).map((it) => {
                    const equipped =
                      outfit[it.slot]?.txd.toLowerCase() === it.name.toLowerCase();
                    return (
                      <button
                        key={`${it.name}_${it.slot}`}
                        type="button"
                        onClick={() => equipItem(it)}
                        className={`flex flex-col gap-1.5 rounded-xl border p-2 text-left transition ${
                          equipped
                            ? "border-emerald-400 bg-emerald-500/15 shadow"
                            : "border-zinc-800 bg-zinc-950/80 hover:border-amber-500/60 hover:bg-zinc-900"
                        }`}
                      >
                        <div className="relative w-full">
                          <DirectorClothThumb
                            dff={it.model_name || it.name}
                            txd={it.name}
                          />
                          {equipped && (
                            <span className="absolute right-1 top-1 rounded-full bg-emerald-500 p-0.5 text-zinc-950 shadow">
                              <Check className="h-3 w-3" />
                            </span>
                          )}
                        </div>
                        <div className="min-w-0">
                          <div className="truncate font-mono text-[11px] font-bold text-zinc-100">
                            {it.name}
                          </div>
                          <div className="flex items-center justify-between gap-1 text-[9px] text-zinc-500">
                            <span className="truncate">{SLOT_LABELS[it.slot]}</span>
                            <span className="font-mono text-emerald-400">
                              ${it.price}
                            </span>
                          </div>
                        </div>
                      </button>
                    );
                  })}
                  {filteredItems.length > 120 && (
                    <div className="col-span-full py-2 text-center text-[11px] text-zinc-500">
                      Mostrando 120 de {filteredItems.length} itens — refine pela loja, peça ou busca.
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
