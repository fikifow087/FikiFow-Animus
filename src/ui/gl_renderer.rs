use crate::preferensi::PenyaringTampilan;
use eframe::glow;
use eframe::glow::HasContext;
use std::collections::HashMap;

/// Satu vertex untuk rendering layer kanvas pada backend OpenGL (`glow`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VertexKanvasGl {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

/// Data tekstur mentah (straight-alpha RGBA) yang siap di-upload ke OpenGL.
pub struct DataTeksturGlUpload {
    pub id_unik: String,
    pub lebar: u32,
    pub tinggi: u32,
    pub piksel_rgba: Vec<u8>,
}

/// Satu perintah gambar layer (quad datar atau mesh terdeformasi) untuk frame ini.
pub struct PerintahGambarLayerGl {
    pub id_unik: String,
    pub vertices: Vec<VertexKanvasGl>,
    pub indices: Vec<u32>,
}

/// Renderer kanvas khusus backend OpenGL (`glow`) yang memakai straight-alpha blending
/// (`GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA`) agar opacity 1%-99% dan tepi anti-aliased
/// bebas dari artefak putih `egui_glow`. Kompatibel dengan OpenGL 2.0+ (GLSL 1.10).
pub struct RendererKanvasGl {
    program: glow::Program,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    vao: Option<glow::VertexArray>,
    u_viewport_points: Option<glow::UniformLocation>,
    u_tekstur: Option<glow::UniformLocation>,
    a_pos: u32,
    a_uv: u32,
    a_color: u32,
    pub tekstur_gl: HashMap<String, glow::Texture>,
    pub penyaring_terpasang: Option<PenyaringTampilan>,
}

