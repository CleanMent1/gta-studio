// Site texts in the four languages of the app. English is the default.
// Every claim here comes from the app's README and the presentation video (checked against the app).

export type Lang = "en" | "pt" | "es" | "ru";
export type GroupId = "files" | "world" | "models" | "media" | "mods";
export type ToolId =
  | "img" | "batch" | "txd" | "catalog" | "data"
  | "regions" | "map" | "paths" | "director"
  | "effects" | "viewport" | "rigging" | "ifp" | "garage"
  | "audio" | "gxt" | "savegame"
  | "modloader" | "integrity" | "history" | "mcp";

export const LANGS: { id: Lang; label: string; short: string }[] = [
  { id: "en", label: "English", short: "EN" },
  { id: "pt", label: "Português", short: "PT" },
  { id: "es", label: "Español", short: "ES" },
  { id: "ru", label: "Русский", short: "RU" },
];

export interface Texts {
  meta: { title: string; description: string };
  nav: { features: string; safe: string; ai: string; start: string; download: string; github: string; language: string };
  hero: { eyebrow: string; title1: string; title2: string; sub: string; download: string; github: string; note: string };
  stats: { tools: string; mcp: string; langs: string; originals: string };
  /** Presentation video in this language (YouTube id); null hides the section. */
  video: { title: string; sub: string; youtubeId: string | null };
  why: { title: string; sub: string; items: { title: string; text: string }[] };
  features: { title: string; sub: string; toolbar: string; zoom: string };
  groups: Record<GroupId, string>;
  tools: Record<ToolId, { name: string; text: string }>;
  safe: { title: string; sub: string; items: { title: string; text: string }[]; tip: string; buttons: [string, string] };
  ai: { title: string; sub: string; points: string[]; clients: string };
  start: { title: string; steps: { title: string; text: string }[]; reqTitle: string; req: string };
  cta: { title: string; sub: string; button: string };
  footer: { disclaimer: string; madeIn: string; source: string; releases: string };
  lightbox: { close: string; prev: string; next: string };
}

