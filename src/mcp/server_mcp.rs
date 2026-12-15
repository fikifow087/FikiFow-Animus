use crate::mcp::jembatan::{HasilTangkap, JembatanMcp, ModeTangkapan};
use crate::model::kompresi_gambar::ke_base64;
use crate::model::{
    bangun_auto_mesh, batas_dunia_kanvas, validasi_nama_unik, DataGambarLayer, NodeHierarki,
    ParameterAutoMesh, ProyekAnimus, TipeNode, TipeInterpolasi, TrackAnimasi,
};
use crate::preferensi::{muat_pengaturan, simpan_pengaturan, PengaturanAplikasi};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Port TCP bawaan server MCP di GUI Animus (indikator "MCP :7420" di toolbar).
/// Dipakai sebagai fallback bila `settings.json` tidak ditemukan; nilai aktifnya
/// dibaca dari Preferences lewat [`port_mcp_terdeteksi`].
const PORT_MCP_GUI: u16 = 7420;

/// Akar kandidat yang mungkin menyimpan `Preferences/settings.json`.
///
/// GUI memakai `current_dir` saat startup, sedangkan proses stdio `--mcp`
/// yang di-launch OpenCode berjalan dengan `cwd` root proyek — keduanya bisa
/// berbeda (mis. GUI dari `target/debug/*.exe` menulis ke
/// `target/debug/Preferences`). Karena itu MCP memeriksa beberapa kandidat:
/// `cwd`, folder exe, dan dua level di atas folder exe (root proyek untuk
/// layout `target/{debug,release}`).
fn kandidat_akar_preferensi() -> Vec<PathBuf> {
    let mut hasil: Vec<PathBuf> = Vec::new();
    let mut tambah = |p: PathBuf| {
        let kunci = p.to_string_lossy().to_ascii_lowercase();
        if !hasil
            .iter()
            .any(|x| x.to_string_lossy().to_ascii_lowercase() == kunci)
        {
            hasil.push(p);
        }
    };
    if let Ok(cd) = std::env::current_dir() {
        tambah(cd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            tambah(dir.to_path_buf());
            tambah(dir.join("..").join(".."));
            tambah(dir.join(".."));
        }
    }
    hasil
}

/// Berkas `settings.json` kandidat yang benar-benar ada, terbaru lebih dulu.
fn berkas_settings_kandidat() -> Vec<PathBuf> {
    let mut berkas: Vec<(SystemTime, PathBuf)> = kandidat_akar_preferensi()
        .iter()
        .map(|akar| akar.join("Preferences").join("settings.json"))
        .filter(|p| p.exists())
        .filter_map(|p| {
            let m = std::fs::metadata(&p).and_then(|m| m.modified()).ok()?;
            Some((m, p))
        })
        .collect();
    berkas.sort_by(|a, b| b.0.cmp(&a.0));
    berkas.into_iter().map(|(_, p)| p).collect()
}

/// Pengaturan dari berkas settings kandidat yang paling baru diubah.
/// Bila tidak ada berkas sama sekali, akar adalah `current_dir` dengan nilai bawaan.
fn pengaturan_terbaru_mcp() -> (PathBuf, PengaturanAplikasi) {
    if let Some(berkas) = berkas_settings_kandidat().first() {
        if let Some(akar) = berkas
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
        {
            return (akar.clone(), muat_pengaturan(&akar));
        }
    }
    let akar = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let p = muat_pengaturan(&akar);
    (akar, p)
}

/// Gabungan daftar recent Rig dari seluruh kandidat settings (terbaru lebih
/// dulu, tanpa duplikat) — sumber yang sama dengan menu `Load Recent Rig` GUI.
fn daftar_rig_terbaru_tergabung() -> Vec<String> {
    let mut hasil: Vec<String> = Vec::new();
    for berkas in berkas_settings_kandidat() {
        if let Some(akar) = berkas.parent().and_then(|p| p.parent()) {
            for jalur in muat_pengaturan(akar).recent_rig_files {
                if !hasil.contains(&jalur) {
                    hasil.push(jalur);
                }
            }
        }
    }
    hasil
}

/// Catat Rig ke settings terbaru (dipakai mode stdio tanpa GUI; mode GUI
/// menyerahkannya ke loop utama lewat `JembatanMcp`).
fn catat_rig_terbaru_ke_settings(jalur: &Path) {
    let (akar, mut pengaturan) = pengaturan_terbaru_mcp();
    pengaturan.catat_rig_terbaru(jalur);
    let _ = simpan_pengaturan(&akar, &pengaturan);
}

/// Port TCP GUI yang terdeteksi dari settings terbaru (fallback 7420).
fn port_mcp_terdeteksi() -> u16 {
    pengaturan_terbaru_mcp().1.port_mcp
}

/// Proyek dianggap kosong bila belum ada layer/bone/mesh sama sekali
/// (folder root Character/Bone/Warp selalu ada sejak proyek dibuat).
fn proyek_kosong(proyek: &ProyekAnimus) -> bool {
    proyek.folder_character.daftar_anak.is_empty()
        && proyek.daftar_bone.is_empty()
        && proyek.peta_mesh.is_empty()
        && proyek.daftar_warp_deformer.is_empty()
}

