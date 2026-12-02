import { useState, useEffect, useMemo, useRef, type ReactNode } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import {
  Store,
  ShoppingBag,
  Car,
  Shirt,
  Scissors,
  Crosshair,
  Utensils,
  Palette,
  DollarSign,
  Search,
  Save,
  RotateCcw,
  Check,
  AlertCircle,
  Eye,
  Filter,
  Sparkles,
  Heart,
  Flame,
  Tag,
  Sliders,
  Package,
  Plus,
  PlusCircle,
  Trash2,
  ArrowRightLeft,
  Copy,
} from "lucide-react";
import {
  dataApi,
  type ShoppingDatDto,
  type ShoppingItem,
  type ShoppingItemKind,
} from "../api/dataApi";
import {
  isometricThumbRenderer,
  adaptiveThumbBgClass,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";
import { WEAPON_REGISTRY } from "../utils/weaponModelMap";

// ============================================================================
// Tattoo Pure White Background Thumbnail
// ============================================================================

interface TattooThumbProps {
  tattooName: string;
}

function TattooTextureThumb({ tattooName }: TattooThumbProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");

  useEffect(() => {
    let cancelled = false;
    setStatus("loading");

    dataApi
      .getTattooTextureRgba(tattooName)
      .then((data) => {
        if (cancelled) return;
        const cvs = canvasRef.current;
        if (!cvs) return;
        cvs.width = data.width;
        cvs.height = data.height;
        const ctx = cvs.getContext("2d");
        if (!ctx) return;

        // Requirement: "quero ver a textura da tatuagem (com fundo branco nelas)"
        ctx.fillStyle = "#ffffff";
        ctx.fillRect(0, 0, data.width, data.height);

        // Blit tattoo pixels over white background
        const tempCanvas = document.createElement("canvas");
        tempCanvas.width = data.width;
        tempCanvas.height = data.height;
        const tempCtx = tempCanvas.getContext("2d");
        if (tempCtx) {
          const imgData = tempCtx.createImageData(data.width, data.height);
          imgData.data.set(data.rgba);
          tempCtx.putImageData(imgData, 0, 0);
          ctx.drawImage(tempCanvas, 0, 0);
        }
        setStatus("ready");
      })
      .catch(() => {
        if (!cancelled) setStatus("error");
      });

    return () => {
      cancelled = true;
    };
  }, [tattooName]);

  return (
    <div
      className="relative flex items-center justify-center w-24 h-24 bg-white border-2 border-zinc-200 rounded-lg p-1.5 shadow-sm overflow-hidden select-none"
      title={`Textura: ${tattooName}.txd (Fundo branco)`}
    >
      {status === "loading" && (
        <div className="flex flex-col items-center justify-center gap-1 text-[11px] text-zinc-400 animate-pulse">
          <Palette className="w-4 h-4 text-zinc-300 animate-spin" />
          <span>Carregando...</span>
        </div>
      )}
      {status === "error" && (
        <div className="flex flex-col items-center justify-center gap-1 text-zinc-400">
          <Palette className="w-5 h-5 text-zinc-300" />
          <span className="text-[10px] text-zinc-400 font-mono">{tattooName}</span>
        </div>
      )}
      <canvas
        ref={canvasRef}
        className={`max-w-full max-h-full object-contain ${
          status === "ready" ? "block" : "hidden"
        }`}
      />
    </div>
  );
}

// ============================================================================
// 3D Isometric Miniature Renderer
// ============================================================================

interface ModelThumb3DProps {
  modelName: string;
  txdName: string;
  canRender3D: boolean;
  sizeClass?: string;
  angle?: "ne" | "se" | "sw" | "nw";
  /** IMG whose files win over same-named ones elsewhere (clothes: `player.img`). */
  sourceImg?: string;
}

function ModelThumb3D({
  modelName,
  txdName,
  canRender3D,
  sizeClass = "w-24 h-24",
  angle = "ne",
  sourceImg,
}: ModelThumb3DProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);

  const opts: ThumbRenderOptions = useMemo(
    () => ({
      angle,
      lightingMode: "studio",
      wireframe: false,
      ...(sourceImg ? { sourceImg } : {}),
    }),
    [angle, sourceImg]
  );

  const key = modelName
    ? isometricThumbRenderer.makeKey(modelName, txdName || modelName, opts, 0)
    : "";
  const cachedInit =
    canRender3D && key ? isometricThumbRenderer.getCachedResult(key) ?? null : null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle"
  );

  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setInView(true);
          observer.disconnect();
        }
      },
      { rootMargin: "200px" }
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!canRender3D || !modelName) {
      setThumb(null);
      setStatus("idle");
      return;
    }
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
      .requestThumbnailWithContrast(modelName, txdName || modelName, opts, 0)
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
  }, [canRender3D, inView, key, modelName, opts, txdName]);

  const bgTone = thumb?.bgTone ?? "neutral";
  const bgClass = adaptiveThumbBgClass(bgTone);

  return (
    <div
      ref={wrapRef}
      className={`relative flex items-center justify-center ${sizeClass} rounded-lg border overflow-hidden select-none shrink-0 ${bgClass}`}
    >
      {status === "ready" && thumb?.dataUrl ? (
        <img
          src={thumb.dataUrl}
          alt={modelName}
          className="max-w-full max-h-full object-contain pointer-events-none drop-shadow"
        />
      ) : status === "loading" ? (
        <div className="flex flex-col items-center justify-center gap-1 text-zinc-400 text-[10px] animate-pulse">
          <Package className="w-4 h-4 animate-spin text-zinc-400" />
          <span>3D...</span>
        </div>
      ) : (
        <div className="flex flex-col items-center justify-center gap-0.5 text-zinc-500 text-[10px]">
          <Package className="w-4 h-4 text-zinc-500" />
          <span className="font-mono text-[9px] truncate max-w-[80px]">{modelName}</span>
        </div>
      )}
    </div>
  );
}

// ============================================================================
// Helpers & Metadata Dictionaries
// ============================================================================

const TATTOO_SLOT_LABELS: Record<string, string> = {
  "4": "Braço Esq. Superior",
  "5": "Braço Esq. Inferior",
  "6": "Braço Dir. Superior",
  "7": "Braço Dir. Inferior",
  "8": "Costas Superior",
  "9": "Peito Esquerdo",
  "10": "Peito Direito",
  "11": "Estômago / Abdômen",
  "12": "Costas Inferior",
};

const CLOTH_SLOT_LABELS: Record<number, string> = {
  0: "Torso / Camisas",
  2: "Pernas / Calças",
  3: "Sapatos / Tênis",
  13: "Colar / Correntes",
  14: "Relógio / Pulseiras",
  15: "Óculos",
  16: "Bonés & Chapéus",
};

const SHOP_CATEGORIES: Record<
  string,
  { label: string; icon: ReactNode; color: string; desc: string }
> = {
  uniform: {
    label: "Uniformes Especiais",
    icon: <Shirt className="w-4 h-4" />,
    color: "text-amber-400 border-amber-500/30 bg-amber-500/10",
    desc: "Policial, Médico, Cafetão, Valet, Couro e Trajes de Namoradas",
  },
  CSchp: {
    label: "Binco",
    icon: <ShoppingBag className="w-4 h-4" />,
    color: "text-emerald-400 border-emerald-500/30 bg-emerald-500/10",
    desc: "Roupas casuais e populares de Ganton / Los Santos",
  },
  CSsprt: {
    label: "ProLaps",
    icon: <Shirt className="w-4 h-4" />,
    color: "text-blue-400 border-blue-500/30 bg-blue-500/10",
    desc: "Roupas e calçados esportivos, basquete e atletismo",
  },
  LACS1: {
    label: "SubUrban",
    icon: <Shirt className="w-4 h-4" />,
    color: "text-indigo-400 border-indigo-500/30 bg-indigo-500/10",
    desc: "Streetwear, moletons com capuz e cultura skater",
  },
  clothgp: {
    label: "Zip",
    icon: <Shirt className="w-4 h-4" />,
    color: "text-cyan-400 border-cyan-500/30 bg-cyan-500/10",
    desc: "Roupas semi-formais, camisas polo e estilo elegante",
  },
  Csdesgn: {
    label: "Victim",
    icon: <Shirt className="w-4 h-4" />,
    color: "text-purple-400 border-purple-500/30 bg-purple-500/10",
    desc: "Moda alternativa, jaquetas de couro e grife de Rodeo",
  },
  Csexl: {
    label: "Didier Sachs",
    icon: <Sparkles className="w-4 h-4" />,
    color: "text-yellow-400 border-yellow-500/30 bg-yellow-500/10",
    desc: "Alta costura, ternos de luxo e sapatos nobres",
  },
  carmod1: {
    label: "TransFender (Tuning Padrão)",
    icon: <Car className="w-4 h-4" />,
    color: "text-rose-400 border-rose-500/30 bg-rose-500/10",
    desc: "Oficina para veículos convencionais, esportivos e sedãs",
  },
  carmod2: {
    label: "Loco Low Co (Lowriders)",
    icon: <Car className="w-4 h-4" />,
    color: "text-orange-400 border-orange-500/30 bg-orange-500/10",
    desc: "Oficina especializada em suspensão hidráulica e lowriders clássicos",
  },
  carmod3: {
    label: "Wheel Arch Angels (Street Racers)",
    icon: <Car className="w-4 h-4" />,
    color: "text-lime-400 border-lime-500/30 bg-lime-500/10",
    desc: "Oficina de corrida, kits aerodinâmicos, spoilers e vinis para tuners japoneses",
  },
  ammun1: {
    label: "Ammu-Nation Los Santos",
    icon: <Crosshair className="w-4 h-4" />,
    color: "text-red-400 border-red-500/30 bg-red-500/10",
    desc: "Armamentos e coletes balísticos de Downtown LS",
  },
  ammun2: {
    label: "Ammu-Nation Red County",
    icon: <Crosshair className="w-4 h-4" />,
    color: "text-red-400 border-red-500/30 bg-red-500/10",
    desc: "Loja de armas rural de Palomino Creek",
  },
  ammun3: {
    label: "Ammu-Nation San Fierro",
    icon: <Crosshair className="w-4 h-4" />,
    color: "text-red-400 border-red-500/30 bg-red-500/10",
    desc: "Loja de armas de Queens / SF",
  },
  ammun4: {
    label: "Ammu-Nation Las Venturas",
    icon: <Crosshair className="w-4 h-4" />,
    color: "text-red-400 border-red-500/30 bg-red-500/10",
    desc: "Loja de armas de alta classe em The Strip / LV",
  },
  ammun5: {
    label: "Ammu-Nation Countryside",
    icon: <Crosshair className="w-4 h-4" />,
    color: "text-red-400 border-red-500/30 bg-red-500/10",
    desc: "Ponto de vendas de armas no interior e deserto",
  },
  tattoo: {
    label: "Tattoo Idlewood (Los Santos)",
    icon: <Palette className="w-4 h-4" />,
    color: "text-teal-400 border-teal-500/30 bg-teal-500/10",
    desc: "Estúdio de tatuagens temáticas de gangue de LS",
  },
  tatto2: {
    label: "Tattoo Queens (San Fierro)",
    icon: <Palette className="w-4 h-4" />,
    color: "text-teal-400 border-teal-500/30 bg-teal-500/10",
    desc: "Estúdio de tatuagens asiáticas, tribais e florais de SF",
  },
  tatto3: {
    label: "Tattoo Redsands (Las Venturas)",
    icon: <Palette className="w-4 h-4" />,
    color: "text-teal-400 border-teal-500/30 bg-teal-500/10",
    desc: "Estúdio de tatuagens de cartas, dados e Vegas de LV",
  },
  barbers: {
    label: "Reece's Hair Facial (Ganton)",
    icon: <Scissors className="w-4 h-4" />,
    color: "text-amber-400 border-amber-500/30 bg-amber-500/10",
    desc: "Barbearia clássica de Old Reece em Los Santos",
  },
  barber2: {
    label: "The Barbershop (San Fierro)",
    icon: <Scissors className="w-4 h-4" />,
    color: "text-amber-400 border-amber-500/30 bg-amber-500/10",
    desc: "Salão moderno de Marina / Queens SF",
  },
  barber3: {
    label: "Dual Barber (Las Venturas)",
    icon: <Scissors className="w-4 h-4" />,
    color: "text-amber-400 border-amber-500/30 bg-amber-500/10",
    desc: "Barbearia e estilo de luxo de Las Venturas",
  },
  FDburg: {
    label: "Burger Shot",
    icon: <Utensils className="w-4 h-4" />,
    color: "text-orange-400 border-orange-500/30 bg-orange-500/10",
    desc: "Rede de hambúrgueres fast-food (Bleeder, Torpedo, Meat Stack)",
  },
  FDchick: {
    label: "Cluckin' Bell",
    icon: <Utensils className="w-4 h-4" />,
    color: "text-yellow-400 border-yellow-500/30 bg-yellow-500/10",
    desc: "Frango frito, asinhas crocantes e baldes gigantes",
  },
  FDpiza: {
    label: "The Well Stacked Pizza Co.",
    icon: <Utensils className="w-4 h-4" />,
    color: "text-emerald-400 border-emerald-500/30 bg-emerald-500/10",
    desc: "Pizzas individuais, médias e gigantes de massa grossa",
  },
  FDrest: {
    label: "Restaurantes Finos (Swank)",
    icon: <Utensils className="w-4 h-4" />,
    color: "text-pink-400 border-pink-500/30 bg-pink-500/10",
    desc: "Refeições requintadas e pratos gourmet",
  },
};