const en: Texts = {
  meta: {
    title: "GTA Studio: the modding studio for GTA San Andreas",
    description: "Every GTA San Andreas modding tool in one desktop app: IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, audio, data files, savegames, ModLoader and AI agents.",
  },
  nav: { features: "Features", safe: "Safe modding", ai: "AI (MCP)", start: "Get started", download: "Download", github: "GitHub", language: "Language" },
  hero: {
    eyebrow: "For GTA San Andreas (PC)",
    title1: "Every modding tool.",
    title2: "One studio.",
    sub: "IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, audio, the data folder, savegames, ModLoader and AI agents, in one modern desktop app.",
    download: "Download for Windows",
    github: "View on GitHub",
    note: "Windows 10/11 x64 · English, Português, Español, Русский",
  },
  stats: { tools: "tools in one app", mcp: "studio tools for AI agents", langs: "interface languages", originals: "copy kept on every direct save into the game" },
  video: { title: "See it in action", sub: "A tour of GTA Studio's tools, from IMG and TXD to the map, savegames and Director Mode.", youtubeId: "-M0C-87tN8o" },
  why: {
    title: "Why GTA Studio?",
    sub: "San Andreas modding still runs on a toolbox of 15–20 year-old programs. GTA Studio puts the whole workflow in a single modern app, built around how the community mods today.",
    items: [
      { title: "ModLoader first", text: "Every editor can save into modloader/, so your game folder stays untouched. Or save straight into the game when you want to." },
      { title: "Never lose an original", text: "Saving directly into the game always keeps a .bak copy of the file it replaced." },
      { title: "See it before you ship it", text: "Textures, models, collisions, animations, effects, vehicles and the map are shown in 3D, using the game's own files." },
      { title: "Knows what is vanilla", text: "A built-in manifest of the original PC files tells you what is intact, modified, missing or overridden by ModLoader." },
    ],
  },
  features: { title: "Everything in one place", sub: "19 tools in 5 groups, plus Batch and Integrity in the toolbar.", toolbar: "Toolbar", zoom: "Click to enlarge" },
  groups: { files: "Game files", world: "World", models: "Models & animation", media: "Media & texts", mods: "Mods & automation" },
  tools: {
    img: { name: "IMG Explorer", text: "Open, extract, add, replace, rename and remove entries in .img archives (v1 and v2). Rebuild to drop wasted space and look inside TXDs without extracting." },
    batch: { name: "Batch", text: "Convert, build and export hundreds of TXDs at once." },
    txd: { name: "TXD Editor", text: "DXT1/3/5, paletted and RGBA formats, mipmaps, alpha views and undo/redo. Edit in Photoshop, GIMP or ArtCraft with live reload and compare before and after." },
    catalog: { name: "ID Catalog", text: "Every model in your install by ID, DFF and TXD, with a 3D preview. Includes a DFF checker, UV flip and a binary IPL decompiler." },
    data: { name: "Data Folder", text: "Visual editors for handling.cfg, carcols, vehicles.ide, peds, weapons, shops, population and more, with an explanation for every field." },
    regions: { name: "3D Regions", text: "Browse San Andreas by region (Los Santos, San Fierro, Las Venturas, countryside, desert, interiors) and open any object in 3D." },
    map: { name: "Map Editor", text: "Load IPL regions in 3D, move, rotate and add objects with a gizmo, preview the 23 weathers and the 24-hour timecyc lighting, and save to the IPL or to ModLoader." },
    paths: { name: "Paths Editor", text: "See and edit the car and pedestrian path nodes in 3D, then test a route by driving a car or walking an NPC along it." },
    director: { name: "Director Mode", text: "Build scenes with actors, vehicles, props, lights, effects and cameras on the real map, animate them on a timeline and record Full HD video." },
    effects: { name: "Effects Manager", text: "View, play and edit explosions, fire, smoke and the game's other particle systems from effects.fxp." },
    viewport: { name: "Viewport 3D", text: "DFF models with textures, materials, damage parts, LODs, day/night prelight and collision (COL1 to COL4, standalone or embedded)." },
    rigging: { name: "Rigging & 3D", text: "Skeletons, skin weights shown as a heat map, basic modeling and character conversion." },
    ifp: { name: "IFP Animations", text: "ANP3 and ANPK packs played on skinned peds at 60 FPS. Rename, merge, convert between versions, give the ped a weapon and convert BVH to IFP." },
    garage: { name: "3D Garage", text: "Vehicles in 3D with their paint jobs, tuning parts and a real-time physics preview driven by handling.cfg." },
    audio: { name: "Audio", text: "Browse and play every SFX bank and radio stream, with names for the sounds. Replace any sound with MP3, WAV, FLAC, OGG, M4A or AAC: it is converted for the game." },
    gxt: { name: "Subtitles & Texts", text: "Edit .gxt files with readable keys, an in-game subtitle preview, colour and button tags, JSON export for translators, and each mission's lines in order." },
    savegame: { name: "Savegames", text: "Money, weapons, stats, CJ's clothes in 3D with his real body shape, gang territories and the 100% guide, with backups." },
    modloader: { name: "ModLoader", text: "Install ModLoader, enable and disable mods, drag to set priorities, manage profiles and IgnoreMods, and see which mod wins each conflict." },
    integrity: { name: "Integrity", text: "Compares your install with the original PC files (CRC-32 and size) and restores modified or missing files from a clean copy or a .bak." },
    history: { name: "History", text: "A log of every file the studio wrote, where, and whether it went through ModLoader." },
    mcp: { name: "MCP (AI)", text: "gta-studio-mcp gives AI agents about 140 studio tools, with read-only and ModLoader-only safety profiles." },
  },
  safe: {
    title: "Your original game stays untouched",
    sub: "Every screen that writes files gives you the same two choices.",
    items: [
      { title: "ModLoader by default", text: "Choose Save to ModLoader and your changes go to modloader/ instead of the original file." },
      { title: ".bak on direct saves", text: "Writing into the game folder first keeps a backup of the original." },
      { title: "Everything is logged", text: "The History screen shows what was written and where." },
      { title: "Shared reads", text: "IMG and audio files are read in streaming mode, so the studio does not lock them." },
    ],
    tip: "Still, back up your game folder before big changes.",
    buttons: ["Save to ModLoader", "Save directly (.bak)"],
  },
  ai: {
    title: "The studio, for AI agents",
    sub: "gta-studio-mcp.exe is an MCP server that exposes the studio to AI agents. Ask for the scene, the texture or the analysis, and the agent uses the studio's own tools.",
    points: [
      "About 140 tools across the studio's domains",
      "Safety profiles: read-only or ModLoader-only writes",
      "The app generates the client config for you",
    ],
    clients: "Works with Claude, Cursor, VS Code, Gemini and other MCP clients",
  },
  start: {
    title: "Get started in a minute",
    steps: [
      { title: "Download", text: "Get the installer (setup.exe or .msi) from the Releases page on GitHub." },
      { title: "Install and open", text: "Run the installer and open GTA Studio." },
      { title: "Pick your game folder", text: "Click Change GTA folder and choose your GTA San Andreas folder. The studio indexes it and remembers it." },
      { title: "Choose a tool", text: "Pick a tool on the home screen. Click the logo in the top-left corner to come back." },
    ],
    reqTitle: "Requirements",
    req: "Windows 10/11 x64 and a GTA San Andreas PC install. ModLoader is optional but recommended.",
  },
  cta: { title: "Ready to mod?", sub: "Download GTA Studio and open your San Andreas folder.", button: "Download from GitHub" },
  footer: {
    disclaimer: "GTA Studio is a fan-made tool for modding and research. It is not affiliated with or endorsed by Rockstar Games or Take-Two Interactive. Grand Theft Auto and GTA San Andreas are trademarks of Take-Two Interactive. The studio ships no game files: you need your own copy of the game.",
    madeIn: "Made in Brazil",
    source: "Source code",
    releases: "Releases",
  },
  lightbox: { close: "Close", prev: "Previous", next: "Next" },
};