/// Kumpulkan ID semua node Raster Layer di subtree Character.
fn kumpulkan_id_raster(node: &NodeHierarki, out: &mut Vec<String>) {
    if node.data_gambar.is_some() {
        out.push(node.id_unik.clone());
    }
    for anak in &node.daftar_anak {
        kumpulkan_id_raster(anak, out);
    }
}

/// Hitung seluruh node dalam satu subtree Hierarchy.
fn hitung_node(node: &NodeHierarki) -> usize {
    1 + node.daftar_anak.iter().map(hitung_node).sum::<usize>()
}

/// Ringkasan kondisi proyek saat ini untuk tool `get_project_summary` dan
/// hasil `open_rig`, supaya AI bisa memutuskan proyek mana yang cocok.
fn ringkasan_proyek_json(proyek: &ProyekAnimus, live_gui: bool) -> Value {
    let mut layer_ids = Vec::new();
    kumpulkan_id_raster(&proyek.folder_character, &mut layer_ids);
    json!({
        "document": proyek.nama_dokumen,
        "canvas": { "width": proyek.lebar_kanvas, "height": proyek.tinggi_kanvas },
        "live_gui": live_gui,
        "is_empty_project": proyek_kosong(proyek),
        "counts": {
            "character_nodes": hitung_node(&proyek.folder_character),
            "raster_layers": layer_ids.len(),
            "bones": proyek.daftar_bone.len(),
            "meshes": proyek.peta_mesh.len(),
            "warp_deformers": proyek.daftar_warp_deformer.len(),
            "spline_deformers": proyek.daftar_spline_deformer.len(),
        },
        "layer_ids": layer_ids,
        "bone_ids": proyek.daftar_bone.iter().map(|b| b.id_unik.clone()).collect::<Vec<_>>(),
        "recent_rigs": daftar_rig_terbaru_tergabung()
            .iter()
            .map(|p| json!({ "path": p, "exists": Path::new(p).exists() }))
            .collect::<Vec<_>>(),
    })
}

/// Metadata satu file Rig untuk `list_recent_rigs` (ringan; detail membaca
/// nama dokumen, ukuran kanvas, dan jumlah layer/bone dari JSON file).
fn metadata_rig_terbaru(jalur_teks: &str, indeks: usize, detail: bool) -> Value {
    let jalur = Path::new(jalur_teks);
    let mut entri = json!({
        "index": indeks,
        "path": jalur_teks,
        "file_name": jalur.file_name().map(|n| n.to_string_lossy().to_string()),
        "exists": jalur.exists(),
    });
    if let Ok(meta) = std::fs::metadata(jalur) {
        entri["size_bytes"] = json!(meta.len());
        if let Ok(m) = meta.modified() {
            if let Ok(d) = m.duration_since(UNIX_EPOCH) {
                entri["modified_unix_seconds"] = json!(d.as_secs());
            }
        }
    }
    if detail {
        if let Ok(isi) = std::fs::read_to_string(jalur) {
            if let Ok(v) = serde_json::from_str::<Value>(&isi) {
                entri["document"] = v.get("nama_dokumen").cloned().unwrap_or(Value::Null);
                entri["canvas"] = json!({
                    "width": v.get("lebar_kanvas").cloned().unwrap_or(Value::Null),
                    "height": v.get("tinggi_kanvas").cloned().unwrap_or(Value::Null),
                });
                entri["bone_count"] = json!(v
                    .get("daftar_bone")
                    .and_then(|x| x.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0));
                entri["warp_deformer_count"] = json!(v
                    .get("daftar_warp_deformer")
                    .and_then(|x| x.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0));
                fn hitung_node_json(node: &Value, sebagai_layer: bool) -> usize {
                    let diri = if sebagai_layer {
                        node.get("data_gambar")
                            .map(|g| !g.is_null())
                            .unwrap_or(false) as usize
                    } else {
                        1
                    };
                    diri + node
                        .get("daftar_anak")
                        .and_then(|a| a.as_array())
                        .map(|arr| arr.iter().map(|c| hitung_node_json(c, sebagai_layer)).sum::<usize>())
                        .unwrap_or(0)
                }
                if let Some(root) = v.get("folder_character") {
                    entri["raster_layer_count"] = json!(hitung_node_json(root, true));
                }
            }
        }
    }
    entri
}

