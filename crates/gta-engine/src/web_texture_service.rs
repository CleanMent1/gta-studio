//! Find texture material and image elements on the internet and turn them into texture-ready PNGs.
//!
//! Sources (no API key, licences reported with every result):
//! - Poly Haven (`api.polyhaven.com`): CC0, seamless/tileable photo-scanned textures;
//! - Openverse (`api.openverse.org`): Creative Commons photos and images (Flickr, Wikimedia
//!   Commons, museums…), filtered by default to licences that allow modification and commercial use.
//!
//! Fetched images are cropped, rotated, resized (power of two for GTA SA), optionally made
//! tileable or keyed out, and saved as PNG (+ a `.license.json` sidecar) in the shared ArtCraft /
//! PhotoCraft staging folder, so the same file works as a PhotoCraft `file.placeEmbedded` layer, a
//! `gta_txd_compose_layers` image layer, or directly in `gta_txd_upsert_texture`.

use std::io::Read;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use image::{imageops, DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{json, Value};

use crate::artcraft_mcp_service::artcraft_staging_root;
use crate::txd_studio_service::{draw_fallback_text, draw_text_ttf, load_system_font};

const USER_AGENT: &str = "GTA-Studio-MCP/0.1 (texture tools)";
const MAX_DOWNLOAD_BYTES: u64 = 40 * 1024 * 1024;
const POLYHAVEN_LIST_TTL: Duration = Duration::from_secs(3600);

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(45))
        .user_agent(USER_AGENT)
        .build()
}

fn get_json(url: &str) -> Result<Value, String> {
    let resp = agent().get(url).call().map_err(|e| format!("Falha ao consultar {url}: {e}"))?;
    let text = resp.into_string().map_err(|e| format!("Falha ao ler {url}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("Resposta inválida de {url}: {e}"))
}

fn get_bytes(url: &str) -> Result<(Vec<u8>, Option<String>), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(format!("URL '{url}' inválida: use http(s)://"));
    }
    let resp = agent().get(url).call().map_err(|e| format!("Falha ao baixar {url}: {e}"))?;
    let ctype = resp.header("content-type").map(str::to_string);
    let mut buf = Vec::new();
    resp.into_reader()
        .take(MAX_DOWNLOAD_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Falha ao ler {url}: {e}"))?;
    if buf.len() as u64 > MAX_DOWNLOAD_BYTES {
        return Err(format!("Arquivo em {url} passa de {} MB.", MAX_DOWNLOAD_BYTES / (1024 * 1024)));
    }
    Ok((buf, ctype))
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn slug(s: &str) -> String {
    let mut out: String = s
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    while out.contains("__") {
        out = out.replace("__", "_");
    }
    let t = out.trim_matches('_');
    if t.is_empty() { "imagem".into() } else { t.chars().take(48).collect() }
}

// ---------------------------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------------------------

fn polyhaven_cache() -> &'static Mutex<Option<(Instant, Value)>> {
    static CELL: OnceLock<Mutex<Option<(Instant, Value)>>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(None))
}

fn polyhaven_assets() -> Result<Value, String> {
    let mut g = polyhaven_cache().lock().unwrap_or_else(|p| p.into_inner());
    if let Some((at, v)) = g.as_ref() {
        if at.elapsed() < POLYHAVEN_LIST_TTL {
            return Ok(v.clone());
        }
    }
    let v = get_json("https://api.polyhaven.com/assets?t=textures")?;
    *g = Some((Instant::now(), v.clone()));
    Ok(v)
}

