# Planejamento — Organizador Cronológico & Visualizador de Roteiro GXT (GTA San Andreas)

## 1. Visão do Produto
Transformar o Editor de Legendas GXT do GTA Studio em um **Visualizador & Editor de Roteiro Interativo**, oferecendo dois modos complementares:
1. **Modo Termos / Técnico (atual):** busca rápida e edição direta por tabela/hash.
2. **Modo Missão / Conversa (novo):**
   - Navegação por **Ato da História → Missão** (ou Escolas, Trabalhos Secundários, Arenas, Minigames e Sub-grupos da `MAIN`).
   - Exibição das legendas **em ordem cronológica real** no formato de **conversa/roteiro**, agrupando também **variações alternativas de falas**.
   - **Classificação visual clara por contexto:**
     - 🎬 **Cutscene** — Diálogos das cenas cinematográficas
     - 🚗 **In-Game** — Diálogos falados durante o gameplay (carro, tiroteio, ligações)
     - 🎯 **Objetivo HUD** — Instruções de missão (`~s~` / `~y~` / `~b~` / `~g~`)
     - 💡 **Tip / Tutorial** — Dicas de teclas (`~k~~...~`) e explicações de mecânica
     - ❌ **Falha / Alerta** — Mensagens de missão falhada (`~r~`)
   - **Quem fala + Avatar 3D Close-up do Rosto:**
     - Ao lado de cada fala de diálogo, exibir o **nome do personagem** (ex.: `CJ`, `Sweet`, `Big Smoke`, `Ryder`, `Tenpenny`, `Woozie`, `Catalina`, `The Truth`, `Cesar`...) acompanhado de uma **foto 3D renderizada em close-up no rosto** diretamente do modelo `.dff` + `.txd` real do jogo instalado do usuário!

---

## 2. Descobertas Técnicas no `american.gxt` Real
1. **127 tabelas reais / 16.589 entradas** — todas as 127 tabelas já foram verificadas contra os textos reais e mapeadas na ordem cronológica oficial em [`gta-studio/data/gxt_catalog_order.json`](../data/gxt_catalog_order.json).
2. **Classificação automática pelos códigos nativos da Rockstar:**
   - `~z~` no início → **Diálogo falado** (Cutscene ou In-Game)
   - `~s~` + cores de destino (`~y~`, `~b~`, `~g~`) → **Objetivo HUD**
   - `~r~` no início → **Mensagem de Falha / Alerta**
   - `~k~~...~` (teclas) ou texto instrutivo sem `~z~` → **Tip / Tutorial**
3. **Ordem cronológica + Quem fala (`speaker`) + Cutscene vs In-Game:**
   - **Fonte Local (`keys_sa.lst`):** chaves sequenciais da Rockstar (`INT1_AA`, `INT1_AB`, `SWE3_AA`...) ordenam grande parte das cenas automaticamente.
   - **Fonte Externa (GTA Wiki — `gta.fandom.com/wiki/<wiki_slug>`):** cada missão já tem seu `wiki_slug` oficial no JSON; as páginas `/Script` da GTA Wiki contêm o roteiro completo em ordem cronológica, separando **Cutscene** de **Gameplay (In-Game)** e identificando **quem fala cada frase** (`Carl:`, `Sweet:`, `Big Smoke:`, `Tenpenny:`, etc.).
   - **Alinhamento Fuzzy por Hash CRC32:** o script/pipeline faz matching do texto normalizado (sem `~z~` e pontuação) contra o `american.gxt` e grava no JSON o **hash CRC32** + `order` + `speaker` + `context` (`cutscene` | `ingame` | `objective` | `tip` | `fail`) + `scene` + `variation_group`.
   - **Universal para qualquer idioma:** como o índice usa o **hash CRC32**, funciona automaticamente em `american.gxt`, `spanish.gxt`, traduções PT-BR e qualquer mod de legenda!

---

## 3. Avatar 3D Close-up do Rosto (Motor `isometricThumbRenderer.ts`)