const VERTEX_SHADER_GL110: &str = r#"
#version 110
uniform vec4 u_viewport_points;
attribute vec2 a_pos;
attribute vec2 a_uv;
attribute vec4 a_color;
varying vec2 v_uv;
varying vec4 v_color;
void main() {
    vec2 ndc = vec2(
        ((a_pos.x - u_viewport_points.x) / u_viewport_points.z) * 2.0 - 1.0,
        1.0 - ((a_pos.y - u_viewport_points.y) / u_viewport_points.w) * 2.0
    );
    gl_Position = vec4(ndc, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
}
"#;

const FRAGMENT_SHADER_GL110: &str = r#"
#version 110
uniform sampler2D u_tekstur;
varying vec2 v_uv;
varying vec4 v_color;
void main() {
    vec4 tex = texture2D(u_tekstur, v_uv);
    gl_FragColor = vec4(tex.rgb * v_color.rgb, tex.a * v_color.a);
}
"#;

impl RendererKanvasGl {
    /// Mengompilasi shader GLSL 1.10 dan menyiapkan buffer VBO/EBO/VAO untuk OpenGL 2.0+.
    pub fn baru(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let program = gl
                .create_program()
                .map_err(|e| format!("Gagal create_program GL: {e}"))?;

            let vs = kompilasi_shader(gl, glow::VERTEX_SHADER, VERTEX_SHADER_GL110)?;
            let fs = match kompilasi_shader(gl, glow::FRAGMENT_SHADER, FRAGMENT_SHADER_GL110) {
                Ok(s) => s,
                Err(e) => {
                    gl.delete_shader(vs);
                    gl.delete_program(program);
                    return Err(e);
                }
            };

            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.link_program(program);

            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                gl.delete_shader(vs);
                gl.delete_shader(fs);
                gl.delete_program(program);
                return Err(format!("Gagal link shader GL kanvas: {log}"));
            }

            gl.detach_shader(program, vs);
            gl.detach_shader(program, fs);
            gl.delete_shader(vs);
            gl.delete_shader(fs);

            let vbo = gl
                .create_buffer()
                .map_err(|e| format!("Gagal create_buffer VBO: {e}"))?;
            let ebo = gl
                .create_buffer()
                .map_err(|e| format!("Gagal create_buffer EBO: {e}"))?;
            let vao = gl.create_vertex_array().ok();

            let u_viewport_points = gl.get_uniform_location(program, "u_viewport_points");
            let u_tekstur = gl.get_uniform_location(program, "u_tekstur");
            let a_pos = gl.get_attrib_location(program, "a_pos").unwrap_or(0);
            let a_uv = gl.get_attrib_location(program, "a_uv").unwrap_or(1);
            let a_color = gl.get_attrib_location(program, "a_color").unwrap_or(2);

            Ok(Self {
                program,
                vbo,
                ebo,
                vao,
                u_viewport_points,
                u_tekstur,
                a_pos,
                a_uv,
                a_color,
                tekstur_gl: HashMap::new(),
                penyaring_terpasang: None,
            })
        }
    }

    /// Menghapus seluruh tekstur cache OpenGL dari VRAM (dipanggil saat ganti PSD atau Smoothing).
    pub fn bersihkan_tekstur(&mut self, gl: &glow::Context) {
        unsafe {
            for (_, tex) in self.tekstur_gl.drain() {
                gl.delete_texture(tex);
            }
        }
    }

    /// Mengubah parameter filter sampling seluruh tekstur yang sudah ada atau baru.
    pub fn pastikan_tekstur(
        &mut self,
        gl: &glow::Context,
        data: &DataTeksturGlUpload,
        penyaring: PenyaringTampilan,
    ) {
        if self.tekstur_gl.contains_key(&data.id_unik) {
            return;
        }
        unsafe {
            let Ok(tex) = gl.create_texture() else {
                return;
            };
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));

            let filter = match penyaring {
                PenyaringTampilan::Nearest => glow::NEAREST as i32,
                PenyaringTampilan::Bilinear => glow::LINEAR as i32,
            };
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filter);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, filter);
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);

            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                data.lebar as i32,
                data.tinggi as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(data.piksel_rgba.as_slice()),
            );

            gl.bind_texture(glow::TEXTURE_2D, None);
            self.tekstur_gl.insert(data.id_unik.clone(), tex);
        }
    }

    /// Merender daftar layer kanvas dengan straight-alpha blending yang akurat.
    pub fn gambar_daftar_layer(
        &self,
        gl: &glow::Context,
        viewport_points: [f32; 4],
        daftar_gambar: &[PerintahGambarLayerGl],
    ) {
        if daftar_gambar.is_empty()
            || viewport_points[2] <= 0.0
            || viewport_points[3] <= 0.0
        {
            return;
        }

        unsafe {
            gl.use_program(Some(self.program));
            gl.enable(glow::BLEND);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::DEPTH_TEST);

            if let Some(ref loc) = self.u_viewport_points {
                gl.uniform_4_f32(
                    Some(loc),
                    viewport_points[0],
                    viewport_points[1],
                    viewport_points[2],
                    viewport_points[3],
                );
            }
            if let Some(ref loc) = self.u_tekstur {
                gl.uniform_1_i32(Some(loc), 0);
            }
            gl.active_texture(glow::TEXTURE0);

            if let Some(vao) = self.vao {
                gl.bind_vertex_array(Some(vao));
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));

            let stride = std::mem::size_of::<VertexKanvasGl>() as i32;
            gl.enable_vertex_attrib_array(self.a_pos);
            gl.vertex_attrib_pointer_f32(self.a_pos, 2, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(self.a_uv);
            gl.vertex_attrib_pointer_f32(self.a_uv, 2, glow::FLOAT, false, stride, 8);
            gl.enable_vertex_attrib_array(self.a_color);
            gl.vertex_attrib_pointer_f32(self.a_color, 4, glow::FLOAT, false, stride, 16);

            for cmd in daftar_gambar {
                if cmd.vertices.is_empty() || cmd.indices.is_empty() {
                    continue;
                }
                let Some(&tex) = self.tekstur_gl.get(&cmd.id_unik) else {
                    continue;
                };

                gl.bind_texture(glow::TEXTURE_2D, Some(tex));

                let v_bytes: &[u8] = std::slice::from_raw_parts(
                    cmd.vertices.as_ptr() as *const u8,
                    std::mem::size_of_val(cmd.vertices.as_slice()),
                );
                let i_bytes: &[u8] = std::slice::from_raw_parts(
                    cmd.indices.as_ptr() as *const u8,
                    std::mem::size_of_val(cmd.indices.as_slice()),
                );

                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, v_bytes, glow::STREAM_DRAW);
                gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, i_bytes, glow::STREAM_DRAW);
                gl.draw_elements(
                    glow::TRIANGLES,
                    cmd.indices.len() as i32,
                    glow::UNSIGNED_INT,
                    0,
                );
            }

            gl.disable_vertex_attrib_array(self.a_pos);
            gl.disable_vertex_attrib_array(self.a_uv);
            gl.disable_vertex_attrib_array(self.a_color);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
            gl.use_program(None);
        }
    }
}

unsafe fn kompilasi_shader(
    gl: &glow::Context,
    jenis: u32,
    sumber: &str,
) -> Result<glow::Shader, String> {
    let shader = gl
        .create_shader(jenis)
        .map_err(|e| format!("Gagal create_shader: {e}"))?;
    gl.shader_source(shader, sumber);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(format!("Gagal kompilasi shader GL: {log}"));
    }
    Ok(shader)
}