/// Selesaikan path tujuan `open_rig` dari `path` / `recent_index` / `file_name`.
fn path_open_rig(args: &Value) -> Result<PathBuf, (i32, String)> {
    if let Some(p) = args.get("path").and_then(|v| v.as_str()) {
        if !p.trim().is_empty() {
            return Ok(PathBuf::from(p));
        }
    }
    let recent = daftar_rig_terbaru_tergabung();
    if let Some(i) = args.get("recent_index").and_then(|v| v.as_u64()) {
        return recent
            .get(i as usize)
            .map(PathBuf::from)
            .ok_or_else(|| {
                (
                    -32602,
                    format!(
                        "recent_index {} out of range ({} recent rig(s) available)",
                        i,
                        recent.len()
                    ),
                )
            });
    }
    if let Some(nama) = args.get("file_name").and_then(|v| v.as_str()) {
        if let Some(t) = recent.iter().find(|p| {
            Path::new(p)
                .file_name()
                .map(|n| n.to_string_lossy() == *nama)
                .unwrap_or(false)
                || p.ends_with(nama)
        }) {
            return Ok(PathBuf::from(t));
        }
        return Err((
            -32602,
            format!("No recent rig matching file_name '{}'", nama),
        ));
    }
    Err((
        -32602,
        "open_rig needs one of: path, recent_index, file_name (see list_recent_rigs)".to_string(),
    ))
}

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

/// Memproses satu permintaan JSON-RPC 2.0 MCP terhadap `ProyekAnimus` tanpa jembatan GUI
/// (dipakai mode stdio & unit test: tangkapan layar tidak tersedia).
/// Mengembalikan `Value::Null` untuk notifikasi (tanpa `id`) yang tidak boleh dibalas.
pub fn proses_permintaan_mcp(proyek: &mut ProyekAnimus, baris_json: &str) -> Value {
    proses_permintaan_mcp_dengan_jembatan(proyek, baris_json, None)
}

/// Seperti [`proses_permintaan_mcp`], tetapi dapat membaca camera/kursor Viewport
/// dan meminta tangkapan layar lewat `jembatan` (saat GUI Animus aktif).
pub fn proses_permintaan_mcp_dengan_jembatan(
    proyek: &mut ProyekAnimus,
    baris_json: &str,
    jembatan: Option<&JembatanMcp>,
) -> Value {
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
            "instructions": "FIKIFOW Animus MCP. Tools operate on the live editor (127.0.0.1, port from Preferences, default 7420) when it is running, otherwise on a local scratch project. Workflow: call get_project_summary first — if is_empty_project is true or the project lacks what you need, call list_recent_rigs (detail:true to inspect contents) and open_rig to load a recent project (open_rig refuses to replace a non-empty project unless force:true). Call get_hierarchy to discover valid layer IDs before mutating them."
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
                    "name": "get_project_summary",
                    "description": "Summary of the currently open project: document name, canvas, whether it is empty (is_empty_project), counts of layers/bones/meshes/deformers, layer & bone IDs, and recent rig files. Call this first; if the project is empty or does not contain what you need, use list_recent_rigs + open_rig.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "list_recent_rigs",
                    "description": "List .animus_rig files from File > Load Recent Rig (merged from all Preferences/settings.json candidates). Each entry has index, path, exists, size and modified time. Set detail:true to also parse document name, canvas size, layer/bone counts from each file. Use this to find a recent project that contains what you need before opening it.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "detail": { "type": "boolean", "description": "Parse each rig file's document/canvas/layer/bone counts" }
                        },
                        "required": []
                    }
                },
                {
                    "name": "open_rig",
                    "description": "Open a .animus_rig file into the live editor (or the MCP scratch project when the GUI is closed). Accepts path, recent_index, or file_name (see list_recent_rigs). SAFETY: refuses to replace a non-empty project unless force:true is passed — check get_project_summary first. On success the GUI resets its texture cache and switches its active file to the opened rig.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "path": { "type": "string", "description": "Full or relative path to a .animus_rig file" },
                            "recent_index": { "type": "integer", "description": "Index from list_recent_rigs" },
                            "file_name": { "type": "string", "description": "File name to match against recent rigs, e.g. 'Mouth Animus.animus_rig'" },
                            "force": { "type": "boolean", "description": "Allow replacing a non-empty current project (its unsaved in-memory changes are discarded; files on disk are untouched)" }
                        },
                        "required": []
                    }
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
                },
                {
                    "name": "get_canvas_info",
                    "description": "Structured spatial data: canvas size, world bounds, camera, live cursor position, and world positions/bounding boxes of visible layers, Bones, Spline Pins and Warp Deformers. Call this before placing Bones, Spline Pins or Warp Deformers instead of guessing coordinates.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "get_viewport_state",
                    "description": "Live Viewport camera and cursor state (zoom, pan, canvas rect on screen, cursor in world/pixel/UV coordinates). Returns available:false when the Animus GUI is not running.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "capture_viewport",
                    "description": "Capture a PNG of the running Animus editor. mode 'full_window' captures the whole window (Hierarchy, Viewport, Inspector, Toolbar); mode 'canvas_only' captures only the visible canvas content and returns a pixel-to-world mapping so rig placements are exact. Canvas coordinates use world space with (0,0) at the canvas center; 'pixel' coordinates use the canvas top-left origin (0..width, 0..height).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "mode": {
                                "type": "string",
                                "enum": ["full_window", "canvas_only"],
                                "default": "full_window",
                                "description": "full_window = entire editor UI, canvas_only = canvas content only with coordinate mapping"
                            }
                        },
                        "required": []
                    }
                }
            ]
        })),
        "tools/call" => {
            let nama_tool = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            eksekusi_tool_mcp(proyek, nama_tool, &args, jembatan)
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
    jembatan: Option<&JembatanMcp>,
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
        "get_project_summary" => Ok(hasil_teks(
            ringkasan_proyek_json(proyek, jembatan.is_some()).to_string(),
        )),
        "list_recent_rigs" => {
            let detail = args.get("detail").and_then(|v| v.as_bool()).unwrap_or(false);
            let entri: Vec<Value> = daftar_rig_terbaru_tergabung()
                .iter()
                .enumerate()
                .take(PengaturanAplikasi::BATAS_RIG_TERBARU)
                .map(|(i, p)| metadata_rig_terbaru(p, i, detail))
                .collect();
            Ok(hasil_teks(
                json!({ "recent_rigs": entri, "count": entri.len() }).to_string(),
            ))
        }
        "open_rig" => {
            let jalur = path_open_rig(args)?;
            if !jalur.exists() {
                return Err((
                    -32602,
                    format!("Rig file not found: {}", jalur.display()),
                ));
            }
            if let Some(ext) = jalur.extension() {
                if !ext.eq_ignore_ascii_case("animus_rig") {
                    return Err((
                        -32602,
                        format!("Not an .animus_rig file: {}", jalur.display()),
                    ));
                }
            }
            let sebelumnya_kosong = proyek_kosong(proyek);
            let dokumen_sebelumnya = proyek.nama_dokumen.clone();
            let paksa = args.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
            if !sebelumnya_kosong && !paksa {
                let mut ring = ringkasan_proyek_json(proyek, jembatan.is_some());
                return Err((
                    -32000,
                    format!(
                        "Refusing to replace non-empty project '{}' with '{}'. Call get_project_summary/list_recent_rigs first, and pass force:true only if discarding the current in-memory project is intended. Current summary: {}",
                        dokumen_sebelumnya,
                        jalur.display(),
                        ring
                    ),
                ));
            }
            proyek
                .muat_rig_dari_file(&jalur)
                .map_err(|e| (-32000, format!("Failed to open rig '{}': {}", jalur.display(), e)))?;
            match jembatan {
                Some(j) => j.tandai_rig_dimuat_mcp(jalur.clone()),
                None => catat_rig_terbaru_ke_settings(&jalur),
            }
            let mut ring = ringkasan_proyek_json(proyek, jembatan.is_some());
            ring["opened_path"] = json!(jalur.to_string_lossy());
            ring["previous_document"] = json!(dokumen_sebelumnya);
            ring["previous_project_discarded"] = json!(!sebelumnya_kosong);
            Ok(hasil_teks(ring.to_string()))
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
        "get_canvas_info" => Ok(hasil_teks(info_spasial_kanvas(proyek, jembatan).to_string())),
        "get_viewport_state" => Ok(hasil_teks(info_state_viewport(jembatan).to_string())),
        "capture_viewport" => jalankan_tangkapan_viewport(jembatan, args),
        _ => Err((-32601, format!("Unknown tool: {}", nama_tool))),
    }
}

