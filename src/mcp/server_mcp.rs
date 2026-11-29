use crate::model::{
    bangun_auto_mesh, validasi_nama_unik, ParameterAutoMesh, ProyekAnimus, TipeInterpolasi,
    TrackAnimasi,
};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// Memproses satu permintaan JSON-RPC 2.0 MCP terhadap `ProyekAnimus`.
pub fn proses_permintaan_mcp(proyek: &mut ProyekAnimus, baris_json: &str) -> Value {
    let req: Value = match serde_json::from_str(baris_json) {
        Ok(v) => v,
        Err(e) => {
            return json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32700, "message": format!("Parse error: {}", e) }
            });
        }
    };

    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let metode = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    let hasil = match metode {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": {
                "name": "fikifow-animus-mcp",
                "version": "0.1.0"
            }
        })),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "get_hierarchy",
                    "description": "Read the full Hierarchy (Character, Bone, Warp Deformer) and canvas metadata.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "validate_layer_id",
                    "description": "Check if a layer ID is unique and whether it exists in the Character folder.",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "layer_id": { "type": "string" } },
                        "required": ["layer_id"]
                    }
                },
                {
                    "name": "run_auto_mesh",
                    "description": "Generate a polygon Mesh for a Character layer.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "layer_id": { "type": "string" },
                            "outline_density": { "type": "number" },
                            "mesh_density": { "type": "number" },
                            "outline_only": { "type": "boolean" }
                        },
                        "required": ["layer_id"]
                    }
                },
                {
                    "name": "create_bone",
                    "description": "Create a Bone for a target layer with auto-prefix 'B - <LayerName>'.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "target_layer": { "type": "string" },
                            "x": { "type": "number" },
                            "y": { "type": "number" },
                            "length": { "type": "number" }
                        },
                        "required": ["target_layer"]
                    }
                },
                {
                    "name": "create_warp_deformer",
                    "description": "Create a Warp Deformer for a target layer with auto-prefix 'WD - <LayerName>'.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "target_layer": { "type": "string" },
                            "width": { "type": "number" },
                            "height": { "type": "number" }
                        },
                        "required": ["target_layer"]
                    }
                },
                {
                    "name": "add_clipping_mask",
                    "description": "Attach a mask layer ID to a target layer's Clipping Mask list.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "target_layer": { "type": "string" },
                            "mask_layer": { "type": "string" }
                        },
                        "required": ["target_layer", "mask_layer"]
                    }
                },
                {
                    "name": "set_keyframe",
                    "description": "Add or update a keyframe in the Dopesheet.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "target_id": { "type": "string" },
                            "property": { "type": "string" },
                            "frame": { "type": "integer" },
                            "value": { "type": "number" }
                        },
                        "required": ["target_id", "property", "frame", "value"]
                    }
                }
            ]
        })),
        "tools/call" => {
            let nama_tool = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            eksekusi_tool_mcp(proyek, nama_tool, &args)
        }
        _ => Err((-32601, format!("Method not found: {}", metode))),
    };

    match hasil {
        Ok(val) => json!({ "jsonrpc": "2.0", "id": id, "result": val }),
        Err((kode, pesan)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": kode, "message": pesan }
        }),
    }
}

