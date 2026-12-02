<div align="center">

# GTA Studio

**Um estúdio de modding completo para GTA San Andreas (PC).**
IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, áudio, arquivos da `data/`, ModLoader e agentes de IA — em um único app.

[English](README.md) · **Português** · [Español](README.es.md) · [Русский](README.ru.md)

![Tela inicial do GTA Studio](docs/screenshots/home.jpg)

</div>

---

## Por que o GTA Studio?

O modding de San Andreas ainda depende de um monte de programas com 15–20 anos: um para IMG, outro para texturas, outro para o mapa, outro para animações, outro para legendas… O GTA Studio junta esse fluxo todo em um app moderno, pensado no jeito que a comunidade moda hoje:

- **ModLoader em primeiro lugar.** Todo editor pode salvar em `modloader/`, deixando a pasta do jogo intacta — ou salvar direto no jogo quando você quiser.
- **Nunca perca um original.** Ao salvar direto no jogo, sempre fica uma cópia `.bak` do arquivo substituído.
- **Veja antes de publicar.** Texturas, modelos, colisões, animações, efeitos, veículos e o mapa aparecem em 3D, usando os próprios arquivos do jogo.
- **Sabe o que é original.** Uma lista embutida dos arquivos originais do PC mostra o que está intacto, modificado, faltando ou sobrescrito pelo ModLoader.

> Feito e testado para **GTA San Andreas PC**. Alguns leitores de formato também entendem arquivos do GTA III / Vice City, mas esses jogos não são testados nem suportados.

---

## Recursos

### Arquivos do jogo

| | |
| :--- | :--- |
| **IMG Explorer** — abra, extraia, adicione, substitua, renomeie e remova entradas de arquivos `.img` (v1 `.dir`+`.img` e v2). Rebuild/desfragmentação para tirar o espaço perdido, verificação de integridade e inspeção de TXDs dentro do arquivo sem extrair. | ![IMG Explorer](docs/screenshots/img.jpg) |
| **Editor TXD** — DXT1/3/5, paletas (PAL4/PAL8) e RGBA puro, geração de mipmaps, visão RGB / alpha / misto, nomes de alpha `_a` no estilo ZModeler, desfazer/refazer e salvar direto dentro de um `.img`. O modo tolerante abre TXDs que outras ferramentas estragaram. Edite texturas num editor externo (ArtCraft, Photoshop, GIMP…) com atualização ao vivo. | ![Editor TXD](docs/screenshots/txd.jpg) |
| **Catálogo de IDs** — todos os modelos da sua instalação por ID, DFF e TXD, com prévia 3D, montado a partir do `gta.dat`, das seções IDE e dos nomes do jogo. Inclui verificador de DFF, UV flip e descompilador de IPL binário. | ![Catálogo de IDs](docs/screenshots/catalog.jpg) |
| **Pasta Data** — editores visuais para `handling.cfg`, `carcols.dat`, `vehicles.ide`, `peds.ide`, `pedstats.dat`, `ped.dat`, `popcycle.dat`, `cargrp.dat`/`pedgrp.dat`, `shopping.dat`/`carmods.dat`, `weapon.dat`/`melee.dat` e outros, com explicação de cada campo e prévias 3D (pintura de carros, armas). | ![Pasta Data](docs/screenshots/data.jpg) |

### Mundo

| | |
| :--- | :--- |
| **Editor de Mapa** — carregue regiões IPL em 3D, mova/gire/adicione objetos com gizmo e snap de ângulo, veja os 23 climas e a iluminação de 24 horas do `timecyc.dat`, desfaça/refaça e salve no IPL ou no ModLoader. | ![Editor de Mapa](docs/screenshots/map.jpg) |
| **Regiões 3D** — navegue pelo estado de San Andreas por região (Los Santos, San Fierro, Las Venturas, interior, deserto, interiores) e abra qualquer objeto no visualizador ou no editor de mapa. | ![Regiões 3D](docs/screenshots/regions.jpg) |
| **Editor de Rotas** — veja e edite os nós de rotas de carros e pedestres em 3D e teste uma rota dirigindo um carro ou andando com um NPC por ela. | ![Editor de Rotas](docs/screenshots/paths.jpg) |
| **Modo Diretor** — monte cenas com atores, veículos e câmeras no mapa real, anime tudo numa linha do tempo e grave tomas em vídeo. | ![Modo Diretor](docs/screenshots/director.jpg) |

### Modelos e animação

| | |
| :--- | :--- |
| **Garagem 3D** — veículos em 3D com pinturas, peças de tuning e uma prévia de física em tempo real baseada no `handling.cfg`. | ![Garagem 3D](docs/screenshots/garage.jpg) |
| **Gestor de Efeitos** — veja, reproduza e edite explosões, fogo, fumaça e os outros sistemas de partículas do `effects.fxp`. | ![Gestor de Efeitos](docs/screenshots/effects.jpg) |

Também inclui:

- **Viewport 3D** — modelos DFF com texturas, materiais, partes danificadas, LODs, prelight dia/noite e colisão (`COLL`, `COL2`, `COL3`, `COL4`, `.col` avulso ou embutido).
- **Animações IFP** — pacotes `ANP3` e `ANPK` tocando em peds com skin a 60 FPS: renomear, duplicar, excluir, mesclar, remover keys de translação, converter entre versões e colocar uma arma na mão do ped enquanto toca.
- **Rigging & 3D** — esqueletos, pesos de skin e conversão de personagens.