const pt: Texts = {
  meta: {
    title: "GTA Studio: o estúdio de modding para GTA San Andreas",
    description: "Todas as ferramentas de modding do GTA San Andreas num só programa: IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, áudio, pasta data, saves, ModLoader e agentes de IA.",
  },
  nav: { features: "Recursos", safe: "Modding seguro", ai: "IA (MCP)", start: "Como começar", download: "Download", github: "GitHub", language: "Idioma" },
  hero: {
    eyebrow: "Para GTA San Andreas (PC)",
    title1: "Todas as ferramentas de modding.",
    title2: "Um só estúdio.",
    sub: "IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, áudio, a pasta data, saves, ModLoader e agentes de IA, num único programa moderno.",
    download: "Baixar para Windows",
    github: "Ver no GitHub",
    note: "Windows 10/11 x64 · English, Português, Español, Русский",
  },
  stats: { tools: "ferramentas num só programa", mcp: "ferramentas do estúdio para agentes de IA", langs: "idiomas na interface", originals: "guardado a cada vez que você salva direto no jogo" },
  video: { title: "Veja funcionando", sub: "Um tour pelas ferramentas do GTA Studio, do IMG e TXD ao mapa, aos saves e ao Modo Diretor.", youtubeId: "8tHPfEtYjMg" },
  why: {
    title: "Por que o GTA Studio?",
    sub: "O modding do San Andreas ainda depende de uma caixa de ferramentas com programas de 15 a 20 anos. O GTA Studio junta todo esse trabalho num só programa moderno, feito do jeito que a comunidade faz mods hoje.",
    items: [
      { title: "ModLoader em primeiro lugar", text: "Todo editor pode salvar em modloader/, e a pasta do jogo fica intacta. Ou salve direto no jogo quando quiser." },
      { title: "Nunca perca um original", text: "Salvar direto no jogo sempre guarda uma cópia .bak do arquivo substituído." },
      { title: "Veja antes de publicar", text: "Texturas, modelos, colisões, animações, efeitos, veículos e o mapa aparecem em 3D, com os próprios arquivos do jogo." },
      { title: "Sabe o que é original", text: "Uma lista embutida dos arquivos originais do PC mostra o que está intacto, modificado, faltando ou substituído pelo ModLoader." },
    ],
  },
  features: { title: "Tudo num lugar só", sub: "19 ferramentas em 5 grupos, mais Em Massa e Integridade na barra do topo.", toolbar: "Barra do topo", zoom: "Clique para ampliar" },
  groups: { files: "Arquivos do jogo", world: "Mundo", models: "Modelos & animação", media: "Mídia & textos", mods: "Mods & automação" },
  tools: {
    img: { name: "IMG Explorer", text: "Abra, extraia, adicione, substitua, renomeie e remova arquivos de .img (v1 e v2). Reconstrua para tirar o espaço perdido e veja TXDs por dentro sem extrair." },
    batch: { name: "Em Massa", text: "Converta, monte e exporte centenas de TXDs de uma vez." },
    txd: { name: "Editor TXD", text: "Formatos DXT1/3/5, paleta e RGBA, mipmaps, visão do alpha e desfazer/refazer. Edite no Photoshop, GIMP ou ArtCraft com atualização ao vivo e compare antes e depois." },
    catalog: { name: "Catálogo de IDs", text: "Todos os modelos da sua instalação por ID, DFF e TXD, com prévia 3D. Inclui verificador de DFF, inversão de UV e descompilador de IPL binário." },
    data: { name: "Pasta Data", text: "Editores visuais para handling.cfg, carcols, vehicles.ide, pedestres, armas, lojas, população e mais, com explicação de cada campo." },
    regions: { name: "Regiões 3D", text: "Navegue pelo San Andreas por região (Los Santos, San Fierro, Las Venturas, interior, deserto, interiores) e abra qualquer objeto em 3D." },
    map: { name: "Editor de Mapa", text: "Carregue regiões IPL em 3D, mova, gire e adicione objetos pelo gizmo, veja os 23 climas e a luz das 24 horas do timecyc, e salve no IPL ou no ModLoader." },
    paths: { name: "Editor de Paths", text: "Veja e edite os nós das rotas de carros e pedestres em 3D, e teste a rota com um carro ou um NPC andando por ela." },
    director: { name: "Modo Diretor", text: "Monte cenas com atores, veículos, props, luzes, efeitos e câmeras no mapa real, anime numa linha do tempo e grave vídeo Full HD." },
    effects: { name: "Gerenciador de Effects", text: "Veja, toque e edite explosões, fogo, fumaça e os outros sistemas de partículas do jogo, do effects.fxp." },
    viewport: { name: "Viewport 3D", text: "Modelos DFF com texturas, materiais, peças de dano, LODs, luz de dia/noite e colisão (COL1 a COL4, solta ou embutida)." },
    rigging: { name: "Rigging & 3D", text: "Esqueletos, pesos de skin em mapa de calor, modelagem básica e conversão de personagens." },
    ifp: { name: "Animações IFP", text: "Pacotes ANP3 e ANPK tocando em pedestres a 60 FPS. Renomeie, junte, converta entre versões, dê uma arma ao pedestre e converta BVH em IFP." },
    garage: { name: "Garagem 3D", text: "Veículos em 3D com pintura, peças de tuning e física em tempo real a partir do handling.cfg." },
    audio: { name: "Áudio", text: "Navegue e ouça todos os bancos de SFX e rádios, com nome para os sons. Troque qualquer som por MP3, WAV, FLAC, OGG, M4A ou AAC: o estúdio converte para o jogo." },
    gxt: { name: "Legendas & Textos", text: "Edite arquivos .gxt com chaves legíveis, prévia da legenda como no jogo, tags de cor e de botão, exportação JSON para tradutores e as falas de cada missão em ordem." },
    savegame: { name: "Savegames", text: "Dinheiro, armas, stats, roupas do CJ em 3D com o corpo dele de verdade (magro, gordo ou musculoso), territórios de gangues e o guia de 100%, com backups." },
    modloader: { name: "ModLoader", text: "Instale o ModLoader, ative e desative mods, arraste para mudar a prioridade, gerencie perfis e IgnoreMods, e veja qual mod vence cada conflito." },
    integrity: { name: "Integridade", text: "Compara sua instalação com os arquivos originais do PC (CRC-32 e tamanho) e restaura arquivos modificados ou faltando de uma cópia limpa ou de um .bak." },
    history: { name: "Histórico", text: "Registro de cada arquivo que o estúdio gravou, onde, e se passou pelo ModLoader." },
    mcp: { name: "MCP (IA)", text: "O gta-studio-mcp dá aos agentes de IA cerca de 140 ferramentas do estúdio, com perfis de segurança só leitura ou só ModLoader." },
  },
  safe: {
    title: "Seu jogo original fica intacto",
    sub: "Toda tela que grava arquivos oferece as mesmas duas opções.",
    items: [
      { title: "ModLoader por padrão", text: "Escolha Salvar no ModLoader e a mudança vai para modloader/, em vez do arquivo original." },
      { title: ".bak ao salvar direto", text: "Gravar na pasta do jogo sempre guarda antes um backup do original." },
      { title: "Tudo fica registrado", text: "A tela Histórico mostra o que foi gravado e onde." },
      { title: "Leitura compartilhada", text: "IMG e áudio são lidos em streaming, então o estúdio não trava esses arquivos." },
    ],
    tip: "Mesmo assim, faça backup da pasta do jogo antes de mudanças grandes.",
    buttons: ["Salvar no ModLoader", "Salvar direto (.bak)"],
  },
  ai: {
    title: "O estúdio para agentes de IA",
    sub: "O gta-studio-mcp.exe é um servidor MCP que abre o estúdio para agentes de IA. Peça a cena, a textura ou a análise, e o agente usa as ferramentas do próprio estúdio.",
    points: [
      "Cerca de 140 ferramentas em todas as áreas do estúdio",
      "Perfis de segurança: só leitura ou só gravar no ModLoader",
      "O app gera a configuração do cliente para você",
    ],
    clients: "Funciona com Claude, Cursor, VS Code, Gemini e outros clientes MCP",
  },
  start: {
    title: "Comece em um minuto",
    steps: [
      { title: "Baixe", text: "Pegue o instalador (setup.exe ou .msi) na página de Releases do GitHub." },
      { title: "Instale e abra", text: "Rode o instalador e abra o GTA Studio." },
      { title: "Escolha a pasta do jogo", text: "Clique em Mudar pasta do GTA e escolha a pasta do GTA San Andreas. O estúdio indexa e lembra dela." },
      { title: "Escolha uma ferramenta", text: "Escolha uma ferramenta na tela inicial. Clique no logo no canto de cima para voltar." },
    ],
    reqTitle: "Requisitos",
    req: "Windows 10/11 x64 e o GTA San Andreas para PC instalado. O ModLoader é opcional, mas recomendado.",
  },
  cta: { title: "Pronto para fazer mods?", sub: "Baixe o GTA Studio e abra a pasta do seu San Andreas.", button: "Baixar no GitHub" },
  footer: {
    disclaimer: "O GTA Studio é uma ferramenta feita por fãs para modding e pesquisa. Não tem ligação nem aprovação da Rockstar Games ou da Take-Two Interactive. Grand Theft Auto e GTA San Andreas são marcas da Take-Two Interactive. O estúdio não traz arquivos do jogo: você precisa da sua própria cópia.",
    madeIn: "Feito no Brasil",
    source: "Código-fonte",
    releases: "Releases",
  },
  lightbox: { close: "Fechar", prev: "Anterior", next: "Próxima" },
};