fn eksekusi_tool_mcp(
    proyek: &mut ProyekAnimus,
    nama_tool: &str,
    args: &Value,
) -> Result<Value, (i32, String)> {
    match nama_tool {
        "get_hierarchy" => {
            let ringkasan = json!({
                "document": proyek.nama_dokumen,
                "canvas": { "width": proyek.lebar_kanvas, "height": proyek.tinggi_kanvas },
                "character": proyek.folder_character,
                "bone": proyek.folder_bone,
                "warp_deformer": proyek.folder_warp_deformer,
            });
            Ok(json!({ "content": [{ "type": "text", "text": ringkasan.to_string() }] }))
        }
        "validate_layer_id" => {
            let id_layer = args
                .get("layer_id")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing layer_id".to_string()))?;
            let id_terpakai = proyek.kumpulkan_semua_id();
            let unik = validasi_nama_unik(id_layer, &id_terpakai);
            let ada_di_character = proyek.apakah_layer_ada_di_character(id_layer);
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": json!({
                        "layer_id": id_layer,
                        "is_unique_available": unik,
                        "exists_in_character": ada_di_character
                    }).to_string()
                }]
            }))
        }
        "run_auto_mesh" => {
            let id_layer = args
                .get("layer_id")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing layer_id".to_string()))?;
            let node = proyek
                .folder_character
                .cari_node(id_layer)
                .ok_or((-32602, format!("Layer '{}' not found in Character", id_layer)))?;
            let (lebar, tinggi) = node
                .data_gambar
                .as_ref()
                .map(|g| (g.lebar as f32, g.tinggi as f32))
                .unwrap_or((180.0, 180.0));
            let mut param = ParameterAutoMesh::default();
            if let Some(od) = args.get("outline_density").and_then(|v| v.as_f64()) {
                param.outline_density = od as f32;
            }
            if let Some(md) = args.get("mesh_density").and_then(|v| v.as_f64()) {
                param.mesh_density = md as f32;
            }
            if let Some(oo) = args.get("outline_only").and_then(|v| v.as_bool()) {
                param.outline_only = oo;
            }
            let mesh = bangun_auto_mesh(id_layer, lebar, tinggi, &param);
            let pts = mesh.jumlah_titik();
            let tris = mesh.jumlah_segitiga();
            proyek.peta_mesh.insert(id_layer.to_string(), mesh);
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": format!("Mesh generated for '{}': {} points, {} triangles", id_layer, pts, tris)
                }]
            }))
        }
        "create_bone" => {
            let target = args
                .get("target_layer")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing target_layer".to_string()))?;
            let x = args.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let y = args.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let len = args.get("length").and_then(|v| v.as_f64()).unwrap_or(80.0) as f32;
            let id_bone = proyek.tambah_bone_untuk_layer(target, [x, y], len);
            Ok(json!({
                "content": [{ "type": "text", "text": format!("Created Bone '{}'", id_bone) }]
            }))
        }
        "create_warp_deformer" => {
            let target = args
                .get("target_layer")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing target_layer".to_string()))?;
            let w = args.get("width").and_then(|v| v.as_f64()).unwrap_or(200.0) as f32;
            let h = args.get("height").and_then(|v| v.as_f64()).unwrap_or(200.0) as f32;
            let id_wd = proyek.tambah_warp_deformer_untuk_layer(target, [0.0, 0.0], w, h);
            Ok(json!({
                "content": [{ "type": "text", "text": format!("Created Warp Deformer '{}'", id_wd) }]
            }))
        }
        "add_clipping_mask" => {
            let target = args
                .get("target_layer")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing target_layer".to_string()))?;
            let mask = args
                .get("mask_layer")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing mask_layer".to_string()))?;
            let node = proyek
                .folder_character
                .cari_node_mut(target)
                .ok_or((-32602, format!("Layer '{}' not found", target)))?;
            if !node.daftar_clipping_mask.contains(&mask.to_string()) {
                node.daftar_clipping_mask.push(mask.to_string());
            }
            Ok(json!({
                "content": [{ "type": "text", "text": format!("Added mask '{}' to '{}'", mask, target) }]
            }))
        }
        "set_keyframe" => {
            let target = args
                .get("target_id")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing target_id".to_string()))?;
            let prop = args
                .get("property")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing property".to_string()))?;
            let frame = args.get("frame").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let value = args.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;

            if let Some(track) = proyek
                .dopesheet
                .daftar_track
                .iter_mut()
                .find(|t| t.id_target == target && t.nama_properti == prop)
            {
                track.tambah_atau_perbarui_keyframe(frame, value, TipeInterpolasi::Linear);
            } else {
                let mut track = TrackAnimasi {
                    id_target: target.to_string(),
                    nama_properti: prop.to_string(),
                    daftar_keyframe: Vec::new(),
                };
                track.tambah_atau_perbarui_keyframe(frame, value, TipeInterpolasi::Linear);
                proyek.dopesheet.daftar_track.push(track);
            }
            Ok(json!({
                "content": [{ "type": "text", "text": format!("Keyframe set: {}.{} @ frame {} = {}", target, prop, frame, value) }]
            }))
        }
        _ => Err((-32601, format!("Unknown tool: {}", nama_tool))),
    }
}

/// Menjalankan server MCP JSON-RPC 2.0 via stdio (untuk pemanggilan CLI `--mcp`).
pub fn jalankan_mcp_stdio(proyek_bersama: Arc<Mutex<ProyekAnimus>>) {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for baris in stdin.lock().lines().map_while(Result::ok) {
        if baris.trim().is_empty() {
            continue;
        }
        let respon = {
            let mut guard = proyek_bersama.lock().unwrap();
            proses_permintaan_mcp(&mut guard, &baris)
        };
        let _ = writeln!(stdout, "{}", respon);
        let _ = stdout.flush();
    }
}

/// Menjalankan server MCP TCP latar belakang agar agen AI eksternal dapat terhubung ke UI yang sedang berjalan.
pub fn mulai_listener_mcp_tcp(proyek_bersama: Arc<Mutex<ProyekAnimus>>, port: u16) {
    std::thread::spawn(move || {
        let alamat = format!("127.0.0.1:{}", port);
        if let Ok(listener) = TcpListener::bind(&alamat) {
            for aliran in listener.incoming().flatten() {
                let proyek_klon = Arc::clone(&proyek_bersama);
                std::thread::spawn(move || {
                    let reader = BufReader::new(&aliran);
                    let mut writer = &aliran;
                    for baris in reader.lines().map_while(Result::ok) {
                        if baris.trim().is_empty() {
                            continue;
                        }
                        let respon = {
                            let mut guard = proyek_klon.lock().unwrap();
                            proses_permintaan_mcp(&mut guard, &baris)
                        };
                        let _ = writeln!(writer, "{}", respon);
                        let _ = writer.flush();
                    }
                });
            }
        }
    });
}