### Mídia e textos

| | |
| :--- | :--- |
| **Áudio** — navegue e ouça todos os bancos SFX e streams (rádio, cutscenes) com nomes da comunidade para os sons. Substitua um som com MP3, WAV, FLAC, OGG, M4A ou AAC: ele é convertido para o formato que o jogo espera. | ![Áudio](docs/screenshots/audio.jpg) |
| **Legendas e Textos** — edite arquivos `.gxt` com nomes de chaves legíveis, prévia da legenda como no jogo, tags de cor e botão em um clique (`~r~`, `~n~`, `~k~~PED_FIREWEAPON~`…) e exportação/importação JSON para tradutores. | ![Legendas e Textos](docs/screenshots/gxt.jpg) |

- **Savegames** — edite saves e gerencie backups.

### Mods e automação

| | |
| :--- | :--- |
| **ModLoader** — instale o ModLoader pela release oficial no GitHub, ative/desative mods, defina prioridades, gerencie perfis e `IgnoreMods` e veja quais mods sobrescrevem o mesmo arquivo. | ![ModLoader](docs/screenshots/modloader.jpg) |

- **Integridade** — compara sua instalação com a lista dos arquivos originais do PC (CRC-32 e tamanho) e restaura arquivos modificados ou faltando a partir de uma cópia limpa ou de um `.bak`.
- **Histórico** — registro de todo arquivo que o estúdio gravou, onde, e se passou pelo ModLoader.
- **Em massa** — exportar, converter e montar TXDs em lote.
- **MCP (IA)** — o `gta-studio-mcp.exe` expõe cerca de 140 ferramentas do estúdio para agentes de IA (Claude, VS Code e outros clientes MCP). Um perfil de segurança limita a só leitura ou a gravar só no ModLoader. O app gera a configuração do cliente para você.

### Idiomas da interface

English, Português, Español e Русский. O app abre em inglês na primeira vez e lembra o idioma que você escolher.

---

## Como começar

1. Baixe o instalador na página de [Releases](../../releases) (`GTA Studio_x.y.z_x64-setup.exe` ou o `.msi`).
2. Instale e abra o GTA Studio.
3. Clique em **Trocar pasta do GTA** e escolha a pasta do seu GTA San Andreas. O estúdio lembra dela.
4. Escolha uma ferramenta na tela inicial. Clique no logo no canto superior esquerdo para voltar.

Para usar as ferramentas de IA, coloque o `gta-studio-mcp.exe` na pasta do app e abra **MCP (IA)** para copiar a configuração do seu cliente.

**Requisitos:** Windows 10/11 x64 e um GTA San Andreas PC instalado. O ModLoader é opcional, mas recomendado.

---

## Modding seguro

- **ModLoader por padrão** — escolha *Salvar no ModLoader* e as mudanças vão para `modloader/` em vez do arquivo original.
- **`.bak` ao salvar direto** — gravar na pasta do jogo guarda antes um backup do original.
- **Tudo fica registrado** — a tela de Histórico mostra o que foi gravado e onde.
- **Leitura compartilhada** — IMG e áudio são lidos em streaming, então o estúdio não trava esses arquivos.

Mesmo assim, faça backup da pasta do jogo antes de mudanças grandes.

---

## Compilar a partir do código

Requisitos: Node.js 18+, Rust (via `rustup`) e o Visual Studio C++ Build Tools.

```bash
npm install
npm run tauri dev                   # rodar em desenvolvimento
npm run tauri build                 # gerar o app e os instaladores
cargo build --release -p gta-mcp    # gerar o gta-studio-mcp.exe
cargo test --workspace              # rodar os testes em Rust
```

Os instaladores ficam em `target/release/bundle/` e os executáveis em `target/release/`.

Alguns testes leem uma instalação real do jogo quando existe: defina `GTA_SA_DIR` com uma cópia limpa do jogo (padrão: `Documentos\Grand Theft Auto San Andreas`).

**Tecnologias:** Tauri 2, Rust, React 19, TypeScript, Three.js (WebGL2) e Tailwind CSS.

---

## Contribuindo

Relatos de bugs, arquivos que não abrem, traduções e pull requests são bem-vindos. Ao relatar um problema, diga qual arquivo e qual tela você usou, e se o arquivo é do jogo original ou de um mod.

---

## Licença

O GTA Studio é gratuito para uso pessoal, hobby, ensino e outros usos sem fins comerciais. Você pode compartilhar e modificar, mas **não pode vender o programa nem usá-lo comercialmente**. **O que você cria com ele é seu**: vídeos, filmes, lives e mods (texturas, mapas, veículos etc.) podem ser monetizados ou vendidos à vontade. Sites de mods podem hospedar o download gratuito, usando os arquivos originais das [Releases](https://github.com/CleanMent1/gta-studio/releases). É proibido publicar versões com vírus ou qualquer código malicioso. Veja o [LICENSE](LICENSE) ([PolyForm Noncommercial 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0)).

---

## Aviso

O GTA Studio é uma ferramenta feita por fãs para modding e pesquisa. Não tem ligação nem aprovação da Rockstar Games ou da Take-Two Interactive. Grand Theft Auto e GTA San Andreas são marcas da Take-Two Interactive. O estúdio não inclui arquivos do jogo — você precisa da sua própria cópia.
