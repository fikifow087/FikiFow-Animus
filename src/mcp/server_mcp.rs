use crate::model::{
    bangun_auto_mesh, validasi_nama_unik, DataGambarLayer, NodeHierarki, ParameterAutoMesh,
    ProyekAnimus, TipeNode, TipeInterpolasi, TrackAnimasi,
};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Port TCP server MCP di GUI Animus (indikator "MCP :7420" di toolbar).
const PORT_MCP_GUI: u16 = 7420;

/// Membungkus pesan tool MCP sesuai skema `tools/call` result.
fn hasil_teks(pesan: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": pesan.into() }] })
}

/// Melepas `data_gambar` seluruh subtree (pre-order) untuk sementara.
fn tarik_gambar_sementara(node: &mut NodeHierarki, hasil: &mut Vec<Option<DataGambarLayer>>) {
    hasil.push(node.data_gambar.take());
    for anak in &mut node.daftar_anak {
        tarik_gambar_sementara(anak, hasil);
    }
}

/// Mengembalikan `data_gambar` hasil `tarik_gambar_sementara` (urutan traversal sama).
fn kembalikan_gambar_sementara(
    node: &mut NodeHierarki,
    gambar: &mut [Option<DataGambarLayer>],
    indeks: &mut usize,
) {
    if let Some(slot) = gambar.get_mut(*indeks) {
        node.data_gambar = slot.take();
    }
    *indeks += 1;
    for anak in &mut node.daftar_anak {
        kembalikan_gambar_sementara(anak, gambar, indeks);
    }
}

/// Memproses satu permintaan JSON-RPC 2.0 MCP terhadap `ProyekAnimus`.
/// Mengembalikan `Value::Null` untuk notifikasi (tanpa `id`) yang tidak boleh dibalas.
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

    // Notifikasi MCP (mis. notifications/initialized) tidak memiliki id dan tidak dijawab.
    // Membalasnya akan merusak handshake klien seperti OpenCode.
    if req.get("id").is_none() && metode.starts_with("notifications/") {
        return Value::Null;
    }

    let hasil = match metode {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": {
                "name": "fikifow-animus-mcp",
                "version": "0.1.0"
            },
            "instructions": "FIKIFOW Animus MCP. Tools operate on the live editor at 127.0.0.1:7420 when it is running, otherwise on a local scratch project. Call get_hierarchy first to discover valid layer IDs before mutating them."
        })),
        "ping" => Ok(json!({})),
        "resources/list" => Ok(json!({ "resources": [] })),
        "prompts/list" => Ok(json!({ "prompts": [] })),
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
                },
                {
                    "name": "create_folder",
                    "description": "Create a new Group folder inside the Character root folder.",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "name": { "type": "string" } },
                        "required": ["name"]
                    }
                },
                {
                    "name": "set_layer_visibility",
                    "description": "Show or hide any node by its unique ID.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "target_id": { "type": "string" },
                            "visible": { "type": "boolean" }
                        },
                        "required": ["target_id", "visible"]
                    }
                },
                {
                    "name": "set_folder_open",
                    "description": "Expand or collapse a folder in the Hierarchy.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "target_id": { "type": "string" },
                            "open": { "type": "boolean" }
                        },
                        "required": ["target_id", "open"]
                    }
                },
                {
                    "name": "delete_node",
                    "description": "Delete a node (and its children) from the Hierarchy by ID.",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "target_id": { "type": "string" } },
                        "required": ["target_id"]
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
            // Piksel layer dilepas sementara agar respons hirarki tidak membawa gambar
            // (buffer RGBA bisa puluhan MB per layer) lalu dikembalikan utuh.
            let mut gambar_lepas: Vec<Option<DataGambarLayer>> = Vec::new();
            tarik_gambar_sementara(&mut proyek.folder_character, &mut gambar_lepas);
            let ringkasan = json!({
                "document": proyek.nama_dokumen,
                "canvas": { "width": proyek.lebar_kanvas, "height": proyek.tinggi_kanvas },
                "character": proyek.folder_character,
                "bone": proyek.folder_bone,
                "warp_deformer": proyek.folder_warp_deformer,
            });
            let mut indeks = 0usize;
            kembalikan_gambar_sementara(&mut proyek.folder_character, &mut gambar_lepas, &mut indeks);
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
        "create_folder" => {
            let nama = args
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing name".to_string()))?;
            let id_terpakai = proyek.kumpulkan_semua_id();
            if !validasi_nama_unik(nama, &id_terpakai) {
                return Err((-32602, format!("Folder name '{}' is empty or already used", nama)));
            }
            let mut node = NodeHierarki::buat_node_baru(nama.to_string(), TipeNode::Group);
            // Konsisten dengan import PSD: folder baru mulai tertutup.
            node.terbuka_di_ui = false;
            proyek.folder_character.daftar_anak.insert(0, node);
            Ok(hasil_teks(format!("Created folder '{}' in Character", nama)))
        }
        "set_layer_visibility" => {
            let target = args
                .get("target_id")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing target_id".to_string()))?;
            let visible = args
                .get("visible")
                .and_then(|v| v.as_bool())
                .ok_or((-32602, "Missing visible".to_string()))?;
            let node = proyek
                .cari_node_mut(target)
                .ok_or((-32602, format!("Node '{}' not found", target)))?;
            node.terlihat = visible;
            Ok(hasil_teks(format!(
                "Visibility of '{}' set to {}",
                target, visible
            )))
        }
        "set_folder_open" => {
            let target = args
                .get("target_id")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing target_id".to_string()))?;
            let open = args
                .get("open")
                .and_then(|v| v.as_bool())
                .ok_or((-32602, "Missing open".to_string()))?;
            let node = proyek
                .cari_node_mut(target)
                .ok_or((-32602, format!("Node '{}' not found", target)))?;
            if !matches!(node.tipe, TipeNode::Group | TipeNode::FolderRoot(_)) {
                return Err((-32602, format!("Node '{}' is not a folder", target)));
            }
            node.terbuka_di_ui = open;
            Ok(hasil_teks(format!(
                "Folder '{}' {}",
                target,
                if open { "expanded" } else { "collapsed" }
            )))
        }
        "delete_node" => {
            let target = args
                .get("target_id")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "Missing target_id".to_string()))?;
            proyek.hapus_node_hierarki(target);
            Ok(hasil_teks(format!("Deleted node '{}'", target)))
        }
        _ => Err((-32601, format!("Unknown tool: {}", nama_tool))),
    }
}