/// Rank Poly Haven texture assets against the query words (id, name, tags and categories).
pub fn rank_polyhaven(assets: &Value, query: &str, limit: usize) -> Vec<Value> {
    let words: Vec<String> = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 2)
        .map(str::to_string)
        .collect();
    let Some(map) = assets.as_object() else { return Vec::new() };
    let mut scored: Vec<(i32, &String, &Value)> = map
        .iter()
        .filter_map(|(id, a)| {
            let name = a["name"].as_str().unwrap_or("").to_lowercase();
            let tags: Vec<String> = a["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str()).map(str::to_lowercase).collect();
            let cats: Vec<String> = a["categories"].as_array().into_iter().flatten().filter_map(|t| t.as_str()).map(str::to_lowercase).collect();
            let mut score = 0;
            let mut matched = 0;
            for w in &words {
                let mut hit = false;
                if id.contains(w.as_str()) || name.contains(w.as_str()) {
                    score += 6;
                    hit = true;
                }
                if tags.iter().any(|t| t == w) || cats.iter().any(|c| c == w) {
                    score += 4;
                    hit = true;
                } else if tags.iter().chain(cats.iter()).any(|t| t.contains(w.as_str())) {
                    score += 2;
                    hit = true;
                }
                if hit {
                    matched += 1;
                }
            }
            if words.is_empty() || matched == 0 {
                return None;
            }
            // Results matching every word come first.
            Some((score + if matched == words.len() { 100 } else { 0 }, id, a))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, id, a)| {
            let authors: Vec<String> = a["authors"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
            json!({
                "result_id": format!("polyhaven:{id}"),
                "source": "Poly Haven",
                "title": a["name"],
                "kind": "textura tileável (scan PBR, cor/diffuse)",
                "tileable": true,
                "license": "CC0 1.0 (domínio público)",
                "license_url": "https://creativecommons.org/publicdomain/zero/1.0/",
                "author": authors.join(", "),
                "page_url": format!("https://polyhaven.com/a/{id}"),
                "thumbnail": format!("https://cdn.polyhaven.com/asset_img/thumbs/{id}.png?width=256&height=256"),
                "max_resolution": a["max_resolution"],
                "tags": a["tags"],
            })
        })
        .collect()
}

fn openverse_search(query: &str, limit: usize, commercial_only: bool) -> Result<Vec<Value>, String> {
    let mut url = format!(
        "https://api.openverse.org/v1/images/?q={}&page_size={}",
        url_encode(query),
        limit.clamp(1, 20)
    );
    if commercial_only {
        url.push_str("&license_type=commercial,modification");
    }
    let v = get_json(&url)?;
    Ok(v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let lic = format!(
                "CC {} {}",
                r["license"].as_str().unwrap_or("?").to_uppercase(),
                r["license_version"].as_str().unwrap_or("")
            );
            json!({
                "result_id": format!("openverse:{}", r["id"].as_str().unwrap_or("")),
                "source": format!("Openverse · {}", r["source"].as_str().unwrap_or("?")),
                "title": r["title"],
                "kind": "foto/imagem (não tileável: corte, ajuste e use como camada ou torne tileável)",
                "tileable": false,
                "width": r["width"],
                "height": r["height"],
                "license": lic.trim(),
                "license_url": r["license_url"],
                "author": r["creator"],
                "page_url": r["foreign_landing_url"],
                "thumbnail": r["thumbnail"],
                "url": r["url"],
                "attribution": r["attribution"],
            })
        })
        .collect())
}