/// Membaca nama mode tangkapan dari argumen tool (default `full_window`).
fn mode_dari_args(args: &Value) -> Result<ModeTangkapan, (i32, String)> {
    let nama = args
        .get("mode")
        .and_then(|v| v.as_str())
        .unwrap_or("full_window");
    ModeTangkapan::dari_nama(nama).ok_or((
        -32602,
        format!(
            "Unknown capture mode '{}'. Use 'full_window' or 'canvas_only'.",
            nama
        ),
    ))
}

/// Menjalankan `capture_viewport` (membutuhkan GUI Animus yang sedang berjalan).
fn jalankan_tangkapan_viewport(
    jembatan: Option<&JembatanMcp>,
    args: &Value,
) -> Result<Value, (i32, String)> {
    let mode = mode_dari_args(args)?;
    let jembatan = jembatan.ok_or((
        -32000,
        "Screenshots require the running Animus GUI (MCP :7420). Start the editor and retry."
            .to_string(),
    ))?;
    let hasil = jembatan.tangkap(mode).map_err(|e| (-32000, e))?;
    Ok(respons_tangkapan(hasil))
}

/// Menyusun respons MCP: metadata spasial (teks JSON) + gambar PNG (Base64).
fn respons_tangkapan(hasil: HasilTangkap) -> Value {
    let mode = hasil.mode;
    let jalur_file = simpan_png_sementara(&hasil.png).ok();
    // Metadata pemetaan + titik kalibrasi siap pakai (piksel gambar ↔ dunia).
    let canvas_to_world = match hasil.pemetaan {
        Some(p) => {
            let mut v = serde_json::to_value(p).unwrap_or(Value::Null);
            v["canvas_center_in_image_pixels"] = json!(p.dunia_ke_piksel_gambar([0.0, 0.0]));
            v["image_origin_in_canvas_pixels"] = json!(p.piksel_gambar_ke_piksel_kanvas([0.0, 0.0]));
            v["world_at_image_center"] = json!(p.piksel_gambar_ke_dunia([
                p.lebar_gambar as f32 * 0.5,
                p.tinggi_gambar as f32 * 0.5,
            ]));
            v
        }
        None => Value::Null,
    };
    let meta = json!({
        "mode": mode.nama(),
        "image": {
            "width": hasil.lebar_gambar,
            "height": hasil.tinggi_gambar,
            "mime_type": "image/png",
            "pixels_per_point": hasil.pixels_per_point,
            "source_origin_px": [hasil.piksel_asal[0], hasil.piksel_asal[1]],
            "file_path": jalur_file,
        },
        "viewport_rect_on_screen_points": rect_json(hasil.rect_kerja),
        "canvas_rect_on_screen_points": rect_json(hasil.rect_kanvas),
        "canvas_to_world": canvas_to_world,
        "notes": [
            "world (0,0) is the canvas center; canvas pixel (0,0) is the canvas top-left",
            "For canvas_only, world = asal_dunia + image_pixel / skala_piksel_per_unit",
            "For full_window, image_pixel = screen_point * pixels_per_point",
        ],
    });
    json!({
        "content": [
            { "type": "text", "text": meta.to_string() },
            { "type": "image", "data": ke_base64(&hasil.png), "mimeType": "image/png" }
        ]
    })
}

