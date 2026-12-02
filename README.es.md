<div align="center">

# GTA Studio

**Un estudio de modding completo para GTA San Andreas (PC).**
IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, audio, archivos de `data/`, ModLoader y agentes de IA — en una sola app.

[English](README.md) · [Português](README.pt-BR.md) · **Español** · [Русский](README.ru.md)

![Pantalla de inicio de GTA Studio](docs/screenshots/home.jpg)

</div>

---

## ¿Por qué GTA Studio?

El modding de San Andreas todavía depende de un montón de programas de hace 15–20 años: uno para IMG, otro para texturas, otro para el mapa, otro para animaciones, otro para subtítulos… GTA Studio reúne todo ese flujo en una app moderna, pensada para cómo modea hoy la comunidad:

- **ModLoader primero.** Todos los editores pueden guardar en `modloader/`, así la carpeta del juego queda intacta — o guardar directamente en el juego cuando quieras.
- **Nunca pierdas un original.** Al guardar directamente en el juego siempre se conserva una copia `.bak` del archivo reemplazado.
- **Míralo antes de publicarlo.** Texturas, modelos, colisiones, animaciones, efectos, vehículos y el mapa se ven en 3D, usando los propios archivos del juego.
- **Sabe qué es original.** Una lista integrada de los archivos originales de PC indica qué está intacto, modificado, falta o lo sobrescribe ModLoader.

> Hecho y probado para **GTA San Andreas PC**. Algunos lectores de formatos también entienden archivos de GTA III / Vice City, pero esos juegos no están probados ni soportados.

---

## Funciones

### Archivos del juego

| | |
| :--- | :--- |
| **IMG Explorer** — abre, extrae, añade, reemplaza, renombra y elimina entradas de archivos `.img` (v1 `.dir`+`.img` y v2). Rebuild/desfragmentación para quitar espacio desperdiciado, comprobación de integridad e inspección de TXD dentro del archivo sin extraerlos. | ![IMG Explorer](docs/screenshots/img.jpg) |
| **Editor TXD** — DXT1/3/5, paletas (PAL4/PAL8) y RGBA sin comprimir, generación de mipmaps, vista RGB / alfa / mixta, nombres de alfa `_a` al estilo ZModeler, deshacer/rehacer y guardado directo dentro de un `.img`. El modo tolerante abre TXD que otras herramientas rompieron. Edita texturas en un editor externo (ArtCraft, Photoshop, GIMP…) con recarga en vivo. | ![Editor TXD](docs/screenshots/txd.jpg) |
| **Catálogo de IDs** — todos los modelos de tu instalación por ID, DFF y TXD, con vista previa 3D, construido a partir de `gta.dat`, las secciones IDE y los nombres del juego. Incluye comprobador de DFF, UV flip y descompilador de IPL binario. | ![Catálogo de IDs](docs/screenshots/catalog.jpg) |
| **Carpeta Data** — editores visuales para `handling.cfg`, `carcols.dat`, `vehicles.ide`, `peds.ide`, `pedstats.dat`, `ped.dat`, `popcycle.dat`, `cargrp.dat`/`pedgrp.dat`, `shopping.dat`/`carmods.dat`, `weapon.dat`/`melee.dat` y más, con una explicación de cada campo y vistas previas 3D (pintura de coches, armas). | ![Carpeta Data](docs/screenshots/data.jpg) |

### Mundo

| | |
| :--- | :--- |
| **Editor de mapa** — carga regiones IPL en 3D, mueve/rota/añade objetos con gizmo y ajuste de ángulo, previsualiza los 23 climas y la iluminación de 24 horas de `timecyc.dat`, deshaz/rehaz y guarda en el IPL o en ModLoader. | ![Editor de mapa](docs/screenshots/map.jpg) |
| **Regiones 3D** — recorre el estado de San Andreas por regiones (Los Santos, San Fierro, Las Venturas, campo, desierto, interiores) y abre cualquier objeto en el visor o en el editor de mapa. | ![Regiones 3D](docs/screenshots/regions.jpg) |
| **Editor de rutas** — ve y edita los nodos de rutas de coches y peatones en 3D y prueba una ruta conduciendo un coche o haciendo caminar a un NPC por ella. | ![Editor de rutas](docs/screenshots/paths.jpg) |
| **Modo Director** — monta escenas con actores, vehículos y cámaras en el mapa real, anímalas en una línea de tiempo y graba tomas en vídeo. | ![Modo Director](docs/screenshots/director.jpg) |

### Modelos y animación

| | |
| :--- | :--- |
| **Garaje 3D** — vehículos en 3D con sus pinturas, piezas de tuning y una vista previa de física en tiempo real basada en `handling.cfg`. | ![Garaje 3D](docs/screenshots/garage.jpg) |
| **Gestor de efectos** — ve, reproduce y edita explosiones, fuego, humo y los demás sistemas de partículas de `effects.fxp`. | ![Gestor de efectos](docs/screenshots/effects.jpg) |

También incluye:

- **Viewport 3D** — modelos DFF con texturas, materiales, piezas dañadas, LOD, prelight día/noche y colisión (`COLL`, `COL2`, `COL3`, `COL4`, `.col` suelto o incrustado).
- **Animaciones IFP** — paquetes `ANP3` y `ANPK` reproducidos en peatones con skin a 60 FPS: renombrar, duplicar, eliminar, fusionar, quitar keys de traslación, convertir entre versiones y darle un arma al peatón mientras se reproduce.
- **Rigging & 3D** — esqueletos, pesos de skin y conversión de personajes.