/// Grid of numbered thumbnails so a multimodal agent can pick results by looking at them.
fn contact_sheet(results: &[Value]) -> Option<Vec<u8>> {
    const CELL: u32 = 192;
    const LABEL: u32 = 22;
    let cols = 4u32;
    let n = results.len().min(16) as u32;
    if n == 0 {
        return None;
    }
    let rows = n.div_ceil(cols);
    let mut sheet = RgbaImage::from_pixel(cols * CELL, rows * (CELL + LABEL), Rgba([24, 24, 27, 255]));
    let font = load_system_font(Some("arial_bold"));
    let thumbs: Vec<Option<DynamicImage>> = std::thread::scope(|s| {
        let handles: Vec<_> = results
            .iter()
            .take(n as usize)
            .map(|r| {
                let url = r["thumbnail"].as_str().unwrap_or("").to_string();
                s.spawn(move || get_bytes(&url).ok().and_then(|(b, _)| image::load_from_memory(&b).ok()))
            })
            .collect();
        handles.into_iter().map(|h| h.join().ok().flatten()).collect()
    });
    for (i, thumb) in thumbs.into_iter().enumerate() {
        let (cx, cy) = ((i as u32 % cols) * CELL, (i as u32 / cols) * (CELL + LABEL));
        if let Some(t) = thumb {
            let t = t.resize(CELL - 4, CELL - 4, imageops::FilterType::Triangle).to_rgba8();
            let ox = cx + (CELL - t.width()) / 2;
            let oy = cy + LABEL + (CELL - t.height()) / 2;
            imageops::overlay(&mut sheet, &t, i64::from(ox), i64::from(oy));
        }
        let title = results[i]["title"].as_str().unwrap_or("");
        let label: String = format!("#{} {}", i + 1, title).chars().take(26).collect();
        match &font {
            Some(f) => draw_text_ttf(&mut sheet, f, &label, cx as f32 + 4.0, cy as f32 + 3.0, 14.0, [250, 204, 21, 255]),
            None => draw_fallback_text(&mut sheet, &label.to_uppercase(), cx as i32 + 4, cy as i32 + 6, 2, [250, 204, 21, 255]),
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(sheet).write_to(&mut out, ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Search the internet for texture material / image elements. Returns results and a numbered
/// thumbnail contact sheet (PNG).
pub fn texture_web_search(
    query: &str,
    kind: Option<&str>,
    limit: usize,
    commercial_only: bool,
) -> Result<(Value, Option<Vec<u8>>), String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("Informe `query` (de preferência em inglês: 'rusty metal', 'brick wall', 'graffiti').".into());
    }
    let limit = limit.clamp(1, 16);
    let kind = kind.unwrap_or("any").to_ascii_lowercase();
    let mut results = Vec::new();
    let mut notes = Vec::new();
    if kind == "any" || kind == "texture" {
        match polyhaven_assets() {
            Ok(a) => results.extend(rank_polyhaven(&a, q, if kind == "texture" { limit } else { limit.div_ceil(2) })),
            Err(e) => notes.push(format!("Poly Haven indisponível: {e}")),
        }
    }
    if kind == "any" || kind == "photo" {
        let remaining = limit.saturating_sub(results.len()).max(if kind == "photo" { limit } else { 1 });
        match openverse_search(q, remaining, commercial_only) {
            Ok(r) => results.extend(r),
            Err(e) => notes.push(format!("Openverse indisponível: {e}")),
        }
    }
    results.truncate(limit);
    if results.is_empty() && !notes.is_empty() {
        return Err(notes.join(" | "));
    }
    let sheet = contact_sheet(&results);
    Ok((
        json!({
            "query": q,
            "count": results.len(),
            "results": results,
            "notes": notes,
            "how_to_use": "Escolha pelo número na imagem e chame gta_texture_fetch_web(result_id=...) para baixar, cortar, redimensionar (potência de 2) e opcionalmente tornar tileável. O PNG resultante serve em gta_txd_upsert_texture(image_path), em camadas 'image' de gta_txd_compose_layers ou num passo { id: 'file.placeEmbedded', params: { path } } de gta_txd_artcraft_edit. Respeite a licença: Poly Haven é CC0; Openverse traz licença e autor de cada imagem (CC BY exige crédito).",
            "search_terms_tip": "As fontes indexam em inglês: 'asphalt', 'concrete wall', 'rusty metal', 'wood planks', 'graffiti', 'brick', 'dirt', 'grass', 'tiles', 'logo sign', 'poster'.",
        }),
        sheet,
    ))
}

// ---------------------------------------------------------------------------------------------
// Fetch + image preparation
// ---------------------------------------------------------------------------------------------

/// How to prepare a fetched image.
#[derive(Debug, Clone, Default)]
pub struct FetchOptions {
    /// Poly Haven resolution: "1k" (default), "2k" or "4k".
    pub resolution: Option<String>,
    /// [x, y, width, height]: pixels, or fractions 0..1 of the image when all values are <= 1.
    pub crop: Option<[f64; 4]>,
    /// 0, 90, 180 or 270 degrees clockwise.
    pub rotate: u32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// "cover" (fill and crop, default), "contain" (fit, transparent borders) or "stretch".
    pub fit: Option<String>,
    /// Round output to powers of two (GTA SA needs them). Default true.
    pub power_of_two: bool,
    /// Blend the borders so the image repeats without visible seams.
    pub make_tileable: bool,
    /// Make this colour transparent (e.g. "#ffffff" to drop a white background of an element).
    pub remove_color: Option<String>,
    pub remove_tolerance: f32,
    pub output_name: Option<String>,
}

fn nearest_pow2(v: u32) -> u32 {
    let v = v.clamp(4, 4096);
    let lo = 1u32 << (31 - v.leading_zeros());
    let hi = lo << 1;
    if v - lo <= hi - v { lo } else { hi.min(4096) }
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([p(0)?, p(2)?, p(4)?])
}

/// Apply crop → rotate/flip → key colour → resize → tileable, in that order.
pub fn prepare_image(img: DynamicImage, o: &FetchOptions) -> Result<RgbaImage, String> {
    let mut img = img.to_rgba8();
    let (w, h) = img.dimensions();
    if let Some([x, y, cw, ch]) = o.crop {
        let frac = [x, y, cw, ch].iter().all(|v| (0.0..=1.0).contains(v));
        let (fx, fy) = if frac { (f64::from(w), f64::from(h)) } else { (1.0, 1.0) };
        let x0 = (x * fx).round().max(0.0) as u32;
        let y0 = (y * fy).round().max(0.0) as u32;
        let cw = ((cw * fx).round() as u32).min(w.saturating_sub(x0));
        let ch = ((ch * fy).round() as u32).min(h.saturating_sub(y0));
        if cw < 2 || ch < 2 {
            return Err(format!("Recorte {:?} fica fora da imagem {w}x{h}.", o.crop));
        }
        img = imageops::crop_imm(&img, x0, y0, cw, ch).to_image();
    }
    img = match o.rotate % 360 {
        90 => imageops::rotate90(&img),
        180 => imageops::rotate180(&img),
        270 => imageops::rotate270(&img),
        _ => img,
    };
    if o.flip_h {
        imageops::flip_horizontal_in_place(&mut img);
    }
    if o.flip_v {
        imageops::flip_vertical_in_place(&mut img);
    }
    if let Some(key) = o.remove_color.as_deref().and_then(parse_hex) {
        let tol = (o.remove_tolerance.clamp(0.0, 1.0) * 441.7).max(1.0);
        for p in img.pixels_mut() {
            let d = ((f32::from(p[0]) - f32::from(key[0])).powi(2)
                + (f32::from(p[1]) - f32::from(key[1])).powi(2)
                + (f32::from(p[2]) - f32::from(key[2])).powi(2))
            .sqrt();
            if d <= tol {
                p[3] = 0;
            } else if d <= tol * 1.5 {
                p[3] = ((f32::from(p[3])) * ((d - tol) / (tol * 0.5))).round() as u8;
            }
        }
    }
    let (cw, ch) = img.dimensions();
    let (mut tw, mut th) = match (o.width, o.height) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) => (a, ((f64::from(a) * f64::from(ch) / f64::from(cw)).round() as u32).max(1)),
        (None, Some(b)) => (((f64::from(b) * f64::from(cw) / f64::from(ch)).round() as u32).max(1), b),
        (None, None) => (cw.min(1024), ch.min(1024)),
    };
    if o.power_of_two {
        tw = nearest_pow2(tw);
        th = nearest_pow2(th);
    }
    tw = tw.clamp(4, 4096);
    th = th.clamp(4, 4096);
    if (tw, th) != (cw, ch) {
        img = match o.fit.as_deref().unwrap_or("cover") {
            "stretch" => imageops::resize(&img, tw, th, imageops::FilterType::Lanczos3),
            "contain" => {
                let s = (f64::from(tw) / f64::from(cw)).min(f64::from(th) / f64::from(ch));
                let (rw, rh) = (((f64::from(cw) * s).round() as u32).max(1), ((f64::from(ch) * s).round() as u32).max(1));
                let r = imageops::resize(&img, rw, rh, imageops::FilterType::Lanczos3);
                let mut canvas = RgbaImage::from_pixel(tw, th, Rgba([0, 0, 0, 0]));
                imageops::overlay(&mut canvas, &r, i64::from((tw - rw) / 2), i64::from((th - rh) / 2));
                canvas
            }
            _ => {
                let s = (f64::from(tw) / f64::from(cw)).max(f64::from(th) / f64::from(ch));
                let (rw, rh) = (((f64::from(cw) * s).ceil() as u32).max(tw), ((f64::from(ch) * s).ceil() as u32).max(th));
                let r = imageops::resize(&img, rw, rh, imageops::FilterType::Lanczos3);
                imageops::crop_imm(&r, (rw - tw) / 2, (rh - th) / 2, tw, th).to_image()
            }
        };
    }
    if o.make_tileable {
        img = make_tileable(&img);
    }
    Ok(img)
}

