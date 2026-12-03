// allow dead code cause so much is gated behind wasm
#![allow(dead_code)]

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;
#[cfg(target_arch = "wasm32")]
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as GL, WebGlBuffer, WebGlProgram, WebGlTexture,
    WebGlVertexArrayObject,
};

const BOARD_COLS: i32 = 10;
const BOARD_ROWS: i32 = 24;

const VS_SRC: &str = inc;

const FS_SRC: &str = r#"#version 300 es
precision mediump float;
precision mediump usampler2D;
uniform usampler2D board;
in vec2 uv;
out vec4 fragColor;

vec3 baseColor(uint p) {
    if (p == 1u) return vec3(0.0,  0.94, 0.94);
    if (p == 2u) return vec3(0.94, 0.94, 0.0);
    if (p == 3u) return vec3(0.63, 0.0,  0.94);
    if (p == 4u) return vec3(0.0,  0.94, 0.0);
    if (p == 5u) return vec3(0.94, 0.0,  0.0);
    if (p == 6u) return vec3(0.0,  0.0,  0.94);
    if (p == 7u) return vec3(0.94, 0.6,  0.0);
    if (p == 8u) return vec3(0.5,  0.5,  0.5);
    return vec3(0.04, 0.04, 0.04);
}

vec3 pieceColor(uint p) {
    if (p >= 9u) return baseColor(p - 8u) * 0.3;
    return baseColor(p);
}