const es: Texts = {
  meta: {
    title: "GTA Studio: el estudio de modding para GTA San Andreas",
    description: "Todas las herramientas de modding de GTA San Andreas en un solo programa: IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, audio, carpeta data, partidas, ModLoader y agentes de IA.",
  },
  nav: { features: "Funciones", safe: "Modding seguro", ai: "IA (MCP)", start: "Empezar", download: "Descargar", github: "GitHub", language: "Idioma" },
  hero: {
    eyebrow: "Para GTA San Andreas (PC)",
    title1: "Todas las herramientas de modding.",
    title2: "Un solo estudio.",
    sub: "IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, audio, la carpeta data, partidas guardadas, ModLoader y agentes de IA, en un solo programa moderno.",
    download: "Descargar para Windows",
    github: "Ver en GitHub",
    note: "Windows 10/11 x64 · English, Português, Español, Русский",
  },
  stats: { tools: "herramientas en un solo programa", mcp: "herramientas del estudio para agentes de IA", langs: "idiomas de la interfaz", originals: "guardado cada vez que guardas directo en el juego" },
  video: { title: "Míralo en acción", sub: "Un recorrido por las herramientas de GTA Studio, del IMG y TXD al mapa, las partidas guardadas y el Modo director.", youtubeId: "uIqaA93xRs0" },
  why: {
    title: "¿Por qué GTA Studio?",
    sub: "El modding de San Andreas todavía depende de programas de hace 15 a 20 años. GTA Studio reúne todo el trabajo en un solo programa moderno, pensado para cómo la comunidad hace mods hoy.",
    items: [
      { title: "ModLoader primero", text: "Cada editor puede guardar en modloader/, así la carpeta del juego queda intacta. O guarda directo en el juego cuando quieras." },
      { title: "Nunca pierdas un original", text: "Guardar directo en el juego siempre deja una copia .bak del archivo reemplazado." },
      { title: "Míralo antes de publicarlo", text: "Texturas, modelos, colisiones, animaciones, efectos, vehículos y el mapa se ven en 3D, con los archivos del propio juego." },
      { title: "Sabe qué es original", text: "Una lista integrada de los archivos originales de PC indica qué está intacto, modificado, faltante o reemplazado por ModLoader." },
    ],
  },
  features: { title: "Todo en un solo lugar", sub: "19 herramientas en 5 grupos, más Por lotes e Integridad en la barra superior.", toolbar: "Barra superior", zoom: "Clic para ampliar" },
  groups: { files: "Archivos del juego", world: "Mundo", models: "Modelos y animación", media: "Medios y textos", mods: "Mods y automatización" },
  tools: {
    img: { name: "IMG Explorer", text: "Abre, extrae, añade, reemplaza, renombra y elimina entradas de archivos .img (v1 y v2). Reconstruye para quitar el espacio perdido y mira los TXD sin extraerlos." },
    batch: { name: "Por lotes", text: "Convierte, arma y exporta cientos de TXD de una vez." },
    txd: { name: "Editor TXD", text: "Formatos DXT1/3/5, con paleta y RGBA, mipmaps, vista del alfa y deshacer/rehacer. Edita en Photoshop, GIMP o ArtCraft con recarga en vivo y compara antes y después." },
    catalog: { name: "Catálogo de IDs", text: "Todos los modelos de tu instalación por ID, DFF y TXD, con vista previa 3D. Incluye verificador de DFF, volteo de UV y descompilador de IPL binario." },
    data: { name: "Carpeta Data", text: "Editores visuales para handling.cfg, carcols, vehicles.ide, peatones, armas, tiendas, población y más, con una explicación de cada campo." },
    regions: { name: "Regiones 3D", text: "Recorre San Andreas por región (Los Santos, San Fierro, Las Venturas, campo, desierto, interiores) y abre cualquier objeto en 3D." },
    map: { name: "Editor de mapa", text: "Carga regiones IPL en 3D, mueve, gira y añade objetos con el gizmo, mira los 23 climas y la luz de 24 horas del timecyc, y guarda en el IPL o en ModLoader." },
    paths: { name: "Editor de paths", text: "Mira y edita los nodos de rutas de coches y peatones en 3D, y prueba una ruta con un coche o un NPC." },
    director: { name: "Modo director", text: "Monta escenas con actores, vehículos, props, luces, efectos y cámaras en el mapa real, anímalas en una línea de tiempo y graba video Full HD." },
    effects: { name: "Gestor de efectos", text: "Mira, reproduce y edita explosiones, fuego, humo y los demás sistemas de partículas del juego, desde effects.fxp." },
    viewport: { name: "Viewport 3D", text: "Modelos DFF con texturas, materiales, piezas de daño, LODs, luz de día/noche y colisión (COL1 a COL4, suelta o integrada)." },
    rigging: { name: "Rigging y 3D", text: "Esqueletos, pesos de skin en mapa de calor, modelado básico y conversión de personajes." },
    ifp: { name: "Animaciones IFP", text: "Paquetes ANP3 y ANPK en peatones a 60 FPS. Renombra, une, convierte entre versiones, dale un arma al peatón y convierte BVH a IFP." },
    garage: { name: "Garaje 3D", text: "Vehículos en 3D con pintura, piezas de tuning y física en tiempo real a partir de handling.cfg." },
    audio: { name: "Audio", text: "Recorre y escucha todos los bancos de SFX y radios, con nombre para los sonidos. Reemplaza cualquier sonido con MP3, WAV, FLAC, OGG, M4A o AAC: se convierte para el juego." },
    gxt: { name: "Subtítulos y textos", text: "Edita archivos .gxt con claves legibles, vista previa del subtítulo como en el juego, etiquetas de color y de botón, exportación JSON para traductores y las líneas de cada misión en orden." },
    savegame: { name: "Partidas guardadas", text: "Dinero, armas, stats, la ropa de CJ en 3D con su cuerpo real (flaco, gordo o musculoso), territorios de pandillas y la guía del 100%, con copias de seguridad." },
    modloader: { name: "ModLoader", text: "Instala ModLoader, activa y desactiva mods, arrastra para cambiar la prioridad, gestiona perfiles e IgnoreMods, y mira qué mod gana cada conflicto." },
    integrity: { name: "Integridad", text: "Compara tu instalación con los archivos originales de PC (CRC-32 y tamaño) y restaura archivos modificados o faltantes desde una copia limpia o un .bak." },
    history: { name: "Historial", text: "Un registro de cada archivo que escribió el estudio, dónde, y si pasó por ModLoader." },
    mcp: { name: "MCP (IA)", text: "gta-studio-mcp da a los agentes de IA unas 140 herramientas del estudio, con perfiles de seguridad de solo lectura o solo ModLoader." },
  },
  safe: {
    title: "Tu juego original queda intacto",
    sub: "Cada pantalla que escribe archivos te da las mismas dos opciones.",
    items: [
      { title: "ModLoader por defecto", text: "Elige Guardar en ModLoader y los cambios van a modloader/ en lugar del archivo original." },
      { title: ".bak al guardar directo", text: "Escribir en la carpeta del juego siempre guarda antes una copia del original." },
      { title: "Todo queda registrado", text: "La pantalla Historial muestra qué se escribió y dónde." },
      { title: "Lectura compartida", text: "Los IMG y el audio se leen en streaming, así el estudio no los bloquea." },
    ],
    tip: "Aun así, haz una copia de la carpeta del juego antes de cambios grandes.",
    buttons: ["Guardar en ModLoader", "Guardar directo (.bak)"],
  },
  ai: {
    title: "El estudio para agentes de IA",
    sub: "gta-studio-mcp.exe es un servidor MCP que abre el estudio a los agentes de IA. Pide la escena, la textura o el análisis, y el agente usa las herramientas del propio estudio.",
    points: [
      "Unas 140 herramientas en todas las áreas del estudio",
      "Perfiles de seguridad: solo lectura o solo escribir en ModLoader",
      "La app genera la configuración del cliente por ti",
    ],
    clients: "Funciona con Claude, Cursor, VS Code, Gemini y otros clientes MCP",
  },
  start: {
    title: "Empieza en un minuto",
    steps: [
      { title: "Descarga", text: "Baja el instalador (setup.exe o .msi) de la página de Releases en GitHub." },
      { title: "Instala y abre", text: "Ejecuta el instalador y abre GTA Studio." },
      { title: "Elige la carpeta del juego", text: "Haz clic en Cambiar carpeta de GTA y elige la carpeta de GTA San Andreas. El estudio la indexa y la recuerda." },
      { title: "Elige una herramienta", text: "Elige una herramienta en la pantalla de inicio. Haz clic en el logo de arriba a la izquierda para volver." },
    ],
    reqTitle: "Requisitos",
    req: "Windows 10/11 x64 y GTA San Andreas para PC instalado. ModLoader es opcional, pero recomendado.",
  },
  cta: { title: "¿Listo para hacer mods?", sub: "Descarga GTA Studio y abre tu carpeta de San Andreas.", button: "Descargar desde GitHub" },
  footer: {
    disclaimer: "GTA Studio es una herramienta hecha por fans para modding e investigación. No tiene relación ni aprobación de Rockstar Games ni de Take-Two Interactive. Grand Theft Auto y GTA San Andreas son marcas de Take-Two Interactive. El estudio no incluye archivos del juego: necesitas tu propia copia.",
    madeIn: "Hecho en Brasil",
    source: "Código fuente",
    releases: "Releases",
  },
  lightbox: { close: "Cerrar", prev: "Anterior", next: "Siguiente" },
};

