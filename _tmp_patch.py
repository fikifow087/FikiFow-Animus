path = r"src/ui/viewport.rs"
text = open(path, encoding='utf-8').read()
text = text.replace("""                    if let Some(pos_ptr) = hover_pos_vp.or(pointer_pos) {""",
"""                    if let Some(pos_ptr) = respon_vp.hover_pos().or(pointer_pos) {""", 1)
text = text.replace("""                            if let Some(gbr) = node.data_gambar.as_ref() {
                                let lebar = (gbr.lebar_px as f32).max(1.0);
                                let tinggi = (gbr.tinggi_px as f32).max(1.0);
                                v.uv = [
                                    (v.posisi_awal[0] / lebar).clamp(0.0, 1.0),
                                    (v.posisi_awal[1] / tinggi).clamp(0.0, 1.0),
                                ];
                            }""",
"""                            if let Some(gbr) = node.data_gambar.as_ref() {
                                let lebar = (gbr.lebar as f32).max(1.0);
                                let tinggi = (gbr.tinggi as f32).max(1.0);
                                v.uv = [
                                    (v.posisi_awal[0] / lebar).clamp(0.0, 1.0),
                                    (v.posisi_awal[1] / tinggi).clamp(0.0, 1.0),
                                ];
                            }""", 1)
open(path,'w',encoding='utf-8',newline='\n').write(text)
print('ok')