void main() {
    vec2 c = vec2(uv.x * 10.0, uv.y * 24.0);
    int col = clamp(int(c.x), 0, 9);
    int row = clamp(int(c.y), 0, 23);
    uint cell = texelFetch(board, ivec2(col, row), 0).r;

    // Byte layout:
    //   bits 0..4 (mask 0x1F) — cell content: 0=empty, 1..7=piece, 8=garbage,
    //                            9..16=dimmed variants (see pieceColor).
    //   bits 5..7 (mask 0xE0) — suggestion piece: 0=none, 1..7=piece hint,
    //                            rendered as a gradient on the cell edges.
    uint content = cell & 0x1Fu;
    uint suggestion = (cell >> 5) & 0x07u;
    vec3 color = pieceColor(content);

    // all derivative work unconditionally, up front
    vec2 w = fwidth(c);                 // cell units per pixel
    vec2 f = fract(c);
    vec2 dist = min(f, 1.0 - f);
    vec2 dpx  = dist / w;               // distance to nearest edge, in pixels
    float visible = step(4.0, c.y);

    if (content != 0u) {
        // inset shading instead of a grid line on top of the piece
        // (f.y small = top of cell, since your vertex shader flips y)
        float hi = 1.0 - smoothstep(2.0, 3.0, min(f.x / w.x, f.y / w.y));
        float lo = 1.0 - smoothstep(2.0, 3.0, min((1.0 - f.x) / w.x, (1.0 - f.y) / w.y));
        color = mix(color, min(color * 1.5 + 0.08, vec3(1.0)), hi);        // top-left light
        color = mix(color, color * 0.55, lo * (1.0 - hi));                 // bottom-right dark
    } else {
        // faint 1px grid, empty cells only
        float line = 1.0 - smoothstep(0.5, 1.5, min(dpx.x, dpx.y));
        color = mix(color, vec3(0.11), line * visible);
    }

    // Suggestion overlay: paint the hinted piece color as a gradient that's
    // strongest at the cell edges and fades toward the center. Renders on
    // both empty and filled cells.
    if (suggestion != 0u) {
        vec3 hint = baseColor(suggestion);
        float edgeDist = min(dist.x, dist.y);        // 0 at edge, 0.5 at center
        float edge = 1.0 - smoothstep(0.0, 0.25, edgeDist);
        color = mix(color, hint, edge * visible);
    }

    // exterior border: 2px on all sides incl. the top of the visible area
    float bx = min(c.x, 10.0 - c.x) / w.x;
    float by = min(24.0 - c.y, c.y - 4.0) / w.y;
    float border = 1.0 - smoothstep(1.5, 2.5, min(bx, by));
    color = mix(color, vec3(0.8), border * visible);

    fragColor = vec4(color, 1.0);
}"#;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct Renderer {
    gl: GL,
    program: WebGlProgram,
    board_texture: WebGlTexture,
    vao: WebGlVertexArrayObject,
    _vbo: WebGlBuffer,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl Renderer {
    #[wasm_bindgen]
    pub fn new(canvas: HtmlCanvasElement) -> Self {
        console_error_panic_hook::set_once();

        use wasm_bindgen::JsCast;

        let gl = canvas
            .get_context("webgl2")
            .expect("getContext call failed")
            .expect("no WebGL2 context")
            .dyn_into::<GL>()
            .expect("not a WebGl2RenderingContext");

        let program = compile_program(&gl, VS_SRC, FS_SRC);

        // Full-screen quad: two triangles, xy coordinates serve as UV [0,1]
        let vertices: [f32; 12] = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0];
        let vertex_bytes: Vec<u8> = vertices.iter().flat_map(|f| f.to_le_bytes()).collect();

        let vao = gl.create_vertex_array().unwrap();
        gl.bind_vertex_array(Some(&vao));

        let vbo = gl.create_buffer().unwrap();
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&vbo));
        gl.buffer_data_with_u8_array(GL::ARRAY_BUFFER, &vertex_bytes, GL::STATIC_DRAW);

        let pos_loc = gl.get_attrib_location(&program, "position") as u32;
        gl.enable_vertex_attrib_array(pos_loc);
        gl.vertex_attrib_pointer_with_i32(pos_loc, 2, GL::FLOAT, false, 0, 0);

        // rows are 10 bytes wide — disable row padding so uploads are tightly packed
        gl.pixel_storei(GL::UNPACK_ALIGNMENT, 1);

        // R8UI texture: 10 cols × 24 rows, one byte per cell
        let board_texture = gl.create_texture().unwrap();
        gl.bind_texture(GL::TEXTURE_2D, Some(&board_texture));
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);

        let zeros = vec![0u8; (BOARD_COLS * BOARD_ROWS) as usize];
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            GL::TEXTURE_2D,
            0,
            GL::R8UI as i32,
            BOARD_COLS,
            BOARD_ROWS,
            0,
            GL::RED_INTEGER,
            GL::UNSIGNED_BYTE,
            Some(&zeros),
        )
        .unwrap();

        gl.use_program(Some(&program));
        let board_loc = gl.get_uniform_location(&program, "board");
        gl.uniform1i(board_loc.as_ref(), 0);

        Self {
            gl,
            program,
            board_texture,
            vao,
            _vbo: vbo,
        }
    }

    #[wasm_bindgen]
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.gl.viewport(0, 0, width as i32, height as i32);
    }

    #[wasm_bindgen]
    pub fn update_board(&self, board: &[u8]) {
        assert_eq!(board.len(), 240);
        self.gl
            .bind_texture(GL::TEXTURE_2D, Some(&self.board_texture));
        self.gl
            .tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_u8_array(
                GL::TEXTURE_2D,
                0,
                0,
                0,
                BOARD_COLS,
                BOARD_ROWS,
                GL::RED_INTEGER,
                GL::UNSIGNED_BYTE,
                Some(board),
            )
            .unwrap();
    }

    #[wasm_bindgen]
    pub fn render(&self) {
        let gl = &self.gl;
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(GL::COLOR_BUFFER_BIT);
        gl.use_program(Some(&self.program));
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.board_texture));
        gl.bind_vertex_array(Some(&self.vao));
        gl.draw_arrays(GL::TRIANGLES, 0, 6);
    }
}

#[cfg(target_arch = "wasm32")]
fn compile_program(gl: &GL, vs_src: &str, fs_src: &str) -> WebGlProgram {
    let vs = compile_shader(gl, GL::VERTEX_SHADER, vs_src);
    let fs = compile_shader(gl, GL::FRAGMENT_SHADER, fs_src);

    let program = gl.create_program().unwrap();
    gl.attach_shader(&program, &vs);
    gl.attach_shader(&program, &fs);
    gl.link_program(&program);

    if !gl
        .get_program_parameter(&program, GL::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        panic!(
            "program link error: {:?}",
            gl.get_program_info_log(&program)
        );
    }
    program
}

#[cfg(target_arch = "wasm32")]
fn compile_shader(gl: &GL, shader_type: u32, source: &str) -> web_sys::WebGlShader {
    let shader = gl.create_shader(shader_type).unwrap();
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);

    if !gl
        .get_shader_parameter(&shader, GL::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        panic!(
            "shader compile error: {:?}",
            gl.get_shader_info_log(&shader)
        );
    }
    shader
}