/// Menyimpan PNG tangkapan ke folder sementara agar agen MCP bisa membacanya dari disk.
fn simpan_png_sementara(png: &[u8]) -> Result<String, String> {
    let direktori = std::env::temp_dir().join("fikifow_animus_mcp");
    std::fs::create_dir_all(&direktori)
        .map_err(|e| format!("Failed to create capture folder: {e}"))?;
    let nama = format!(
        "animus_capture_{}.png",
        chrono::Local::now().format("%Y%m%d_%H%M%S_%3f")
    );
    let jalur = direktori.join(nama);
    std::fs::write(&jalur, png).map_err(|e| format!("Failed to write capture PNG: {e}"))?;
    Ok(jalur.to_string_lossy().to_string())
}

fn rect_json(rect: egui::Rect) -> Value {
    json!({
        "x": rect.min.x,
        "y": rect.min.y,
        "width": rect.width(),
        "height": rect.height(),
    })
}

/// Info kanvas, camera, kursor, dan seluruh posisi rig untuk penempatan presisi.
fn info_spasial_kanvas(proyek: &ProyekAnimus, jembatan: Option<&JembatanMcp>) -> Value {
    let (min_x, max_x, min_y, max_y) =
        batas_dunia_kanvas(proyek.lebar_kanvas, proyek.tinggi_kanvas);
    let info = jembatan.map(|j| j.info());
    let (viewport, kursor) = match &info {
        Some(i) => (
            json!({
                "available": true,
                "zoom": i.zoom,
                "pan": i.pan,
                "pixels_per_point": i.pixels_per_point,
                "viewport_rect": i.viewport_rect,
                "canvas_rect": i.canvas_rect,
                "canvas_fully_visible": i.kanvas_tampak_penuh,
            }),
            json!({
                "in_viewport": i.kursor_di_viewport,
                "in_canvas": i.di_dalam_kanvas,
                "world": i.kursor_dunia,
                "pixel": i.kursor_piksel,
                "uv": i.kursor_uv,
            }),
        ),
        None => (
            json!({
                "available": false,
                "reason": "Animus GUI is not running or has not drawn a frame yet",
            }),
            json!({
                "in_viewport": false,
                "in_canvas": false,
                "world": null,
                "pixel": null,
                "uv": null,
            }),
        ),
    };

    json!({
        "document": proyek.nama_dokumen,
        "canvas": {
            "width": proyek.lebar_kanvas,
            "height": proyek.tinggi_kanvas,
            "world_bounds": {
                "min_x": min_x,
                "max_x": max_x,
                "min_y": min_y,
                "max_y": max_y,
            },
            "pixel_origin": "top-left",
        },
        "viewport": viewport,
        "cursor": kursor,
        "layers": daftar_layer_spasial(proyek),
        "bones": daftar_bone_spasial(proyek),
        "spline_pins": daftar_pin_spasial(proyek),
        "warp_deformers": daftar_warp_spasial(proyek),
    })
}

/// State camera & kursor Viewport saja (tanpa data scene).
fn info_state_viewport(jembatan: Option<&JembatanMcp>) -> Value {
    match jembatan {
        Some(j) => match serde_json::to_value(j.info()) {
            Ok(mut v) => {
                v["available"] = json!(true);
                v
            }
            Err(e) => json!({ "available": false, "reason": e.to_string() }),
        },
        None => json!({
            "available": false,
            "reason": "Animus GUI is not running or has not drawn a frame yet",
        }),
    }
}

/// Bounding box dunia sebuah quad layer (memperhitungkan rotasi).
fn bbox_quad(
    posisi: [f32; 2],
    rotasi_derajat: f32,
    lebar: f32,
    tinggi: f32,
) -> ([f32; 2], [f32; 2]) {
    let (sin, cos) = rotasi_derajat.to_radians().sin_cos();
    let setengah = [lebar * 0.5, tinggi * 0.5];
    let sudut = [
        [-setengah[0], -setengah[1]],
        [setengah[0], -setengah[1]],
        [setengah[0], setengah[1]],
        [-setengah[0], setengah[1]],
    ];
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for s in sudut {
        let x = posisi[0] + s[0] * cos - s[1] * sin;
        let y = posisi[1] + s[0] * sin + s[1] * cos;
        min[0] = min[0].min(x);
        min[1] = min[1].min(y);
        max[0] = max[0].max(x);
        max[1] = max[1].max(y);
    }
    (min, max)
}