// ============================================================================
// Food Item 3D & Icon Resolver
// ============================================================================

function getFoodModelAndTxd(foodName: string): { modelName: string; txdName: string } {
  const n = foodName.toLowerCase();
  if (n.startsWith("burger")) {
    return { modelName: n, txdName: "burger_tray" };
  } else if (n.startsWith("cluck")) {
    return { modelName: n, txdName: "chick_tray" };
  } else if (n.startsWith("pizza")) {
    return { modelName: n, txdName: "pizza_tray" };
  } else if (n.startsWith("rusty")) {
    return { modelName: n, txdName: "chick_tray" };
  }
  return { modelName: n, txdName: "burger_tray" };
}

// ============================================================================
// Weapon Model & TXD Resolver
// ============================================================================

function getWeaponModelAndTxd(weaponName: string): {
  modelName: string;
  txdName: string;
  displayName: string;
} {
  const key = weaponName.toUpperCase();
  if (key === "ARMOUR") {
    return {
      modelName: "bodyarmour",
      txdName: "bodyarmour",
      displayName: "Colete Balístico",
    };
  }
  const reg = WEAPON_REGISTRY[key];
  if (reg && reg.dffName) {
    return {
      modelName: reg.dffName,
      txdName: reg.txdName || reg.dffName,
      displayName: reg.displayName,
    };
  }
  return {
    modelName: weaponName.toLowerCase(),
    txdName: weaponName.toLowerCase(),
    displayName: weaponName,
  };
}

// ============================================================================
// Main Component
// ============================================================================

