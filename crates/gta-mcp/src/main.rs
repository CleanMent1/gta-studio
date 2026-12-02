mod catalog;
mod handlers;
mod protocol;

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use gta_engine::EngineSession;
use serde_json::{json, Value};

use crate::catalog::{all_prompts, all_resources, tools_list_json};
use crate::handlers::{dispatch_tool, get_prompt, read_resource, ServerConfig};
use crate::protocol::{
    JsonRpcRequest, JsonRpcResponse, MCP_PROTOCOL_VERSION, SERVER_NAME, SERVER_VERSION,
};

fn handle_request(
    session: &mut EngineSession,
    cfg: &ServerConfig,
    req: JsonRpcRequest,
) -> Option<JsonRpcResponse> {
    let id = req.id?;

    let resp = match req.method.as_str() {
        "initialize" => JsonRpcResponse::ok(
            id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                    "prompts": { "listChanged": false }
                },
                "serverInfo": {
                    "name": SERVER_NAME,
                    "version": SERVER_VERSION
                },
                "instructions": "Servidor MCP oficial do GTA Studio. Use gta_workspace_open se nenhuma pasta do GTA estiver carregada. Para conhecer qualquer lugar do mapa, prédios, zonas, interiores ENEX e altura EXATA do chão (via raycasting 3D real em .col + water.dat) antes de posicionar atores/câmeras no Modo Diretor ou editar objetos no Modo de Edição de Mapa, use gta_world_overview, gta_world_resolve_location, gta_world_inspect_area, gta_world_probe_ground, gta_world_find_structures, gta_world_find_clear_spots e gta_world_list_interiors (leia gta://docs/world-atlas). Para Sound Design com áudios reais do jogo (sirenes, motores por veículo, tiros/armas, explosões, fogo, passos por superfície, chuva, vozes, AMBIENCE e 11 rádios) e mixagem multitrack em .mp4 no Modo Diretor, use gta_audio_search, gta_audio_inspect_bank, gta_audio_list_streams, gta_audio_extract, gta_audio_suggest_for_scene e gta_director_mix_audio (leia gta://docs/audio-sound-design). Por padrão, toda gravação salva de forma segura em modloader/<mod_folder>/ sem alterar arquivos originais. BACKUPS: toda gravação direta no jogo (save_mode='direct', inclusive dentro de .img), feita pelo app ou por este MCP, guarda antes o original e a versão anterior em <GTA>/gta-studio-backups/; gta_history_list mostra o histórico unificado app+MCP, gta_history_revert(id) desfaz uma alteração, gta_backup_list_originals lista o que foi alterado, gta_backup_restore_original volta um arquivo/entrada ao original do jogo, e gta_txd_original_diff + gta_txd_restore_original resetam texturas ao padrão (leia gta://docs/backups). EFEITOS DO JOGO (explosões, fogo, fumaça, água, faíscas): gta_fx_list_systems, gta_fx_get_system e gta_fx_save_system editam models/effects.fxp (quantidade, tamanho, cor, espalhamento, duração); gta_fx_list_textures, gta_fx_export_texture e gta_fx_import_texture editam as texturas de models/effectsPC.txd (leia gta://docs/effects). FLUXO DE CENA NO MODO DIRETOR: (1) gta_world_roads_near / gta_world_route para saber por onde se chega e gerar o movimento de veículos e peds pelas ruas reais; gta_director_probe_ground para a altura do chão. (2) gta_director_create_scene (valida a cena campo a campo; leia validation.warnings). (3) gta_director_check_framing nos instantes-chave e gta_director_capture_frame(times=[...]) para ver. (4) gta_director_patch_scene para corrigir. (5) gta_director_record_take e gta_director_assemble_episode; som com gta_audio_suggest_for_scene + gta_director_mix_audio. Cada ferramenta traz annotations.title (grupo) e readOnlyHint (false = altera arquivos ou a cena ao vivo)."
            }),
        ),
        "ping" => JsonRpcResponse::ok(id, json!({})),
        "tools/list" => JsonRpcResponse::ok(id, json!({ "tools": tools_list_json() })),
        "tools/call" => {
            let name = req
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let result = dispatch_tool(session, cfg, name, &args);
            JsonRpcResponse::ok(id, result)
        }
        "resources/list" => JsonRpcResponse::ok(id, json!({ "resources": all_resources() })),
        "resources/read" => {
            let uri = req
                .params
                .get("uri")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            match read_resource(session, uri) {
                Ok(val) => JsonRpcResponse::ok(id, val),
                Err(msg) => JsonRpcResponse::err(id, -32602, msg),
            }
        }
        "prompts/list" => JsonRpcResponse::ok(id, json!({ "prompts": all_prompts() })),
        "prompts/get" => {
            let name = req
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match get_prompt(name, &args) {
                Ok(val) => JsonRpcResponse::ok(id, val),
                Err(msg) => JsonRpcResponse::err(id, -32602, msg),
            }
        }
        other => JsonRpcResponse::err(id, -32601, format!("Método MCP não suportado: '{other}'.")),
    };

    Some(resp)
}