fn daftar_layer_spasial(proyek: &ProyekAnimus) -> Value {
    let mut hasil: Vec<Value> = Vec::new();
    kumpulkan_layer_spasial(&proyek.folder_character, &mut hasil);
    Value::Array(hasil)
}

fn kumpulkan_layer_spasial(node: &NodeHierarki, hasil: &mut Vec<Value>) {
    if !node.terlihat {
        return;
    }
    match node.tipe {
        TipeNode::RasterLayer => {
            let (lebar, tinggi) = node
                .data_gambar
                .as_ref()
                .map(|g| (g.lebar as f32, g.tinggi as f32))
                .unwrap_or((0.0, 0.0));
            let (min, max) = bbox_quad(
                node.transformasi.posisi,
                node.transformasi.rotasi_derajat,
                lebar,
                tinggi,
            );
            hasil.push(json!({
                "id": node.id_unik,
                "type": "raster_layer",
                "position": node.transformasi.posisi,
                "rotation_degrees": node.transformasi.rotasi_derajat,
                "scale": node.transformasi.skala,
                "size": [lebar, tinggi],
                "bbox": { "min": min, "max": max },
            }));
            for anak in &node.daftar_anak {
                kumpulkan_layer_spasial(anak, hasil);
            }
        }
        TipeNode::Group | TipeNode::FolderRoot(_) => {
            for anak in &node.daftar_anak {
                kumpulkan_layer_spasial(anak, hasil);
            }
        }
        _ => {}
    }
}

fn daftar_bone_spasial(proyek: &ProyekAnimus) -> Value {
    let daftar: Vec<Value> = proyek
        .daftar_bone
        .iter()
        .map(|bone| {
            let (sin, cos) = bone.rotasi_lokal_derajat.to_radians().sin_cos();
            let ujung = [
                bone.posisi_pangkal[0] + bone.panjang * cos,
                bone.posisi_pangkal[1] + bone.panjang * sin,
            ];
            json!({
                "id": bone.id_unik,
                "parent": bone.id_bone_induk,
                "base_position": bone.posisi_pangkal,
                "tip_position": ujung,
                "length": bone.panjang,
                "rotation_degrees": bone.rotasi_lokal_derajat,
                "layers": bone.daftar_layer_terikat,
            })
        })
        .collect();
    Value::Array(daftar)
}

fn daftar_pin_spasial(proyek: &ProyekAnimus) -> Value {
    let mut daftar: Vec<Value> = Vec::new();
    for spline in &proyek.daftar_spline_deformer {
        for pin in &spline.daftar_pin {
            daftar.push(json!({
                "id": pin.id_unik,
                "layer_id": spline.id_layer_mesh,
                "position": pin.posisi_saat_ini,
                "rest_position": pin.posisi_awal,
            }));
        }
    }
    Value::Array(daftar)
}

fn daftar_warp_spasial(proyek: &ProyekAnimus) -> Value {
    let daftar: Vec<Value> = proyek
        .daftar_warp_deformer
        .iter()
        .map(|warp| {
            let (min, max) = bbox_quad(
                warp.posisi_pusat,
                0.0,
                warp.lebar,
                warp.tinggi,
            );
            json!({
                "id": warp.id_unik,
                "center": warp.posisi_pusat,
                "size": [warp.lebar, warp.tinggi],
                "bbox": { "min": min, "max": max },
                "layers": warp.daftar_layer_terikat,
            })
        })
        .collect();
    Value::Array(daftar)
}

/// Menangani `capture_viewport` **sebelum** guard `ProyekAnimus` dikunci.
///
/// Tangkapan layar menunggu frame GUI, sedangkan GUI mengunci proyek setiap frame;
/// menunggu sambil memegang guard akan deadlock. Mengembalikan `None` bila baris
/// JSON bukan permintaan `capture_viewport`.
fn tangkap_sebelum_guard(jembatan: Option<&JembatanMcp>, baris_json: &str) -> Option<Value> {
    let req: Value = serde_json::from_str(baris_json).ok()?;
    if req.get("method").and_then(|m| m.as_str())? != "tools/call" {
        return None;
    }
    let params = req.get("params")?;
    if params.get("name").and_then(|n| n.as_str())? != "capture_viewport" {
        return None;
    }
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    Some(match jalankan_tangkapan_viewport(jembatan, &args) {
        Ok(val) => json!({ "jsonrpc": "2.0", "id": id, "result": val }),
        Err((kode, pesan)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": kode, "message": pesan }
        }),
    })
}