Em [`gta-studio/src/utils/isometricThumbRenderer.ts`](../src/utils/isometricThumbRenderer.ts):
- Adicionar opção `framing?: "full" | "head_closeup"` em `ThumbRenderOptions`.
- Quando `framing === "head_closeup"`:
  - O pedestre já é montado em pé (`rotation = (0, 0, 0)`, cabeça em `+Y`, rosto voltado para `+Z`).
  - A câmera foca nos **30% superiores** do bounding box (`headCenterY = box.max.y - size.y * 0.15`, `maxExtent = size.y * 0.17`), em ângulo de retrato frontal 3/4 (`[0.24, 0.04, 1.0]`).
  - Cache compartilhado por personagem (renderiza 1 vez por personagem e reutiliza instantaneamente em todas as falas!).
- Mapa de personagens (`speakers` no JSON): vincula cada `speaker_id` ao seu modelo `.dff` + `.txd` real no jogo (ex.: `sweet`, `smoke`, `ryder`, `tenpen`, `pulaski`, `cesar`, `truth`, `cat`, `wuzimu`, `zero`, `toreno`, `ogloc`, `maddogg`, `jizzy`, `tbone`, `kendl`, `paul`, `maccer`, `emmet`, `denise`, `millie`, `player`/`head` para CJ).

---

## 4. Esquema JSON de Cada Fala (`gxt_catalog_order.json`)

```json
{
  "speakers": {
    "cj": { "name": "Carl 'CJ' Johnson", "model": "head", "txd": "player_face", "color": "#10b981" },
    "sweet": { "name": "Sweet Johnson", "model": "sweet", "txd": "sweet", "color": "#22c55e" },
    "smoke": { "name": "Big Smoke", "model": "smoke", "txd": "smoke", "color": "#eab308" },
    "ryder": { "name": "Ryder", "model": "ryder", "txd": "ryder", "color": "#84cc16" },
    "tenpenny": { "name": "Officer Tenpenny", "model": "tenpen", "txd": "tenpen", "color": "#ef4444" }
  },
  "ordered_entries": [
    {
      "hash": "0x1A2B3C4D",
      "order": 1,
      "context": "cutscene",
      "scene": "Cutscene Inicial — Chegada ao Aeroporto",
      "speaker": "tenpenny",
      "variation_group": null
    }
  ]
}
```

---

## 5. Etapas de Implementação

1. **Etapa 1 — Suporte a Avatar 3D Close-up do Rosto (`isometricThumbRenderer.ts`) + Catálogo de Personagens (`speakers`):**
   - Adicionar `framing: "head_closeup"` no renderer 3D.
   - Mapear todos os ~40 personagens principais do GTA San Andreas para seus `.dff` / `.txd` reais (verificados em `gta3.img` / `cutscene.img` / `player.img`).
2. **Etapa 2 — Motor de Classificação Automática + Alinhamento com Transcrições Oficiais (GTA Wiki):**
   - Script automatizado que:
     1. Classifica **100% das 16.589 entradas** em `cutscene` / `ingame` / `objective` / `tip` / `fail` usando os marcadores reais (`~z~`, `~s~`, `~r~`, `~k~`) + ordenação inicial por `keys_sa.lst`.
     2. Consulta as páginas `/Script` oficiais da GTA Wiki para alinhar **ordem exata**, **Cutscene vs In-Game**, **nome de quem fala (`speaker`)** e **variações de falas** para cada missão!
3. **Etapa 3 — Interface "Modo Roteiro / Conversa" no `GxtEditorView.tsx`:**
   - Alternador: **Modo Termos (Tabela)** ↔ **Modo Missão (Conversa)**.
   - Árvore lateral por **Ato → Missão** (e **Sub-grupos da `MAIN`**).
   - Visualização estilo chat/roteiro com separadores (`🎬 Cutscene`, `🚗 In-Game`, `🎯 Objetivos`, `💡 Tips`, `❌ Falhas`), **foto 3D close-up do rosto** ao lado de cada fala, edição inline direta do texto e salvamento no ModLoader ou Direto!