export function DataShoppingEditor() {
  const [data, setData] = useState<ShoppingDatDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [isDirty, setIsDirty] = useState(false);
  const [saveFeedback, setSaveFeedback] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<"prices" | "shops">("prices");
  const [activePriceCategory, setActivePriceCategory] = useState<ShoppingItemKind>("carmod");
  const [activeShopName, setActiveShopName] = useState<string>("carmod1");
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedVehicleModal, setSelectedVehicleModal] = useState<string | null>(null);
  const [selectedItem, setSelectedItem] = useState<ShoppingItem | null>(null);

  // New Modals State
  const [showAddShopItemModal, setShowAddShopItemModal] = useState(false);
  const [addShopSearch, setAddShopSearch] = useState("");
  const [addShopCategoryFilter, setAddShopCategoryFilter] = useState<string>("all");
  const [customCodeInput, setCustomCodeInput] = useState("");

  const [movingItem, setMovingItem] = useState<{ itemName: string; fromShop: string } | null>(null);
  const [isCopyMode, setIsCopyMode] = useState(false);
  const [moveSearchQuery, setMoveSearchQuery] = useState("");

  const [showCreateItemModal, setShowCreateItemModal] = useState(false);
  const [newItemForm, setNewItemForm] = useState<{
    kind: ShoppingItemKind;
    name: string;
    nametag: string;
    model_name: string;
    item_type_id: number;
    price: number;
    stat1_name: string;
    stat1_val: number;
    stat2_name: string;
    stat2_val: number;
    ammo: number;
    targetShop: string;
  }>({
    kind: "cloth",
    name: "",
    nametag: "",
    model_name: "vest",
    item_type_id: 0,
    price: 50,
    stat1_name: "respect",
    stat1_val: 5,
    stat2_name: "sexy",
    stat2_val: 10,
    ammo: 30,
    targetShop: "",
  });

  // Load shopping.dat and carmods.dat
  const loadData = async (preferMl = true) => {
    try {
      setLoading(true);
      const res = await dataApi.loadShoppingDat(preferMl);
      setData(res);
      setIsDirty(false);
      if (res.file.shops.length > 0 && !activeShopName) {
        setActiveShopName(res.file.shops[0].name);
      }
    } catch (err) {
      console.error("Falha ao carregar shopping.dat:", err);
      setSaveFeedback(`Erro ao carregar: ${String(err)}`);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadData(true);
  }, []);

  // Save Direct
  const handleSaveDirect = async () => {
    if (!data) return;
    if (!(await confirmGameWrite("data/shopping.dat"))) return;
    try {
      setSaving(true);
      const msg = await dataApi.saveShoppingDatDirect(data.file);
      setSaveFeedback(msg);
      setIsDirty(false);
      setTimeout(() => setSaveFeedback(null), 5000);
      loadData(false);
    } catch (err) {
      setSaveFeedback(`Erro ao salvar direto: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  // Save ModLoader
  const handleSaveModLoader = async () => {
    if (!data) return;
    try {
      setSaving(true);
      const res = await dataApi.saveShoppingDatModLoader(data.file);
      setSaveFeedback(res.summary);
      setIsDirty(false);
      setTimeout(() => setSaveFeedback(null), 5000);
      loadData(true);
    } catch (err) {
      setSaveFeedback(`Erro ao salvar no ModLoader: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  // Mutate item in prices list
  const updateItemPriceOrStat = (
    itemName: string,
    field: "price" | "stat1_val" | "stat2_val" | "stat1_name" | "stat2_name" | "nametag" | "ammo",
    val: any
  ) => {
    if (!data) return;
    setIsDirty(true);
    setData((prev) => {
      if (!prev) return prev;
      const updatedPrices = prev.file.prices.map((item) => {
        if (item.name === itemName) {
          return { ...item, [field]: val };
        }
        return item;
      });
      return {
        ...prev,
        file: {
          ...prev.file,
          prices: updatedPrices,
        },
      };
    });

    if (selectedItem && selectedItem.name === itemName) {
      setSelectedItem((prev) => (prev ? { ...prev, [field]: val } : null));
    }
  };

  // Add item to shop
  const addItemToShop = (
    shopName: string,
    rawItemName: string,
    explicitKind?: ShoppingItemKind
  ) => {
    if (!data) return;
    const cleanName = rawItemName.trim().toLowerCase();
    if (!cleanName) return;

    setIsDirty(true);
    setData((prev) => {
      if (!prev) return prev;

      // 1. Ensure item is in shop.items
      const updatedShops = prev.file.shops.map((shop) => {
        if (shop.name === shopName) {
          if (shop.items.some((it) => it.toLowerCase() === cleanName)) {
            return shop;
          }
          return {
            ...shop,
            items: [...shop.items, cleanName],
          };
        }
        return shop;
      });

      // 2. Ensure item exists in prev.file.prices so it has valid shopping attributes and price
      let updatedPrices = prev.file.prices;
      const existsInPrices = prev.file.prices.some(
        (p) => p.name.toLowerCase() === cleanName
      );
      if (!existsInPrices) {
        const shop = prev.file.shops.find((s) => s.name === shopName);
        const shopType = shop?.shop_type.toLowerCase() || "";
        let kind: ShoppingItemKind = explicitKind || "cloth";
        if (!explicitKind) {
          if (shopType.includes("carmod")) kind = "carmod";
          else if (shopType.includes("tattoo")) kind = "tattoo";
          else if (shopType.includes("weapon")) kind = "weapon";
          else if (shopType.includes("food")) kind = "food";
          else if (shopType.includes("barber") || shopType.includes("hair")) kind = "haircut";
        }

        const newPriceItem: ShoppingItem = {
          kind,
          name: cleanName,
          nametag: cleanName.toUpperCase(),
          model_name: kind === "cloth" ? "vest" : kind === "haircut" ? "head" : undefined,
          item_type_id: kind === "cloth" ? 0 : kind === "haircut" ? 1 : kind === "tattoo" ? 4 : undefined,
          price: 50,
          stat1_name: "-",
          stat1_val: 0,
          stat2_name: "-",
          stat2_val: 0,
          ammo: kind === "weapon" ? 30 : undefined,
        };
        updatedPrices = [newPriceItem, ...updatedPrices];
      }

      return {
        ...prev,
        file: {
          ...prev.file,
          shops: updatedShops,
          prices: updatedPrices,
        },
      };
    });

    setSaveFeedback(`Item '${cleanName}' adicionado à loja ${shopName}!`);
    setTimeout(() => setSaveFeedback(null), 4000);
  };

  // Remove item from shop
  const removeItemFromShop = (shopName: string, rawItemName: string) => {
    if (!data) return;
    const cleanName = rawItemName.trim().toLowerCase();

    setIsDirty(true);
    setData((prev) => {
      if (!prev) return prev;
      const updatedShops = prev.file.shops.map((shop) => {
        if (shop.name === shopName) {
          return {
            ...shop,
            items: shop.items.filter((it) => it.toLowerCase() !== cleanName),
          };
        }
        return shop;
      });
      return {
        ...prev,
        file: {
          ...prev.file,
          shops: updatedShops,
        },
      };
    });

    setSaveFeedback(`Item '${cleanName}' removido da loja ${shopName}!`);
    setTimeout(() => setSaveFeedback(null), 4000);
  };

  // Move or copy item between shops
  const moveOrCopyItem = (
    itemName: string,
    fromShopName: string,
    toShopName: string,
    copyOnly: boolean
  ) => {
    if (!data) return;
    const cleanName = itemName.trim().toLowerCase();

    setIsDirty(true);
    setData((prev) => {
      if (!prev) return prev;
      const updatedShops = prev.file.shops.map((shop) => {
        let items = shop.items;
        if (!copyOnly && shop.name === fromShopName) {
          items = items.filter((it) => it.toLowerCase() !== cleanName);
        }
        if (shop.name === toShopName) {
          if (!items.some((it) => it.toLowerCase() === cleanName)) {
            items = [...items, cleanName];
          }
        }
        return { ...shop, items };
      });
      return {
        ...prev,
        file: {
          ...prev.file,
          shops: updatedShops,
        },
      };
    });

    setSaveFeedback(
      copyOnly
        ? `Item '${cleanName}' copiado de ${fromShopName} para ${toShopName}!`
        : `Item '${cleanName}' transferido de ${fromShopName} para ${toShopName}!`
    );
    setTimeout(() => setSaveFeedback(null), 4000);
  };

  // Create brand new catalog price item
  const createCatalogItem = (
    newItem: ShoppingItem,
    targetShopName?: string
  ) => {
    if (!data) return;
    setIsDirty(true);

    setData((prev) => {
      if (!prev) return prev;
      const updatedPrices = [newItem, ...prev.file.prices];
      let updatedShops = prev.file.shops;

      if (targetShopName) {
        updatedShops = prev.file.shops.map((s) => {
          if (s.name === targetShopName) {
            if (!s.items.some((it) => it.toLowerCase() === newItem.name.toLowerCase())) {
              return { ...s, items: [...s.items, newItem.name.toLowerCase()] };
            }
          }
          return s;
        });
      }

      return {
        ...prev,
        file: {
          ...prev.file,
          prices: updatedPrices,
          shops: updatedShops,
        },
      };
    });

    setSelectedItem(newItem);
    setSaveFeedback(
      `Novo item '${newItem.name}' cadastrado por $${newItem.price}${
        targetShopName ? ` e adicionado à loja ${targetShopName}` : ""
      }!`
    );
    setTimeout(() => setSaveFeedback(null), 5000);
  };

  // Filtered prices for the active tab
  const filteredPrices = useMemo(() => {
    if (!data) return [];
    let list = data.file.prices.filter((item) => item.kind === activePriceCategory);
    if (searchQuery.trim()) {
      const q = searchQuery.toLowerCase().trim();
      list = list.filter((item) => {
        if (item.name.toLowerCase().includes(q)) return true;
        if (item.nametag.toLowerCase().includes(q)) return true;
        if (item.kind === "carmod") {
          const compatibleCars = data.part_to_vehicles[item.name.toLowerCase()] || [];
          if (compatibleCars.some((c) => c.toLowerCase().includes(q))) return true;
        }
        return false;
      });
    }
    return list;
  }, [data, activePriceCategory, searchQuery]);

  // Current selected shop section
  const currentShop = useMemo(() => {
    if (!data) return null;
    return data.file.shops.find((s) => s.name === activeShopName) ?? null;
  }, [data, activeShopName]);

  // Find price item definition for shop item
  const getPriceDef = (itemName: string): ShoppingItem | undefined => {
    return data?.file.prices.find(
      (p) => p.name.toLowerCase() === itemName.toLowerCase()
    );
  };

  // List of shops that sell the currently selected item
  const sellingShops = useMemo(() => {
    if (!data || !selectedItem) return [];
    const targetName = selectedItem.name.toLowerCase();
    return data.file.shops.filter((s) =>
      s.items.some((it) => it.toLowerCase() === targetName)
    );
  }, [data, selectedItem]);

  if (loading) {
    return (
      <div className="flex flex-col items-center justify-center h-full min-h-[400px] text-zinc-400 gap-3">
        <Store className="w-8 h-8 text-amber-500 animate-bounce" />
        <p className="text-sm">Carregando catálogo de lojas, preços e tuning de San Andreas...</p>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="flex flex-col items-center justify-center h-full min-h-[400px] text-zinc-400 gap-3">
        <AlertCircle className="w-8 h-8 text-rose-500" />
        <p className="text-sm">shopping.dat não encontrado ou falha na leitura.</p>
        <button
          onClick={() => loadData(true)}
          className="px-3 py-1.5 bg-zinc-800 hover:bg-zinc-700 text-zinc-200 text-xs rounded border border-zinc-700 flex items-center gap-1.5"
        >
          <RotateCcw className="w-3.5 h-3.5" />
          Tentar novamente
        </button>
      </div>
    );
  }

  return (
    <div className="flex flex-col h-full bg-zinc-950 text-zinc-100 overflow-hidden select-none">
      {/* ==================================================================== */}
      {/* Top Header & Actions                                                 */}
      {/* ==================================================================== */}
      <header className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 bg-zinc-900 border-b border-zinc-800 shrink-0">
        <div className="flex items-center gap-2.5">
          <div className="p-2 rounded-lg bg-amber-500/10 border border-amber-500/30 text-amber-400">
            <Store className="w-5 h-5" />
          </div>
          <div>
            <div className="flex items-center gap-2">
              <h1 className="text-base font-semibold text-zinc-100">
                Catálogo de Lojas, Preços & Tuning
              </h1>
              <span className="font-mono text-xs px-2 py-0.5 rounded bg-zinc-800 text-zinc-300 border border-zinc-700">
                shopping.dat
              </span>
              <span className="font-mono text-xs px-2 py-0.5 rounded bg-indigo-950/60 text-indigo-300 border border-indigo-800/40">
                carmods.dat
              </span>
            </div>
            <p className="text-xs text-zinc-400">
              {data.file.prices.length} itens de preço cadastrados • {data.file.shops.length} lojas
              no mapa • {Object.keys(data.part_to_vehicles).length} modificações vinculadas a veículos
            </p>
          </div>
        </div>

        {/* Save & Reload Buttons */}
        <div className="flex items-center gap-2">
          {isDirty && (
            <span className="text-[11px] font-semibold text-amber-400 bg-amber-500/15 border border-amber-500/30 px-2.5 py-1 rounded-md flex items-center gap-1 animate-pulse">
              ● Alterações pendentes
            </span>
          )}
          {saveFeedback && (
            <div
              className={`text-xs px-3 py-1 rounded border flex items-center gap-1.5 ${
                saveFeedback.includes("Erro")
                  ? "bg-rose-950/70 text-rose-300 border-rose-800/60"
                  : "bg-emerald-950/70 text-emerald-300 border-emerald-800/60"
              }`}
            >
              {saveFeedback.includes("Erro") ? (
                <AlertCircle className="w-3.5 h-3.5" />
              ) : (
                <Check className="w-3.5 h-3.5" />
              )}
              <span>{saveFeedback}</span>
            </div>
          )}

          <button
            onClick={() => loadData(!data.is_modloader)}
            className="px-2.5 py-1.5 text-xs text-zinc-300 bg-zinc-800 hover:bg-zinc-700 rounded border border-zinc-700 flex items-center gap-1.5 transition"
            title="Alternar entre fonte ModLoader e Vanilla"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            <span>{data.is_modloader ? "Origem: ModLoader" : "Origem: Direto"}</span>
          </button>

          <button
            onClick={handleSaveDirect}
            disabled={saving}
            className={`px-3 py-1.5 text-xs font-medium rounded border flex items-center gap-1.5 transition disabled:opacity-50 ${
              isDirty
                ? "text-emerald-100 bg-emerald-700 hover:bg-emerald-600 border-emerald-500 shadow-sm"
                : "text-zinc-200 bg-zinc-800 hover:bg-zinc-700 active:bg-zinc-600 border-zinc-700"
            }`}
            title="Salvar diretamente em data/shopping.dat com backup .bak automático"
          >
            <Save className="w-3.5 h-3.5 text-zinc-400" />
            <span>Salvar no jogo</span>
          </button>

          <button
            onClick={handleSaveModLoader}
            disabled={saving}
            className={`px-3 py-1.5 text-xs font-medium rounded shadow flex items-center gap-1.5 transition disabled:opacity-50 ${
              isDirty
                ? "text-amber-100 bg-amber-600 hover:bg-amber-500 active:bg-amber-700 ring-1 ring-amber-400/50"
                : "text-amber-200 bg-amber-700 hover:bg-amber-600"
            }`}
            title="Salvar isolado no ModLoader (modloader/gta-studio/data/shopping.dat)"
          >
            <Sparkles className="w-3.5 h-3.5" />
            <span>Salvar no ModLoader</span>
          </button>
        </div>
      </header>

      {/* ==================================================================== */}
      {/* Navigation Sub-Header (Tabs: Mode + Search + New Item)               */}
      {/* ==================================================================== */}
      <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 bg-zinc-900/60 border-b border-zinc-800/80 shrink-0">
        <div className="flex items-center gap-1 bg-zinc-900 p-1 rounded-lg border border-zinc-800">
          <button
            onClick={() => setActiveTab("prices")}
            className={`px-3 py-1 text-xs rounded-md font-medium transition flex items-center gap-1.5 ${
              activeTab === "prices"
                ? "bg-amber-500/20 text-amber-300 border border-amber-500/40 shadow-sm"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Tag className="w-3.5 h-3.5" />
            <span>Tabela Geral de Preços & Stats</span>
          </button>
          <button
            onClick={() => setActiveTab("shops")}
            className={`px-3 py-1 text-xs rounded-md font-medium transition flex items-center gap-1.5 ${
              activeTab === "shops"
                ? "bg-amber-500/20 text-amber-300 border border-amber-500/40 shadow-sm"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Store className="w-3.5 h-3.5" />
            <span>Lojas & Oficinas de San Andreas</span>
          </button>
        </div>

        <div className="flex items-center gap-2">
          {/* Global Search */}
          <div className="relative flex items-center w-64">
            <Search className="w-3.5 h-3.5 absolute left-2.5 text-zinc-500" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Buscar peça, roupa, arma..."
              className="w-full pl-8 pr-3 py-1 bg-zinc-900 border border-zinc-700 rounded-md text-xs text-zinc-200 placeholder:text-zinc-500 focus:outline-none focus:border-amber-500 transition"
            />
          </div>

          <button
            onClick={() => {
              setNewItemForm({
                kind: activePriceCategory,
                name: "",
                nametag: "",
                model_name:
                  activePriceCategory === "cloth"
                    ? "vest"
                    : activePriceCategory === "haircut"
                      ? "head"
                      : "",
                item_type_id:
                  activePriceCategory === "cloth"
                    ? 0
                    : activePriceCategory === "haircut"
                      ? 1
                      : activePriceCategory === "tattoo"
                        ? 4
                        : 0,
                price: 50,
                stat1_name: activePriceCategory === "food" ? "health" : "respect",
                stat1_val: activePriceCategory === "food" ? 20 : 5,
                stat2_name: activePriceCategory === "food" ? "fat" : "sexy",
                stat2_val: activePriceCategory === "food" ? 5 : 10,
                ammo: 30,
                targetShop: activeShopName,
              });
              setShowCreateItemModal(true);
            }}
            title="Cadastrar um novo item no catálogo de preços e vincular a lojas"
            className="px-3 py-1 text-xs rounded-md font-semibold bg-emerald-600 hover:bg-emerald-500 text-white flex items-center gap-1.5 shadow-sm transition"
          >
            <PlusCircle className="w-3.5 h-3.5" />
            <span>+ Novo Item</span>
          </button>
        </div>
      </div>

      {/* ==================================================================== */}
      {/* Content Area                                                         */}
      {/* ==================================================================== */}
      <div className="flex flex-1 overflow-hidden">
        {activeTab === "prices" ? (
          // ==================================================================
          // VIEW 1: MASTER PRICES & STATS BY CATEGORY
          // ==================================================================
          <div className="flex flex-col flex-1 overflow-hidden">
            {/* Category Ribbon */}
            <div className="flex items-center gap-2 px-4 py-2 bg-zinc-900/40 border-b border-zinc-800/60 overflow-x-auto shrink-0">
              <span className="text-xs text-zinc-500 font-medium mr-1 flex items-center gap-1">
                <Filter className="w-3.5 h-3.5" /> Categorias:
              </span>
              {[
                {
                  id: "carmod" as ShoppingItemKind,
                  label: "🚗 Modificações & Tuning (carmods.dat)",
                  hint: "Peças de tunagem de carros em garagens como TransFender, Loco Low Co e Wheel Arch Angels (carmods.dat)",
                  count: data.file.prices.filter((p) => p.kind === "carmod").length,
                },
                {
                  id: "cloth" as ShoppingItemKind,
                  label: "👕 Roupas & Acessórios",
                  hint: "Camisas, calças, tênis, chapéus e correntes das lojas Binco, Sub Urban, ProLaps, Zip e Didier Sachs",
                  count: data.file.prices.filter((p) => p.kind === "cloth").length,
                },
                {
                  id: "tattoo" as ShoppingItemKind,
                  label: "🎨 Tatuagens (Fundo Branco)",
                  hint: "Tatuagens corporais dos estúdios com visualização nítida da textura sobre fundo branco puro",
                  count: data.file.prices.filter((p) => p.kind === "tattoo").length,
                },
                {
                  id: "food" as ShoppingItemKind,
                  label: "🍔 Lanches & Refeições",
                  hint: "Cardápio dos restaurantes fast-food: Cluckin' Bell, Well Stacked Pizza, Burger Shot e Rusty Brown's",
                  count: data.file.prices.filter((p) => p.kind === "food").length,
                },
                {
                  id: "weapon" as ShoppingItemKind,
                  label: "🔫 Armas & Munição",
                  hint: "Arsenal de armas de fogo e arremesso vendidas nas lojas Ammu-Nation com preços e lotes de munição",
                  count: data.file.prices.filter((p) => p.kind === "weapon").length,
                },
                {
                  id: "haircut" as ShoppingItemKind,
                  label: "💇 Cortes & Barbas",
                  hint: "Cortes de cabelo, penteados e barbas das barbearias (Reece's, Old Reece, etc.)",
                  count: data.file.prices.filter((p) => p.kind === "haircut").length,
                },
              ].map((cat) => (
                <button
                  key={cat.id}
                  onClick={() => setActivePriceCategory(cat.id)}
                  title={cat.hint}
                  className={`px-3 py-1 text-xs rounded-md font-medium whitespace-nowrap transition flex items-center gap-1.5 ${
                    activePriceCategory === cat.id
                      ? "bg-zinc-800 text-amber-300 border border-amber-500/40 shadow-sm"
                      : "text-zinc-400 hover:text-zinc-200 hover:bg-zinc-900"
                  }`}
                >
                  <span>{cat.label}</span>
                  <span className="text-[10px] px-1.5 py-0.2 rounded-full bg-zinc-900 text-zinc-400 border border-zinc-800">
                    {cat.count}
                  </span>
                </button>
              ))}
            </div>

            {/* Items Grid */}
            <div className="flex-1 overflow-y-auto p-4">
              {filteredPrices.length === 0 ? (
                <div className="flex flex-col items-center justify-center h-64 text-zinc-500 gap-2">
                  <Package className="w-8 h-8 text-zinc-600" />
                  <p className="text-sm">Nenhum item encontrado nesta categoria ou pesquisa.</p>
                </div>
              ) : (
                <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-3">
                  {filteredPrices.map((item) => {
                    const compatibleVehicles =
                      item.kind === "carmod"
                        ? data.part_to_vehicles[item.name.toLowerCase()] || []
                        : [];

                    return (
                      <div
                        key={item.name}
                        onClick={() => setSelectedItem(item)}
                        title={`Clique para inspecionar e editar preços/atributos de ${item.name} (${item.nametag})`}
                        className={`flex flex-col p-3 rounded-lg border transition cursor-pointer group ${
                          selectedItem?.name === item.name
                            ? "bg-amber-950/20 border-amber-500/60 shadow-md ring-1 ring-amber-500/40"
                            : "bg-zinc-900/70 border-zinc-800/80 hover:border-zinc-700 hover:bg-zinc-900"
                        }`}
                      >
                        {/* Top: Thumbnail & Basic Info */}
                        <div className="flex items-start gap-3">
                          {/* Miniature according to requested category */}
                          {item.kind === "tattoo" ? (
                            <TattooTextureThumb tattooName={item.name} />
                          ) : item.kind === "weapon" ? (
                            <ModelThumb3D
                              modelName={getWeaponModelAndTxd(item.name).modelName}
                              txdName={getWeaponModelAndTxd(item.name).txdName}
                              canRender3D={true}
                              sizeClass="w-24 h-24"
                            />
                          ) : item.kind === "cloth" ? (
                            <ModelThumb3D
                              modelName={item.model_name || "vest"}
                              txdName={item.name}
                              canRender3D={true}
                              sourceImg="player.img"
                              sizeClass="w-24 h-24"
                            />
                          ) : item.kind === "food" ? (
                            <ModelThumb3D
                              modelName={getFoodModelAndTxd(item.name).modelName}
                              txdName={getFoodModelAndTxd(item.name).txdName}
                              canRender3D={true}
                              sizeClass="w-24 h-24"
                            />
                          ) : item.kind === "carmod" ? (
                            <ModelThumb3D
                              modelName={item.name}
                              txdName="vehicle"
                              canRender3D={true}
                              sizeClass="w-24 h-24"
                            />
                          ) : item.kind === "haircut" ? (
                            <ModelThumb3D
                              modelName="head"
                              txdName={item.name}
                              canRender3D={true}
                              sourceImg="player.img"
                              sizeClass="w-24 h-24"
                            />
                          ) : (
                            <div className="w-24 h-24 rounded-lg bg-zinc-800 flex items-center justify-center text-zinc-500">
                              <Package className="w-6 h-6" />
                            </div>
                          )}

                          {/* Info Fields */}
                          <div className="flex-1 min-w-0">
                            <div className="flex items-center justify-between gap-1">
                              <span className="font-semibold text-sm text-zinc-100 truncate group-hover:text-amber-300 transition">
                                {item.kind === "weapon"
                                  ? getWeaponModelAndTxd(item.name).displayName
                                  : item.name}
                              </span>
                            </div>

                            <span
                              title="Chave de texto GXT utilizada para exibir o nome deste item nos menus de compra das lojas"
                              className="text-[11px] font-mono text-zinc-400 block truncate"
                            >
                              Tag: {item.nametag}
                            </span>

                            {/* Specific Subtitle */}
                            {item.kind === "tattoo" && (
                              <span
                                title="Região anatômica do corpo do CJ onde a tatuagem é aplicada"
                                className="text-[11px] text-teal-400 font-medium block mt-0.5"
                              >
                                {item.item_type_id !== null && item.item_type_id !== undefined
                                  ? TATTOO_SLOT_LABELS[String(item.item_type_id)] || `Slot ${item.item_type_id}`
                                  : "Tatuagem"}
                              </span>
                            )}

                            {item.kind === "cloth" && (
                              <span
                                title="Categoria da peça de vestuário (Torso, Pernas, Pés, Chapéus, Óculos, Relógios ou Correntes)"
                                className="text-[11px] text-blue-400 font-medium block mt-0.5"
                              >
                                {item.item_type_id !== null && item.item_type_id !== undefined
                                  ? CLOTH_SLOT_LABELS[item.item_type_id] || `Tipo ${item.item_type_id}`
                                  : "Vestuário"}
                              </span>
                            )}

                            {/* Price Badge */}
                            <div
                              title="Preço cobrado em dólares no shopping.dat ao comprar este item"
                              className="flex items-center gap-1 mt-2"
                            >
                              <DollarSign className="w-3.5 h-3.5 text-emerald-400" />
                              <span className="text-xs font-semibold text-emerald-400">
                                ${item.price}
                              </span>
                            </div>
                          </div>
                        </div>

                        {/* Middle: Stats to change */}
                        <div className="flex items-center gap-2 mt-3 pt-2.5 border-t border-zinc-800/80 text-[11px]">
                          {item.stat1_name && item.stat1_name !== "-" && (
                            <span
                              title={`Atributo 1 (${item.stat1_name}): concede ${item.stat1_val > 0 ? `+${item.stat1_val}` : item.stat1_val} pontos ao jogador`}
                              className="flex items-center gap-1 text-zinc-300"
                            >
                              {item.stat1_name === "respect" ? (
                                <Heart className="w-3 h-3 text-rose-400" />
                              ) : item.stat1_name === "health" ? (
                                <Heart className="w-3 h-3 text-emerald-400" />
                              ) : (
                                <Flame className="w-3 h-3 text-amber-400" />
                              )}
                              <span className="capitalize">{item.stat1_name}:</span>
                              <span className="font-semibold text-zinc-100">
                                {item.stat1_val > 0 ? `+${item.stat1_val}` : item.stat1_val}
                              </span>
                            </span>
                          )}

                          {item.stat2_name && item.stat2_name !== "-" && (
                            <span
                              title={`Atributo 2 (${item.stat2_name}): concede ${item.stat2_val > 0 ? `+${item.stat2_val}` : item.stat2_val} pontos ao jogador`}
                              className="flex items-center gap-1 text-zinc-300"
                            >
                              <Sparkles className="w-3 h-3 text-purple-400" />
                              <span className="capitalize">{item.stat2_name}:</span>
                              <span className="font-semibold text-zinc-100">
                                {item.stat2_val > 0 ? `+${item.stat2_val}` : item.stat2_val}
                              </span>
                            </span>
                          )}

                          {item.ammo !== null && item.ammo !== undefined && (
                            <span
                              title={`Lote de munição: entrega ${item.ammo} balas ao comprar esta arma`}
                              className="flex items-center gap-1 text-zinc-300"
                            >
                              <Crosshair className="w-3 h-3 text-red-400" />
                              <span>Munição:</span>
                              <span className="font-semibold text-zinc-100">{item.ammo}</span>
                            </span>
                          )}
                        </div>

                        {/* Bottom: Carmods Compatible Vehicles (User requirement!) */}
                        {item.kind === "carmod" && (
                          <div className="mt-2.5 pt-2 border-t border-zinc-800/80">
                            <div className="flex items-center justify-between text-[11px] text-zinc-400 mb-1.5">
                              <span className="flex items-center gap-1 text-indigo-400 font-medium">
                                <Car className="w-3.5 h-3.5" />
                                <span>Veículos Compatíveis:</span>
                              </span>
                              <span className="font-mono text-xs text-zinc-300 bg-indigo-950/80 px-1.5 py-0.2 rounded border border-indigo-800/40">
                                {compatibleVehicles.length} carros
                              </span>
                            </div>

                            {/* Mini car chips with preview click */}
                            <div className="flex flex-wrap gap-1 max-h-16 overflow-y-auto pr-1">
                              {compatibleVehicles.slice(0, 8).map((veh) => (
                                <button
                                  key={veh}
                                  type="button"
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    setSelectedVehicleModal(veh);
                                  }}
                                  className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-zinc-800 hover:bg-indigo-900/60 hover:text-indigo-200 text-zinc-300 border border-zinc-700/80 transition flex items-center gap-1"
                                  title={`Clique para ver miniatura 3D de ${veh}`}
                                >
                                  <span>{veh}</span>
                                  <Eye className="w-2.5 h-2.5 text-zinc-400" />
                                </button>
                              ))}
                              {compatibleVehicles.length > 8 && (
                                <span className="text-[10px] text-zinc-500 self-center">
                                  +{compatibleVehicles.length - 8} outros
                                </span>
                              )}
                            </div>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        ) : (
          // ==================================================================
          // VIEW 2: WORLD SHOPS & INVENTORIES
          // ==================================================================
          <div className="flex flex-1 overflow-hidden">
            {/* Sidebar with all shops */}
            <div className="w-80 bg-zinc-900 border-r border-zinc-800 flex flex-col shrink-0 overflow-y-auto">
              <div className="p-3 border-b border-zinc-800 text-xs font-semibold text-zinc-400 uppercase tracking-wider flex items-center gap-1.5">
                <Store className="w-4 h-4 text-amber-500" />
                <span>Lojas & Oficinas ({data.file.shops.length})</span>
              </div>

              <div className="divide-y divide-zinc-800/50">
                {data.file.shops.map((shop) => {
                  const meta = SHOP_CATEGORIES[shop.name] || {
                    label: shop.name,
                    icon: <Store className="w-4 h-4" />,
                    color: "text-zinc-400 border-zinc-700 bg-zinc-800/50",
                    desc: shop.comment || shop.shop_type,
                  };

                  const isSelected = activeShopName === shop.name;

                  return (
                    <button
                      key={shop.name}
                      onClick={() => setActiveShopName(shop.name)}
                      className={`w-full text-left p-3 flex items-start gap-3 transition ${
                        isSelected
                          ? "bg-zinc-800/90 border-l-4 border-amber-500"
                          : "hover:bg-zinc-800/40"
                      }`}
                    >
                      <div className={`p-2 rounded-lg border shrink-0 ${meta.color}`}>
                        {meta.icon}
                      </div>
                      <div className="flex-1 min-w-0">
                        <div className="flex items-center justify-between">
                          <span
                            className={`font-semibold text-xs truncate ${
                              isSelected ? "text-amber-300" : "text-zinc-200"
                            }`}
                          >
                            {meta.label}
                          </span>
                          <span className="text-[10px] font-mono text-zinc-500">
                            {shop.items.length} itens
                          </span>
                        </div>
                        <p className="text-[11px] text-zinc-400 line-clamp-1 mt-0.5">
                          {meta.desc}
                        </p>
                        <span className="text-[10px] font-mono text-zinc-500 block mt-1">
                          Código: {shop.name} ({shop.shop_type})
                        </span>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Shop Inventory Grid */}
            <div className="flex-1 overflow-y-auto p-4 flex flex-col">
              {currentShop ? (
                <div>
                  {/* Shop Details Header */}
                  <div className="flex items-center justify-between mb-4 pb-3 border-b border-zinc-800">
                    <div>
                      <div className="flex items-center gap-2">
                        <h2 className="text-base font-bold text-zinc-100">
                          {SHOP_CATEGORIES[currentShop.name]?.label || currentShop.name}
                        </h2>
                        <span className="text-xs px-2 py-0.5 rounded bg-zinc-800 text-zinc-300 font-mono border border-zinc-700">
                          {currentShop.name}
                        </span>
                        <span className="text-xs px-2 py-0.5 rounded bg-amber-500/10 text-amber-300 font-medium border border-amber-500/30 capitalize">
                          Tipo: {currentShop.shop_type}
                        </span>
                      </div>
                      <p className="text-xs text-zinc-400 mt-1">
                        {SHOP_CATEGORIES[currentShop.name]?.desc || currentShop.comment || "Catálogo de itens à venda"}
                      </p>
                    </div>

                    <div className="flex items-center gap-2">
                      <div className="text-xs text-zinc-400 font-medium bg-zinc-900 px-3 py-1.5 rounded-md border border-zinc-800">
                        Total: {currentShop.items.length} itens à venda
                      </div>
                      <button
                        type="button"
                        onClick={() => {
                          setAddShopSearch("");
                          setAddShopCategoryFilter("all");
                          setCustomCodeInput("");
                          setShowAddShopItemModal(true);
                        }}
                        className="px-3 py-1.5 text-xs font-semibold text-white bg-amber-600 hover:bg-amber-500 rounded-md shadow flex items-center gap-1.5 transition"
                        title={`Adicionar novos itens ao catálogo da loja ${currentShop.name}`}
                      >
                        <Plus className="w-3.5 h-3.5" />
                        <span>Adicionar Item à Loja</span>
                      </button>
                    </div>
                  </div>

                  {/* Items Grid for this Shop */}
                  <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-3">
                    {currentShop.items.map((itemName) => {
                      const def = getPriceDef(itemName);
                      const isCarMod = currentShop.shop_type.toLowerCase() === "carmods";
                      const isTattoo = currentShop.shop_type.toLowerCase() === "tattoos";
                      const isFood = currentShop.shop_type.toLowerCase() === "food";
                      const isWeapon = currentShop.shop_type.toLowerCase() === "weapons";
                      const isCloth = currentShop.shop_type.toLowerCase() === "clothes";
                      const isHair = currentShop.shop_type.toLowerCase() === "haircuts";

                      const compatibleVehicles = isCarMod
                        ? data.part_to_vehicles[itemName.toLowerCase()] || []
                        : [];

                      return (
                        <div
                          key={itemName}
                          onClick={() => def && setSelectedItem(def)}
                          className="flex flex-col p-3 rounded-lg border border-zinc-800/80 bg-zinc-900/70 hover:border-zinc-700 hover:bg-zinc-900 transition cursor-pointer group"
                        >
                          <div className="flex items-start gap-3">
                            {/* Visual Miniature according to shop type */}
                            {isTattoo ? (
                              <TattooTextureThumb tattooName={itemName} />
                            ) : isWeapon ? (
                              <ModelThumb3D
                                modelName={getWeaponModelAndTxd(itemName).modelName}
                                txdName={getWeaponModelAndTxd(itemName).txdName}
                                canRender3D={true}
                                sizeClass="w-24 h-24"
                              />
                            ) : isCloth ? (
                              <ModelThumb3D
                                modelName={def?.model_name || "vest"}
                                txdName={itemName}
                                canRender3D={true}
                                sourceImg="player.img"
                                sizeClass="w-24 h-24"
                              />
                            ) : isFood ? (
                              <ModelThumb3D
                                modelName={getFoodModelAndTxd(itemName).modelName}
                                txdName={getFoodModelAndTxd(itemName).txdName}
                                canRender3D={true}
                                sizeClass="w-24 h-24"
                              />
                            ) : isCarMod ? (
                              <ModelThumb3D
                                modelName={itemName}
                                txdName="vehicle"
                                canRender3D={true}
                                sizeClass="w-24 h-24"
                              />
                            ) : isHair ? (
                              <ModelThumb3D
                                modelName="head"
                                txdName={itemName}
                                canRender3D={true}
                                sourceImg="player.img"
                                sizeClass="w-24 h-24"
                              />
                            ) : (
                              <div className="w-24 h-24 rounded-lg bg-zinc-800 flex items-center justify-center text-zinc-500">
                                <Package className="w-6 h-6" />
                              </div>
                            )}

                            {/* Item Information */}
                            <div className="flex-1 min-w-0">
                              <div className="flex items-start justify-between gap-1">
                                <span className="font-semibold text-sm text-zinc-100 truncate group-hover:text-amber-300 transition block">
                                  {isWeapon
                                    ? getWeaponModelAndTxd(itemName).displayName
                                    : itemName}
                                </span>

                                <div className="flex items-center gap-1 opacity-70 group-hover:opacity-100 transition shrink-0 ml-1">
                                  <button
                                    type="button"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      setMovingItem({ itemName, fromShop: currentShop.name });
                                      setIsCopyMode(false);
                                      setMoveSearchQuery("");
                                    }}
                                    title={`Transferir ou copiar '${itemName}' para outra loja`}
                                    className="p-1 rounded text-zinc-400 hover:text-amber-300 hover:bg-zinc-800 transition"
                                  >
                                    <ArrowRightLeft className="w-3.5 h-3.5" />
                                  </button>
                                  <button
                                    type="button"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      removeItemFromShop(currentShop.name, itemName);
                                    }}
                                    title={`Remover '${itemName}' do inventário de ${currentShop.name}`}
                                    className="p-1 rounded text-zinc-400 hover:text-rose-400 hover:bg-zinc-800 transition"
                                  >
                                    <Trash2 className="w-3.5 h-3.5" />
                                  </button>
                                </div>
                              </div>

                              {def && (
                                <span className="text-[11px] font-mono text-zinc-400 block truncate">
                                  Tag: {def.nametag}
                                </span>
                              )}

                              {def ? (
                                <div className="flex items-center gap-1 mt-2">
                                  <DollarSign className="w-3.5 h-3.5 text-emerald-400" />
                                  <span className="text-xs font-semibold text-emerald-400">
                                    ${def.price}
                                  </span>
                                </div>
                              ) : (
                                <span className="text-[10px] text-zinc-500 block mt-2">
                                  Preço padrão
                                </span>
                              )}
                            </div>
                          </div>

                          {/* Stats */}
                          {def && (
                            <div className="flex items-center gap-2 mt-3 pt-2 border-t border-zinc-800/80 text-[11px]">
                              {def.stat1_name && def.stat1_name !== "-" && (
                                <span className="flex items-center gap-1 text-zinc-300">
                                  <Heart className="w-3 h-3 text-rose-400" />
                                  <span className="capitalize">{def.stat1_name}:</span>
                                  <span className="font-semibold text-zinc-100">
                                    {def.stat1_val > 0 ? `+${def.stat1_val}` : def.stat1_val}
                                  </span>
                                </span>
                              )}
                              {def.stat2_name && def.stat2_name !== "-" && (
                                <span className="flex items-center gap-1 text-zinc-300">
                                  <Sparkles className="w-3 h-3 text-purple-400" />
                                  <span className="capitalize">{def.stat2_name}:</span>
                                  <span className="font-semibold text-zinc-100">
                                    {def.stat2_val > 0 ? `+${def.stat2_val}` : def.stat2_val}
                                  </span>
                                </span>
                              )}
                              {def.ammo !== null && def.ammo !== undefined && (
                                <span className="flex items-center gap-1 text-zinc-300">
                                  <Crosshair className="w-3 h-3 text-red-400" />
                                  <span>Munição:</span>
                                  <span className="font-semibold text-zinc-100">{def.ammo}</span>
                                </span>
                              )}
                            </div>
                          )}

                          {/* Compatible Cars for Tuning Garages */}
                          {isCarMod && (
                            <div className="mt-2.5 pt-2 border-t border-zinc-800/80">
                              <div className="flex items-center justify-between text-[11px] text-zinc-400 mb-1">
                                <span className="flex items-center gap-1 text-indigo-400 font-medium">
                                  <Car className="w-3.5 h-3.5" />
                                  <span>Carros Compatíveis:</span>
                                </span>
                                <span className="font-mono text-xs text-zinc-300 bg-indigo-950/80 px-1.5 py-0.2 rounded border border-indigo-800/40">
                                  {compatibleVehicles.length}
                                </span>
                              </div>

                              <div className="flex flex-wrap gap-1 max-h-14 overflow-y-auto pr-1">
                                {compatibleVehicles.slice(0, 6).map((veh) => (
                                  <button
                                    key={veh}
                                    type="button"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      setSelectedVehicleModal(veh);
                                    }}
                                    className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-zinc-800 hover:bg-indigo-900/60 hover:text-indigo-200 text-zinc-300 border border-zinc-700/80 transition flex items-center gap-1"
                                    title={`Clique para ver miniatura 3D de ${veh}`}
                                  >
                                    <span>{veh}</span>
                                    <Eye className="w-2.5 h-2.5 text-zinc-400" />
                                  </button>
                                ))}
                                {compatibleVehicles.length > 6 && (
                                  <span className="text-[10px] text-zinc-500 self-center">
                                    +{compatibleVehicles.length - 6} outros
                                  </span>
                                )}
                              </div>
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </div>
              ) : (
                <div className="flex flex-col items-center justify-center h-64 text-zinc-500">
                  <p>Selecione uma loja na barra lateral para ver o inventário.</p>
                </div>
              )}
            </div>
          </div>
        )}

        {/* ================================================================== */}
        {/* Detail & Quick Edit Drawer                                         */}
        {/* ================================================================== */}
        {selectedItem && (
          <div className="w-80 bg-zinc-900 border-l border-zinc-800 flex flex-col shrink-0 overflow-y-auto p-4">
            <div className="flex items-center justify-between pb-3 border-b border-zinc-800">
              <div className="flex items-center gap-1.5 text-xs font-semibold text-zinc-200 uppercase tracking-wide">
                <Sliders className="w-4 h-4 text-amber-500" />
                <span>Editar Preço & Stats</span>
              </div>
              <button
                onClick={() => setSelectedItem(null)}
                className="text-zinc-400 hover:text-zinc-200 text-xs px-2 py-0.5 rounded hover:bg-zinc-800"
              >
                ✕
              </button>
            </div>

            {/* Selected item preview */}
            <div className="flex flex-col items-center my-4 p-3 bg-zinc-950/60 rounded-lg border border-zinc-800">
              {selectedItem.kind === "tattoo" ? (
                <TattooTextureThumb tattooName={selectedItem.name} />
              ) : selectedItem.kind === "weapon" ? (
                <ModelThumb3D
                  modelName={getWeaponModelAndTxd(selectedItem.name).modelName}
                  txdName={getWeaponModelAndTxd(selectedItem.name).txdName}
                  canRender3D={true}
                  sizeClass="w-32 h-32"
                />
              ) : selectedItem.kind === "cloth" ? (
                <ModelThumb3D
                  modelName={selectedItem.model_name || "vest"}
                  txdName={selectedItem.name}
                  canRender3D={true}
                  sourceImg="player.img"
                  sizeClass="w-32 h-32"
                />
              ) : selectedItem.kind === "food" ? (
                <ModelThumb3D
                  modelName={getFoodModelAndTxd(selectedItem.name).modelName}
                  txdName={getFoodModelAndTxd(selectedItem.name).txdName}
                  canRender3D={true}
                  sizeClass="w-32 h-32"
                />
              ) : selectedItem.kind === "carmod" ? (
                <ModelThumb3D
                  modelName={selectedItem.name}
                  txdName="vehicle"
                  canRender3D={true}
                  sizeClass="w-32 h-32"
                />
              ) : selectedItem.kind === "haircut" ? (
                <ModelThumb3D
                  modelName="head"
                  txdName={selectedItem.name}
                  canRender3D={true}
                  sourceImg="player.img"
                  sizeClass="w-32 h-32"
                />
              ) : null}

              <span className="font-semibold text-sm text-zinc-100 mt-2 text-center">
                {selectedItem.kind === "weapon"
                  ? getWeaponModelAndTxd(selectedItem.name).displayName
                  : selectedItem.name}
              </span>
              <span className="text-xs font-mono text-zinc-400">
                GXT: {selectedItem.nametag}
              </span>
            </div>

            {/* Editable Fields */}
            <div className="space-y-3.5">
              <div title="Preço de compra em dólares cobrado do jogador CJ ao adquirir o item no balcão da loja (shopping.dat).">
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Preço de Compra ($)
                </label>
                <div className="relative">
                  <DollarSign className="w-3.5 h-3.5 absolute left-2.5 top-2.5 text-zinc-500" />
                  <input
                    type="number"
                    min={0}
                    max={999999}
                    value={selectedItem.price}
                    onChange={(e) =>
                      updateItemPriceOrStat(
                        selectedItem.name,
                        "price",
                        Math.max(0, parseInt(e.target.value) || 0)
                      )
                    }
                    className="w-full pl-8 pr-3 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-emerald-400 font-bold focus:outline-none focus:border-amber-500"
                  />
                </div>
                {/* Fast price adjustment pills */}
                <div className="flex flex-wrap gap-1 mt-1.5">
                  {[
                    { label: "Grátis", val: 0 },
                    { label: "-$50", delta: -50 },
                    { label: "-$10", delta: -10 },
                    { label: "+$10", delta: 10 },
                    { label: "+$50", delta: 50 },
                    { label: "+$100", delta: 100 },
                    { label: "+$500", delta: 500 },
                  ].map((btn, idx) => (
                    <button
                      key={idx}
                      type="button"
                      onClick={() => {
                        const current = selectedItem.price || 0;
                        const next =
                          btn.val !== undefined
                            ? btn.val
                            : Math.max(0, current + (btn.delta || 0));
                        updateItemPriceOrStat(selectedItem.name, "price", next);
                      }}
                      className="px-1.5 py-0.5 text-[10px] font-mono bg-zinc-800 hover:bg-zinc-700 text-zinc-300 hover:text-emerald-300 rounded border border-zinc-700 transition"
                    >
                      {btn.label}
                    </button>
                  ))}
                </div>
              </div>

              {/* Stat 1 */}
              <div className="grid grid-cols-2 gap-2">
                <div title="Primeiro atributo afetado pelo item (ex: 'respect' para bônus de gangue, 'health' para recuperação de vida, 'fat' para gordura).">
                  <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                    Stat 1 (Nome)
                  </label>
                  <input
                    type="text"
                    value={selectedItem.stat1_name}
                    onChange={(e) =>
                      updateItemPriceOrStat(selectedItem.name, "stat1_name", e.target.value)
                    }
                    className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                  />
                </div>
                <div title="Quantidade de pontos adicionados ou subtraídos do atributo 1 (-128 a +127).">
                  <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                    Stat 1 (Valor)
                  </label>
                  <input
                    type="number"
                    min={-128}
                    max={127}
                    value={selectedItem.stat1_val}
                    onChange={(e) =>
                      updateItemPriceOrStat(
                        selectedItem.name,
                        "stat1_val",
                        parseInt(e.target.value) || 0
                      )
                    }
                    className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                  />
                </div>
              </div>

              {/* Stat 2 */}
              <div className="grid grid-cols-2 gap-2">
                <div title="Segundo atributo afetado pelo item (ex: 'sexy' para Sex Appeal / atratividade com namoradas).">
                  <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                    Stat 2 (Nome)
                  </label>
                  <input
                    type="text"
                    value={selectedItem.stat2_name}
                    onChange={(e) =>
                      updateItemPriceOrStat(selectedItem.name, "stat2_name", e.target.value)
                    }
                    className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                  />
                </div>
                <div title="Quantidade de pontos adicionados ou subtraídos do atributo 2 (-128 a +127).">
                  <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                    Stat 2 (Valor)
                  </label>
                  <input
                    type="number"
                    min={-128}
                    max={127}
                    value={selectedItem.stat2_val}
                    onChange={(e) =>
                      updateItemPriceOrStat(
                        selectedItem.name,
                        "stat2_val",
                        parseInt(e.target.value) || 0
                      )
                    }
                    className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                  />
                </div>
              </div>

              {/* Weapon Ammo if applicable */}
              {selectedItem.kind === "weapon" && (
                <div title="Quantidade de munição adicionada ao inventário do jogador CJ por compra da arma na Ammu-Nation.">
                  <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                    Munição Concedida por Compra
                  </label>
                  <input
                    type="number"
                    min={1}
                    max={9999}
                    value={selectedItem.ammo || 30}
                    onChange={(e) =>
                      updateItemPriceOrStat(
                        selectedItem.name,
                        "ammo",
                        Math.max(1, parseInt(e.target.value) || 1)
                      )
                    }
                    className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                  />
                </div>
              )}

              {/* GXT Tag */}
              <div>
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Tag de Texto GXT (nametag)
                </label>
                <input
                  type="text"
                  value={selectedItem.nametag}
                  onChange={(e) =>
                    updateItemPriceOrStat(selectedItem.name, "nametag", e.target.value)
                  }
                  className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                />
              </div>

              {/* Shops Selling This Item */}
              <div className="mt-4 pt-3 border-t border-zinc-800">
                <span className="text-xs font-semibold text-amber-400 flex items-center gap-1.5 mb-2">
                  <Store className="w-3.5 h-3.5" />
                  <span>À Venda nas Lojas ({sellingShops.length}):</span>
                </span>

                {sellingShops.length > 0 ? (
                  <div className="flex flex-wrap gap-1.5 max-h-36 overflow-y-auto pr-1">
                    {sellingShops.map((s) => (
                      <span
                        key={s.name}
                        className="inline-flex items-center gap-1.5 text-[11px] font-medium px-2 py-0.5 rounded-md bg-zinc-800 text-zinc-200 border border-zinc-700"
                      >
                        <span>{SHOP_CATEGORIES[s.name]?.label || s.name}</span>
                        <button
                          type="button"
                          onClick={() => removeItemFromShop(s.name, selectedItem.name)}
                          title={`Remover '${selectedItem.name}' da loja ${s.name}`}
                          className="text-zinc-400 hover:text-rose-400 text-xs px-0.5 rounded hover:bg-zinc-700"
                        >
                          ✕
                        </button>
                      </span>
                    ))}
                  </div>
                ) : (
                  <p className="text-[11px] text-zinc-500 italic">
                    Não está vinculado a nenhuma loja no momento.
                  </p>
                )}

                {/* Add to another shop dropdown */}
                <div className="mt-2.5">
                  <select
                    value=""
                    onChange={(e) => {
                      if (e.target.value) {
                        addItemToShop(e.target.value, selectedItem.name, selectedItem.kind);
                      }
                    }}
                    className="w-full text-xs bg-zinc-950 border border-zinc-700 text-zinc-300 rounded px-2 py-1.5 focus:outline-none focus:border-amber-500 cursor-pointer"
                  >
                    <option value="">+ Vincular a outra loja...</option>
                    {data.file.shops
                      .filter((s) => !sellingShops.some((ss) => ss.name === s.name))
                      .map((s) => (
                        <option key={s.name} value={s.name}>
                          {SHOP_CATEGORIES[s.name]?.label || s.name} ({s.name})
                        </option>
                      ))}
                  </select>
                </div>
              </div>

              {/* Compatible Vehicles list in drawer if CarMod */}
              {selectedItem.kind === "carmod" && (
                <div className="mt-4 pt-3 border-t border-zinc-800">
                  <span className="text-xs font-semibold text-indigo-400 block mb-1.5">
                    Veículos Vinculados em carmods.dat:
                  </span>
                  <div className="flex flex-wrap gap-1 max-h-40 overflow-y-auto">
                    {(data.part_to_vehicles[selectedItem.name.toLowerCase()] || []).map((v) => (
                      <button
                        key={v}
                        onClick={() => setSelectedVehicleModal(v)}
                        className="text-[10px] font-mono px-2 py-0.5 rounded bg-zinc-800 hover:bg-indigo-900/60 text-zinc-300 border border-zinc-700 flex items-center gap-1"
                      >
                        <span>{v}</span>
                        <Eye className="w-3 h-3 text-zinc-400" />
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </div>
        )}
      </div>

      {/* ==================================================================== */}
      {/* 3D Vehicle Preview Modal (When clicking a compatible vehicle!)       */}
      {/* ==================================================================== */}
      {selectedVehicleModal && (
        <div
          className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4 animate-in fade-in duration-200"
          onClick={() => setSelectedVehicleModal(null)}
        >
          <div
            className="bg-zinc-900 border border-zinc-700 rounded-xl max-w-lg w-full p-5 shadow-2xl flex flex-col gap-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between pb-2 border-b border-zinc-800">
              <div className="flex items-center gap-2">
                <div className="p-2 rounded-lg bg-indigo-500/10 border border-indigo-500/30 text-indigo-400">
                  <Car className="w-5 h-5" />
                </div>
                <div>
                  <h3 className="text-base font-bold text-zinc-100 uppercase tracking-wide">
                    {selectedVehicleModal}
                  </h3>
                  <span className="text-xs text-zinc-400">
                    Veículo compatível com esta modificação (carmods.dat)
                  </span>
                </div>
              </div>
              <button
                onClick={() => setSelectedVehicleModal(null)}
                className="text-zinc-400 hover:text-zinc-100 p-1 rounded-md hover:bg-zinc-800 text-sm"
              >
                ✕
              </button>
            </div>

            {/* Big 3D Vehicle Miniature */}
            <div className="flex items-center justify-center p-6 bg-zinc-950 rounded-lg border border-zinc-800">
              <ModelThumb3D
                modelName={selectedVehicleModal}
                txdName={selectedVehicleModal}
                canRender3D={true}
                sizeClass="w-64 h-64"
                angle="ne"
              />
            </div>

            {/* List of other tuning parts this vehicle supports */}
            <div>
              <span className="text-xs font-semibold text-zinc-300 block mb-1.5">
                Outras peças suportadas por este carro em carmods.dat:
              </span>
              <div className="flex flex-wrap gap-1 max-h-28 overflow-y-auto pr-1">
                {(
                  data.carmods.mods.find(
                    (m) => m.vehicle_name.toLowerCase() === selectedVehicleModal.toLowerCase()
                  )?.parts || []
                ).map((p) => (
                  <span
                    key={p}
                    className="text-[10px] font-mono px-2 py-0.5 rounded bg-zinc-800 text-zinc-300 border border-zinc-700"
                  >
                    {p}
                  </span>
                ))}
              </div>
            </div>

            <div className="flex justify-end pt-2 border-t border-zinc-800">
              <button
                onClick={() => setSelectedVehicleModal(null)}
                className="px-4 py-1.5 text-xs font-medium text-zinc-200 bg-zinc-800 hover:bg-zinc-700 rounded-md border border-zinc-700 transition"
              >
                Fechar
              </button>
            </div>
          </div>
        </div>
      )}

      {/* ==================================================================== */}
      {/* Modal 1: Adicionar Itens à Loja                                      */}
      {/* ==================================================================== */}
      {showAddShopItemModal && currentShop && (
        <div
          className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4 animate-in fade-in duration-200"
          onClick={() => setShowAddShopItemModal(false)}
        >
          <div
            className="bg-zinc-900 border border-zinc-700 rounded-xl max-w-3xl w-full p-5 shadow-2xl flex flex-col gap-4 max-h-[90vh]"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between pb-3 border-b border-zinc-800">
              <div className="flex items-center gap-2">
                <div className="p-2 rounded-lg bg-amber-500/10 border border-amber-500/30 text-amber-400">
                  <PlusCircle className="w-5 h-5" />
                </div>
                <div>
                  <h3 className="text-base font-bold text-zinc-100">
                    Adicionar Itens à Loja: {SHOP_CATEGORIES[currentShop.name]?.label || currentShop.name}
                  </h3>
                  <p className="text-xs text-zinc-400">
                    Código: <span className="font-mono text-zinc-300">{currentShop.name}</span> • Tipo: <span className="font-medium text-amber-300">{currentShop.shop_type}</span>
                  </p>
                </div>
              </div>
              <button
                onClick={() => setShowAddShopItemModal(false)}
                className="text-zinc-400 hover:text-zinc-100 p-1 rounded-md hover:bg-zinc-800 text-sm"
              >
                ✕
              </button>
            </div>

            {/* Category Filter and Search */}
            <div className="flex flex-wrap items-center justify-between gap-2.5">
              <div className="flex flex-wrap gap-1">
                {[
                  { id: "all", label: "Todos" },
                  { id: "cloth", label: "Roupas" },
                  { id: "carmod", label: "Tuning" },
                  { id: "tattoo", label: "Tatuagens" },
                  { id: "food", label: "Lanches" },
                  { id: "weapon", label: "Armas" },
                  { id: "haircut", label: "Cortes" },
                ].map((cat) => (
                  <button
                    key={cat.id}
                    type="button"
                    onClick={() => setAddShopCategoryFilter(cat.id)}
                    className={`px-2.5 py-1 text-xs rounded-md transition font-medium ${
                      addShopCategoryFilter === cat.id
                        ? "bg-amber-600 text-white shadow-sm"
                        : "bg-zinc-800 text-zinc-400 hover:text-zinc-200 hover:bg-zinc-700"
                    }`}
                  >
                    {cat.label}
                  </button>
                ))}
              </div>

              <div className="relative flex-1 max-w-xs">
                <Search className="w-3.5 h-3.5 absolute left-2.5 top-2.5 text-zinc-500" />
                <input
                  type="text"
                  value={addShopSearch}
                  onChange={(e) => setAddShopSearch(e.target.value)}
                  placeholder="Filtrar por nome ou tag..."
                  className="w-full pl-8 pr-3 py-1 bg-zinc-950 border border-zinc-700 rounded-md text-xs text-zinc-200 placeholder:text-zinc-500 focus:outline-none focus:border-amber-500"
                />
              </div>
            </div>

            {/* Items Grid from Master Prices */}
            <div className="flex-1 overflow-y-auto max-h-[380px] p-1 border border-zinc-800/80 rounded-lg bg-zinc-950/40">
              {(() => {
                const filtered = data.file.prices.filter((item) => {
                  if (addShopCategoryFilter !== "all" && item.kind !== addShopCategoryFilter) {
                    return false;
                  }
                  if (addShopSearch.trim()) {
                    const q = addShopSearch.toLowerCase().trim();
                    if (!item.name.toLowerCase().includes(q) && !item.nametag.toLowerCase().includes(q)) {
                      return false;
                    }
                  }
                  return true;
                });

                if (filtered.length === 0) {
                  return (
                    <div className="flex flex-col items-center justify-center p-8 text-zinc-500 text-xs">
                      Nenhum item encontrado no catálogo com esses filtros.
                    </div>
                  );
                }

                return (
                  <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-2">
                    {filtered.map((item) => {
                      const isAlreadyIn = currentShop.items.some(
                        (it) => it.toLowerCase() === item.name.toLowerCase()
                      );

                      return (
                        <div
                          key={item.name}
                          className="flex items-center justify-between gap-2 p-2 rounded-lg border border-zinc-800 bg-zinc-900/80 hover:border-zinc-700 transition"
                        >
                          <div className="flex items-center gap-2 min-w-0">
                            {item.kind === "tattoo" ? (
                              <div className="w-10 h-10 rounded bg-white p-0.5 border border-zinc-300 shrink-0 flex items-center justify-center overflow-hidden">
                                <TattooTextureThumb tattooName={item.name} />
                              </div>
                            ) : (
                              <div className="w-10 h-10 rounded bg-zinc-800 shrink-0 flex items-center justify-center text-zinc-400">
                                {item.kind === "weapon" ? (
                                  <Crosshair className="w-4 h-4 text-red-400" />
                                ) : item.kind === "carmod" ? (
                                  <Car className="w-4 h-4 text-indigo-400" />
                                ) : item.kind === "food" ? (
                                  <Utensils className="w-4 h-4 text-amber-400" />
                                ) : item.kind === "haircut" ? (
                                  <Scissors className="w-4 h-4 text-yellow-400" />
                                ) : (
                                  <Shirt className="w-4 h-4 text-blue-400" />
                                )}
                              </div>
                            )}

                            <div className="min-w-0">
                              <span className="text-xs font-semibold text-zinc-200 block truncate">
                                {item.name}
                              </span>
                              <div className="flex items-center gap-1.5 text-[10px] text-zinc-400">
                                <span>${item.price}</span>
                                <span>•</span>
                                <span className="font-mono truncate">{item.nametag}</span>
                              </div>
                            </div>
                          </div>

                          <div>
                            {isAlreadyIn ? (
                              <span className="px-2 py-1 text-[10px] font-semibold text-emerald-400 bg-emerald-950/60 border border-emerald-800/40 rounded flex items-center gap-1">
                                <Check className="w-3 h-3" />
                                <span>Na loja</span>
                              </span>
                            ) : (
                              <button
                                type="button"
                                onClick={() => addItemToShop(currentShop.name, item.name, item.kind)}
                                className="px-2.5 py-1 text-[11px] font-semibold text-white bg-amber-600 hover:bg-amber-500 rounded shadow-sm flex items-center gap-1 transition"
                              >
                                <Plus className="w-3 h-3" />
                                <span>Adicionar</span>
                              </button>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                );
              })()}
            </div>

            {/* Add by Custom Code box */}
            <div className="flex items-center gap-2 pt-2 border-t border-zinc-800">
              <input
                type="text"
                value={customCodeInput}
                onChange={(e) => setCustomCodeInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && customCodeInput.trim()) {
                    addItemToShop(currentShop.name, customCodeInput.trim());
                    setCustomCodeInput("");
                  }
                }}
                placeholder="Ou digite o código direto (ex: desert_eagle, hood_a, vestblack)..."
                className="flex-1 px-3 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs text-zinc-200 placeholder:text-zinc-500 focus:outline-none focus:border-amber-500 font-mono"
              />
              <button
                type="button"
                onClick={() => {
                  if (customCodeInput.trim()) {
                    addItemToShop(currentShop.name, customCodeInput.trim());
                    setCustomCodeInput("");
                  }
                }}
                className="px-3 py-1.5 text-xs font-semibold text-zinc-200 bg-zinc-800 hover:bg-zinc-700 rounded-md border border-zinc-700 flex items-center gap-1.5 transition"
              >
                <Plus className="w-3.5 h-3.5" />
                <span>Adicionar Código</span>
              </button>
            </div>

            <div className="flex justify-end pt-2 border-t border-zinc-800">
              <button
                onClick={() => setShowAddShopItemModal(false)}
                className="px-4 py-1.5 text-xs font-medium text-zinc-200 bg-zinc-800 hover:bg-zinc-700 rounded-md border border-zinc-700 transition"
              >
                Concluir
              </button>
            </div>
          </div>
        </div>
      )}

      {/* ==================================================================== */}
      {/* Modal 2: Transferir ou Copiar Item de Loja                           */}
      {/* ==================================================================== */}
      {movingItem && (
        <div
          className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4 animate-in fade-in duration-200"
          onClick={() => setMovingItem(null)}
        >
          <div
            className="bg-zinc-900 border border-zinc-700 rounded-xl max-w-xl w-full p-5 shadow-2xl flex flex-col gap-4 max-h-[90vh]"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between pb-3 border-b border-zinc-800">
              <div className="flex items-center gap-2">
                <div className="p-2 rounded-lg bg-amber-500/10 border border-amber-500/30 text-amber-400">
                  <ArrowRightLeft className="w-5 h-5" />
                </div>
                <div>
                  <h3 className="text-base font-bold text-zinc-100">
                    Transferir ou Copiar: <span className="text-amber-300 font-mono">{movingItem.itemName}</span>
                  </h3>
                  <p className="text-xs text-zinc-400">
                    Origem atual: <span className="font-semibold text-zinc-200">{SHOP_CATEGORIES[movingItem.fromShop]?.label || movingItem.fromShop}</span> ({movingItem.fromShop})
                  </p>
                </div>
              </div>
              <button
                onClick={() => setMovingItem(null)}
                className="text-zinc-400 hover:text-zinc-100 p-1 rounded-md hover:bg-zinc-800 text-sm"
              >
                ✕
              </button>
            </div>

            {/* Mode Selector (Move vs Copy) */}
            <div className="flex items-center gap-2 bg-zinc-950 p-1 rounded-lg border border-zinc-800">
              <button
                type="button"
                onClick={() => setIsCopyMode(false)}
                className={`flex-1 py-1.5 text-xs font-semibold rounded-md flex items-center justify-center gap-1.5 transition ${
                  !isCopyMode
                    ? "bg-amber-600 text-white shadow-sm"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                <ArrowRightLeft className="w-3.5 h-3.5" />
                <span>Mover (remover de {movingItem.fromShop})</span>
              </button>
              <button
                type="button"
                onClick={() => setIsCopyMode(true)}
                className={`flex-1 py-1.5 text-xs font-semibold rounded-md flex items-center justify-center gap-1.5 transition ${
                  isCopyMode
                    ? "bg-blue-600 text-white shadow-sm"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                <Copy className="w-3.5 h-3.5" />
                <span>Copiar (manter em {movingItem.fromShop})</span>
              </button>
            </div>

            {/* Shop Search Filter */}
            <div className="relative">
              <Search className="w-3.5 h-3.5 absolute left-2.5 top-2.5 text-zinc-500" />
              <input
                type="text"
                value={moveSearchQuery}
                onChange={(e) => setMoveSearchQuery(e.target.value)}
                placeholder="Buscar loja de destino..."
                className="w-full pl-8 pr-3 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs text-zinc-200 placeholder:text-zinc-500 focus:outline-none focus:border-amber-500"
              />
            </div>

            {/* Available Destination Shops */}
            <div className="flex-1 overflow-y-auto max-h-[340px] space-y-2 pr-1">
              {data.file.shops
                .filter((s) => s.name !== movingItem.fromShop)
                .filter((s) => {
                  if (!moveSearchQuery.trim()) return true;
                  const q = moveSearchQuery.toLowerCase().trim();
                  const meta = SHOP_CATEGORIES[s.name];
                  return (
                    s.name.toLowerCase().includes(q) ||
                    s.shop_type.toLowerCase().includes(q) ||
                    (meta && meta.label.toLowerCase().includes(q))
                  );
                })
                .map((shop) => {
                  const meta = SHOP_CATEGORIES[shop.name] || {
                    label: shop.name,
                    icon: <Store className="w-4 h-4" />,
                    color: "text-zinc-400 border-zinc-700 bg-zinc-800",
                    desc: shop.comment || "Loja do jogo",
                  };
                  const isAlreadyInTarget = shop.items.some(
                    (it) => it.toLowerCase() === movingItem.itemName.toLowerCase()
                  );

                  return (
                    <div
                      key={shop.name}
                      className="flex items-center justify-between p-2.5 rounded-lg border border-zinc-800 bg-zinc-950/60 hover:border-zinc-700 hover:bg-zinc-900 transition"
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <div className={`p-1.5 rounded-md border shrink-0 ${meta.color}`}>
                          {meta.icon}
                        </div>
                        <div className="min-w-0">
                          <div className="flex items-center gap-1.5">
                            <span className="text-xs font-semibold text-zinc-200 truncate">
                              {meta.label}
                            </span>
                            <span className="text-[10px] font-mono text-zinc-400">
                              ({shop.name})
                            </span>
                          </div>
                          <span className="text-[10px] text-zinc-400 block truncate">
                            {meta.desc} • {shop.items.length} itens
                          </span>
                        </div>
                      </div>

                      <div className="shrink-0 ml-2">
                        {isAlreadyInTarget ? (
                          <span className="px-2 py-1 text-[10px] font-medium text-zinc-500 bg-zinc-900 border border-zinc-800 rounded">
                            Já possui este item
                          </span>
                        ) : (
                          <button
                            type="button"
                            onClick={() => {
                              moveOrCopyItem(
                                movingItem.itemName,
                                movingItem.fromShop,
                                shop.name,
                                isCopyMode
                              );
                              setMovingItem(null);
                            }}
                            className={`px-3 py-1 text-xs font-semibold text-white rounded shadow-sm flex items-center gap-1 transition ${
                              isCopyMode
                                ? "bg-blue-600 hover:bg-blue-500"
                                : "bg-amber-600 hover:bg-amber-500"
                            }`}
                          >
                            <span>{isCopyMode ? "Copiar para cá" : "Mover para cá"}</span>
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
            </div>

            <div className="flex justify-end pt-2 border-t border-zinc-800">
              <button
                onClick={() => setMovingItem(null)}
                className="px-4 py-1.5 text-xs font-medium text-zinc-200 bg-zinc-800 hover:bg-zinc-700 rounded-md border border-zinc-700 transition"
              >
                Cancelar
              </button>
            </div>
          </div>
        </div>
      )}

      {/* ==================================================================== */}
      {/* Modal 3: Cadastrar Novo Item no Catálogo (Preços & Lojas)             */}
      {/* ==================================================================== */}
      {showCreateItemModal && (
        <div
          className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4 animate-in fade-in duration-200"
          onClick={() => setShowCreateItemModal(false)}
        >
          <div
            className="bg-zinc-900 border border-zinc-700 rounded-xl max-w-xl w-full p-5 shadow-2xl flex flex-col gap-4 max-h-[90vh] overflow-y-auto"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between pb-3 border-b border-zinc-800">
              <div className="flex items-center gap-2">
                <div className="p-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-emerald-400">
                  <PlusCircle className="w-5 h-5" />
                </div>
                <div>
                  <h3 className="text-base font-bold text-zinc-100">
                    Cadastrar Novo Item no shopping.dat
                  </h3>
                  <p className="text-xs text-zinc-400">
                    Crie novos itens com preço, tags GXT, atributos e adicione a lojas
                  </p>
                </div>
              </div>
              <button
                onClick={() => setShowCreateItemModal(false)}
                className="text-zinc-400 hover:text-zinc-100 p-1 rounded-md hover:bg-zinc-800 text-sm"
              >
                ✕
              </button>
            </div>

            {/* Category Selector */}
            <div>
              <label className="text-xs font-medium text-zinc-300 block mb-1.5">
                Categoria do Item:
              </label>
              <div className="grid grid-cols-3 sm:grid-cols-6 gap-1.5">
                {[
                  { id: "cloth", label: "Roupa" },
                  { id: "carmod", label: "Tuning" },
                  { id: "tattoo", label: "Tatuagem" },
                  { id: "food", label: "Lanche" },
                  { id: "weapon", label: "Arma" },
                  { id: "haircut", label: "Cabelo" },
                ].map((c) => (
                  <button
                    key={c.id}
                    type="button"
                    onClick={() => {
                      const kind = c.id as ShoppingItemKind;
                      setNewItemForm((prev) => ({
                        ...prev,
                        kind,
                        model_name:
                          kind === "cloth" ? "vest" : kind === "haircut" ? "head" : "",
                        item_type_id:
                          kind === "cloth" ? 0 : kind === "haircut" ? 1 : kind === "tattoo" ? 4 : 0,
                        stat1_name: kind === "food" ? "health" : "respect",
                        stat1_val: kind === "food" ? 20 : 5,
                        stat2_name: kind === "food" ? "fat" : "sexy",
                        stat2_val: kind === "food" ? 5 : 10,
                      }));
                    }}
                    className={`py-1.5 text-xs font-semibold rounded-md border text-center transition ${
                      newItemForm.kind === c.id
                        ? "bg-amber-600 text-white border-amber-500 shadow-sm"
                        : "bg-zinc-800 text-zinc-400 border-zinc-700 hover:text-zinc-200"
                    }`}
                  >
                    {c.label}
                  </button>
                ))}
              </div>
            </div>

            {/* Basic Info: Code, Nametag & Price */}
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
              <div>
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Código do Item *
                </label>
                <input
                  type="text"
                  value={newItemForm.name}
                  onChange={(e) =>
                    setNewItemForm((prev) => ({
                      ...prev,
                      name: e.target.value,
                      nametag: prev.nametag || e.target.value.toUpperCase(),
                    }))
                  }
                  placeholder="ex: colt45, vestblue, nitro5"
                  className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                />
              </div>

              <div>
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Chave GXT (nametag)
                </label>
                <input
                  type="text"
                  value={newItemForm.nametag}
                  onChange={(e) =>
                    setNewItemForm((prev) => ({ ...prev, nametag: e.target.value }))
                  }
                  placeholder="ex: WEP_COLT, VEST_1"
                  className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                />
              </div>

              <div>
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Preço em Dólares ($)
                </label>
                <div className="relative">
                  <DollarSign className="w-3.5 h-3.5 absolute left-2.5 top-2.5 text-zinc-500" />
                  <input
                    type="number"
                    min={0}
                    max={999999}
                    value={newItemForm.price}
                    onChange={(e) =>
                      setNewItemForm((prev) => ({
                        ...prev,
                        price: Math.max(0, parseInt(e.target.value) || 0),
                      }))
                    }
                    className="w-full pl-8 pr-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs font-mono text-emerald-400 font-bold focus:outline-none focus:border-amber-500"
                  />
                </div>
              </div>
            </div>

            {/* Category Specific Fields */}
            {newItemForm.kind === "cloth" && (
              <div className="grid grid-cols-2 gap-3 p-3 bg-zinc-950/60 rounded-lg border border-zinc-800">
                <div>
                  <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                    Modelo 3D DFF Base
                  </label>
                  <input
                    type="text"
                    value={newItemForm.model_name}
                    onChange={(e) =>
                      setNewItemForm((prev) => ({ ...prev, model_name: e.target.value }))
                    }
                    placeholder="ex: vest, legs, glasses01"
                    className="w-full px-2.5 py-1.5 bg-zinc-900 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                  />
                </div>
                <div>
                  <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                    Slot / Tipo de Vestuário
                  </label>
                  <select
                    value={newItemForm.item_type_id}
                    onChange={(e) =>
                      setNewItemForm((prev) => ({
                        ...prev,
                        item_type_id: parseInt(e.target.value) || 0,
                      }))
                    }
                    className="w-full px-2.5 py-1.5 bg-zinc-900 border border-zinc-700 rounded-md text-xs text-zinc-200 focus:outline-none focus:border-amber-500"
                  >
                    {Object.entries(CLOTH_SLOT_LABELS).map(([slotId, label]) => (
                      <option key={slotId} value={slotId}>
                        {label} (Slot {slotId})
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            )}

            {newItemForm.kind === "tattoo" && (
              <div className="p-3 bg-zinc-950/60 rounded-lg border border-zinc-800">
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Região do Corpo do CJ
                </label>
                <select
                  value={newItemForm.item_type_id}
                  onChange={(e) =>
                    setNewItemForm((prev) => ({
                      ...prev,
                      item_type_id: parseInt(e.target.value) || 4,
                    }))
                  }
                  className="w-full px-2.5 py-1.5 bg-zinc-900 border border-zinc-700 rounded-md text-xs text-zinc-200 focus:outline-none focus:border-amber-500"
                >
                  {Object.entries(TATTOO_SLOT_LABELS).map(([slotId, label]) => (
                    <option key={slotId} value={slotId}>
                      {label} (Slot {slotId})
                    </option>
                  ))}
                </select>
              </div>
            )}

            {newItemForm.kind === "weapon" && (
              <div className="p-3 bg-zinc-950/60 rounded-lg border border-zinc-800">
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Munição Concedida por Compra
                </label>
                <input
                  type="number"
                  min={1}
                  max={9999}
                  value={newItemForm.ammo}
                  onChange={(e) =>
                    setNewItemForm((prev) => ({
                      ...prev,
                      ammo: Math.max(1, parseInt(e.target.value) || 1),
                    }))
                  }
                  className="w-full px-2.5 py-1.5 bg-zinc-900 border border-zinc-700 rounded-md text-xs font-mono text-zinc-200 focus:outline-none focus:border-amber-500"
                />
              </div>
            )}

            {/* Stats Attributes */}
            <div className="grid grid-cols-2 gap-3">
              <div className="p-2.5 bg-zinc-950/50 rounded-lg border border-zinc-800">
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Atributo 1 (ex: respect, health, fat)
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={newItemForm.stat1_name}
                    onChange={(e) =>
                      setNewItemForm((prev) => ({ ...prev, stat1_name: e.target.value }))
                    }
                    placeholder="Nome"
                    className="flex-1 px-2 py-1 bg-zinc-900 border border-zinc-700 rounded text-xs font-mono text-zinc-200"
                  />
                  <input
                    type="number"
                    min={-128}
                    max={127}
                    value={newItemForm.stat1_val}
                    onChange={(e) =>
                      setNewItemForm((prev) => ({
                        ...prev,
                        stat1_val: parseInt(e.target.value) || 0,
                      }))
                    }
                    placeholder="Valor"
                    className="w-20 px-2 py-1 bg-zinc-900 border border-zinc-700 rounded text-xs font-mono text-zinc-200"
                  />
                </div>
              </div>

              <div className="p-2.5 bg-zinc-950/50 rounded-lg border border-zinc-800">
                <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                  Atributo 2 (ex: sexy, calories)
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={newItemForm.stat2_name}
                    onChange={(e) =>
                      setNewItemForm((prev) => ({ ...prev, stat2_name: e.target.value }))
                    }
                    placeholder="Nome"
                    className="flex-1 px-2 py-1 bg-zinc-900 border border-zinc-700 rounded text-xs font-mono text-zinc-200"
                  />
                  <input
                    type="number"
                    min={-128}
                    max={127}
                    value={newItemForm.stat2_val}
                    onChange={(e) =>
                      setNewItemForm((prev) => ({
                        ...prev,
                        stat2_val: parseInt(e.target.value) || 0,
                      }))
                    }
                    placeholder="Valor"
                    className="w-20 px-2 py-1 bg-zinc-900 border border-zinc-700 rounded text-xs font-mono text-zinc-200"
                  />
                </div>
              </div>
            </div>

            {/* Target Shop */}
            <div>
              <label className="text-[11px] font-medium text-zinc-400 block mb-1">
                Adicionar Imediatamente a uma Loja:
              </label>
              <select
                value={newItemForm.targetShop}
                onChange={(e) =>
                  setNewItemForm((prev) => ({ ...prev, targetShop: e.target.value }))
                }
                className="w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-md text-xs text-zinc-200 focus:outline-none focus:border-amber-500 cursor-pointer"
              >
                <option value="">(Nenhuma - apenas adicionar ao catálogo de preços)</option>
                {data.file.shops.map((s) => (
                  <option key={s.name} value={s.name}>
                    {SHOP_CATEGORIES[s.name]?.label || s.name} ({s.name}) • {s.shop_type}
                  </option>
                ))}
              </select>
            </div>

            {/* Actions */}
            <div className="flex items-center justify-end gap-2 pt-3 border-t border-zinc-800">
              <button
                type="button"
                onClick={() => setShowCreateItemModal(false)}
                className="px-4 py-1.5 text-xs font-medium text-zinc-300 bg-zinc-800 hover:bg-zinc-700 rounded-md border border-zinc-700 transition"
              >
                Cancelar
              </button>
              <button
                type="button"
                onClick={() => {
                  if (!newItemForm.name.trim()) {
                    alert("Informe o código identificador do item.");
                    return;
                  }
                  const cleanName = newItemForm.name.trim().toLowerCase();
                  const item: ShoppingItem = {
                    kind: newItemForm.kind,
                    name: cleanName,
                    nametag: (newItemForm.nametag || cleanName).trim().toUpperCase(),
                    model_name:
                      newItemForm.kind === "cloth" || newItemForm.kind === "haircut"
                        ? newItemForm.model_name
                        : undefined,
                    item_type_id:
                      newItemForm.kind === "cloth" ||
                      newItemForm.kind === "tattoo" ||
                      newItemForm.kind === "haircut"
                        ? Number(newItemForm.item_type_id)
                        : undefined,
                    price: Math.max(0, Number(newItemForm.price) || 0),
                    stat1_name: newItemForm.stat1_name.trim() || "-",
                    stat1_val: Number(newItemForm.stat1_val) || 0,
                    stat2_name: newItemForm.stat2_name.trim() || "-",
                    stat2_val: Number(newItemForm.stat2_val) || 0,
                    ammo:
                      newItemForm.kind === "weapon"
                        ? Math.max(1, Number(newItemForm.ammo) || 1)
                        : undefined,
                  };
                  createCatalogItem(item, newItemForm.targetShop || undefined);
                  setShowCreateItemModal(false);
                }}
                className="px-4 py-1.5 text-xs font-semibold text-white bg-emerald-600 hover:bg-emerald-500 rounded-md shadow-sm flex items-center gap-1.5 transition"
              >
                <Check className="w-3.5 h-3.5" />
                <span>Cadastrar Item</span>
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