/// Seamless version of an image: near the borders it shows a half-offset copy (which wraps
/// continuously), in the middle the original, cross-faded between them.
pub fn make_tileable(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let band = (w.min(h) as f32 / 4.0).max(1.0);
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let edge = (x.min(w - 1 - x)).min(y.min(h - 1 - y)) as f32;
            let t = (edge / band).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            let a = img.get_pixel(x, y);
            let b = img.get_pixel((x + w / 2) % w, (y + h / 2) % h);
            let mut px = [0u8; 4];
            for c in 0..4 {
                px[c] = (f32::from(a[c]) * t + f32::from(b[c]) * (1.0 - t)).round() as u8;
            }
            out.put_pixel(x, y, Rgba(px));
        }
    }
    out
}

/// Where the image of a search result (or a direct URL) is downloaded from, plus its licence.
fn resolve_source(source: &str, resolution: &str) -> Result<(String, Value), String> {
    let s = source.trim();
    if let Some(id) = s.strip_prefix("polyhaven:") {
        let files = get_json(&format!("https://api.polyhaven.com/files/{}", url_encode(id)))?;
        let diffuse = files.get("Diffuse").or_else(|| files.get("diffuse")).ok_or_else(|| {
            format!("A textura Poly Haven '{id}' não tem mapa de cor (Diffuse).")
        })?;
        let res = diffuse
            .get(resolution)
            .or_else(|| diffuse.get("1k"))
            .ok_or_else(|| format!("Resolução '{resolution}' indisponível para '{id}'."))?;
        let url = res["png"]["url"]
            .as_str()
            .or_else(|| res["jpg"]["url"].as_str())
            .ok_or_else(|| format!("Sem arquivo de imagem para '{id}'."))?;
        return Ok((
            url.to_string(),
            json!({ "source": "Poly Haven", "id": id, "license": "CC0 1.0", "license_url": "https://creativecommons.org/publicdomain/zero/1.0/", "page_url": format!("https://polyhaven.com/a/{id}"), "attribution_required": false }),
        ));
    }
    if let Some(id) = s.strip_prefix("openverse:") {
        let r = get_json(&format!("https://api.openverse.org/v1/images/{}/", url_encode(id)))?;
        let url = r["url"].as_str().ok_or_else(|| format!("Imagem Openverse '{id}' sem URL."))?;
        let lic = r["license"].as_str().unwrap_or("");
        return Ok((
            url.to_string(),
            json!({
                "source": format!("Openverse · {}", r["source"].as_str().unwrap_or("?")),
                "id": id,
                "title": r["title"],
                "author": r["creator"],
                "license": format!("CC {} {}", lic.to_uppercase(), r["license_version"].as_str().unwrap_or("")).trim(),
                "license_url": r["license_url"],
                "page_url": r["foreign_landing_url"],
                "attribution": r["attribution"],
                "attribution_required": !matches!(lic, "cc0" | "pdm"),
            }),
        ));
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        return Ok((
            s.to_string(),
            json!({ "source": "URL direta", "page_url": s, "license": "desconhecida — confira os direitos de uso na página de origem", "attribution_required": true }),
        ));
    }
    Err(format!("`source` '{s}' inválido: use um result_id ('polyhaven:...', 'openverse:...') de gta_texture_search_web ou uma URL http(s) de imagem."))
}

