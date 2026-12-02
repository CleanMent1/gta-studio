export interface WeaponMeta {
  weaponType: string;
  modelId: number;
  dffName: string;
  txdName: string;
  displayName: string;
  slot: number;
  slotLabel: string;
  category: "melee" | "handgun" | "shotgun" | "smg" | "rifle" | "sniper" | "heavy" | "thrown" | "special" | "gift";
}

export const WEAPON_REGISTRY: Record<string, WeaponMeta> = {
  // Slot 0 & 1 - Corpo a Corpo / Armas Brancas
  UNARMED: {
    weaponType: "UNARMED",
    modelId: -1,
    dffName: "",
    txdName: "",
    displayName: "Desarmado (Punhos)",
    slot: 0,
    slotLabel: "Slot 0: Punhos",
    category: "melee",
  },
  BRASSKNUCKLE: {
    weaponType: "BRASSKNUCKLE",
    modelId: 331,
    dffName: "brassknuckle",
    txdName: "brassknuckle",
    displayName: "Soco Inglês",
    slot: 0,
    slotLabel: "Slot 0: Punhos",
    category: "melee",
  },
  GOLFCLUB: {
    weaponType: "GOLFCLUB",
    modelId: 333,
    dffName: "golfclub",
    txdName: "golfclub",
    displayName: "Taco de Golfe",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },
  NIGHTSTICK: {
    weaponType: "NIGHTSTICK",
    modelId: 334,
    dffName: "nitestick",
    txdName: "nitestick",
    displayName: "Cassetete Policial",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },
  KNIFE: {
    weaponType: "KNIFE",
    modelId: 335,
    dffName: "knifecur",
    txdName: "knifecur",
    displayName: "Faca de Caça",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },
  BASEBALLBAT: {
    weaponType: "BASEBALLBAT",
    modelId: 336,
    dffName: "bat",
    txdName: "bat",
    displayName: "Taco de Beisebol",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },
  SHOVEL: {
    weaponType: "SHOVEL",
    modelId: 337,
    dffName: "shovel",
    txdName: "shovel",
    displayName: "Pá de Construção",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },
  POOLCUE: {
    weaponType: "POOLCUE",
    modelId: 338,
    dffName: "poolcue",
    txdName: "poolcue",
    displayName: "Taco de Sinuca",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },
  KATANA: {
    weaponType: "KATANA",
    modelId: 339,
    dffName: "katana",
    txdName: "katana",
    displayName: "Katana Japonesa",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },
  CHAINSAW: {
    weaponType: "CHAINSAW",
    modelId: 341,
    dffName: "chnsaw",
    txdName: "chnsaw",
    displayName: "Motosserra",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },
  CANE: {
    weaponType: "CANE",
    modelId: 326,
    dffName: "gun_cane",
    txdName: "gun_cane",
    displayName: "Bengala",
    slot: 1,
    slotLabel: "Slot 1: Armas Brancas",
    category: "melee",
  },

  // Slot 2 - Pistolas
  PISTOL: {
    weaponType: "PISTOL",
    modelId: 346,
    dffName: "colt45",
    txdName: "colt45",
    displayName: "Pistola 9mm (Colt .45)",
    slot: 2,
    slotLabel: "Slot 2: Pistolas",
    category: "handgun",
  },
  PISTOL_SILENCED: {
    weaponType: "PISTOL_SILENCED",
    modelId: 347,
    dffName: "silenced",
    txdName: "silenced",
    displayName: "Pistola com Silenciador",
    slot: 2,
    slotLabel: "Slot 2: Pistolas",
    category: "handgun",
  },
  DESERT_EAGLE: {
    weaponType: "DESERT_EAGLE",
    modelId: 348,
    dffName: "desert_eagle",
    txdName: "desert_eagle",
    displayName: "Desert Eagle .50",
    slot: 2,
    slotLabel: "Slot 2: Pistolas",
    category: "handgun",
  },

  // Slot 3 - Espingardas / Shotguns
  SHOTGUN: {
    weaponType: "SHOTGUN",
    modelId: 349,
    dffName: "chromegun",
    txdName: "chromegun",
    displayName: "Espingarda Calibre 12",
    slot: 3,
    slotLabel: "Slot 3: Espingardas",
    category: "shotgun",
  },
  SAWNOFF: {
    weaponType: "SAWNOFF",
    modelId: 350,
    dffName: "sawnoff",
    txdName: "sawnoff",
    displayName: "Escopeta de Cano Serrado",
    slot: 3,
    slotLabel: "Slot 3: Espingardas",
    category: "shotgun",
  },
  SPAS12: {
    weaponType: "SPAS12",
    modelId: 351,
    dffName: "shotgspa",
    txdName: "shotgspa",
    displayName: "Espingarda de Combate (SPAS-12)",
    slot: 3,
    slotLabel: "Slot 3: Espingardas",
    category: "shotgun",
  },

  // Slot 4 - Submetralhadoras / SMGs
  MICRO_UZI: {
    weaponType: "MICRO_UZI",
    modelId: 352,
    dffName: "micro_uzi",
    txdName: "micro_uzi",
    displayName: "Micro-Uzi",
    slot: 4,
    slotLabel: "Slot 4: Submetralhadoras",
    category: "smg",
  },
  TEC9: {
    weaponType: "TEC9",
    modelId: 372,
    dffName: "tec9",
    txdName: "tec9",
    displayName: "Tec-9",
    slot: 4,
    slotLabel: "Slot 4: Submetralhadoras",
    category: "smg",
  },
  MP5: {
    weaponType: "MP5",
    modelId: 353,
    dffName: "mp5lng",
    txdName: "mp5lng",
    displayName: "MP5 Submetralhadora",
    slot: 4,
    slotLabel: "Slot 4: Submetralhadoras",
    category: "smg",
  },

  // Slot 5 - Fuzis de Assalto
  AK47: {
    weaponType: "AK47",
    modelId: 355,
    dffName: "ak47",
    txdName: "ak47",
    displayName: "AK-47 Kalashnikov",
    slot: 5,
    slotLabel: "Slot 5: Fuzis de Assalto",
    category: "rifle",
  },
  M4: {
    weaponType: "M4",
    modelId: 356,
    dffName: "m4",
    txdName: "m4",
    displayName: "M4 Carabina",
    slot: 5,
    slotLabel: "Slot 5: Fuzis de Assalto",
    category: "rifle",
  },

  // Slot 6 - Rifles de Longo Alcance
  COUNTRYRIFLE: {
    weaponType: "COUNTRYRIFLE",
    modelId: 357,
    dffName: "cuntgun",
    txdName: "cuntgun",
    displayName: "Rifle de Caça",
    slot: 6,
    slotLabel: "Slot 6: Rifles",
    category: "sniper",
  },
  SNIPERRIFLE: {
    weaponType: "SNIPERRIFLE",
    modelId: 358,
    dffName: "sniper",
    txdName: "sniper",
    displayName: "Rifle Sniper",
    slot: 6,
    slotLabel: "Slot 6: Rifles",
    category: "sniper",
  },

  // Slot 7 - Armas Pesadas
  RLAUNCHER: {
    weaponType: "RLAUNCHER",
    modelId: 359,
    dffName: "rocketla",
    txdName: "rocketla",
    displayName: "Lança-Foguetes RPG",
    slot: 7,
    slotLabel: "Slot 7: Armas Pesadas",
    category: "heavy",
  },
  RLAUNCHER_HS: {
    weaponType: "RLAUNCHER_HS",
    modelId: 360,
    dffName: "heatseek",
    txdName: "heatseek",
    displayName: "Lança-Mísseis Teleguiado",
    slot: 7,
    slotLabel: "Slot 7: Armas Pesadas",
    category: "heavy",
  },
  FTHROWER: {
    weaponType: "FTHROWER",
    modelId: 361,
    dffName: "flame",
    txdName: "flame",
    displayName: "Lança-Chamas",
    slot: 7,
    slotLabel: "Slot 7: Armas Pesadas",
    category: "heavy",
  },
  MINIGUN: {
    weaponType: "MINIGUN",
    modelId: 362,
    dffName: "minigun",
    txdName: "minigun",
    displayName: "Metralhadora Giratória Minigun",
    slot: 7,
    slotLabel: "Slot 7: Armas Pesadas",
    category: "heavy",
  },

  // Slot 8 - Projéteis / Arremesso
  GRENADE: {
    weaponType: "GRENADE",
    modelId: 342,
    dffName: "grenade",
    txdName: "grenade",
    displayName: "Granada de Fragmentação",
    slot: 8,
    slotLabel: "Slot 8: Arremesso",
    category: "thrown",
  },
  TEARGAS: {
    weaponType: "TEARGAS",
    modelId: 343,
    dffName: "teargas",
    txdName: "teargas",
    displayName: "Gás Lacrimogêneo",
    slot: 8,
    slotLabel: "Slot 8: Arremesso",
    category: "thrown",
  },
  MOLOTOV: {
    weaponType: "MOLOTOV",
    modelId: 344,
    dffName: "molotov",
    txdName: "molotov",
    displayName: "Coquetel Molotov",
    slot: 8,
    slotLabel: "Slot 8: Arremesso",
    category: "thrown",
  },
  SATCHEL_CHARGE: {
    weaponType: "SATCHEL_CHARGE",
    modelId: 363,
    dffName: "satchel",
    txdName: "satchel",
    displayName: "Carga Explosiva Remota (Satchel)",
    slot: 8,
    slotLabel: "Slot 8: Arremesso",
    category: "thrown",
  },

  // Slot 9 - Especiais
  SPRAYCAN: {
    weaponType: "SPRAYCAN",
    modelId: 365,
    dffName: "spraycan",
    txdName: "spraycan",
    displayName: "Lata de Spray de Tinta",
    slot: 9,
    slotLabel: "Slot 9: Utilitários",
    category: "special",
  },
  EXTINGUISHER: {
    weaponType: "EXTINGUISHER",
    modelId: 366,
    dffName: "fire_ex",
    txdName: "fire_ex",
    displayName: "Extintor de Incêndio",
    slot: 9,
    slotLabel: "Slot 9: Utilitários",
    category: "special",
  },
  CAMERA: {
    weaponType: "CAMERA",
    modelId: 367,
    dffName: "camera",
    txdName: "camera",
    displayName: "Câmera Fotográfica",
    slot: 9,
    slotLabel: "Slot 9: Utilitários",
    category: "special",
  },

  // Slot 10 - Presentes
  FLOWERS: {
    weaponType: "FLOWERS",
    modelId: 325,
    dffName: "flowera",
    txdName: "flowera",
    displayName: "Buquê de Flores",
    slot: 10,
    slotLabel: "Slot 10: Presentes",
    category: "gift",
  },
  DILDO1: {
    weaponType: "DILDO1",
    modelId: 321,
    dffName: "gun_dildo1",
    txdName: "gun_dildo1",
    displayName: "Consolador Roxo Grande",
    slot: 10,
    slotLabel: "Slot 10: Presentes",
    category: "gift",
  },
  DILDO2: {
    weaponType: "DILDO2",
    modelId: 322,
    dffName: "gun_dildo2",
    txdName: "gun_dildo2",
    displayName: "Consolador Pequeno",
    slot: 10,
    slotLabel: "Slot 10: Presentes",
    category: "gift",
  },
  VIBE1: {
    weaponType: "VIBE1",
    modelId: 323,
    dffName: "gun_vibe1",
    txdName: "gun_vibe1",
    displayName: "Vibrador Branco",
    slot: 10,
    slotLabel: "Slot 10: Presentes",
    category: "gift",
  },
  VIBE2: {
    weaponType: "VIBE2",
    modelId: 324,
    dffName: "gun_vibe2",
    txdName: "gun_vibe2",
    displayName: "Vibrador Prata",
    slot: 10,
    slotLabel: "Slot 10: Presentes",
    category: "gift",
  },

  // Slot 11 - Visão / Paraquedas
  NIGHTVISION: {
    weaponType: "NIGHTVISION",
    modelId: 368,
    dffName: "nvgoggles",
    txdName: "nvgoggles",
    displayName: "Óculos de Visão Noturna",
    slot: 11,
    slotLabel: "Slot 11: Equipamentos",
    category: "special",
  },
  INFRARED: {
    weaponType: "INFRARED",
    modelId: 369,
    dffName: "irgoggles",
    txdName: "irgoggles",
    displayName: "Óculos de Visão Térmica",
    slot: 11,
    slotLabel: "Slot 11: Equipamentos",
    category: "special",
  },
  PARACHUTE: {
    weaponType: "PARACHUTE",
    modelId: 371,
    dffName: "gun_para",
    txdName: "gun_para",
    displayName: "Paraquedas",
    slot: 11,
    slotLabel: "Slot 11: Equipamentos",
    category: "special",
  },

  // Slot 12 - Detonador
  DETONATOR: {
    weaponType: "DETONATOR",
    modelId: 364,
    dffName: "bomb",
    txdName: "bomb",
    displayName: "Detonador Remoto",
    slot: 12,
    slotLabel: "Slot 12: Detonador",
    category: "special",
  },
};