/// Meneruskan satu permintaan ke GUI Animus yang sedang berjalan.
/// Port tujuan dibaca dari Preferences (`port_mcp`, default 7420) agar
/// forwarder stdio tetap menemukan GUI Listener setelah port diganti user.
/// Mengembalikan `None` bila GUI tidak aktif atau tidak merespons.
fn teruskan_ke_gui(baris: &str) -> Option<String> {
    let alamat: SocketAddr = format!("127.0.0.1:{}", port_mcp_terdeteksi()).parse().ok()?;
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
pub fn mulai_listener_mcp_tcp(
    proyek_bersama: Arc<Mutex<ProyekAnimus>>,
    port: u16,
    jembatan: JembatanMcp,
) {
    std::thread::spawn(move || {
        let alamat = format!("127.0.0.1:{}", port);
        if let Ok(listener) = TcpListener::bind(&alamat) {
            for aliran in listener.incoming().flatten() {
                let proyek_klon = Arc::clone(&proyek_bersama);
                let jembatan_klon = jembatan.clone();
                std::thread::spawn(move || {
                    let reader = BufReader::new(&aliran);
                    let mut writer = &aliran;
                    for baris in reader.lines().map_while(Result::ok) {
                        if baris.trim().is_empty() {
                            continue;
                        }
                        // Tangkapan layar ditangani sebelum guard proyek dikunci (anti-deadlock).
                        let respon = match tangkap_sebelum_guard(Some(&jembatan_klon), &baris) {
                            Some(hasil_tangkap) => hasil_tangkap,
                            None => {
                                let mut guard = proyek_klon.lock().unwrap();
                                proses_permintaan_mcp_dengan_jembatan(
                                    &mut guard,
                                    &baris,
                                    Some(&jembatan_klon),
                                )
                            }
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
    use super::{proses_permintaan_mcp, proses_permintaan_mcp_dengan_jembatan};
    use crate::mcp::jembatan::JembatanMcp;
    use crate::model::{NodeHierarki, ProyekAnimus, TipeNode};
    use crate::ui::viewport::StateViewport;
    use serde_json::Value;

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

    fn teks_json(respon: &Value) -> Value {
        let teks = respon["result"]["content"][0]["text"]
            .as_str()
            .expect("respons MCP harus berisi teks JSON");
        serde_json::from_str(teks).expect("teks respons harus JSON yang sah")
    }

    #[test]
    fn uji_info_spasial_kanvas_json() {
        let mut proyek = proyek_uji();
        let respon = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_canvas_info","arguments":{}}}"#,
        );
        let info = teks_json(&respon);
        assert_eq!(info["canvas"]["width"], 1280);
        assert_eq!(info["canvas"]["height"], 1024);
        assert_eq!(info["canvas"]["world_bounds"]["min_x"], -640.0);
        assert_eq!(info["canvas"]["world_bounds"]["max_x"], 640.0);
        assert_eq!(info["canvas"]["world_bounds"]["min_y"], -512.0);
        assert_eq!(info["canvas"]["world_bounds"]["max_y"], 512.0);
        assert_eq!(info["canvas"]["pixel_origin"], "top-left");

        // Tanpa GUI: camera tidak tersedia dan kursor kosong (bukan angka karangan).
        assert_eq!(info["viewport"]["available"], false);
        assert_eq!(info["cursor"]["in_viewport"], false);
        assert_eq!(info["cursor"]["in_canvas"], false);
        assert!(info["cursor"]["world"].is_null());
        assert!(info["cursor"]["pixel"].is_null());

        // Layer terlihat, bone & pin ikut dilaporkan sebagai array.
        let layer = info["layers"].as_array().unwrap();
        assert_eq!(layer.len(), 1, "hanya layer terlihat yang dilaporkan");
        assert_eq!(layer[0]["id"], "Body");
        assert_eq!(layer[0]["position"], serde_json::json!([0.0, 0.0]));
        assert!(info["bones"].as_array().unwrap().is_empty());
        assert!(info["spline_pins"].as_array().unwrap().is_empty());
        assert!(info["warp_deformers"].as_array().unwrap().is_empty());

        // `get_viewport_state` tanpa GUI juga jujur soal ketersediaannya.
        let state = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_viewport_state","arguments":{}}}"#,
        );
        assert_eq!(teks_json(&state)["available"], false);
    }

    #[test]
    fn uji_info_spasial_dengan_jembatan_gui() {
        let mut proyek = proyek_uji();
        let ctx = egui::Context::default();
        let jembatan = JembatanMcp::baru(ctx.clone());
        let mut state_vp = StateViewport::default();
        state_vp.zoom = 0.23;
        state_vp.rect_kerja_terakhir = egui::Rect::from_min_size(
            egui::Pos2::new(200.0, 40.0),
            egui::Vec2::new(900.0, 700.0),
        );
        state_vp.rect_kanvas_terakhir = egui::Rect::from_min_size(
            egui::Pos2::new(250.0, 80.0),
            egui::Vec2::new(294.4, 301.5),
        );
        state_vp.posisi_kursor_dunia = Some([124.5, -86.0]);
        state_vp.posisi_kursor_piksel_kanvas = Some([764.5, 426.0]);
        state_vp.kursor_di_dalam_kanvas = true;
        jembatan.perbarui_info(&ctx, &state_vp, &proyek);

        let respon = proses_permintaan_mcp_dengan_jembatan(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_canvas_info","arguments":{}}}"#,
            Some(&jembatan),
        );
        let info = teks_json(&respon);
        assert_eq!(info["viewport"]["available"], true);
        assert!((info["viewport"]["zoom"].as_f64().unwrap() - 0.23).abs() < 1e-6);
        assert_eq!(info["viewport"]["canvas_fully_visible"], true);
        assert_eq!(info["cursor"]["world"], serde_json::json!([124.5, -86.0]));
        assert_eq!(info["cursor"]["pixel"], serde_json::json!([764.5, 426.0]));
        assert_eq!(info["cursor"]["in_canvas"], true);
        let uv = info["cursor"]["uv"].as_array().unwrap();
        assert!((uv[0].as_f64().unwrap() - 764.5 / 1280.0).abs() < 1e-4);

        let state = proses_permintaan_mcp_dengan_jembatan(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_viewport_state","arguments":{}}}"#,
            Some(&jembatan),
        );
        let state = teks_json(&state);
        assert_eq!(state["available"], true);
        assert_eq!(state["lebar_kanvas"], 1280);
        assert_eq!(state["kursor_dunia"], serde_json::json!([124.5, -86.0]));
    }

    #[test]
    fn uji_ringkas_proyek_dan_buka_rig() {
        // `get_project_summary` pada proyek kosong harus jujur soal is_empty.
        let mut kosong = ProyekAnimus::baru("Untitled Project - FIKIFOW");
        let respon = proses_permintaan_mcp(
            &mut kosong,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_project_summary","arguments":{}}}"#,
        );
        let ring = teks_json(&respon);
        assert_eq!(ring["is_empty_project"], true);
        assert_eq!(ring["live_gui"], false);
        assert_eq!(ring["counts"]["raster_layers"], 0);

        // `list_recent_rigs` selalu menjawab dengan array (boleh kosong di mesin lain).
        let mut proyek = proyek_uji();
        let respon = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_recent_rigs","arguments":{"detail":true}}}"#,
        );
        let daftar = teks_json(&respon);
        assert!(daftar["recent_rigs"].is_array());
        assert_eq!(
            daftar["count"].as_u64().unwrap() as usize,
            daftar["recent_rigs"].as_array().unwrap().len()
        );

        // Proyek berisi TANPA force: open_rig wajib menolak dan tidak mengubah isi.
        let respon = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"open_rig","arguments":{"path":"Docs/Hair Test.animus_rig"}}}"#,
        );
        assert_eq!(respon["error"]["code"], -32000);
        assert!(respon["error"]["message"]
            .as_str()
            .unwrap()
            .contains("force"));
        assert!(proyek.apakah_layer_ada_di_character("Body"));

        // Proyek kosong: open_rig memuat file dan ringkasannya berubah.
        // Lewat jembatan GUI agar test tidak menulis settings.json asli mesin.
        let jembatan = JembatanMcp::baru(egui::Context::default());
        let respon = proses_permintaan_mcp_dengan_jembatan(
            &mut kosong,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"open_rig","arguments":{"path":"Docs/Hair Test.animus_rig"}}}"#,
            Some(&jembatan),
        );
        let hasil = teks_json(&respon);
        assert_eq!(hasil["is_empty_project"], false);
        assert_eq!(hasil["previous_project_discarded"], false);
        assert_eq!(hasil["live_gui"], true);
        assert!(!kosong.daftar_bone.is_empty() || !kosong.folder_character.daftar_anak.is_empty());
        // GUI loop utama wajib diberi tahu: path termuat untuk reset tekstur & jalur aktif.
        let jalur = jembatan.ambil_rig_dimuat_mcp().expect("flag rig dimuat MCP terisi");
        assert!(jalur.to_string_lossy().ends_with("Hair Test.animus_rig"));
        assert!(jembatan.ambil_rig_dimuat_mcp().is_none(), "flag diambil sekali");

        // Path tidak ada: ditolak dengan -32602.
        let mut lain = ProyekAnimus::baru("Untitled Project - FIKIFOW");
        let respon = proses_permintaan_mcp(
            &mut lain,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"open_rig","arguments":{"path":"Docs/tidak-ada-xyz.animus_rig"}}}"#,
        );
        assert_eq!(respon["error"]["code"], -32602);
    }

    #[test]
    fn uji_capture_tanpa_gui_menolak_dengan_jelas() {
        let mut proyek = proyek_uji();
        let respon = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"capture_viewport","arguments":{"mode":"canvas_only"}}}"#,
        );
        let pesan = respon["error"]["message"].as_str().unwrap();
        assert!(pesan.contains("GUI"), "pesan harus menjelaskan butuh GUI: {pesan}");

        // Mode tidak dikenal ditolak sebelum menyentuh GUI.
        let salah = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"capture_viewport","arguments":{"mode":"thumbnail"}}}"#,
        );
        assert_eq!(salah["error"]["code"], -32602);
        assert!(salah["error"]["message"]
            .as_str()
            .unwrap()
            .contains("canvas_only"));
    }
}