fn main() {
    let mut gta_root: Option<PathBuf> = std::env::var("GTA_STUDIO_ROOT")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    let mut mod_folder: Option<String> = None;
    let mut read_only = false;
    let mut no_direct_write = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--gta-root" => {
                if let Some(p) = args.next() {
                    gta_root = Some(PathBuf::from(p));
                }
            }
            "--mod-folder" => {
                if let Some(f) = args.next() {
                    mod_folder = Some(f);
                }
            }
            "--read-only" => read_only = true,
            "--no-direct-write" => no_direct_write = true,
            "--version" | "-V" => {
                println!("{SERVER_NAME} {SERVER_VERSION}");
                return;
            }
            "--help" | "-h" => {
                println!(
                    "{SERVER_NAME} {SERVER_VERSION} — Servidor MCP (stdio) do GTA Studio\n\n\
                     USO:\n  gta-studio-mcp [OPÇÕES]\n\n\
                     OPÇÕES:\n\
                       --gta-root <CAMINHO>    Abre automaticamente a pasta do GTA ao iniciar (ou env GTA_STUDIO_ROOT)\n\
                       --mod-folder <NOME>     Pasta padrão no ModLoader (padrão: gta-studio)\n\
                       --read-only             Bloqueia todas as ferramentas de escrita\n\
                       --no-direct-write       Permite escrita apenas no ModLoader (bloqueia save_mode='direct')\n\
                       -V, --version           Exibe a versão\n\
                       -h, --help              Exibe esta ajuda"
                );
                return;
            }
            _ => {}
        }
    }

    let mut session = EngineSession::default();
    if let Some(folder) = mod_folder {
        session.default_mod_folder = folder;
    }
    session.allow_direct_write = !no_direct_write;

    if let Some(root) = gta_root {
        match session.open_gta_folder(&root) {
            Ok(st) => {
                eprintln!(
                    "[{SERVER_NAME}] Workspace aberto: {} ({} modelos, {} regiões)",
                    root.display(),
                    st.model_count,
                    st.region_count
                );
            }
            Err(e) => {
                eprintln!("[{SERVER_NAME}] Aviso ao abrir --gta-root: {e}");
            }
        }
    }

    let cfg = ServerConfig { read_only };
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let parsed: Result<JsonRpcRequest, _> = serde_json::from_str(trimmed);
        let resp_opt = match parsed {
            Ok(req) => handle_request(&mut session, &cfg, req),
            Err(e) => Some(JsonRpcResponse::err(
                Value::Null,
                -32700,
                format!("JSON-RPC parse error: {e}"),
            )),
        };

        if let Some(resp) = resp_opt {
            if let Ok(serialized) = serde_json::to_string(&resp) {
                let _ = writeln!(out, "{serialized}");
                let _ = out.flush();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes a minimal synthetic SA folder (data/gta.dat + one vehicle IDE line)
    /// into `root`, so tests need no game files.
    fn write_synthetic_gta_root(root: &std::path::Path) {
        let data = root.join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("gta.dat"), "IDE DATA\\VEHICLES.IDE\n").unwrap();
        std::fs::write(
            data.join("vehicles.ide"),
            "cars\n411, infernus, infernus, car, INFERNUS, INFERNUS, null, executive, 5, 0, 0, -1, 0.7, 0.7, -1\nend\n",
        )
        .unwrap();
    }

    fn session_with_synthetic_catalog(tag: &str) -> EngineSession {
        let root = std::env::temp_dir().join(format!(
            "gta_studio_mcp_{tag}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        write_synthetic_gta_root(&root);
        let mut session = EngineSession::default();
        session.open_gta_folder(&root).expect("open synthetic GTA folder");
        session
    }

    #[test]
    fn mcp_lifecycle_and_catalog_schemas_are_valid() {
        let mut session = session_with_synthetic_catalog("lifecycle");
        let cfg = ServerConfig { read_only: false };

        let init = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(1)),
                method: "initialize".into(),
                params: json!({}),
            },
        )
        .expect("initialize response");
        assert!(init.error.is_none());
        assert_eq!(
            init.result.unwrap()["serverInfo"]["name"],
            json!("gta-studio-mcp")
        );

        let tools_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(2)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .expect("tools/list response");
        let tools = tools_resp.result.unwrap()["tools"]
            .as_array()
            .cloned()
            .unwrap();
        assert!(tools.len() >= 40, "expected >= 40 tools, got {}", tools.len());
        for t in &tools {
            assert_eq!(t["inputSchema"]["type"], json!("object"));
        }

        let search_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(3)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_catalog_search",
                    "arguments": { "query": "infernus", "category": "vehicle" }
                }),
            },
        )
        .expect("tools/call response");
        let call_res = search_resp.result.unwrap();
        assert_eq!(call_res["isError"], json!(false));
        let text = call_res["content"][0]["text"].as_str().unwrap();
        assert!(text.to_ascii_lowercase().contains("infernus"));

        let res_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(4)),
                method: "resources/read".into(),
                params: json!({ "uri": "gta://workspace/summary" }),
            },
        )
        .expect("resources/read response");
        assert!(res_resp.error.is_none());

        let prompt_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(5)),
                method: "prompts/get".into(),
                params: json!({
                    "name": "tune_vehicle",
                    "arguments": { "vehicle": "infernus", "style": "drift" }
                }),
            },
        )
        .expect("prompts/get response");
        assert!(prompt_resp.error.is_none());
    }

    #[test]
    fn read_only_mode_blocks_write_tools() {
        let mut session = EngineSession::default();
        let cfg = ServerConfig { read_only: true };
        let resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(10)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_handling_patch",
                    "arguments": {
                        "vehicle_identifier": "INFERNUS",
                        "patch": { "f_mass": 1200.0 }
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(resp.result.unwrap()["isError"], json!(true));
    }

    #[test]
    fn gxt_missions_catalog_is_embedded_and_queryable() {
        let mut session = EngineSession::default();
        let cfg = ServerConfig { read_only: false };
        let resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(11)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_gxt_list_missions",
                    "arguments": { "query": "Drive-Thru" }
                }),
            },
        )
        .unwrap();
        let res = resp.result.unwrap();
        assert_eq!(res["isError"], json!(false));
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("SWEET3"));
        assert!(text.contains("Big Smoke"));
    }

    #[test]
    fn new_voice_map_and_savegame_tools_are_registered() {
        let mut session = EngineSession::default();
        let cfg = ServerConfig { read_only: false };
        let list_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(20)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap();
        let tools = list_resp.result.unwrap()["tools"]
            .as_array()
            .cloned()
            .unwrap();
        assert!(tools.len() >= 57, "expected >= 57 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        for expected in [
            "gta_savegame_list",
            "gta_savegame_load",
            "gta_savegame_edit",
            "gta_savegame_put_garage_car",
            "gta_savegame_backup",
            "gta_savegame_completion",
            "gta_map_get_timecyc",
            "gta_map_get_collisions",
            "gta_gxt_get_voice_map",
            "gta_enex_list",
            "gta_enex_edit",
        ] {
            assert!(names.contains(&expected), "missing tool {expected}");
        }

        // Verify embedded GXT voice map works offline
        let voice_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(21)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_gxt_get_voice_map",
                    "arguments": { "table": "INTRO1", "limit": 10 }
                }),
            },
        )
        .unwrap();
        let vres = voice_resp.result.unwrap();
        assert_eq!(vres["isError"], json!(false));

        // Verify read-only blocks savegame edits
        let ro_cfg = ServerConfig { read_only: true };
        let ro_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(22)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_savegame_edit",
                    "arguments": { "save": "1", "patch": { "money": 999999 } }
                }),
            },
        )
        .unwrap();
        assert_eq!(ro_resp.result.unwrap()["isError"], json!(true));
    }

    #[test]
    fn director_mcp_tools_resources_and_prompt_work() {
        let mut session = EngineSession::default();
        let cfg = ServerConfig { read_only: false };

        let list_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(30)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap();
        let tools = list_resp.result.unwrap()["tools"]
            .as_array()
            .cloned()
            .unwrap();
        assert!(tools.len() >= 67, "expected >= 67 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        for expected in [
            "gta_director_search_assets",
            "gta_director_peek_ifp",
            "gta_director_probe_ground",
            "gta_director_status",
            "gta_director_create_scene",
            "gta_director_patch_scene",
            "gta_director_capture_frame",
            "gta_director_record_take",
            "gta_director_assemble_episode",
        ] {
            assert!(names.contains(&expected), "missing director tool {expected}");
        }

        // Test offline asset search (locations, animations, bones)
        let search_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(31)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_search_assets",
                    "arguments": { "category": "locations", "query": "grove" }
                }),
            },
        )
        .unwrap();
        let sres = search_resp.result.unwrap();
        assert_eq!(sres["isError"], json!(false));
        let stext = sres["content"][0]["text"].as_str().unwrap();
        assert!(stext.contains("grove_street"));

        // Test offline VFX effects search (fire, explosion, bubbles...)
        let fx_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(310)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_search_assets",
                    "arguments": { "category": "effects", "query": "explosion" }
                }),
            },
        )
        .unwrap();
        let fxres = fx_resp.result.unwrap();
        assert_eq!(fxres["isError"], json!(false));
        assert!(fxres["content"][0]["text"].as_str().unwrap().contains("explosion"));

        // Test offline keyframe easing curves search
        let ea_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(311)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_search_assets",
                    "arguments": { "category": "easings", "query": "ease_out" }
                }),
            },
        )
        .unwrap();
        let eares = ea_resp.result.unwrap();
        assert_eq!(eares["isError"], json!(false));
        assert!(eares["content"][0]["text"].as_str().unwrap().contains("ease_out_bounce"));

        // Test offline video_formats & duration limits knowledge
        let vf_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(312)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_search_assets",
                    "arguments": { "category": "video_formats" }
                }),
            },
        )
        .unwrap();
        let vfres = vf_resp.result.unwrap();
        assert_eq!(vfres["isError"], json!(false));
        let vftxt = vfres["content"][0]["text"].as_str().unwrap();
        assert!(vftxt.contains("vertical"));
        assert!(vftxt.contains("9:16"));
        assert!(vftxt.contains("600"));

        // Test resources
        for uri in ["gta://director/locations", "gta://director/animations"] {
            let r = handle_request(
                &mut session,
                &cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(32)),
                    method: "resources/read".into(),
                    params: json!({ "uri": uri }),
                },
            )
            .unwrap();
            assert!(r.error.is_none(), "resource {uri} failed: {:?}", r.error);
        }

        // Test prompt
        let p = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(33)),
                method: "prompts/get".into(),
                params: json!({
                    "name": "direct_gta_episode",
                    "arguments": { "premise": "Perseguição na Grove", "output_dir": "C:/Temp/ep1" }
                }),
            },
        )
        .unwrap();
        assert!(p.error.is_none());

        // Test read-only blocks create_scene
        let ro_cfg = ServerConfig { read_only: true };
        let ro = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(34)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_create_scene",
                    "arguments": { "scene": { "title": "Test" }, "send_live": false }
                }),
            },
        )
        .unwrap();
        assert_eq!(ro.result.unwrap()["isError"], json!(true));
    }

    #[test]
    fn txd_studio_phase1_and_phase2_tools_work_end_to_end() {
        let mut session = EngineSession::default();
        session.allow_direct_write = true;
        let cfg = ServerConfig { read_only: false };

        let tmp_dir = std::env::temp_dir().join(format!(
            "gta_studio_txd_mcp_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let txd_path = tmp_dir.join("loja_teste.txd");
        let txd_str = txd_path.display().to_string();

        // 1. Verify all 8 new tools are registered (>= 75 total)
        let list_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(40)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap();
        let tools = list_resp.result.unwrap()["tools"].as_array().cloned().unwrap();
        assert!(tools.len() >= 75, "expected >= 75 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        for expected in [
            "gta_txd_contact_sheet",
            "gta_txd_color_grade",
            "gta_txd_alpha_edit",
            "gta_txd_compose_layers",
            "gta_txd_draw_text_sign",
            "gta_txd_create_from_spec",
            "gta_txd_batch_retexture_region",
            "gta_mod_audit_assets",
        ] {
            assert!(names.contains(&expected), "missing tool {expected}");
        }

        // 2. Create TXD from spec (bricks + solid green chroma wall)
        let r_create = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(41)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_txd_create_from_spec",
                    "arguments": {
                        "txd_name": "loja_teste.txd",
                        "save_mode": "direct",
                        "output_path": txd_str,
                        "textures": [
                            { "name": "fachada_tijolo", "width": 128, "height": 128, "pattern": "bricks", "fill_color": "#b91c1c", "secondary_color": "#e5e7eb" },
                            { "name": "logo_alpha", "width": 64, "height": 64, "pattern": "solid", "fill_color": "#00ff00" }
                        ]
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_create.result.unwrap()["isError"], json!(false));
        assert!(txd_path.is_file());

        // 3. Color grade with selective HSL replace
        let r_grade = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(42)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_txd_color_grade",
                    "arguments": {
                        "txd_source": txd_str,
                        "texture_name": "fachada_tijolo",
                        "save_mode": "direct",
                        "grade": {
                            "contrast": 1.15,
                            "replace_colors": [{ "from_hex": "#b91c1c", "to_hex": "#1d4ed8", "hue_tolerance": 30.0 }]
                        }
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_grade.result.unwrap()["isError"], json!(false));

        // 4. Compose multi-layers (stripe + weathering)
        let r_comp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(43)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_txd_compose_layers",
                    "arguments": {
                        "txd_source": txd_str,
                        "texture_name": "fachada_tijolo",
                        "save_mode": "direct",
                        "layers": [
                            { "kind": "rect", "x": 0, "y": 48, "width": 128, "height": 32, "color": "#111827", "opacity": 0.9 },
                            { "kind": "weathering", "style": "grunge", "intensity": 0.8, "opacity": 0.35, "blend_mode": "multiply" }
                        ]
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_comp.result.unwrap()["isError"], json!(false));

        // 5. Draw TrueType sign on top
        let r_sign = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(44)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_txd_draw_text_sign",
                    "arguments": {
                        "txd_source": txd_str,
                        "texture_name": "fachada_tijolo",
                        "save_mode": "direct",
                        "sign": {
                            "text": "GROVE\n24H",
                            "font": "impact",
                            "font_size": 22,
                            "color": "#facc15",
                            "stroke_color": "#000000",
                            "stroke_width": 2,
                            "wear": 0.15
                        }
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_sign.result.unwrap()["isError"], json!(false));

        // 6. Alpha chroma-key + extract PNG
        let r_alpha = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(45)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_txd_alpha_edit",
                    "arguments": {
                        "txd_source": txd_str,
                        "texture_name": "logo_alpha",
                        "action": "chroma_key",
                        "chroma_hex": "#00ff00",
                        "save_mode": "direct"
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_alpha.result.unwrap()["isError"], json!(false));

        // 7. Multimodal contact sheet (returns image/png + JSON)
        let r_sheet = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(46)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_txd_contact_sheet",
                    "arguments": { "txd_source": txd_str, "columns": 2, "thumb_size": 64 }
                }),
            },
        )
        .unwrap();
        let sheet_res = r_sheet.result.unwrap();
        assert_eq!(sheet_res["isError"], json!(false));
        assert!(sheet_res["content"].as_array().unwrap().iter().any(|c| c["type"] == json!("image")));

        // 8. Audit folder + conventions resource + prompt + read-only guard
        let r_audit = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(47)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_mod_audit_assets",
                    "arguments": { "dir_path": tmp_dir.display().to_string(), "auto_fix": true }
                }),
            },
        )
        .unwrap();
        let audit_res = r_audit.result.unwrap();
        assert_eq!(audit_res["isError"], json!(false));
        assert!(audit_res["content"][0]["text"].as_str().unwrap().contains("\"healthy\": true"));

        let res_doc = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(48)),
                method: "resources/read".into(),
                params: json!({ "uri": "gta://docs/txd-conventions" }),
            },
        )
        .unwrap();
        assert!(res_doc.error.is_none());

        let pr_tex = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(49)),
                method: "prompts/get".into(),
                params: json!({
                    "name": "create_texture_pack_mod",
                    "arguments": { "mod_name": "grove-cyber", "theme": "Cyberpunk" }
                }),
            },
        )
        .unwrap();
        assert!(pr_tex.error.is_none());

        let ro_cfg = ServerConfig { read_only: true };
        let ro_block = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(50)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_txd_color_grade",
                    "arguments": { "txd_source": txd_str, "grade": { "contrast": 1.2 } }
                }),
            },
        )
        .unwrap();
        assert_eq!(ro_block.result.unwrap()["isError"], json!(true));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn dff_studio_phase3_and_phase4_tools_work_end_to_end() {
        let mut session = EngineSession::default();
        session.allow_direct_write = true;
        let cfg = ServerConfig { read_only: false };

        // 1. Verify all 8 new DFF/COL/Preview tools are registered (>= 83 total)
        let list_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(60)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap();
        let tools = list_resp.result.unwrap()["tools"].as_array().cloned().unwrap();
        assert!(tools.len() >= 83, "expected >= 83 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        for expected in [
            "gta_dff_render_uv_map",
            "gta_dff_render_preview_3d",
            "gta_dff_edit_materials",
            "gta_dff_edit_vertex_colors",
            "gta_dff_transform_geometry",
            "gta_dff_edit_2dfx",
            "gta_dff_export_obj",
            "gta_col_generate_from_dff",
        ] {
            assert!(names.contains(&expected), "missing DFF/COL tool {expected}");
        }

        // 2. Build a synthetic GTA SA DFF on disk
        let tmp_dir = std::env::temp_dir().join(format!(
            "gta_studio_dff_mcp_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let dff_path = tmp_dir.join("test_building.dff");
        let obj_path = tmp_dir.join("test_building.obj");
        let col_path = tmp_dir.join("test_building.col");
        let dff_str = dff_path.display().to_string();

        let ver = rw_core::RwVersion::GTASA_PC.to_raw();
        let mut w = rw_core::stream::RwWriter::new();
        w.write_chunk(rw_core::stream::chunk_id::CLUMP, ver, |cw| {
            cw.write_chunk(rw_core::stream::chunk_id::STRUCT, ver, |sw| {
                sw.write_u32(1);
                sw.write_u32(0);
                sw.write_u32(0);
                Ok(())
            })?;
            cw.write_chunk(rw_core::stream::chunk_id::GEOMETRY_LIST, ver, |glw| {
                glw.write_chunk(rw_core::stream::chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(1);
                    Ok(())
                })?;
                glw.write_chunk(rw_core::stream::chunk_id::GEOMETRY, ver, |gw| {
                    gw.write_chunk(rw_core::stream::chunk_id::STRUCT, ver, |sw| {
                        sw.write_u32(0x02 | 0x04 | 0x08 | (1 << 16));
                        sw.write_u32(1);
                        sw.write_u32(3);
                        sw.write_u32(1);
                        for _ in 0..3 {
                            sw.write_bytes(&[200, 200, 200, 255]);
                        }
                        for f in [0.1f32, 0.1, 0.9, 0.1, 0.5, 0.9] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        for u in [1u16, 0, 0, 2] {
                            sw.write_bytes(&u.to_le_bytes());
                        }
                        for f in [0.0f32, 0.0, 0.0, 2.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        sw.write_u32(1);
                        sw.write_u32(0);
                        for f in [0.0f32, 0.0, 0.0, 2.0, 0.0, 0.0, 1.0, 2.0, 0.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        Ok(())
                    })?;
                    gw.write_chunk(rw_core::stream::chunk_id::MATERIAL_LIST, ver, |mlw| {
                        mlw.write_chunk(rw_core::stream::chunk_id::STRUCT, ver, |sw| {
                            sw.write_u32(1);
                            sw.write_i32(-1);
                            Ok(())
                        })?;
                        mlw.write_chunk(rw_core::stream::chunk_id::MATERIAL, ver, |mw| {
                            mw.write_chunk(rw_core::stream::chunk_id::STRUCT, ver, |sw| {
                                sw.write_u32(0);
                                sw.write_bytes(&[255, 255, 255, 255]);
                                sw.write_u32(0);
                                sw.write_u32(1);
                                for f in [1.0f32, 0.0, 1.0] {
                                    sw.write_bytes(&f.to_le_bytes());
                                }
                                Ok(())
                            })?;
                            mw.write_chunk(rw_core::stream::chunk_id::TEXTURE, ver, |tw| {
                                tw.write_chunk(rw_core::stream::chunk_id::STRUCT, ver, |sw| {
                                    sw.write_u32(0x1106);
                                    Ok(())
                                })?;
                                tw.write_chunk(rw_core::stream::chunk_id::STRING, ver, |sw| {
                                    sw.write_bytes(b"wall_orig\0\0\0");
                                    Ok(())
                                })?;
                                tw.write_chunk(rw_core::stream::chunk_id::STRING, ver, |sw| {
                                    sw.write_bytes(b"\0\0\0\0");
                                    Ok(())
                                })?;
                                Ok(())
                            })?;
                            Ok(())
                        })?;
                        Ok(())
                    })?;
                    Ok(())
                })?;
                Ok(())
            })?;
            Ok(())
        })
        .unwrap();
        std::fs::write(&dff_path, w.into_bytes()).unwrap();

        // 3. UV Map wireframe multimodal render
        let r_uv = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(61)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_dff_render_uv_map",
                    "arguments": { "dff_source": dff_str, "size": 256, "overlay_txd": false }
                }),
            },
        )
        .unwrap();
        let uv_res = r_uv.result.unwrap();
        assert_eq!(uv_res["isError"], json!(false));
        assert!(uv_res["content"].as_array().unwrap().iter().any(|c| c["type"] == json!("image")));

        // 4. Edit materials, vertex colors, geometry, 2DFX
        let r_mat = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(62)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_dff_edit_materials",
                    "arguments": {
                        "dff_source": dff_str,
                        "save_mode": "direct",
                        "patches": [{ "match_texture": "wall_orig", "diffuse_texture": "neon_wall_hd", "reflection_intensity": 0.45 }]
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_mat.result.unwrap()["isError"], json!(false));

        let r_vc = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(63)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_dff_edit_vertex_colors",
                    "arguments": {
                        "dff_source": dff_str,
                        "save_mode": "direct",
                        "spec": { "channel": "both", "generate_night_from_day": true, "night_scale": 0.35 }
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_vc.result.unwrap()["isError"], json!(false));

        let r_tf = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(64)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_dff_transform_geometry",
                    "arguments": {
                        "dff_source": dff_str,
                        "save_mode": "direct",
                        "spec": { "scale": [1.5, 1.5, 1.5], "uv_scale": [2.0, 2.0] }
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_tf.result.unwrap()["isError"], json!(false));

        let r_2d = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(65)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_dff_edit_2dfx",
                    "arguments": {
                        "dff_source": dff_str,
                        "save_mode": "direct",
                        "geometry_index": 0,
                        "add_lights": [{ "position": [0.5, 0.5, 2.0], "color": [0, 255, 255, 255] }]
                    }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_2d.result.unwrap()["isError"], json!(false));

        // 5. Export OBJ & generate COL3 + verify COL3 parses cleanly
        let r_obj = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(66)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_dff_export_obj",
                    "arguments": { "dff_source": dff_str, "output_obj_path": obj_path.display().to_string(), "export_textures": false }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_obj.result.unwrap()["isError"], json!(false));
        assert!(obj_path.is_file());

        let r_col = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(67)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_col_generate_from_dff",
                    "arguments": { "dff_source": dff_str, "save_mode": "direct", "output_path": col_path.display().to_string() }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_col.result.unwrap()["isError"], json!(false));
        assert!(col_path.is_file());

        let r_col_insp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(68)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_col_inspect",
                    "arguments": { "col_source": col_path.display().to_string() }
                }),
            },
        )
        .unwrap();
        assert_eq!(r_col_insp.result.unwrap()["isError"], json!(false));

        // 6. Resource + Prompt + read-only block
        let res_doc = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(69)),
                method: "resources/read".into(),
                params: json!({ "uri": "gta://docs/dff-materials" }),
            },
        )
        .unwrap();
        assert!(res_doc.error.is_none());

        let pr_liv = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(70)),
                method: "prompts/get".into(),
                params: json!({
                    "name": "create_vehicle_livery_mod",
                    "arguments": { "vehicle": "elegy", "design": "Drift JDM", "mod_name": "elegy-drift" }
                }),
            },
        )
        .unwrap();
        assert!(pr_liv.error.is_none());

        let ro_cfg = ServerConfig { read_only: true };
        let ro_block = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(71)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_dff_edit_materials",
                    "arguments": { "dff_source": dff_str, "patches": [] }
                }),
            },
        )
        .unwrap();
        assert_eq!(ro_block.result.unwrap()["isError"], json!(true));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn object_encyclopedia_tools_and_taxonomy_work() {
        let mut session = session_with_synthetic_catalog("encyclopedia");
        let cfg = ServerConfig { read_only: true }; // All encyclopedia tools work in read-only mode!

        let list_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(80)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap();
        let tools = list_resp.result.unwrap()["tools"].as_array().cloned().unwrap();
        assert!(tools.len() >= 88, "expected >= 88 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        for expected in [
            "gta_objects_semantic_search",
            "gta_object_dossier",
            "gta_object_find_placements",
            "gta_world_query_radius",
            "gta_objects_encyclopedia_stats",
        ] {
            assert!(names.contains(&expected), "missing encyclopedia tool {expected}");
        }

        // Test encyclopedia stats
        let stats = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(81)),
                method: "tools/call".into(),
                params: json!({ "name": "gta_objects_encyclopedia_stats", "arguments": {} }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(stats["isError"], json!(false));
        assert!(stats["content"][0]["text"].as_str().unwrap().contains("semantic_categories"));

        // Test semantic search (offline catalog has vehicles/peds/weapons)
        let search = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(82)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_objects_semantic_search",
                    "arguments": { "query": "infernus", "limit": 5 }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(search["isError"], json!(false));
        assert!(search["content"][0]["text"].as_str().unwrap().contains("vehicles_parts"));

        // Test 360 dossier by ID (411 = Infernus)
        let dossier = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(83)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_object_dossier",
                    "arguments": { "identifier": "411", "include_placements": false }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(dossier["isError"], json!(false));
        assert!(dossier["content"][0]["text"].as_str().unwrap().to_ascii_lowercase().contains("infernus"));

        // Test taxonomy resource
        let tax = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(84)),
                method: "resources/read".into(),
                params: json!({ "uri": "gta://objects/taxonomy" }),
            },
        )
        .unwrap();
        assert!(tax.error.is_none());
    }

    #[test]
    fn director_modloader_assets_listing_works_in_read_only_mode() {
        let mut session = EngineSession::default();
        let cfg = ServerConfig { read_only: true };

        let list_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(90)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap();
        let tools = list_resp.result.unwrap()["tools"].as_array().cloned().unwrap();
        assert!(tools.len() >= 89, "expected >= 89 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert!(names.contains(&"gta_director_list_modloader_assets"));

        // Create temporary GTA root with a modloader override
        let tmp_dir = std::env::temp_dir().join(format!(
            "gta_studio_mcp_ml_test_{}",
            std::process::id()
        ));
        let mod_sub = tmp_dir.join("modloader").join("meu-carro").join("models");
        std::fs::create_dir_all(&mod_sub).unwrap();
        std::fs::write(mod_sub.join("infernus.dff"), b"dummy-dff").unwrap();
        std::fs::write(mod_sub.join("infernus.txd"), b"dummy-txd").unwrap();
        write_synthetic_gta_root(&tmp_dir);
        session.open_gta_folder(&tmp_dir).expect("open synthetic GTA folder");

        let ml_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(91)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_list_modloader_assets",
                    "arguments": { "query": "infernus", "kind": "vehicle" }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(ml_resp["isError"], json!(false));
        let text = ml_resp["content"][0]["text"].as_str().unwrap();
        let parsed: Value = serde_json::from_str(text).unwrap();
        assert_eq!(parsed["total_assets"], json!(1));
        assert_eq!(parsed["assets"][0]["model_name"], json!("infernus"));
        assert_eq!(parsed["assets"][0]["mod_folder"], json!("meu-carro"));
        assert_eq!(parsed["assets"][0]["has_dff"], json!(true));
        assert_eq!(parsed["assets"][0]["has_txd"], json!(true));
        assert_eq!(parsed["assets"][0]["kind"], json!("vehicle"));

        // Also test via gta_director_search_assets(category="modloader")
        let sr_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(92)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_search_assets",
                    "arguments": { "category": "modloader", "query": "meu-carro" }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(sr_resp["isError"], json!(false));
        assert!(sr_resp["content"][0]["text"].as_str().unwrap().contains("infernus"));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn txd_artcraft_photocraft_mcp_integration_works_end_to_end() {
        let mut session = EngineSession::default();
        let cfg = ServerConfig { read_only: false };

        // 1. Check all 5 ArtCraft/PhotoCraft tools are registered (>= 94 tools total)
        let list_resp = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(100)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap();
        let tools = list_resp.result.unwrap()["tools"].as_array().cloned().unwrap();
        assert!(tools.len() >= 94, "expected >= 94 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        for expected in [
            "gta_txd_artcraft_status",
            "gta_txd_artcraft_commands",
            "gta_txd_artcraft_edit",
            "gta_txd_artcraft_batch",
            "gta_txd_artcraft_handoff",
        ] {
            assert!(names.contains(&expected), "missing artcraft tool {expected}");
        }

        // 2. Verify resource & prompt
        let res_doc = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(101)),
                method: "resources/read".into(),
                params: json!({ "uri": "gta://docs/artcraft-photocraft" }),
            },
        )
        .unwrap();
        assert!(res_doc.error.is_none());

        let pr = handle_request(
            &mut session,
            &cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(102)),
                method: "prompts/get".into(),
                params: json!({
                    "name": "edit_texture_with_artcraft",
                    "arguments": { "txd_source": "elegy.txd", "goal": "Contraste HD", "mod_name": "elegy-ac" }
                }),
            },
        )
        .unwrap();
        assert!(pr.error.is_none());

        // 3. Status tool works even in read-only mode
        let ro_cfg = ServerConfig { read_only: true };
        let st_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(103)),
                method: "tools/call".into(),
                params: json!({ "name": "gta_txd_artcraft_status", "arguments": {} }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(st_resp["isError"], json!(false));
        let st_json: Value =
            serde_json::from_str(st_resp["content"][0]["text"].as_str().unwrap()).unwrap();

        // 4. Read-only blocks write edit
        let ro_block = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(104)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_txd_artcraft_edit",
                    "arguments": {
                        "txd_source": "dummy.txd",
                        "texture_name": "body",
                        "steps": [{ "id": "image.adjustments.desaturate" }]
                    }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(ro_block["isError"], json!(true));

        // 5. If photocraft-cli is installed on this machine, run a REAL full TXD <-> PhotoCraft MCP roundtrip!
        if st_json["cli_found"] == json!(true) {
            assert_eq!(st_json["mcp_probe"]["connected"], json!(true));

            // Commands discovery
            let cmd_resp = handle_request(
                &mut session,
                &ro_cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(105)),
                    method: "tools/call".into(),
                    params: json!({
                        "name": "gta_txd_artcraft_commands",
                        "arguments": { "filter": "hueSaturation", "limit": 10 }
                    }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(cmd_resp["isError"], json!(false));
            assert!(cmd_resp["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("image.adjustments.hueSaturation"));

            // Create temp GTA root + sample TXD
            let tmp_dir = std::env::temp_dir().join(format!(
                "gta_studio_artcraft_e2e_{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&tmp_dir);
            std::fs::create_dir_all(tmp_dir.join("modloader")).unwrap();
            session.gta_root = Some(tmp_dir.clone());
            session.allow_direct_write = true;

            let src_txd = tmp_dir.join("demo_car.txd");
            let create_res = handle_request(
                &mut session,
                &cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(106)),
                    method: "tools/call".into(),
                    params: json!({
                        "name": "gta_txd_create_from_spec",
                        "arguments": {
                            "txd_name": "demo_car.txd",
                            "save_mode": "direct",
                            "output_path": src_txd.display().to_string(),
                            "textures": [
                                { "name": "paint_body", "width": 128, "height": 128, "fill_color": "#cc2222" },
                                { "name": "trim_detail", "width": 64, "height": 64, "fill_color": "#2266cc" }
                            ]
                        }
                    }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(create_res["isError"], json!(false));

            // Full roundtrip: TXD -> PhotoCraft MCP (hue/sat + brightness/contrast + save .psd) -> ModLoader TXD!
            let psd_out = tmp_dir.join("paint_body_project.psd");
            let edit_res = handle_request(
                &mut session,
                &cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(107)),
                    method: "tools/call".into(),
                    params: json!({
                        "name": "gta_txd_artcraft_edit",
                        "arguments": {
                            "txd_source": src_txd.display().to_string(),
                            "texture_name": "paint_body",
                            "steps": [
                                { "id": "image.adjustments.hueSaturation", "params": { "hue": 120, "saturation": 15, "lightness": 0 } },
                                { "id": "image.adjustments.brightnessContrast", "params": { "brightness": 10, "contrast": 20 } }
                            ],
                            "save_project_path": psd_out.display().to_string(),
                            "save_mode": "modloader",
                            "mod_folder": "artcraft-test"
                        }
                    }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(edit_res["isError"], json!(false), "edit failed: {edit_res}");
            assert_eq!(edit_res["content"][1]["type"], json!("image"));
            assert!(psd_out.is_file(), "expected saved .psd project");
            assert!(tmp_dir.join("modloader").join("artcraft-test").join("demo_car.txd").is_file());

            // Batch edit all textures in demo_car.txd
            let batch_res = handle_request(
                &mut session,
                &cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(108)),
                    method: "tools/call".into(),
                    params: json!({
                        "name": "gta_txd_artcraft_batch",
                        "arguments": {
                            "txd_source": src_txd.display().to_string(),
                            "steps": [{ "id": "image.adjustments.vibrance", "params": { "vibrance": 30, "saturation": 10 } }],
                            "save_mode": "modloader",
                            "mod_folder": "artcraft-batch"
                        }
                    }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(batch_res["isError"], json!(false), "batch failed: {batch_res}");
            assert_eq!(batch_res["content"][1]["type"], json!("image"));

            // Handoff: import the saved .psd directly back into demo_car.txd (auto-converted via photocraft-cli!)
            let imp_res = handle_request(
                &mut session,
                &cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(109)),
                    method: "tools/call".into(),
                    params: json!({
                        "name": "gta_txd_artcraft_handoff",
                        "arguments": {
                            "action": "import",
                            "txd_source": src_txd.display().to_string(),
                            "texture_name": "paint_body",
                            "edited_file_path": psd_out.display().to_string(),
                            "save_mode": "modloader",
                            "mod_folder": "artcraft-psd-import"
                        }
                    }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(imp_res["isError"], json!(false), "psd import failed: {imp_res}");
            assert_eq!(imp_res["content"][1]["type"], json!("image"));
            assert!(imp_res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("\"converted_via_photocraft_cli\": true"));

            let _ = std::fs::remove_dir_all(&tmp_dir);
        }
    }

    #[test]
    fn director_cj_wardrobe_tool_resource_and_shorthand_resolution_work() {
        let mut session = EngineSession::default();
        let ro_cfg = ServerConfig { read_only: true };

        // 1. Check tool count >= 95 and presence of gta_director_cj_wardrobe
        let list_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(110)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap();
        let tools = list_resp.result.unwrap()["tools"].as_array().cloned().unwrap();
        assert!(tools.len() >= 95, "expected >= 95 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert!(names.contains(&"gta_director_cj_wardrobe"));

        // 2. CJ appears in gta_director_search_assets(category="peds", query="cj")
        let ped_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(111)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_search_assets",
                    "arguments": { "category": "peds", "query": "cj" }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(ped_resp["isError"], json!(false));
        assert!(ped_resp["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"supports_cj_wardrobe\": true"));

        // 3. Wardrobe tool works in read-only mode & returns presets, stores directory & taxonomy
        let w_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(112)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_cj_wardrobe",
                    "arguments": { "query": "óculos de sol", "slot": "glasses", "garment_type": "oculos_de_sol" }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(w_resp["isError"], json!(false));
        let w_text = w_resp["content"][0]["text"].as_str().unwrap();
        assert!(w_text.contains("didier_suit"));
        assert!(w_text.contains("stores_directory"));
        assert!(w_text.contains("taxonomy_summary"));

        // 4. Resource gta://director/cj-wardrobe works
        let res_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(113)),
                method: "resources/read".into(),
                params: json!({ "uri": "gta://director/cj-wardrobe" }),
            },
        )
        .unwrap();
        assert!(res_resp.error.is_none());

        // 5. Shorthand cjOutfitPreset + cjOutfit resolution when saving a scene
        let tmp_scene = std::env::temp_dir().join(format!(
            "gta_studio_cj_scene_{}.gtascene.json",
            std::process::id()
        ));
        let rw_cfg = ServerConfig { read_only: false };
        let scene_resp = handle_request(
            &mut session,
            &rw_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(114)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_director_create_scene",
                    "arguments": {
                        "send_live": false,
                        "save_path": tmp_scene.display().to_string(),
                        "scene": {
                            "title": "CJ Wardrobe Test",
                            "actors": [{
                                "id": "cj_1",
                                "name": "CJ",
                                "kind": "ped",
                                "modelName": "cj",
                                "pos": [0.0, 0.0, 10.0],
                                "cjOutfitPreset": "didier_suit",
                                "cjOutfit": { "glasses": null }
                            }]
                        }
                    }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(scene_resp["isError"], json!(false));
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(&tmp_scene).unwrap()).unwrap();
        assert_eq!(saved["actors"][0]["cjOutfit"]["torso"]["txd"], json!("suit1blk"));
        assert_eq!(saved["actors"][0]["cjOutfit"]["torso"]["dff"], json!("suit1"));
        assert_eq!(saved["actors"][0]["cjOutfit"]["glasses"], Value::Null);
        let _ = std::fs::remove_file(&tmp_scene);
    }

    /// Effects tools edit effects.fxp; a direct save is backed up, listed as modified, and
    /// `gta_history_revert` puts the previous file back (in a temporary GTA folder).
    #[test]
    fn fx_direct_save_is_backed_up_and_revertible() {
        use gta_formats::fx_project::{write_fx_project, FxPrim, FxProject, FxSystem};
        let root = std::env::temp_dir().join(format!("gta_mcp_fx_backup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("models")).unwrap();
        let project = FxProject {
            systems: vec![FxSystem {
                version: "109".into(),
                filename: "X:\\fx\\teste.fxs".into(),
                name: "teste_fx".into(),
                length: 1.5,
                prims: vec![FxPrim {
                    name: "fumaca".into(),
                    texture_slots: vec!["cloudmasked".into(), "NULL".into(), "NULL".into(), "NULL".into()],
                    textures: vec!["cloudmasked".into()],
                    ..Default::default()
                }],
                txd_name: "NOTXDSET".into(),
                ..Default::default()
            }],
        };
        let fxp = root.join("models").join("effects.fxp");
        let original_text = write_fx_project(&project);
        std::fs::write(&fxp, &original_text).unwrap();

        let mut session = EngineSession::default();
        session.gta_root = Some(root.clone());
        gta_formats::backup_store::set_active_root(Some(&root));
        let cfg = ServerConfig { read_only: false };
        let mut call = |name: &str, args: Value| -> Value {
            let res = dispatch_tool(&mut session, &cfg, name, &args);
            assert_eq!(res["isError"], json!(false), "{name}: {res}");
            serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap_or(Value::Null)
        };

        let list = call("gta_fx_list_systems", json!({ "query": "teste" }));
        assert_eq!(list["count"], json!(1));
        assert_eq!(list["systems"][0]["textures"], json!(["cloudmasked"]));

        let mut sys = call("gta_fx_get_system", json!({ "name": "teste_fx" }))["system"].clone();
        sys["length"] = json!(3.0);
        call("gta_fx_save_system", json!({ "system": sys, "save_mode": "direct" }));
        assert!(std::fs::read_to_string(&fxp).unwrap().contains("3.0"));

        let hist = call("gta_history_list", json!({ "limit": 5 }));
        let entry = &hist["entries"][0];
        assert_eq!(entry["source"], json!("mcp"));
        assert_eq!(entry["backups"].as_array().map(Vec::len), Some(1));
        let originals = call("gta_backup_list_originals", json!({ "only_modified": true }));
        assert_eq!(originals["modified_count"], json!(1));

        let id = entry["id"].as_str().unwrap().to_string();
        let rev = call("gta_history_revert", json!({ "id": id }));
        assert_eq!(rev["restored"], json!(["effects.fxp"]));
        assert_eq!(std::fs::read_to_string(&fxp).unwrap(), original_text);
        let originals = call("gta_backup_list_originals", json!({ "only_modified": true }));
        assert_eq!(originals["modified_count"], json!(0));
        let hist = call("gta_history_list", json!({ "limit": 5 }));
        assert_eq!(hist["entries"][1]["reverted_by"], hist["entries"][0]["id"]);

        // Read-only servers refuse to revert.
        let ro = ServerConfig { read_only: true };
        let res = dispatch_tool(&mut session, &ro, "gta_history_revert", &json!({ "id": id }));
        assert_eq!(res["isError"], json!(true));

        gta_formats::backup_store::set_active_root(None);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `WRITE_TOOLS` must list exactly the handlers that call `require_write`, and every tool
    /// must carry annotations.
    #[test]
    fn tool_annotations_match_write_handlers() {
        let src = include_str!("handlers.rs");
        let mut current: Option<String> = None;
        let mut writers = std::collections::BTreeSet::new();
        for line in src.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix('"') {
                if let Some(end) = rest.find('"') {
                    let name = &rest[..end];
                    if name.starts_with("gta_") && rest[end..].contains("=>") {
                        current = Some(name.to_string());
                    }
                }
            }
            if t.contains("require_write(") {
                if let Some(c) = &current {
                    writers.insert(c.clone());
                }
            }
        }
        let declared: std::collections::BTreeSet<String> =
            crate::catalog::WRITE_TOOLS.iter().map(|s| s.to_string()).collect();
        assert_eq!(writers, declared, "WRITE_TOOLS fora de sincronia com handlers.rs");

        let list = tools_list_json();
        let names: Vec<&str> = list.iter().filter_map(|t| t["name"].as_str()).collect();
        for w in crate::catalog::WRITE_TOOLS.iter().chain(crate::catalog::DESTRUCTIVE_TOOLS) {
            assert!(names.contains(w), "{w} não está no catálogo");
        }
        for t in &list {
            let a = &t["annotations"];
            assert!(a["title"].as_str().is_some_and(|s| !s.is_empty()), "{t}");
            let ro = a["readOnlyHint"].as_bool().unwrap();
            assert_eq!(ro, !crate::catalog::WRITE_TOOLS.contains(&t["name"].as_str().unwrap()));
            if ro {
                assert_eq!(a["destructiveHint"], json!(false));
            }
        }
    }

    #[test]
    fn director_scene_contract_refuses_with_paths_and_converts_gta_cameras() {
        let mut session = EngineSession::default();
        let cfg = ServerConfig { read_only: false };
        let mut call = |id: i64, args: Value| {
            handle_request(
                &mut session,
                &cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(id)),
                    method: "tools/call".into(),
                    params: json!({ "name": "gta_director_create_scene", "arguments": args }),
                },
            )
            .unwrap()
            .result
            .unwrap()
        };

        // Malformed scene: refused before any save/live send, every error addressed by its JSON path.
        let bad_path = std::env::temp_dir().join(format!("gta_studio_bad_scene_{}.gtascene.json", std::process::id()));
        let _ = std::fs::remove_file(&bad_path);
        let bad = call(
            201,
            json!({
                "send_live": false,
                "save_path": bad_path.display().to_string(),
                "scene": {
                    "title": "bad", "loadedRegions": ["countN2"], "duration": 8,
                    "actors": [{ "id": "cj", "kind": "ped", "modelName": "cj", "pos": [134.0, 1960.0] }],
                    "cameraKeyframes": [{ "time": 0, "pos": [134.0, 21.0, -1966.0], "trackActorId": "ghost" }]
                }
            }),
        );
        assert_eq!(bad["isError"], json!(true));
        let text = bad["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("scene.actors[0].pos"), "{text}");
        assert!(text.contains("scene.cameraKeyframes[0].trackActorId"), "{text}");
        assert!(!bad_path.exists(), "a refused scene must not be saved");

        // Cameras written in GTA coordinates are converted to the viewport space before saving.
        let ok_path = std::env::temp_dir().join(format!("gta_studio_gta_cam_{}.gtascene.json", std::process::id()));
        let ok = call(
            202,
            json!({
                "send_live": false,
                "save_path": ok_path.display().to_string(),
                "scene": {
                    "title": "gta cam", "loadedRegions": ["countN2"], "duration": 6, "cameraSpace": "gta",
                    "actors": [{ "id": "truth", "kind": "ped", "modelName": "truth", "pos": [135.0, 1960.0, 19.5] }],
                    "cameraKeyframes": [{ "time": 0, "pos": [135.0, 1966.0, 21.0], "trackActorId": "truth", "easing": "linear" }]
                }
            }),
        );
        assert_eq!(ok["isError"], json!(false), "{ok}");
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&ok_path).unwrap()).unwrap();
        assert_eq!(saved["cameraKeyframes"][0]["pos"], json!([135.0, 21.0, -1966.0]));
        assert_eq!(saved["actors"][0]["txdName"], json!("truth"));
        assert!(saved.get("cameraSpace").is_none());
        let _ = std::fs::remove_file(&ok_path);
    }

    /// Real path network: needs a GTA SA folder in `GTA_STUDIO_ROOT` (skipped otherwise).
    #[test]
    fn road_network_tools_follow_the_games_paths() {
        let Some(root) = std::env::var("GTA_STUDIO_ROOT").ok().filter(|s| !s.trim().is_empty()) else {
            return;
        };
        let mut session = EngineSession::default();
        session.open_gta_folder(std::path::Path::new(&root)).expect("open GTA_STUDIO_ROOT");
        let cfg = ServerConfig { read_only: false };
        let mut call = |id: i64, name: &str, args: Value| -> Value {
            let r = handle_request(
                &mut session,
                &cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(id)),
                    method: "tools/call".into(),
                    params: json!({ "name": name, "arguments": args }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(r["isError"], json!(false), "{name}: {r}");
            serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap()
        };

        // Area 69 access road: the game's network ends ~70 m north of the gate, on a restricted road.
        let near = call(401, "gta_world_roads_near", json!({ "x": 134.0, "y": 2013.0, "radius": 120 }));
        assert_eq!(near["network"]["areas_loaded"], json!(64));
        assert_eq!(near["network"]["dangling_links"], json!(0));
        assert_eq!(near["nearest"]["link"]["emergency_only"], json!(true));

        // Region ids are case-sensitive in the viewport: 'countn2' is corrected to the catalog's 'countN2'.
        let probe_scene = std::env::temp_dir().join(format!("gta_studio_region_case_{}.gtascene.json", std::process::id()));
        call(
            404,
            "gta_director_create_scene",
            json!({ "send_live": false, "save_path": probe_scene.display().to_string(),
                    "scene": { "title": "r", "loadedRegions": ["countn2"], "duration": 3 } }),
        );
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&probe_scene).unwrap()).unwrap();
        assert_eq!(saved["loadedRegions"], json!(["countN2"]));
        let _ = std::fs::remove_file(&probe_scene);
        assert!(near["dead_ends"].as_array().unwrap().iter().any(|d| (d["pos"][1].as_f64().unwrap() - 2013.1).abs() < 1.0));

        // Desert road -> gate: east along y≈2070, then one right turn south at x≈134.
        let route = call(
            402,
            "gta_world_route",
            json!({ "from": [-100.0, 2069.0], "to": [134.0, 1950.0], "director_keyframes": { "speed_mps": 15 } }),
        );
        let turns = route["turns"].as_array().unwrap();
        assert_eq!(turns.len(), 1, "{turns:?}");
        assert_eq!(turns[0]["direction"], json!("direita"));
        let kfs = route["director_keyframes"]["keyframes"].as_array().unwrap();
        let first = &kfs[0];
        assert!((first["rotZ"].as_f64().unwrap() - 270.0).abs() < 10.0, "starts heading east: {first}");
        // Right-hand lane while heading east = south of the centre line (y≈2063).
        assert!(first["pos"][1].as_f64().unwrap() < 2062.0, "{first}");
        let last = kfs.last().unwrap();
        assert!((last["rotZ"].as_f64().unwrap() - 180.0).abs() < 15.0, "ends heading south: {last}");
        assert!(route["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("fim da via")));

        // Restricting to ordinary-traffic roads must not use any restricted metre.
        let lawful = call(
            403,
            "gta_world_route",
            json!({ "from": "Grove Street", "to": "Unity Station", "allow_emergency_only": false }),
        );
        assert_eq!(lawful["route_features"]["emergency_only_m"], json!(0.0));
        assert_eq!(lawful["route_features"]["wrong_way_segments"], json!(0));
    }

    #[test]
    fn rigging_skeleton_modeling_and_col3_mcp_end_to_end() {
        let mut session = EngineSession::default();
        session.allow_direct_write = true;
        let rw_cfg = ServerConfig { read_only: false };
        let ro_cfg = ServerConfig { read_only: true };

        // 1. Verify all 10 rigging/modeling/conversion/overlay tools are registered (>= 105 total)
        let list_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(200)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap()
        .result
        .unwrap();
        let tools = list_resp["tools"].as_array().unwrap();
        assert!(tools.len() >= 105, "expected >= 105 tools, got {}", tools.len());
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        for expected in [
            "gta_rig_inspect",
            "gta_rig_validate",
            "gta_rig_inspect_external_character",
            "gta_rig_convert_character_skeleton",
            "gta_rig_overlay_skin",
            "gta_rig_edit_skeleton",
            "gta_rig_edit_weights",
            "gta_rig_sculpt_mesh",
            "gta_rig_import_obj_to_dff",
            "gta_rig_embed_col",
        ] {
            assert!(names.contains(&expected), "missing tool {expected}");
        }

        // 2. Verify resource gta://docs/rigging-modeling & prompt rig_and_install_character_mod
        let res = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(201)),
                method: "resources/read".into(),
                params: json!({ "uri": "gta://docs/rigging-modeling" }),
            },
        )
        .unwrap();
        assert!(res.error.is_none());
        let doc_txt = res.result.unwrap()["contents"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(doc_txt.contains("0x1803FFFF"));
        assert!(doc_txt.contains("SKIN_PLG"));

        let pr = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(202)),
                method: "prompts/get".into(),
                params: json!({
                    "name": "rig_and_install_character_mod",
                    "arguments": { "target_model": "smoke", "kind": "ped", "mod_name": "meu-ped" }
                }),
            },
        )
        .unwrap();
        assert!(pr.error.is_none());

        // 3. Compile OBJ -> Game-Ready DFF + standalone COL3 + embedded COL3
        let tmp_dir = std::env::temp_dir().join(format!(
            "gta_studio_rig_mcp_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let obj_path = tmp_dir.join("crate_3d.obj");
        let dff_path = tmp_dir.join("crate_3d.dff");
        let col_path = tmp_dir.join("crate_3d.col");

        let obj_src = "\
v -0.5 0.0 -0.5
v  0.5 0.0 -0.5
v  0.5 0.0  0.5
v -0.5 0.0  0.5
v -0.5 1.0 -0.5
v  0.5 1.0 -0.5
v  0.5 1.0  0.5
v -0.5 1.0  0.5
vt 0.0 0.0
vt 1.0 0.0
vt 1.0 1.0
vt 0.0 1.0
usemtl crate_wood
f 1/1 2/2 3/3 4/4
f 5/1 6/2 7/3 8/4
f 1/1 2/2 6/3 5/4
";
        std::fs::write(&obj_path, obj_src).unwrap();

        let imp = handle_request(
            &mut session,
            &rw_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(203)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_rig_import_obj_to_dff",
                    "arguments": {
                        "obj_path": obj_path.display().to_string(),
                        "model_name": "crate_3d",
                        "target_kind": "object",
                        "input_up_axis": "y",
                        "default_texture": "crate_wood",
                        "center_base_at_origin": true,
                        "embed_col3": true,
                        "generate_standalone_col": true,
                        "save_mode": "direct",
                        "output_path": dff_path.display().to_string()
                    }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(imp["isError"], json!(false), "import failed: {imp}");
        assert!(dff_path.is_file());
        assert!(col_path.is_file());

        // 4. Inspect & Validate in read-only mode
        let insp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(204)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_rig_inspect",
                    "arguments": { "dff_source": dff_path.display().to_string(), "target_kind": "object" }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(insp["isError"], json!(false));
        assert!(insp["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"has_embedded_col\": true"));

        // 5. Add a dummy frame + sculpt vertices + re-embed COL3 + validate game_ready
        let sk = handle_request(
            &mut session,
            &rw_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(205)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_rig_edit_skeleton",
                    "arguments": {
                        "dff_source": dff_path.display().to_string(),
                        "add_frames": [{ "name": "top_attach_dummy", "parent_index": 0, "position": [0.0, 0.0, 1.0] }],
                        "save_mode": "direct",
                        "output_path": dff_path.display().to_string()
                    }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(sk["isError"], json!(false));

        let sc = handle_request(
            &mut session,
            &rw_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(206)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_rig_sculpt_mesh",
                    "arguments": {
                        "dff_source": dff_path.display().to_string(),
                        "ops": [{ "op": "inflate_sphere", "center": [0.0, 0.0, 0.5], "radius": 2.0, "amount": 0.05 }],
                        "regenerate_embedded_col": true,
                        "save_mode": "direct",
                        "output_path": dff_path.display().to_string()
                    }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(sc["isError"], json!(false));

        let val = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(207)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_rig_validate",
                    "arguments": { "dff_source": dff_path.display().to_string(), "target_kind": "object" }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(val["isError"], json!(false));
        assert!(val["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"game_ready\": true"));

        // 6. Read-only mode blocks write rigging tool
        let ro_block = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(208)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_rig_edit_skeleton",
                    "arguments": { "dff_source": dff_path.display().to_string(), "patches": [] }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(ro_block["isError"], json!(true));

        // 7. Inspect external OBJ character in read-only mode
        let ext_insp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(209)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_rig_inspect_external_character",
                    "arguments": { "source": obj_path.display().to_string() }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(ext_insp["isError"], json!(false));
        assert!(ext_insp["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"source_format\": \"obj\""));

        // 8. Read-only blocks gta_rig_overlay_skin & gta_rig_convert_character_skeleton
        for blocked_name in ["gta_rig_convert_character_skeleton", "gta_rig_overlay_skin"] {
            let b = handle_request(
                &mut session,
                &ro_cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(210)),
                    method: "tools/call".into(),
                    params: json!({
                        "name": blocked_name,
                        "arguments": { "source": obj_path.display().to_string(), "base_ped_dff": dff_path.display().to_string(), "skin_source": obj_path.display().to_string(), "model_name": "test" }
                    }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(b["isError"], json!(true), "{blocked_name} should be blocked in read-only");
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn mcp_world_atlas_spatial_ground_and_structures_end_to_end() {
        let mut session = EngineSession::default();
        let ro_cfg = ServerConfig { read_only: true };

        // 1. Verify all 7 new gta_world_* tools, 2 resources & 1 prompt are advertised
        let tools_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(300)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap()
        .result
        .unwrap();
        let tool_names: Vec<&str> = tools_resp["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        for expected in [
            "gta_world_overview",
            "gta_world_resolve_location",
            "gta_world_probe_ground",
            "gta_world_inspect_area",
            "gta_world_find_structures",
            "gta_world_find_clear_spots",
            "gta_world_list_interiors",
        ] {
            assert!(tool_names.contains(&expected), "missing world atlas tool {expected}");
        }

        // 2. Verify resources gta://docs/world-atlas & gta://world/landmarks
        for uri in ["gta://docs/world-atlas", "gta://world/landmarks"] {
            let r = handle_request(
                &mut session,
                &ro_cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(301)),
                    method: "resources/read".into(),
                    params: json!({ "uri": uri }),
                },
            )
            .unwrap();
            assert!(r.error.is_none(), "resource {uri} failed: {:?}", r.error);
        }

        // 3. Verify prompt plan_world_placement_and_scene
        let pr = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(302)),
                method: "prompts/get".into(),
                params: json!({
                    "name": "plan_world_placement_and_scene",
                    "arguments": { "location": "Santa Maria Beach", "mode": "director", "goal": "Cena na praia" }
                }),
            },
        )
        .unwrap();
        assert!(pr.error.is_none(), "prompt failed: {:?}", pr.error);

        // 4. Live end-to-end verification against real GTA SA installation if present on host
        let Some(real_gta) = std::env::var_os("GTA_STUDIO_REAL_GTA").map(std::path::PathBuf::from) else { return; };
        let real_gta = real_gta.as_path();
        if !real_gta.join("data").join("info.zon").is_file() {
            return;
        }
        session.open_gta_folder(real_gta).expect("open real GTA SA");

        let call_json = |s: &mut EngineSession, name: &str, arguments: Value| -> Value {
            let resp = handle_request(
                s,
                &ro_cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(310)),
                    method: "tools/call".into(),
                    params: json!({ "name": name, "arguments": arguments }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(resp["isError"], json!(false), "{name} failed: {}", resp);
            serde_json::from_str(resp["content"][0]["text"].as_str().unwrap()).unwrap()
        };

        // 4a. Overview
        let ov = call_json(&mut session, "gta_world_overview", json!({}));
        assert!(ov["indexed_totals"]["official_zones"].as_u64().unwrap() > 250);
        assert!(ov["indexed_totals"]["total_map_instances"].as_u64().unwrap() > 20_000);
        assert!(ov["indexed_totals"]["interior_entrances_enex"].as_u64().unwrap() > 100);
        assert!(ov["indexed_totals"]["water_polygons"].as_u64().unwrap() > 150);

        // 4b. Forward & reverse location resolution
        let loc_fwd = call_json(
            &mut session,
            "gta_world_resolve_location",
            json!({ "query": "Santa Maria Beach" }),
        );
        assert!(!loc_fwd["landmarks"].as_array().unwrap().is_empty());
        assert_eq!(loc_fwd["top_match_ground_probe"]["ground_found"], json!(true));

        let loc_rev = call_json(
            &mut session,
            "gta_world_resolve_location",
            json!({ "x": 2495.2, "y": -1672.0 }),
        );
        assert_eq!(loc_rev["mode"], json!("reverse_geocode"));
        assert!(
            loc_rev["ground_probe"]["location"]["zone"]
                .as_str()
                .unwrap()
                .to_ascii_lowercase()
                .contains("ganton"),
            "Expected Ganton at Grove Street, got: {}",
            loc_rev["ground_probe"]["location"]
        );

        // 4c. Exact 3D .col raycast ground probing (batch: Grove Street, Santa Maria sand, Ocean water)
        let batch = call_json(
            &mut session,
            "gta_world_probe_ground",
            json!({
                "points": [
                    [2495.2, -1672.0],
                    [318.0, -1886.2],
                    [318.0, -2150.0]
                ]
            }),
        );
        let res = batch["results"].as_array().unwrap();
        assert_eq!(res.len(), 3);
        let grove_z = res[0]["ground_z"].as_f64().unwrap();
        assert!(
            (12.0..=15.0).contains(&grove_z),
            "Grove Street ground_z expected ~13.3m, got {grove_z}"
        );
        let beach_z = res[1]["ground_z"].as_f64().unwrap();
        assert!(
            (0.2..=4.0).contains(&beach_z),
            "Santa Maria Beach sand ground_z expected ~1.6m, got {beach_z}"
        );
        assert_eq!(res[2]["water"]["has_water"], json!(true));
        assert_eq!(res[2]["water"]["water_z"], json!(0.0));

        // 4d. Area inspection with real building bounds & IPL instance_index
        let area = call_json(
            &mut session,
            "gta_world_inspect_area",
            json!({ "location": "Grove Street", "radius": 65.0, "limit": 30 }),
        );
        assert!(area["total_structures_in_radius"].as_u64().unwrap() > 10);
        assert!(!area["interiors_enex_in_area"].as_array().unwrap().is_empty());

        // 4e. Global structure search with min_height_m (skyscrapers in Los Santos!)
        let towers = call_json(
            &mut session,
            "gta_world_find_structures",
            json!({ "city_or_zone": "Los Santos", "min_height_m": 60.0, "limit": 10 }),
        );
        assert!(!towers["structures"].as_array().unwrap().is_empty());

        // 4f. Automatic clear-spot planner on Santa Maria Beach sand (out of water!)
        let spots = call_json(
            &mut session,
            "gta_world_find_clear_spots",
            json!({
                "x": 318.0,
                "y": -1886.2,
                "radius": 25.0,
                "count": 5,
                "min_spacing_m": 2.5,
                "surface_preference": "sand",
                "avoid_water": true
            }),
        );
        assert!(
            spots["found_count"].as_u64().unwrap() >= 3,
            "Expected >=3 clear sand spots on Santa Maria Beach, got {}",
            spots
        );

        // 4g. Interior ENEX + Garages search
        let cluckin = call_json(
            &mut session,
            "gta_world_list_interiors",
            json!({ "query": "cluckin", "include_garages": false }),
        );
        assert!(cluckin["total_enex_matching"].as_u64().unwrap() >= 3);
    }

    #[test]
    fn mcp_audio_encyclopedia_extract_and_mix_end_to_end() {
        let mut session = EngineSession::default();
        let ro_cfg = ServerConfig { read_only: true };
        let rw_cfg = ServerConfig { read_only: false };

        // 1. Verify all 6 new audio & director sound-design tools are registered
        let tools_resp = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(400)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .unwrap()
        .result
        .unwrap();
        let tool_names: Vec<&str> = tools_resp["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        for expected in [
            "gta_audio_search",
            "gta_audio_inspect_bank",
            "gta_audio_list_streams",
            "gta_audio_extract",
            "gta_audio_suggest_for_scene",
            "gta_director_mix_audio",
        ] {
            assert!(tool_names.contains(&expected), "missing audio tool {expected}");
        }

        // 2. Verify resources & prompt
        for uri in ["gta://docs/audio-sound-design", "gta://audio/director-cues"] {
            let r = handle_request(
                &mut session,
                &ro_cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(401)),
                    method: "resources/read".into(),
                    params: json!({ "uri": uri }),
                },
            )
            .unwrap();
            assert!(r.error.is_none(), "resource {uri} failed: {:?}", r.error);
        }

        let pr = handle_request(
            &mut session,
            &ro_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(402)),
                method: "prompts/get".into(),
                params: json!({
                    "name": "sound_design_director_video",
                    "arguments": {
                        "video_path": "C:/Videos/teste.mp4",
                        "scene_description": "Perseguição policial com tiros",
                        "output_path": "C:/Videos/teste_som.mp4"
                    }
                }),
            },
        )
        .unwrap();
        assert!(pr.error.is_none());

        // 3. Semantic search works even offline (curated cues + GENRL/FEET/radios metadata)
        let call_ro = |s: &mut EngineSession, name: &str, arguments: Value| -> Value {
            let resp = handle_request(
                s,
                &ro_cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(410)),
                    method: "tools/call".into(),
                    params: json!({ "name": name, "arguments": arguments }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(resp["isError"], json!(false), "{name} failed: {resp}");
            serde_json::from_str(resp["content"][0]["text"].as_str().unwrap()).unwrap()
        };

        let s_siren = call_ro(&mut session, "gta_audio_search", json!({ "query": "sirene" }));
        assert!(!s_siren["director_cues"].as_array().unwrap().is_empty());

        let s_inf = call_ro(&mut session, "gta_audio_search", json!({ "query": "motor infernus" }));
        assert_eq!(s_inf["vehicle_engine_match"]["accel_bank"], json!(32));

        let sug = call_ro(
            &mut session,
            "gta_audio_suggest_for_scene",
            json!({
                "location": "Santa Maria Beach",
                "vehicles": ["copcarla", "savanna"],
                "weapons": ["ak47"],
                "effects": ["siren", "fire", "explosion_large"],
                "surface_group": "sand",
                "duration_secs": 30.0
            }),
        );
        assert!(sug["ready_tracks_for_mix"].as_array().unwrap().len() >= 6);

        // 4. Read-only blocks write tools gta_audio_extract & gta_director_mix_audio
        for blocked in ["gta_audio_extract", "gta_director_mix_audio"] {
            let b = handle_request(
                &mut session,
                &ro_cfg,
                JsonRpcRequest {
                    jsonrpc: Some("2.0".into()),
                    id: Some(json!(415)),
                    method: "tools/call".into(),
                    params: json!({ "name": blocked, "arguments": {} }),
                },
            )
            .unwrap()
            .result
            .unwrap();
            assert_eq!(b["isError"], json!(true), "{blocked} must be blocked in read-only");
        }

        // 5. Live end-to-end verification against real GTA SA audio files if present
        let Some(real_gta) = std::env::var_os("GTA_STUDIO_REAL_GTA").map(std::path::PathBuf::from) else { return; };
        let real_gta = real_gta.as_path();
        if !real_gta.join("audio").join("CONFIG").join("BankLkup.dat").is_file() {
            return;
        }
        session.open_gta_folder(real_gta).expect("open real GTA SA");

        let b68 = call_ro(
            &mut session,
            "gta_audio_inspect_bank",
            json!({ "archive": "GENRL", "bank": 68 }),
        );
        assert!(b68["total_sounds"].as_u64().unwrap() >= 12);

        let b137 = call_ro(
            &mut session,
            "gta_audio_inspect_bank",
            json!({ "archive": "GENRL", "bank": 137 }),
        );
        assert!(b137["total_sounds"].as_u64().unwrap() >= 70);

        let amb = call_ro(
            &mut session,
            "gta_audio_list_streams",
            json!({ "stream": "AMBIENCE" }),
        );
        assert!(amb["total_tracks"].as_u64().unwrap() >= 20);

        // Extract real siren WAV & Beach Party OGG to temp dir and validate magic bytes!
        let tmp_dir = std::env::temp_dir().join("gta_mcp_audio_test");
        let _ = std::fs::create_dir_all(&tmp_dir);
        let wav_out = tmp_dir.join("sirene.wav");
        let ogg_out = tmp_dir.join("beach_party.ogg");

        let ex_wav = handle_request(
            &mut session,
            &rw_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(420)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_audio_extract",
                    "arguments": {
                        "kind": "sfx",
                        "archive": "GENRL",
                        "bank_or_track": 68,
                        "sound": 11,
                        "output_path": wav_out.display().to_string()
                    }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(ex_wav["isError"], json!(false), "extract WAV failed: {ex_wav}");
        let wav_bytes = std::fs::read(&wav_out).unwrap();
        assert!(wav_bytes.len() > 1024 && &wav_bytes[0..4] == b"RIFF");

        let ex_ogg = handle_request(
            &mut session,
            &rw_cfg,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(421)),
                method: "tools/call".into(),
                params: json!({
                    "name": "gta_audio_extract",
                    "arguments": {
                        "kind": "stream",
                        "archive": "AMBIENCE",
                        "bank_or_track": 6,
                        "output_path": ogg_out.display().to_string()
                    }
                }),
            },
        )
        .unwrap()
        .result
        .unwrap();
        assert_eq!(ex_ogg["isError"], json!(false), "extract OGG failed: {ex_ogg}");
        let ogg_bytes = std::fs::read(&ogg_out).unwrap();
        assert!(ogg_bytes.len() > 4096 && &ogg_bytes[0..4] == b"OggS");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