export function getWeaponMeta(weaponType: string, modelId?: number): WeaponMeta {
  const norm = weaponType.trim().toUpperCase();
  if (WEAPON_REGISTRY[norm]) {
    return WEAPON_REGISTRY[norm];
  }
  return {
    weaponType,
    modelId: modelId ?? -1,
    dffName: "",
    txdName: "",
    displayName: weaponType,
    slot: -1,
    slotLabel: "Outro",
    category: "special",
  };
}

export interface WeaponFlagDef {
  bit: number;
  id: string;
  label: string;
  desc: string;
  nibble: number;
}

export const WEAPON_FLAGS: WeaponFlagDef[] = [
  // 1st digit / Nibble 0 (1s)
  { bit: 0x1, id: "CANAIM", label: "Pode Mirar (Can Aim)", desc: "Permite travar a mira automaticamente no alvo ou usar o retículo.", nibble: 0 },
  { bit: 0x2, id: "AIMWITHARM", label: "Mira com o Braço (Aim With Arm)", desc: "O CJ levanta apenas um dos braços para mirar em vez do tronco inteiro.", nibble: 0 },
  { bit: 0x4, id: "1STPERSON", label: "Primeira Pessoa (1st Person)", desc: "Ativa visão em primeira pessoa ao mirar (ex: Sniper Rifle, Câmera e Lança-Mísseis).", nibble: 0 },
  { bit: 0x8, id: "ONLYFREEAIM", label: "Apenas Mira Livre (Only Free Aim)", desc: "Não trava mira automática em pedestres; exige pontaria manual analógica/mouse.", nibble: 0 },

  // 2nd digit / Nibble 1 (16s)
  { bit: 0x10, id: "MOVEAIM", label: "Mover Mirando (Move & Aim)", desc: "Permite que o jogador ande enquanto mantém a arma engatilhada/mirada.", nibble: 1 },
  { bit: 0x20, id: "MOVEFIRE", label: "Mover Atirando (Move & Fire)", desc: "Permite caminhar ou correr enquanto dispara rajadas de tiros (típico de SMGs e pistolas).", nibble: 1 },

  // 3rd digit / Nibble 2 (256s)
  { bit: 0x100, id: "THROW", label: "Arremessável (Throw)", desc: "Arma com trajetória de arco arremessada com a mão (Granadas, Coquetel Molotov).", nibble: 2 },
  { bit: 0x200, id: "HEAVY", label: "Arma Pesada (Heavy)", desc: "Reduz a velocidade de corrida do CJ e exige empunhadura pesada de duas mãos com postura firme.", nibble: 2 },
  { bit: 0x400, id: "CONTINUOUSFIRE", label: "Disparo Contínuo (Continuous Fire)", desc: "Mantém fluxo constante de ataque sem reiniciar a animação de recuo (Minigun, Lança-Chamas).", nibble: 2 },
  { bit: 0x800, id: "TWIN_PISTOL", label: "Empunhadura Dupla (Dual Wield / Akimbo)", desc: "Permite segurar DUAS armas ao mesmo tempo (uma em cada mão)! Nível Hitman do CJ.", nibble: 2 },

  // 4th digit / Nibble 3 (4096s)
  { bit: 0x1000, id: "RELOAD", label: "Recarga Obrigatória (Reload)", desc: "O pente esvazia e a animação de recarga é executada ao atingir o limite de balas.", nibble: 3 },
  { bit: 0x2000, id: "CROUCHFIRE", label: "Atirar Agachado (Crouch Fire)", desc: "Permite abaixar e atirar protegido atrás de muretas e coberturas.", nibble: 3 },
  { bit: 0x4000, id: "RELOAD2START", label: "Recarregar no Início (Reload to Start)", desc: "Inicia a animação de recarga desde o primeiro frame do ciclo secundário.", nibble: 3 },
  { bit: 0x8000, id: "LONG_RELOAD", label: "Recarga Longa (Long Reload)", desc: "Utiliza animação estendida de troca de tambor/cartucho.", nibble: 3 },

  // 5th digit / Nibble 4 (65536s)
  { bit: 0x10000, id: "SLOWSDWN", label: "Desacelera Alvo (Slow Down)", desc: "O impacto dos disparos reduz a velocidade de movimento do alvo atingido.", nibble: 4 },
  { bit: 0x20000, id: "RANDSPEED", label: "Velocidade Aleatória (Random Speed)", desc: "Varia ligeiramente a cadência entre rajadas consecutivas.", nibble: 4 },
  { bit: 0x40000, id: "EXPANDS", label: "Projétil Expansivo (Expands)", desc: "Área de impacto ou cone de estilhaço/fogo se expande progressivamente com a distância.", nibble: 4 },
];