const ru: Texts = {
  meta: {
    title: "GTA Studio — студия моддинга для GTA San Andreas",
    description: "Все инструменты для моддинга GTA San Andreas в одной программе: IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, аудио, папка data, сохранения, ModLoader и ИИ-агенты.",
  },
  nav: { features: "Возможности", safe: "Безопасный моддинг", ai: "ИИ (MCP)", start: "Начало работы", download: "Скачать", github: "GitHub", language: "Язык" },
  hero: {
    eyebrow: "Для GTA San Andreas (PC)",
    title1: "Все инструменты моддинга.",
    title2: "Одна студия.",
    sub: "IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, аудио, папка data, сохранения, ModLoader и ИИ-агенты в одной современной программе.",
    download: "Скачать для Windows",
    github: "Открыть на GitHub",
    note: "Windows 10/11 x64 · English, Português, Español, Русский",
  },
  stats: { tools: "инструментов в одной программе", mcp: "инструментов студии для ИИ-агентов", langs: "языка интерфейса", originals: "сохраняется при каждой прямой записи в игру" },
  video: { title: "Посмотрите в работе", sub: "Обзор инструментов GTA Studio: от IMG и TXD до карты, сохранений и режима режиссёра.", youtubeId: "kkqbInahcZQ" },
  why: {
    title: "Зачем GTA Studio?",
    sub: "Моддинг San Andreas до сих пор держится на наборе программ 15–20-летней давности. GTA Studio собирает всю работу в одной современной программе, сделанной так, как моддеры работают сегодня.",
    items: [
      { title: "Сначала ModLoader", text: "Любой редактор может сохранять в modloader/, и папка игры остаётся нетронутой. Или сохраняйте прямо в игру, когда нужно." },
      { title: "Оригинал не потеряется", text: "При сохранении прямо в игру всегда остаётся копия .bak заменённого файла." },
      { title: "Смотрите до публикации", text: "Текстуры, модели, коллизии, анимации, эффекты, машины и карта показываются в 3D по файлам самой игры." },
      { title: "Знает, что оригинально", text: "Встроенный список оригинальных файлов PC-версии показывает, что цело, изменено, отсутствует или заменено через ModLoader." },
    ],
  },
  features: { title: "Всё в одном месте", sub: "19 инструментов в 5 группах, плюс пакетная обработка и проверка целостности на верхней панели.", toolbar: "Верхняя панель", zoom: "Нажмите, чтобы увеличить" },
  groups: { files: "Файлы игры", world: "Мир", models: "Модели и анимация", media: "Медиа и тексты", mods: "Моды и автоматизация" },
  tools: {
    img: { name: "IMG Explorer", text: "Открывайте, извлекайте, добавляйте, заменяйте, переименовывайте и удаляйте файлы в архивах .img (v1 и v2). Пересборка убирает пустое место, а TXD можно смотреть без извлечения." },
    batch: { name: "Пакетная обработка", text: "Конвертируйте, собирайте и экспортируйте сотни TXD за один раз." },
    txd: { name: "Редактор TXD", text: "Форматы DXT1/3/5, палитра и RGBA, мипмапы, просмотр альфы и отмена действий. Редактируйте в Photoshop, GIMP или ArtCraft с живым обновлением и сравнением до/после." },
    catalog: { name: "Каталог ID", text: "Все модели вашей игры по ID, DFF и TXD с 3D-превью. Есть проверка DFF, отражение UV и декомпилятор бинарных IPL." },
    data: { name: "Папка Data", text: "Визуальные редакторы handling.cfg, carcols, vehicles.ide, пешеходов, оружия, магазинов, населения и других файлов с объяснением каждого поля." },
    regions: { name: "3D-регионы", text: "Просматривайте San Andreas по регионам (Лос-Сантос, Сан-Фиерро, Лас-Вентурас, сельская местность, пустыня, интерьеры) и открывайте любой объект в 3D." },
    map: { name: "Редактор карты", text: "Загружайте регионы IPL в 3D, двигайте, вращайте и добавляйте объекты гизмо, смотрите 23 погоды и 24-часовое освещение timecyc и сохраняйте в IPL или ModLoader." },
    paths: { name: "Редактор путей", text: "Смотрите и редактируйте узлы путей машин и пешеходов в 3D и проверяйте маршрут машиной или NPC." },
    director: { name: "Режим режиссёра", text: "Собирайте сцены с актёрами, машинами, пропсами, светом, эффектами и камерами на настоящей карте, анимируйте их на таймлайне и записывайте видео Full HD." },
    effects: { name: "Менеджер эффектов", text: "Смотрите, проигрывайте и редактируйте взрывы, огонь, дым и другие системы частиц игры из effects.fxp." },
    viewport: { name: "3D-просмотр", text: "Модели DFF с текстурами, материалами, частями повреждений, LOD, дневным и ночным освещением и коллизией (COL1–COL4, отдельной или встроенной)." },
    rigging: { name: "Риггинг и 3D", text: "Скелеты, веса скина в виде тепловой карты, базовое моделирование и конвертация персонажей." },
    ifp: { name: "Анимации IFP", text: "Пакеты ANP3 и ANPK на пешеходах со скином в 60 FPS. Переименование, объединение, конвертация версий, оружие в руке и конвертация BVH в IFP." },
    garage: { name: "3D-гараж", text: "Машины в 3D с покраской, тюнингом и физикой в реальном времени на основе handling.cfg." },
    audio: { name: "Аудио", text: "Слушайте все банки SFX и радио, с названиями звуков. Заменяйте любой звук файлом MP3, WAV, FLAC, OGG, M4A или AAC: студия сама конвертирует его для игры." },
    gxt: { name: "Субтитры и тексты", text: "Редактируйте .gxt с понятными ключами, превью субтитров как в игре, тегами цвета и кнопок, экспортом JSON для переводчиков и репликами каждой миссии по порядку." },
    savegame: { name: "Сохранения", text: "Деньги, оружие, статы, одежда CJ в 3D с его настоящим телом (худой, толстый или мускулистый), территории банд и гид на 100%, с резервными копиями." },
    modloader: { name: "ModLoader", text: "Устанавливайте ModLoader, включайте и выключайте моды, меняйте приоритет перетаскиванием, управляйте профилями и IgnoreMods и смотрите, какой мод побеждает в конфликте." },
    integrity: { name: "Целостность", text: "Сравнивает вашу игру с оригинальными файлами PC (CRC-32 и размер) и восстанавливает изменённые или отсутствующие файлы из чистой копии или .bak." },
    history: { name: "История", text: "Журнал всех файлов, записанных студией: где и через ModLoader или нет." },
    mcp: { name: "MCP (ИИ)", text: "gta-studio-mcp даёт ИИ-агентам около 140 инструментов студии с профилями безопасности «только чтение» или «только ModLoader»." },
  },
  safe: {
    title: "Оригинальная игра остаётся нетронутой",
    sub: "Каждый экран, который записывает файлы, даёт одни и те же два варианта.",
    items: [
      { title: "ModLoader по умолчанию", text: "Выберите «Сохранить в ModLoader», и изменения попадут в modloader/, а не в оригинальный файл." },
      { title: ".bak при прямом сохранении", text: "Перед записью в папку игры всегда сохраняется копия оригинала." },
      { title: "Всё записывается", text: "Экран «История» показывает, что и куда было записано." },
      { title: "Совместное чтение", text: "IMG и аудио читаются потоком, поэтому студия их не блокирует." },
    ],
    tip: "И всё же делайте копию папки игры перед большими изменениями.",
    buttons: ["Сохранить в ModLoader", "Сохранить напрямую (.bak)"],
  },
  ai: {
    title: "Студия для ИИ-агентов",
    sub: "gta-studio-mcp.exe — это MCP-сервер, который открывает студию для ИИ-агентов. Попросите сцену, текстуру или анализ, и агент воспользуется инструментами самой студии.",
    points: [
      "Около 140 инструментов во всех разделах студии",
      "Профили безопасности: только чтение или запись только в ModLoader",
      "Программа сама создаёт конфигурацию клиента",
    ],
    clients: "Работает с Claude, Cursor, VS Code, Gemini и другими MCP-клиентами",
  },
  start: {
    title: "Начните за минуту",
    steps: [
      { title: "Скачайте", text: "Возьмите установщик (setup.exe или .msi) на странице Releases на GitHub." },
      { title: "Установите и откройте", text: "Запустите установщик и откройте GTA Studio." },
      { title: "Выберите папку игры", text: "Нажмите «Сменить папку GTA» и выберите папку GTA San Andreas. Студия проиндексирует её и запомнит." },
      { title: "Выберите инструмент", text: "Выберите инструмент на главном экране. Нажмите на логотип в левом верхнем углу, чтобы вернуться." },
    ],
    reqTitle: "Требования",
    req: "Windows 10/11 x64 и установленная GTA San Andreas для PC. ModLoader необязателен, но рекомендуется.",
  },
  cta: { title: "Готовы к моддингу?", sub: "Скачайте GTA Studio и откройте папку San Andreas.", button: "Скачать с GitHub" },
  footer: {
    disclaimer: "GTA Studio — фанатский инструмент для моддинга и исследований. Он не связан с Rockstar Games и Take-Two Interactive и не одобрен ими. Grand Theft Auto и GTA San Andreas — товарные знаки Take-Two Interactive. Студия не содержит файлов игры: нужна своя копия.",
    madeIn: "Сделано в Бразилии",
    source: "Исходный код",
    releases: "Релизы",
  },
  lightbox: { close: "Закрыть", prev: "Назад", next: "Вперёд" },
};

export const TEXTS: Record<Lang, Texts> = { en, pt, es, ru };
