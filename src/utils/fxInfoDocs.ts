/**
 * Caller-facing descriptions of the `FX_INFO_*` blocks of GTA SA's `effects.fxp`, for the Effects
 * Manager. `simulated` says whether the studio preview reproduces the block; blocks the preview does
 * not simulate are still kept and saved exactly.
 */
import type { FxInfo, FxInterp, FxSystemDef } from "./gtaFx";

export interface FxInfoDoc {
  label: string;
  description: string;
  /** Emission blocks sample their curves at system time (seconds) and have no TIMEMODEPRT. */
  emission: boolean;
  simulated: boolean;
  channels: Record<string, string>;
  /** Default channels (file order) for a block that no system in the project has yet. */
  defaults?: [string, number][];
}

export const FX_INFO_DOCS: Record<string, FxInfoDoc> = {
  EMRATE: {
    label: "Taxa de emissão",
    description: "Quantas partículas nascem por segundo, ao longo do tempo do sistema.",
    emission: true,
    simulated: true,
    channels: { RATE: "partículas por segundo" },
    defaults: [["RATE", 20]],
  },
  EMSIZE: {
    label: "Área de emissão",
    description:
      "Onde as partículas nascem: esfera de raio RADIUS ou, com RADIUS = 0, uma caixa entre SIZEMIN e SIZEMAX (metros).",
    emission: true,
    simulated: true,
    channels: {
      RADIUS: "raio da esfera (negativo = só na superfície)",
      SIZEMINX: "caixa: mínimo X",
      SIZEMAXX: "caixa: máximo X",
      SIZEMINY: "caixa: mínimo Y",
      SIZEMAXY: "caixa: máximo Y",
      SIZEMINZ: "caixa: mínimo Z",
      SIZEMAXZ: "caixa: máximo Z",
    },
    defaults: [
      ["RADIUS", 0],
      ["SIZEMINX", -0.1],
      ["SIZEMAXX", 0.1],
      ["SIZEMINY", -0.1],
      ["SIZEMAXY", 0.1],
      ["SIZEMINZ", 0],
      ["SIZEMAXZ", 0],
    ],
  },
  EMSPEED: {
    label: "Velocidade inicial",
    description: "Velocidade de saída em m/s; BIAS sorteia ± em torno dela.",
    emission: true,
    simulated: true,
    channels: { SPEED: "m/s", BIAS: "variação ± (m/s)" },
    defaults: [["SPEED", 1], ["BIAS", 0]],
  },
  EMDIR: {
    label: "Direção de emissão",
    description: "Vetor para onde as partículas saem (padrão +Z, para cima), no espaço do emissor.",
    emission: true,
    simulated: true,
    channels: { DIRX: "X", DIRY: "Y", DIRZ: "Z (cima)" },
    defaults: [["DIRX", 0], ["DIRY", 0], ["DIRZ", 1]],
  },
  EMANGLE: {
    label: "Espalhamento (cone)",
    description: "Ângulo em graus em volta da direção: 0 = jato reto, 180 = todas as direções.",
    emission: true,
    simulated: true,
    channels: { MIN: "ângulo mínimo (°)", MAX: "ângulo máximo (°)" },
    defaults: [["MIN", 0], ["MAX", 30]],
  },
  EMLIFE: {
    label: "Vida da partícula",
    description: "Quanto tempo cada partícula vive, em segundos; BIAS sorteia ±.",
    emission: true,
    simulated: true,
    channels: { LIFE: "segundos", BIAS: "variação ± (s)" },
    defaults: [["LIFE", 1], ["BIAS", 0]],
  },
  EMPOS: {
    label: "Deslocamento da emissão",
    description: "Desloca o ponto de nascimento (metros, espaço do emissor).",
    emission: true,
    simulated: true,
    channels: { X: "X", Y: "Y", Z: "Z" },
    defaults: [["X", 0], ["Y", 0], ["Z", 0]],
  },
  EMWEATHER: {
    label: "Clima",
    description: "Emite só com vento/chuva dentro das faixas (o jogo lê o clima atual).",
    emission: true,
    simulated: false,
    channels: { WINDMIN: "vento mínimo", WINDMAX: "vento máximo", RAINMIN: "chuva mínima", RAINMAX: "chuva máxima" },
  },
  EMROTATION: {
    label: "Rotação inicial",
    description: "Ângulo sorteado do sprite ao nascer (graus).",
    emission: true,
    simulated: true,
    channels: { ANGLEMIN: "mínimo (°)", ANGLEMAX: "máximo (°)" },
    defaults: [["ANGLEMIN", 0], ["ANGLEMAX", 360]],
  },
  NOISE: {
    label: "Ruído",
    description: "Agitação aleatória da velocidade.",
    emission: false,
    simulated: false,
    channels: { NOISE: "intensidade" },
  },
  FORCE: {
    label: "Força / gravidade",
    description: "Aceleração constante em m/s² (FORCEZ negativo = cai, positivo = sobe como fumaça).",
    emission: false,
    simulated: true,
    channels: { FORCEX: "X", FORCEY: "Y", FORCEZ: "Z (cima)" },
    defaults: [["FORCEX", 0], ["FORCEY", 0], ["FORCEZ", -9.8]],
  },
  FRICTION: {
    label: "Atrito do ar",
    description: "Fração da velocidade mantida a cada 1/50 s (1 = sem atrito, 0.9 = freia rápido).",
    emission: false,
    simulated: true,
    channels: { FRICTION: "fator (0–1)" },
    defaults: [["FRICTION", 0.98]],
  },
  ATTRACTPT: {
    label: "Ponto de atração",
    description: "Puxa as partículas para um ponto.",
    emission: false,
    simulated: false,
    channels: { POSX: "X", POSY: "Y", POSZ: "Z", FORCE: "força" },
  },
  ATTRACTLINE: {
    label: "Linha de atração",
    description: "Puxa as partículas para uma linha.",
    emission: false,
    simulated: false,
    channels: {},
  },
  GROUNDCOLLIDE: {
    label: "Colisão com o chão",
    description: "Partículas quicam no chão.",
    emission: false,
    simulated: false,
    channels: { BOUNCE: "elasticidade", SPEEDMULT: "multiplicador de velocidade", BOUNCEERROR: "variação" },
  },
  WIND: {
    label: "Vento",
    description: "Quanto o vento do clima empurra as partículas.",
    emission: false,
    simulated: false,
    channels: { WINDFACTOR: "fator" },
  },
  JITTER: {
    label: "Tremor",
    description: "Tremulação da posição desenhada.",
    emission: false,
    simulated: false,
    channels: { JITTERFACTOR: "fator" },
  },
  ROTSPEED: {
    label: "Velocidade de giro",
    description: "Giro do sprite em graus/s; metade das partículas gira em cada sentido.",
    emission: false,
    simulated: true,
    channels: {
      MINCW: "horário mínimo (°/s)",
      MAXCW: "horário máximo (°/s)",
      MINCCW: "anti-horário mínimo (°/s)",
      MAXCCW: "anti-horário máximo (°/s)",
    },
    defaults: [["MINCW", 0], ["MAXCW", 30], ["MINCCW", 0], ["MAXCCW", 30]],
  },
  FLOAT: { label: "Flutuar", description: "Partículas boiam na água.", emission: false, simulated: false, channels: {} },
  UNDERWATER: {
    label: "Debaixo d'água",
    description: "Só existem debaixo d'água.",
    emission: false,
    simulated: false,
    channels: {},
  },
  COLOUR: {
    label: "Cor",
    description: "Cor e opacidade (0–255) ao longo da vida da partícula.",
    emission: false,
    simulated: true,
    channels: { RED: "vermelho", GREEN: "verde", BLUE: "azul", ALPHA: "opacidade" },
    defaults: [["RED", 255], ["GREEN", 255], ["BLUE", 255], ["ALPHA", 255]],
  },
  COLOURBRIGHT: {
    label: "Cor com brilho",
    description: "Cor e opacidade (0–255); BIAS clareia/escurece cada partícula ao acaso.",
    emission: false,
    simulated: true,
    channels: { RED: "vermelho", GREEN: "verde", BLUE: "azul", ALPHA: "opacidade", BIAS: "variação de brilho" },
  },
  SIZE: {
    label: "Tamanho",
    description: "Largura (X) e altura (Y) do sprite em metros ao longo da vida; BIAS soma um valor sorteado.",
    emission: false,
    simulated: true,
    channels: { SIZEX: "largura (m)", SIZEY: "altura (m)", SIZEXBIAS: "variação largura", SIZEYBIAS: "variação altura" },
    defaults: [["SIZEX", 0.5], ["SIZEY", 0.5], ["SIZEXBIAS", 0], ["SIZEYBIAS", 0]],
  },
  SPRITERECT: {
    label: "Recorte do sprite",
    description: "Bordas do quadrado em unidades do tamanho (ex.: TOP 3 alonga para cima, como o clarão de tiro).",
    emission: false,
    simulated: true,
    channels: { TOP: "topo", BOTTOM: "base", LEFT: "esquerda", RIGHT: "direita" },
  },
  HEATHAZE: {
    label: "Distorção de calor",
    description: "Ondulação do ar quente (efeito de tela do jogo).",
    emission: false,
    simulated: false,
    channels: {},
  },
  TRAIL: {
    label: "Rastro",
    description: "Desenha a partícula esticada na direção do movimento (faíscas).",
    emission: false,
    simulated: true,
    channels: { TRAILTIME: "duração do rastro", SCREENSPACE: "espaço de tela" },
  },
  FLAT: {
    label: "Plano fixo",
    description: "Sprite deitado num plano fixo (vetores Right/Up/At) em vez de virado para a câmera.",
    emission: false,
    simulated: true,
    channels: { RX: "Right X", RY: "Right Y", RZ: "Right Z", UX: "Up X", UY: "Up Y", UZ: "Up Z", AX: "At X", AY: "At Y", AZ: "At Z" },
  },
  DIR: {
    label: "Alinhar à direção",
    description: "Sprite alinhado a um vetor; vetor zero = alinhado à velocidade.",
    emission: false,
    simulated: true,
    channels: { X: "X", Y: "Y", Z: "Z" },
  },
  ANIMTEX: {
    label: "Textura animada",
    description: "Troca entre TEXTURE..TEXTURE4 ao longo da vida (TEXID = índice).",
    emission: false,
    simulated: false,
    channels: { TEXID: "índice da textura" },
  },
  SELFLIT: {
    label: "Autoiluminado",
    description: "Ignora a iluminação do ambiente.",
    emission: false,
    simulated: false,
    channels: {},
  },
  SMOKE: { label: "Fumaça", description: "Comportamento de fumaça.", emission: false, simulated: false, channels: {} },
};