### Medios y textos

| | |
| :--- | :--- |
| **Audio** — explora y escucha todos los bancos SFX y streams (radio, cinemáticas) con nombres de la comunidad para los sonidos. Reemplaza un sonido con MP3, WAV, FLAC, OGG, M4A o AAC: se convierte al formato que espera el juego. | ![Audio](docs/screenshots/audio.jpg) |
| **Subtítulos y textos** — edita archivos `.gxt` con nombres de claves legibles, vista previa del subtítulo como en el juego, etiquetas de color y botón con un clic (`~r~`, `~n~`, `~k~~PED_FIREWEAPON~`…) y exportación/importación JSON para traductores. | ![Subtítulos y textos](docs/screenshots/gxt.jpg) |

- **Partidas guardadas** — edita partidas y gestiona copias de seguridad.

### Mods y automatización

| | |
| :--- | :--- |
| **ModLoader** — instala ModLoader desde su release oficial de GitHub, activa/desactiva mods, define prioridades, gestiona perfiles e `IgnoreMods` y ve qué mods sobrescriben el mismo archivo. | ![ModLoader](docs/screenshots/modloader.jpg) |

- **Integridad** — compara tu instalación con la lista de archivos originales de PC (CRC-32 y tamaño) y restaura archivos modificados o que faltan desde una copia limpia o un `.bak`.
- **Historial** — registro de cada archivo que escribió el estudio, dónde, y si pasó por ModLoader.
- **En masa** — exporta, convierte y crea TXD por lotes.
- **MCP (IA)** — `gta-studio-mcp.exe` ofrece unas 140 herramientas del estudio a agentes de IA (Claude, VS Code y otros clientes MCP). Un perfil de seguridad lo limita a solo lectura o a escribir solo en ModLoader. La app genera la configuración del cliente por ti.

### Idiomas de la interfaz

English, Português, Español y Русский. La app se abre en inglés la primera vez y recuerda el idioma que elijas.

---

## Primeros pasos

1. Descarga el instalador en la página de [Releases](../../releases) (`GTA Studio_x.y.z_x64-setup.exe` o el `.msi`).
2. Instala y abre GTA Studio.
3. Haz clic en **Cambiar carpeta de GTA** y elige la carpeta de tu GTA San Andreas. El estudio la recuerda.
4. Elige una herramienta en la pantalla de inicio. Haz clic en el logo de la esquina superior izquierda para volver.

Para usar las herramientas de IA, pon `gta-studio-mcp.exe` en la carpeta de la app y abre **MCP (IA)** para copiar la configuración de tu cliente.

**Requisitos:** Windows 10/11 x64 y GTA San Andreas PC instalado. ModLoader es opcional, pero recomendado.

---

## Modding seguro

- **ModLoader por defecto** — elige *Guardar en ModLoader* y los cambios van a `modloader/` en lugar del archivo original.
- **`.bak` al guardar directamente** — escribir en la carpeta del juego guarda antes una copia del original.
- **Todo queda registrado** — la pantalla de Historial muestra qué se escribió y dónde.
- **Lectura compartida** — los IMG y el audio se leen en streaming, así que el estudio no los bloquea.

Aun así, haz una copia de seguridad de la carpeta del juego antes de cambios grandes.

---

## Compilar desde el código

Requisitos: Node.js 18+, Rust (con `rustup`) y Visual Studio C++ Build Tools.

```bash
npm install
npm run tauri dev                   # ejecutar en desarrollo
npm run tauri build                 # generar la app y los instaladores
cargo build --release -p gta-mcp    # generar gta-studio-mcp.exe
cargo test --workspace              # ejecutar las pruebas de Rust
```

Los instaladores quedan en `target/release/bundle/` y los ejecutables en `target/release/`.

Algunas pruebas leen una instalación real del juego si existe: define `GTA_SA_DIR` con una copia limpia del juego (por defecto: `Documentos\Grand Theft Auto San Andreas`).

**Tecnologías:** Tauri 2, Rust, React 19, TypeScript, Three.js (WebGL2) y Tailwind CSS.

---

## Contribuir

Se agradecen reportes de errores, archivos que no abren, traducciones y pull requests. Al reportar un problema, indica qué archivo y qué pantalla usaste, y si el archivo es del juego original o de un mod.

---

## Licencia

GTA Studio es gratuito para uso personal, hobby, educativo y otros usos sin fines comerciales. Puedes compartirlo y modificarlo, pero **no puedes vender el programa ni usarlo comercialmente**. **Lo que creas con él es tuyo**: videos, películas, directos y mods (texturas, mapas, vehículos, etc.) se pueden monetizar o vender libremente. Los sitios de mods pueden alojar la descarga gratuita usando los archivos originales de las [Releases](https://github.com/CleanMent1/gta-studio/releases). Está prohibido publicar versiones con virus o cualquier código malicioso. Consulta el [LICENSE](LICENSE) ([PolyForm Noncommercial 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0)).

---

## Aviso

GTA Studio es una herramienta hecha por fans para modding e investigación. No está afiliada ni respaldada por Rockstar Games ni Take-Two Interactive. Grand Theft Auto y GTA San Andreas son marcas de Take-Two Interactive. El estudio no incluye archivos del juego — necesitas tu propia copia.