/// Meneruskan satu permintaan ke GUI Animus yang sedang berjalan (MCP :7420).
/// Mengembalikan `None` bila GUI tidak aktif atau tidak merespons.
fn teruskan_ke_gui(baris: &str) -> Option<String> {
    let alamat: SocketAddr = format!("127.0.0.1:{}", PORT_MCP_GUI).parse().ok()?;
    let mut aliran = TcpStream::connect_timeout(&alamat, Duration::from_millis(400)).ok()?;
    aliran.set_read_timeout(Some(Duration::from_secs(30))).ok()?;
    aliran.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
    writeln!(aliran, "{}", baris).ok()?;

    let mut pembaca = BufReader::new(aliran);
    let mut respon = String::new();
    if pembaca.read_line(&mut respon).ok()? == 0 {
        return None;
    }
    let respon = respon.trim().to_string();
    if respon.is_empty() {
        None
    } else {
        Some(respon)
    }
}

/// Menjalankan server MCP JSON-RPC 2.0 via stdio (untuk pemanggilan CLI `--mcp`).
/// Permintaan diteruskan ke GUI yang aktif agar tool bekerja pada proyek live;
/// bila GUI belum berjalan, diproses lokal pada proyek sementara.
pub fn jalankan_mcp_stdio(proyek_bersama: Arc<Mutex<ProyekAnimus>>) {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for baris in stdin.lock().lines().map_while(Result::ok) {
        if baris.trim().is_empty() {
            continue;
        }

        if let Some(respon) = teruskan_ke_gui(&baris) {
            let _ = writeln!(stdout, "{}", respon);
            let _ = stdout.flush();
            continue;
        }

        let respon = {
            let mut guard = proyek_bersama.lock().unwrap();
            proses_permintaan_mcp(&mut guard, &baris)
        };
        if !respon.is_null() {
            let _ = writeln!(stdout, "{}", respon);
            let _ = stdout.flush();
        }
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
                        if !respon.is_null() {
                            let _ = writeln!(writer, "{}", respon);
                            let _ = writer.flush();
                        }
                    }
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::proses_permintaan_mcp;
    use crate::model::{NodeHierarki, ProyekAnimus, TipeNode};

    fn proyek_uji() -> ProyekAnimus {
        let mut proyek = ProyekAnimus::baru("MCP Update Test");
        proyek
            .folder_character
            .daftar_anak
            .push(NodeHierarki::buat_node_baru("Body".to_string(), TipeNode::RasterLayer));
        proyek
    }

    #[test]
    fn notifikasi_tanpa_id_tidak_dijawab() {
        let mut proyek = proyek_uji();
        let respon = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        );
        assert!(respon.is_null(), "notifikasi tidak boleh dikirim balasan");
    }

    #[test]
    fn ping_dan_daftar_tool_lengkap() {
        let mut proyek = proyek_uji();
        let ping = proses_permintaan_mcp(&mut proyek, r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
        assert!(ping["result"].is_object());

        let daftar = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        );
        let nama: Vec<&str> = daftar["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        for tool in ["get_hierarchy", "create_folder", "set_layer_visibility", "set_folder_open", "delete_node"] {
            assert!(nama.contains(&tool), "tool {} harus terdaftar", tool);
        }
    }

    #[test]
    fn tool_hierarki_baru_bekerja() {
        let mut proyek = proyek_uji();

        let folder = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"create_folder","arguments":{"name":"Model"}}}"#,
        );
        assert!(folder["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Model"));
        assert!(!proyek.folder_character.daftar_anak[0].terbuka_di_ui);

        let buka = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"set_folder_open","arguments":{"target_id":"Model","open":true}}}"#,
        );
        assert!(buka["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("expanded"));
        assert!(proyek.folder_character.daftar_anak[0].terbuka_di_ui);

        let sembunyi = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"set_layer_visibility","arguments":{"target_id":"Body","visible":false}}}"#,
        );
        assert!(sembunyi["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("false"));
        assert!(!proyek.folder_character.daftar_anak[1].terlihat);

        let hapus = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"delete_node","arguments":{"target_id":"Model"}}}"#,
        );
        assert!(hapus["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Deleted"));
        assert!(!proyek.folder_character.cari_node("Model").is_some());
    }
}