/** Description of a block (unknown kinds get a neutral entry). */
export function fxInfoDoc(kind: string): FxInfoDoc {
  return (
    FX_INFO_DOCS[kind] ?? { label: kind, description: "", emission: false, simulated: false, channels: {} }
  );
}

/** Channel names of an info in file order (then any others). */
export function orderedChannels(info: FxInfo): string[] {
  const order = (info.channel_order ?? []).filter((c) => c in info.channels);
  for (const c of Object.keys(info.channels)) if (!order.includes(c)) order.push(c);
  return order;
}

function constant(v: number): FxInterp {
  return { looped: false, keys: [{ t: 0, v }] };
}

/**
 * A new block of `kind`: a copy of the first block of that kind in the project (so channel order and
 * typical values match what the game reads), else the documented defaults.
 */
export function newFxInfo(kind: string, systems: readonly FxSystemDef[]): FxInfo | null {
  for (const s of systems) {
    for (const p of s.prims) {
      const hit = p.infos.find((i) => i.kind === kind);
      if (hit) return structuredClone(hit);
    }
  }
  const doc = FX_INFO_DOCS[kind];
  if (!doc?.defaults) return null;
  const channels: Record<string, FxInterp> = {};
  for (const [name, v] of doc.defaults) channels[name] = constant(v);
  return {
    kind,
    ...(doc.emission ? {} : { time_mode_prt: true }),
    channels,
    channel_order: doc.defaults.map(([n]) => n),
  };
}

/** Kinds that can be added: those with documented defaults or present somewhere in the project. */
export function addableInfoKinds(systems: readonly FxSystemDef[]): string[] {
  const present = new Set<string>();
  for (const s of systems) for (const p of s.prims) for (const i of p.infos) present.add(i.kind);
  return Object.keys(FX_INFO_DOCS).filter((k) => present.has(k) || FX_INFO_DOCS[k]?.defaults);
}

export const FX_BLEND_NAMES = [
  "ZERO",
  "ONE",
  "SRCCOLOR",
  "INVSRCCOLOR",
  "SRCALPHA",
  "INVSRCALPHA",
  "DESTALPHA",
  "INVDESTALPHA",
  "DESTCOLOR",
  "INVDESTCOLOR",
  "SRCALPHASAT",
];

/** Common blend presets of effects.fxp. */
export const FX_BLEND_PRESETS: { label: string; src: number; dst: number }[] = [
  { label: "Normal (transparência)", src: 4, dst: 5 },
  { label: "Aditivo (brilho: fogo, clarão)", src: 4, dst: 1 },
  { label: "Multiplicar (escurecer)", src: 0, dst: 2 },
];