/// Download an image (search result or URL), prepare it and save a PNG in the staging folder.
/// Returns metadata and a preview PNG.
pub fn texture_web_fetch(source: &str, o: &FetchOptions) -> Result<(Value, Vec<u8>), String> {
    let resolution = o.resolution.clone().unwrap_or_else(|| "1k".into());
    let (url, license) = resolve_source(source, &resolution)?;
    let (bytes, ctype) = get_bytes(&url)?;
    let img = image::load_from_memory(&bytes).map_err(|e| {
        format!(
            "O conteúdo de {url} não é uma imagem suportada (PNG/JPEG/WebP/BMP/TGA/TIFF){}: {e}",
            ctype.map(|c| format!(", tipo '{c}'")).unwrap_or_default()
        )
    })?;
    let (ow, oh) = (img.width(), img.height());
    let prepared = prepare_image(img, o)?;

    let dir = artcraft_staging_root().join("web-assets");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Falha ao criar {}: {e}", dir.display()))?;
    let base = slug(o.output_name.as_deref().unwrap_or_else(|| {
        source.rsplit([':', '/']).find(|p| !p.is_empty()).unwrap_or("imagem")
    }));
    let png_path: PathBuf = dir.join(format!("{base}.png"));
    DynamicImage::ImageRgba8(prepared.clone())
        .save_with_format(&png_path, ImageFormat::Png)
        .map_err(|e| format!("Falha ao salvar {}: {e}", png_path.display()))?;
    let sidecar = dir.join(format!("{base}.license.json"));
    let meta_license = json!({ "downloaded_from": url, "license": license });
    let _ = std::fs::write(&sidecar, serde_json::to_vec_pretty(&meta_license).unwrap_or_default());

    let preview = {
        let p = DynamicImage::ImageRgba8(prepared.clone());
        let p = if p.width() > 512 || p.height() > 512 { p.resize(512, 512, imageops::FilterType::Triangle) } else { p };
        let mut out = std::io::Cursor::new(Vec::new());
        p.write_to(&mut out, ImageFormat::Png).map_err(|e| e.to_string())?;
        out.into_inner()
    };
    let has_alpha = prepared.pixels().any(|p| p[3] < 250);
    Ok((
        json!({
            "image_path": png_path.display().to_string(),
            "license_file": sidecar.display().to_string(),
            "original_size": [ow, oh],
            "size": [prepared.width(), prepared.height()],
            "power_of_two": prepared.width().is_power_of_two() && prepared.height().is_power_of_two(),
            "tileable": o.make_tileable || license["source"] == "Poly Haven",
            "has_transparency": has_alpha,
            "suggested_compression": if has_alpha { "dxt5" } else { "dxt1" },
            "license": license,
            "next_steps": {
                "replace_texture": "gta_txd_upsert_texture(txd_source, texture_name, image_path)",
                "compose_layer": "gta_txd_compose_layers(..., layers: [{ kind: 'image', image_path, x, y, width, height, blend_mode, opacity }])",
                "photocraft_layer": "gta_txd_artcraft_edit(..., steps: [{ id: 'file.placeEmbedded', params: { path: image_path } }, { id: 'edit.transform', params: { scaleX, scaleY, dx, dy } }, ...])"
            }
        }),
        preview,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| {
            if (x / 8 + y / 8) % 2 == 0 { Rgba([255, 255, 255, 255]) } else { Rgba([200, 30, 30, 255]) }
        }))
    }

    #[test]
    fn crop_in_fractions_and_cover_to_power_of_two() {
        let o = FetchOptions { crop: Some([0.25, 0.0, 0.5, 1.0]), width: Some(300), height: Some(300), power_of_two: true, ..Default::default() };
        let out = prepare_image(checker(400, 200), &o).unwrap();
        assert_eq!(out.dimensions(), (256, 256));
    }

    #[test]
    fn contain_keeps_aspect_with_transparent_borders() {
        let o = FetchOptions { width: Some(256), height: Some(256), fit: Some("contain".into()), power_of_two: true, ..Default::default() };
        let out = prepare_image(checker(512, 256), &o).unwrap();
        assert_eq!(out.dimensions(), (256, 256));
        assert_eq!(out.get_pixel(128, 2)[3], 0, "top border transparent");
        assert_eq!(out.get_pixel(128, 128)[3], 255);
    }

    #[test]
    fn remove_color_keys_out_background() {
        let mut img = RgbaImage::from_pixel(16, 16, Rgba([255, 255, 255, 255]));
        img.put_pixel(8, 8, Rgba([10, 10, 10, 255]));
        let o = FetchOptions { remove_color: Some("#ffffff".into()), remove_tolerance: 0.1, power_of_two: true, ..Default::default() };
        let out = prepare_image(DynamicImage::ImageRgba8(img), &o).unwrap();
        assert_eq!(out.get_pixel(0, 0)[3], 0);
        assert_eq!(out.get_pixel(8, 8)[3], 255);
    }

    #[test]
    fn tileable_output_wraps_seamlessly() {
        // A left-to-right gradient has a hard seam when tiled; after make_tileable the first and
        // last columns are nearly equal.
        let img = RgbaImage::from_fn(64, 64, |x, _| Rgba([(x * 4) as u8, 0, 0, 255]));
        let seam_before = (i32::from(img.get_pixel(0, 32)[0]) - i32::from(img.get_pixel(63, 32)[0])).abs();
        let t = make_tileable(&img);
        let seam_after = (i32::from(t.get_pixel(0, 32)[0]) - i32::from(t.get_pixel(63, 32)[0])).abs();
        assert!(seam_before > 200 && seam_after < 12, "{seam_before} -> {seam_after}");
    }

    #[test]
    fn nearest_power_of_two() {
        assert_eq!(nearest_pow2(300), 256);
        assert_eq!(nearest_pow2(400), 512);
        assert_eq!(nearest_pow2(1024), 1024);
        assert_eq!(nearest_pow2(9000), 4096);
    }

    #[test]
    fn polyhaven_ranking_prefers_full_matches() {
        let assets = json!({
            "rusty_metal_02": { "name": "Rusty Metal 02", "tags": ["rust", "metal"], "categories": ["metal"], "authors": { "A": "All" } },
            "metal_plate": { "name": "Metal Plate", "tags": ["metal"], "categories": ["metal"], "authors": { "B": "All" } },
            "red_brick": { "name": "Red Brick", "tags": ["brick"], "categories": ["wall"], "authors": { "C": "All" } }
        });
        let r = rank_polyhaven(&assets, "rusty metal", 5);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0]["result_id"], json!("polyhaven:rusty_metal_02"));
        assert_eq!(r[0]["license"], json!("CC0 1.0 (domínio público)"));
    }

    #[test]
    fn source_ids_are_validated() {
        assert!(resolve_source("ftp://x", "1k").is_err());
        assert!(resolve_source("algo", "1k").is_err());
    }
}
