use glam::{Mat4, Vec3, Vec4};
use miniquad::*;

use crate::font;
use crate::game::{Axis, Game, PIECES, WELL_D, WELL_H, WELL_W, unpack};
use crate::particles::Particles;

pub struct Pop {
    pub cells: Vec<[i32; 3]>,
    pub colors: Vec<[f32; 3]>,
    pub t0: f64,
}

pub struct Popup {
    pub pos: [f32; 3],
    pub text: String,
    pub t0: f64,
}

#[derive(Default)]
pub struct FxView {
    pub pops: Vec<Pop>,
    pub vapor: Vec<Pop>,
    pub popups: Vec<Popup>,
    pub rot_axis: Option<Axis>,
    pub rot_dir: i32,
    pub rot_t0: f64,
    pub kick_t0: f64,
}

pub const POP_DUR: f64 = 0.28;
pub const VAPOR_DUR: f64 = 0.32;
pub const POPUP_DUR: f64 = 0.9;
pub const ROT_DUR: f64 = 0.12;
pub const KICK_DUR: f64 = 0.25;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub col: [f32; 3],
}

#[repr(C)]
struct PostVertex {
    pos: [f32; 2],
    uv: [f32; 2],
}

#[repr(C)]
struct Uniforms {
    proj: [f32; 16],
    view: [f32; 16],
    view_inv: [f32; 16],
    light: [f32; 3],
    cam: [f32; 3],
    fog: f32,
    alpha: f32,
    hud: f32,
    fogc: [f32; 3],
    contrast: f32,
}

/// Per-frame rendering options driven by accessibility settings.
#[derive(Clone, Copy)]
pub struct RenderOpts {
    pub contrast: bool,
    pub ghost_alpha: f32,
}

impl Default for RenderOpts {
    fn default() -> Self {
        RenderOpts {
            contrast: false,
            ghost_alpha: 0.38,
        }
    }
}

#[repr(C)]
struct SkyUniforms {
    time: f32,
    sky_a: [f32; 3],
    sky_b: [f32; 3],
}

/// Per-level atmosphere: sky gradient + fog color.
#[derive(Clone, Copy)]
pub struct Palette {
    pub sky_a: [f32; 3],
    pub sky_b: [f32; 3],
    pub fogc: [f32; 3],
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            sky_a: [0.075, 0.045, 0.130],
            sky_b: [0.010, 0.016, 0.045],
            fogc: [0.030, 0.038, 0.068],
        }
    }
}

#[repr(C)]
struct BrightUniforms {
    threshold: f32,
}

#[repr(C)]
struct BlurUniforms {
    dir: [f32; 2],
}

#[repr(C)]
struct CompositeUniforms {
    strength: f32,
    vig: f32,
    texel: [f32; 2],
}

const WORLD_VS: &str = r#"
#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_nrm;
layout(location = 2) in vec3 a_col;

uniform mat4 u_proj;
uniform mat4 u_view;

out vec3 v_col;
out vec3 v_nrm;
out vec3 v_world;
out float v_dist;

void main() {
    vec4 view_pos = u_view * vec4(a_pos, 1.0);
    gl_Position = u_proj * view_pos;
    v_col = a_col;
    v_nrm = a_nrm;
    v_world = a_pos;
    v_dist = length(view_pos.xyz);
}
"#;

const WORLD_FS: &str = r#"
#version 330 core
in vec3 v_col;
in vec3 v_nrm;
in vec3 v_world;
in float v_dist;

uniform mat4 u_view_inv;
uniform vec3 u_light;
uniform vec3 u_cam;
uniform float u_fog;
uniform float u_alpha;
uniform float u_hud;
uniform vec3 u_fogc;
uniform float u_contrast;

out vec4 f_color;

void main() {
    if (u_hud > 0.5) {
        f_color = vec4(v_col, u_alpha);
        return;
    }

    vec3 n = normalize(mat3(u_view_inv) * v_nrm);
    vec3 v = normalize(u_cam - v_world);
    vec3 key = normalize(u_light);
    vec3 fill = normalize(vec3(-0.6, 0.25, -0.55));

    float diff = max(dot(n, key), 0.0);
    float fil = max(dot(n, fill), 0.0);
    vec3 ambient = vec3(0.30) + vec3(0.16) * max(n.y, 0.0);
    vec3 col = v_col * (ambient
        + diff * vec3(1.00, 0.96, 0.90)
        + fil * vec3(0.45, 0.55, 0.80) * 0.45);

    vec3 h = normalize(v + key);
    col += vec3(pow(max(dot(n, h), 0.0), 48.0)) * 0.30;

    float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    col += rim * vec3(0.20, 0.30, 0.50) * 0.55;

    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    col = mix(vec3(luma), col, 1.0 + u_contrast * 0.8);
    col *= 1.0 + u_contrast * 0.12;

    float fog = 1.0 - exp(-u_fog * v_dist * v_dist);
    col = mix(col, u_fogc, clamp(fog, 0.0, 1.0));

    f_color = vec4(col, u_alpha);
}
"#;

const POST_VS: &str = r#"
#version 330 core
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
out vec2 v_uv;
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const SKY_FS: &str = r#"
#version 330 core
in vec2 v_uv;
uniform float u_time;
uniform vec3 u_sky_a;
uniform vec3 u_sky_b;
out vec4 f_color;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec3 col = mix(u_sky_a, u_sky_b, pow(v_uv.y, 0.75));

    // horizon glow
    float horizon = exp(-abs(v_uv.y - 0.18) * 9.0);
    col += vec3(0.10, 0.05, 0.16) * horizon * 0.7;

    // stars
    vec2 g = floor(v_uv * vec2(260.0, 150.0));
    float h = hash(g);
    float star = step(0.9965, h);
    float tw = 0.55 + 0.45 * sin(u_time * 2.2 + h * 60.0);
    col += vec3(0.8, 0.85, 1.0) * star * tw * smoothstep(0.30, 0.65, v_uv.y) * 0.7;

    f_color = vec4(col, 1.0);
}
"#;

const BRIGHT_FS: &str = r#"
#version 330 core
in vec2 v_uv;
uniform sampler2D u_scene;
uniform float u_threshold;
out vec4 f_color;
void main() {
    vec3 c = texture(u_scene, v_uv).rgb;
    float l = max(max(c.r, c.g), c.b);
    float w = max(l - u_threshold, 0.0) / max(l, 0.0001);
    f_color = vec4(c * w, 1.0);
}
"#;

const BLUR_FS: &str = r#"
#version 330 core
in vec2 v_uv;
uniform sampler2D u_scene;
uniform vec2 u_dir;
out vec4 f_color;
void main() {
    vec3 sum = texture(u_scene, v_uv).rgb * 0.227027;
    vec2 o1 = u_dir * 1.3846153846;
    vec2 o2 = u_dir * 3.2307692308;
    sum += (texture(u_scene, v_uv + o1).rgb + texture(u_scene, v_uv - o1).rgb) * 0.3162162162;
    sum += (texture(u_scene, v_uv + o2).rgb + texture(u_scene, v_uv - o2).rgb) * 0.0702702703;
    f_color = vec4(sum, 1.0);
}
"#;

const COMPOSITE_FS: &str = r#"
#version 330 core
in vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2D u_bloom;
uniform float u_strength;
uniform float u_vig;
uniform vec2 u_texel;
out vec4 f_color;

vec3 aces(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    vec3 scene = texture(u_scene, v_uv).rgb;

    vec2 o = u_texel * 2.0;
    vec3 bloom = texture(u_bloom, v_uv).rgb * 0.4;
    bloom += texture(u_bloom, v_uv + vec2(o.x, 0.0)).rgb * 0.15;
    bloom += texture(u_bloom, v_uv - vec2(o.x, 0.0)).rgb * 0.15;
    bloom += texture(u_bloom, v_uv + vec2(0.0, o.y)).rgb * 0.15;
    bloom += texture(u_bloom, v_uv - vec2(0.0, o.y)).rgb * 0.15;

    vec3 col = scene + bloom * u_strength;
    col = aces(col * 1.15);

    vec2 q = v_uv - 0.5;
    col *= 1.0 - dot(q, q) * u_vig;

    f_color = vec4(col, 1.0);
}
"#;

const MAX_BOARD_CUBES: usize = (WELL_W * WELL_D * WELL_H) as usize;
const MAX_MESH_CUBES: usize = MAX_BOARD_CUBES + 1024;

struct FaceSpec {
    n: [f32; 3],
    a: [f32; 3],
    b: [f32; 3],
}

// each face: outward normal n, in-plane axes a, b with cross(a, b) == n
const FACES: [FaceSpec; 6] = [
    FaceSpec {
        n: [0.0, 1.0, 0.0],
        a: [1.0, 0.0, 0.0],
        b: [0.0, 0.0, -1.0],
    },
    FaceSpec {
        n: [0.0, -1.0, 0.0],
        a: [1.0, 0.0, 0.0],
        b: [0.0, 0.0, 1.0],
    },
    FaceSpec {
        n: [1.0, 0.0, 0.0],
        a: [0.0, 1.0, 0.0],
        b: [0.0, 0.0, 1.0],
    },
    FaceSpec {
        n: [-1.0, 0.0, 0.0],
        a: [0.0, 1.0, 0.0],
        b: [0.0, 0.0, -1.0],
    },
    FaceSpec {
        n: [0.0, 0.0, 1.0],
        a: [1.0, 0.0, 0.0],
        b: [0.0, 1.0, 0.0],
    },
    FaceSpec {
        n: [0.0, 0.0, -1.0],
        a: [1.0, 0.0, 0.0],
        b: [0.0, -1.0, 0.0],
    },
];

struct Targets {
    w: u32,
    h: u32,
    resolved: TextureId,
    bloom_a: TextureId,
    bloom_b: TextureId,
    bloom_c: TextureId,
    pass_scene: RenderPass,
    pass_bright: RenderPass,
    pass_blur_h: RenderPass,
    pass_blur_v: RenderPass,
}

pub struct HudOverlay {
    pub big: Option<String>,
    pub small: Option<String>,
    pub small2: Option<String>,
    pub extra: Vec<String>,
}

pub struct CameraState {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
}

pub struct Renderer {
    ctx: Box<dyn RenderingBackend>,
    pipe_opaque: Pipeline,
    pipe_lines: Pipeline,
    pipe_ghost: Pipeline,
    pipe_hud: Pipeline,
    pipe_sky: Pipeline,
    pipe_bright: Pipeline,
    pipe_blur: Pipeline,
    pipe_composite: Pipeline,
    mesh_vbuf: BufferId,
    mesh_ibuf: BufferId,
    ghost_vbuf: BufferId,
    ghost_ibuf: BufferId,
    line_vbuf: BufferId,
    line_ibuf: BufferId,
    line_count: i32,
    hud_vbuf: BufferId,
    hud_ibuf: BufferId,
    quad_vbuf: BufferId,
    quad_ibuf: BufferId,
    verts: Vec<Vertex>,
    ghost_verts: Vec<Vertex>,
    hud_verts: Vec<Vertex>,
    mesh_idx_count: i32,
    ghost_idx_count: i32,
    targets: Option<Targets>,
}

fn mat_to_arr(m: Mat4) -> [f32; 16] {
    [
        m.x_axis.x, m.x_axis.y, m.x_axis.z, m.x_axis.w, m.y_axis.x, m.y_axis.y, m.y_axis.z,
        m.y_axis.w, m.z_axis.x, m.z_axis.y, m.z_axis.z, m.z_axis.w, m.w_axis.x, m.w_axis.y,
        m.w_axis.z, m.w_axis.w,
    ]
}

impl Renderer {
    pub fn new(mut ctx: Box<dyn RenderingBackend>) -> Self {
        let world_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: WORLD_VS,
                    fragment: WORLD_FS,
                },
                ShaderMeta {
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_proj", UniformType::Mat4),
                            UniformDesc::new("u_view", UniformType::Mat4),
                            UniformDesc::new("u_view_inv", UniformType::Mat4),
                            UniformDesc::new("u_light", UniformType::Float3),
                            UniformDesc::new("u_cam", UniformType::Float3),
                            UniformDesc::new("u_fog", UniformType::Float1),
                            UniformDesc::new("u_alpha", UniformType::Float1),
                            UniformDesc::new("u_hud", UniformType::Float1),
                            UniformDesc::new("u_fogc", UniformType::Float3),
                            UniformDesc::new("u_contrast", UniformType::Float1),
                        ],
                    },
                    images: vec![],
                },
            )
            .expect("world shader compile failed");

        let layout = [BufferLayout::default()];
        let attributes = [
            VertexAttribute::new("a_pos", VertexFormat::Float3),
            VertexAttribute::new("a_nrm", VertexFormat::Float3),
            VertexAttribute::new("a_col", VertexFormat::Float3),
        ];

        let pipe_opaque = ctx.new_pipeline(
            &layout,
            &attributes,
            world_shader,
            PipelineParams {
                cull_face: CullFace::Back,
                front_face_order: FrontFaceOrder::CounterClockwise,
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
        );

        let pipe_lines = ctx.new_pipeline(
            &layout,
            &attributes,
            world_shader,
            PipelineParams {
                primitive_type: PrimitiveType::Lines,
                depth_test: Comparison::LessOrEqual,
                depth_write: false,
                ..Default::default()
            },
        );

        let pipe_ghost = ctx.new_pipeline(
            &layout,
            &attributes,
            world_shader,
            PipelineParams {
                cull_face: CullFace::Back,
                front_face_order: FrontFaceOrder::CounterClockwise,
                depth_test: Comparison::LessOrEqual,
                depth_write: false,
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
        );

        let pipe_hud = ctx.new_pipeline(
            &layout,
            &attributes,
            world_shader,
            PipelineParams {
                cull_face: CullFace::Nothing,
                depth_test: Comparison::Always,
                depth_write: false,
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
        );

        // ---- post-processing pipelines ----
        let post_layout = [BufferLayout::default()];
        let post_attrs = [
            VertexAttribute::new("a_pos", VertexFormat::Float2),
            VertexAttribute::new("a_uv", VertexFormat::Float2),
        ];
        let post_params = PipelineParams {
            cull_face: CullFace::Nothing,
            depth_test: Comparison::Always,
            depth_write: false,
            ..Default::default()
        };

        let sky_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: POST_VS,
                    fragment: SKY_FS,
                },
                ShaderMeta {
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_time", UniformType::Float1),
                            UniformDesc::new("u_sky_a", UniformType::Float3),
                            UniformDesc::new("u_sky_b", UniformType::Float3),
                        ],
                    },
                    images: vec![],
                },
            )
            .expect("sky shader failed");
        let pipe_sky = ctx.new_pipeline(&post_layout, &post_attrs, sky_shader, post_params);

        let bright_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: POST_VS,
                    fragment: BRIGHT_FS,
                },
                ShaderMeta {
                    uniforms: UniformBlockLayout {
                        uniforms: vec![UniformDesc::new("u_threshold", UniformType::Float1)],
                    },
                    images: vec!["u_scene".to_string()],
                },
            )
            .expect("bright shader failed");
        let pipe_bright = ctx.new_pipeline(&post_layout, &post_attrs, bright_shader, post_params);

        let blur_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: POST_VS,
                    fragment: BLUR_FS,
                },
                ShaderMeta {
                    uniforms: UniformBlockLayout {
                        uniforms: vec![UniformDesc::new("u_dir", UniformType::Float2)],
                    },
                    images: vec!["u_scene".to_string()],
                },
            )
            .expect("blur shader failed");
        let pipe_blur = ctx.new_pipeline(&post_layout, &post_attrs, blur_shader, post_params);

        let comp_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: POST_VS,
                    fragment: COMPOSITE_FS,
                },
                ShaderMeta {
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_strength", UniformType::Float1),
                            UniformDesc::new("u_vig", UniformType::Float1),
                            UniformDesc::new("u_texel", UniformType::Float2),
                        ],
                    },
                    images: vec!["u_scene".to_string(), "u_bloom".to_string()],
                },
            )
            .expect("composite shader failed");
        let pipe_composite = ctx.new_pipeline(&post_layout, &post_attrs, comp_shader, post_params);

        // ---- buffers ----
        let mut indices: Vec<u32> = Vec::with_capacity(MAX_MESH_CUBES * 36);
        for c in 0..MAX_MESH_CUBES {
            let base = (c * 24) as u32;
            for f in 0..6u32 {
                let v = base + f * 4;
                indices.extend_from_slice(&[v, v + 1, v + 2, v, v + 2, v + 3]);
            }
        }
        let mesh_ibuf = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&indices),
        );
        let mesh_vbuf = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Stream,
            BufferSource::empty::<Vertex>(MAX_MESH_CUBES * 24),
        );

        let mut ghost_indices: Vec<u32> = Vec::with_capacity(8 * 36);
        for c in 0..8u32 {
            let base = c * 24;
            for f in 0..6 {
                let v = base + f * 4;
                ghost_indices.extend_from_slice(&[v, v + 1, v + 2, v, v + 2, v + 3]);
            }
        }
        let ghost_ibuf = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&ghost_indices),
        );
        let ghost_vbuf = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Stream,
            BufferSource::empty::<Vertex>(8 * 24),
        );

        let (line_vbuf, line_ibuf, line_count) = Self::build_well_lines(&mut ctx);

        let hud_indices: Vec<u32> = (0..font::MAX_QUAD_VERTS as u32).collect();
        let hud_ibuf = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&hud_indices),
        );
        let hud_vbuf = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Stream,
            BufferSource::empty::<Vertex>(font::MAX_QUAD_VERTS),
        );

        let quad: [PostVertex; 6] = [
            PostVertex { pos: [-1.0, -1.0], uv: [0.0, 0.0] },
            PostVertex { pos: [1.0, -1.0], uv: [1.0, 0.0] },
            PostVertex { pos: [1.0, 1.0], uv: [1.0, 1.0] },
            PostVertex { pos: [-1.0, -1.0], uv: [0.0, 0.0] },
            PostVertex { pos: [1.0, 1.0], uv: [1.0, 1.0] },
            PostVertex { pos: [-1.0, 1.0], uv: [0.0, 1.0] },
        ];
        let quad_vbuf = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&quad),
        );
        let quad_ibuf = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&[0u32, 1, 2, 3, 4, 5]),
        );

        Self {
            ctx,
            pipe_opaque,
            pipe_lines,
            pipe_ghost,
            pipe_hud,
            pipe_sky,
            pipe_bright,
            pipe_blur,
            pipe_composite,
            mesh_vbuf,
            mesh_ibuf,
            ghost_vbuf,
            ghost_ibuf,
            line_vbuf,
            line_ibuf,
            line_count,
            hud_vbuf,
            hud_ibuf,
            quad_vbuf,
            quad_ibuf,
            verts: Vec::with_capacity(MAX_MESH_CUBES * 24),
            ghost_verts: Vec::with_capacity(8 * 24),
            hud_verts: Vec::with_capacity(font::MAX_QUAD_VERTS),
            mesh_idx_count: 0,
            ghost_idx_count: 0,
            targets: None,
        }
    }

    fn build_well_lines(ctx: &mut Box<dyn RenderingBackend>) -> (BufferId, BufferId, i32) {
        let mut verts: Vec<Vertex> = Vec::new();
        let gray = [0.45, 0.50, 0.62];
        let dim = [0.22, 0.25, 0.34];

        let mut line = |x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, c: [f32; 3]| {
            verts.push(Vertex {
                pos: [x0, y0, z0],
                nrm: [0.0, 1.0, 0.0],
                col: c,
            });
            verts.push(Vertex {
                pos: [x1, y1, z1],
                nrm: [0.0, 1.0, 0.0],
                col: c,
            });
        };

        let w = WELL_W as f32;
        let d = WELL_D as f32;
        let h = WELL_H as f32;

        for x in 0..=WELL_W {
            let fx = x as f32;
            line(fx, 0.0, 0.0, fx, 0.0, d, dim);
        }
        for z in 0..=WELL_D {
            let fz = z as f32;
            line(0.0, 0.0, fz, w, 0.0, fz, dim);
        }
        line(0.0, h, 0.0, w, h, 0.0, gray);
        line(w, h, 0.0, w, h, d, gray);
        line(w, h, d, 0.0, h, d, gray);
        line(0.0, h, d, 0.0, h, 0.0, gray);
        line(0.0, 0.0, 0.0, 0.0, h, 0.0, gray);
        line(w, 0.0, 0.0, w, h, 0.0, gray);
        line(w, 0.0, d, w, h, d, gray);
        line(0.0, 0.0, d, 0.0, h, d, gray);

        let count = verts.len() as i32;
        let buf = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&verts),
        );
        let line_indices: Vec<u32> = (0..verts.len() as u32).collect();
        let ibuf = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&line_indices),
        );
        (buf, ibuf, count)
    }

    fn ensure_targets(&mut self, w: u32, h: u32) {
        if let Some(t) = &self.targets {
            if t.w == w && t.h == h {
                return;
            }
            let t = self.targets.take().unwrap();
            self.ctx.delete_render_pass(t.pass_scene);
            self.ctx.delete_render_pass(t.pass_bright);
            self.ctx.delete_render_pass(t.pass_blur_h);
            self.ctx.delete_render_pass(t.pass_blur_v);
        }

        let rt = |ctx: &mut Box<dyn RenderingBackend>,
                  width: u32,
                  height: u32,
                  fmt: TextureFormat,
                  samples: i32| {
            ctx.new_render_texture(TextureParams {
                kind: TextureKind::Texture2D,
                format: fmt,
                wrap: TextureWrap::Clamp,
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::None,
                width,
                height,
                allocate_mipmaps: false,
                sample_count: samples,
            })
        };

        let tw = (w * 3 / 2).max(1);
        let th = (h * 3 / 2).max(1);
        let msaa = rt(&mut self.ctx, tw, th, TextureFormat::RGBA8, 1);
        let resolved = rt(&mut self.ctx, tw, th, TextureFormat::RGBA8, 1);
        let depth = rt(&mut self.ctx, tw, th, TextureFormat::Depth32, 1);
        let hw = (w / 2).max(1);
        let hh = (h / 2).max(1);
        let bloom_a = rt(&mut self.ctx, hw, hh, TextureFormat::RGBA8, 1);
        let bloom_b = rt(&mut self.ctx, hw, hh, TextureFormat::RGBA8, 1);
        let bloom_c = rt(&mut self.ctx, hw, hh, TextureFormat::RGBA8, 1);

        let pass_scene = self
            .ctx
            .new_render_pass_mrt(&[msaa], Some(&[resolved]), Some(depth));
        let pass_bright = self.ctx.new_render_pass(bloom_a, None);
        let pass_blur_h = self.ctx.new_render_pass(bloom_b, None);
        let pass_blur_v = self.ctx.new_render_pass(bloom_c, None);

        self.targets = Some(Targets {
            w,
            h,
            resolved,
            bloom_a,
            bloom_b,
            bloom_c,
            pass_scene,
            pass_bright,
            pass_blur_h,
            pass_blur_v,
        });
    }

    fn push_cube(
        verts: &mut Vec<Vertex>,
        center: Vec3,
        half: f32,
        color: [f32; 3],
        rot: Option<Mat4>,
    ) {
        for face in FACES {
            let n = Vec3::from(face.n);
            let a = Vec3::from(face.a);
            let b = Vec3::from(face.b);
            let mut corners = [Vec3::ZERO; 4];
            let signs = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            for (i, &(sa, sb)) in signs.iter().enumerate() {
                let offset = n * half + a * (sa * half) + b * (sb * half);
                let world = match rot {
                    Some(r) => center + r.transform_point3(offset),
                    None => center + offset,
                };
                corners[i] = world;
            }
            let wn = match rot {
                Some(r) => r.transform_vector3(n),
                None => n,
            };
            for c in corners {
                verts.push(Vertex {
                    pos: [c.x, c.y, c.z],
                    nrm: [wn.x, wn.y, wn.z],
                    col: color,
                });
            }
        }
    }

    /// Push a piece definition as a spinning preview cluster around `pivot`.
    fn push_piece_preview(
        verts: &mut Vec<Vertex>,
        cells: &[[i32; 3]],
        color: [f32; 3],
        pivot: Vec3,
        rot: Mat4,
        scale: f32,
        dim: f32,
    ) {
        let (min_x, max_x, _, _, min_z, max_z) = {
            let mut mnx = i32::MAX;
            let mut mxx = i32::MIN;
            let mut mnz = i32::MAX;
            let mut mxz = i32::MIN;
            for c in cells {
                mnx = mnx.min(c[0]);
                mxx = mxx.max(c[0]);
                mnz = mnz.min(c[2]);
                mxz = mxz.max(c[2]);
            }
            (mnx, mxx, 0, 0, mnz, mxz)
        };
        let cx = (min_x + max_x) as f32 / 2.0;
        let cz = (min_z + max_z) as f32 / 2.0;
        for &[x, y, z] in cells {
            let local = Vec3::new(
                (x as f32 - cx) * scale,
                (y as f32) * scale,
                (z as f32 - cz) * scale,
            );
            Self::push_cube(
                verts,
                pivot + rot.transform_point3(local),
                0.42 * scale / 0.85,
                [color[0] * dim, color[1] * dim, color[2] * dim],
                Some(rot),
            );
        }
    }

    fn upload(ctx: &mut Box<dyn RenderingBackend>, vbuf: BufferId, verts: &[Vertex]) {
        ctx.buffer_update(vbuf, BufferSource::slice(verts));
    }

    pub fn render(
        &mut self,
        game: &Game,
        camera: &CameraState,
        time: f64,
        particles: &Particles,
        shake: [f32; 2],
        overlay: &HudOverlay,
        fx: &FxView,
        palette: &Palette,
        opts: &RenderOpts,
        fade: f32,
    ) {
        let (sw, sh) = window::screen_size();
        let (fw, fh) = (sw as u32, sh as u32);
        self.ensure_targets(fw, fh);
        let targets = self.targets.as_ref().unwrap();
        let aspect = fw as f32 / (fh as f32).max(1.0);

        let center = Vec3::new(
            WELL_W as f32 / 2.0,
            WELL_H as f32 / 2.0 - 1.0,
            WELL_D as f32 / 2.0,
        );
        let cp = camera.pitch.clamp(-0.15, 1.45);
        let mut eye = center + Vec3::new(
            camera.dist * cp.cos() * camera.yaw.sin(),
            camera.dist * cp.sin(),
            camera.dist * cp.cos() * camera.yaw.cos(),
        );
        eye += Vec3::new(shake[0], shake[1], 0.0);
        let view = Mat4::look_at_rh(eye, center, Vec3::Y);
        let view_inv = view.inverse();
        let kick_u = ((time - fx.kick_t0) / KICK_DUR).clamp(0.0, 1.0);
        let fov = (50.0 + 4.0 * (1.0 - kick_u) * (1.0 - kick_u)) as f32;
        let proj = Mat4::perspective_rh_gl(fov.to_radians(), aspect, 0.1, 250.0);

        // ---- score popups: project world anchors to screen ----
        let mut popup_screen: Vec<(f32, f32, f32, String)> = Vec::new();
        for pp in &fx.popups {
            let age = time - pp.t0;
            if !(0.0..POPUP_DUR).contains(&age) {
                continue;
            }
            let u = (age / POPUP_DUR) as f32;
            let wpos = Vec4::new(pp.pos[0], pp.pos[1] + u * 2.5, pp.pos[2], 1.0);
            let clip = proj * view * wpos;
            if clip.w <= 0.0 {
                continue;
            }
            let ndc = clip / clip.w;
            let sx = (ndc.x + 1.0) * 0.5 * sw as f32;
            let sy = (ndc.y + 1.0) * 0.5 * sh as f32;
            popup_screen.push((sx, sy, 1.0 - u, pp.text.clone()));
        }

        // ---- build opaque mesh: board + current piece + preview + particles ----
        self.verts.clear();
        let cube_half = 0.47;

        for y in 0..WELL_H {
            for z in 0..WELL_D {
                for x in 0..WELL_W {
                    let packed = game.board[((y * WELL_D + z) * WELL_W + x) as usize];
                    if packed != 0 {
                        let mut col = unpack(packed);
                        let shade = if (x + z + y) % 2 == 0 { 1.0 } else { 0.88 };
                        col[0] *= shade;
                        col[1] *= shade;
                        col[2] *= shade;
                        Self::push_cube(
                            &mut self.verts,
                            Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5),
                            cube_half,
                            col,
                            None,
                        );
                    }
                }
            }
        }

        if let Some(piece) = &game.current {
            let rot_age = time - fx.rot_t0;
            let tween: Option<(Mat4, Vec3)> = match fx.rot_axis {
                Some(ax) if rot_age >= 0.0 && rot_age < ROT_DUR => {
                    let u = (rot_age / ROT_DUR) as f32;
                    // sweep in the direction the piece actually rotated,
                    // otherwise opposite spins take a 180 degree detour
                    let ang = (fx.rot_dir as f32) * (1.0 - u) * (1.0 - u)
                        * std::f32::consts::FRAC_PI_2;
                    // pivot on the bounding-box center (the axis rotate_cells
                    // actually pivots on) so the tween lands exactly on the
                    // logical position instead of snapping
                    let (mnx, mxx, mny, mxy, mnz, mxz) = crate::game::bounds(&piece.cells);
                    let mid = |a: i32, b: i32| (a as f32 + b as f32 + 1.0) * 0.5;
                    let n = piece.cells.len() as f32;
                    let mut mean = Vec3::ZERO;
                    for &[x, y, z] in &piece.cells {
                        mean += Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                    }
                    mean /= n;
                    let c = match ax {
                        Axis::X => Vec3::new(mean.x, mid(mny, mxy), mid(mnz, mxz)),
                        Axis::Y => Vec3::new(mid(mnx, mxx), mean.y, mid(mnz, mxz)),
                        Axis::Z => Vec3::new(mid(mnx, mxx), mid(mny, mxy), mean.z),
                    };
                    let r = match ax {
                        Axis::X => Mat4::from_rotation_x(ang),
                        Axis::Y => Mat4::from_rotation_y(ang),
                        Axis::Z => Mat4::from_rotation_z(ang),
                    };
                    Some((r, c))
                }
                _ => None,
            };
            for &[x, y, z] in &piece.cells {
                let center = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                match &tween {
                    Some((r, c)) => {
                        let w = *c + r.transform_vector3(center - *c);
                        Self::push_cube(&mut self.verts, w, cube_half, piece.color, Some(*r));
                    }
                    None => {
                        Self::push_cube(&mut self.verts, center, cube_half, piece.color, None)
                    }
                }
            }
        }

        // queue previews: lead piece spins large beside the well, the rest
        // stack below it smaller and dimmer
        for (i, &def_idx) in game.queue.iter().take(3).enumerate() {
            let def = PIECES[def_idx];
            let scale = [0.85f32, 0.55, 0.40][i];
            let dim = [1.0f32, 0.65, 0.45][i];
            let pivot = Vec3::new(
                WELL_W as f32 + 4.0,
                WELL_H as f32 - 2.0 - i as f32 * 3.6,
                WELL_D as f32 / 2.0,
            );
            let rot = Mat4::from_rotation_y((time as f32) * (0.8 - 0.2 * i as f32) + i as f32);
            Self::push_piece_preview(&mut self.verts, &def.cells, def.color, pivot, rot, scale, dim);
        }

        // hold preview mirrored on the opposite side, dimmed once used
        if let Some(h) = game.hold {
            let def = PIECES[h];
            let dim = if game.hold_used { 0.35 } else { 1.0 };
            let pivot = Vec3::new(-4.0, WELL_H as f32 - 2.0, WELL_D as f32 / 2.0);
            let rot = Mat4::from_rotation_y((time * 0.5) as f32);
            Self::push_piece_preview(&mut self.verts, &def.cells, def.color, pivot, rot, 0.7, dim);
        }

        // particles
        for p in &particles.list {
            let fade = (p.life / p.max_life).clamp(0.0, 1.0);
            let size = p.size * (0.35 + 0.65 * fade);
            let boost = 1.0 + fade * 0.9;
            Self::push_cube(
                &mut self.verts,
                Vec3::from(p.pos),
                size * 0.5,
                [p.color[0] * boost, p.color[1] * boost, p.color[2] * boost],
                None,
            );
        }

        // ---- lock pops: bulge + flash over freshly locked cells ----
        for pop in &fx.pops {
            let age = time - pop.t0;
            if !(0.0..POP_DUR).contains(&age) {
                continue;
            }
            let u = (age / POP_DUR) as f32;
            let scale = cube_half * (1.0 + 0.45 * (u * std::f32::consts::PI).sin());
            let bright = 1.0 + 1.6 * (1.0 - u) * (1.0 - u);
            for (i, &[x, y, z]) in pop.cells.iter().enumerate() {
                let col = pop.colors.get(i).copied().unwrap_or([1.0, 1.0, 1.0]);
                Self::push_cube(
                    &mut self.verts,
                    Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5),
                    scale,
                    [col[0] * bright, col[1] * bright, col[2] * bright],
                    None,
                );
            }
        }

        // ---- clear vaporize: shrinking white-hot cubes ----
        for pop in &fx.vapor {
            let age = time - pop.t0;
            if !(0.0..VAPOR_DUR).contains(&age) {
                continue;
            }
            let u = (age / VAPOR_DUR) as f32;
            let scale = cube_half * (1.0 - u * u);
            if scale <= 0.01 {
                continue;
            }
            let bright = 1.0 + 2.2 * (1.0 - u);
            let white = u * 0.65;
            for (i, &[x, y, z]) in pop.cells.iter().enumerate() {
                let col = pop.colors.get(i).copied().unwrap_or([1.0, 1.0, 1.0]);
                let c = [
                    col[0] * (1.0 - white) + white * bright,
                    col[1] * (1.0 - white) + white * bright,
                    col[2] * (1.0 - white) + white * bright,
                ];
                Self::push_cube(
                    &mut self.verts,
                    Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5),
                    scale,
                    c,
                    None,
                );
            }
        }

        self.mesh_idx_count = (self.verts.len() / 24) as i32 * 36;
        Self::upload(&mut self.ctx, self.mesh_vbuf, &self.verts);

        // ---- ghost piece ----
        self.ghost_verts.clear();
        self.ghost_idx_count = 0;
        if let Some(piece) = &game.current {
            let ghost = game.ghost_cells();
            for &[x, y, z] in &ghost {
                Self::push_cube(
                    &mut self.ghost_verts,
                    Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5),
                    0.40,
                    piece.color,
                    None,
                );
            }
            self.ghost_idx_count = (self.ghost_verts.len() / 24) as i32 * 36;
            Self::upload(&mut self.ctx, self.ghost_vbuf, &self.ghost_verts);
        }

        let mut uniforms = Uniforms {
            proj: mat_to_arr(proj),
            view: mat_to_arr(view),
            view_inv: mat_to_arr(view_inv),
            light: [0.5, 0.9, 0.35],
            cam: [eye.x, eye.y, eye.z],
            fog: 0.00075,
            alpha: 1.0,
            hud: 0.0,
            fogc: palette.fogc,
            contrast: if opts.contrast { 1.0 } else { 0.0 },
        };

        // ---- pass 1: scene into offscreen target ----
        let pass_scene = targets.pass_scene;
        let pass_bright = targets.pass_bright;
        let pass_blur_h = targets.pass_blur_h;
        let pass_blur_v = targets.pass_blur_v;
        let tex_resolved = targets.resolved;
        let tex_bloom_a = targets.bloom_a;
        let tex_bloom_b = targets.bloom_b;
        let tex_bloom_c = targets.bloom_c;
        self.ctx.begin_pass(
            Some(pass_scene),
            PassAction::Clear {
                color: Some((0.01, 0.012, 0.03, 1.0)),
                depth: Some(1.0),
                stencil: None,
            },
        );
        let tw = (fw * 3 / 2).max(1);
        let th = (fh * 3 / 2).max(1);
        self.ctx.apply_viewport(0, 0, tw as i32, th as i32);
        self.draw_world(&mut uniforms, time, palette, opts);
        self.ctx.end_render_pass();

        // ---- pass 2..4: bloom chain at half res ----
        let hw = (fw / 2).max(1);
        let hh = (fh / 2).max(1);

        let bright_u = BrightUniforms { threshold: 0.30 };
        let scene_bindings = Bindings {
            vertex_buffers: vec![self.quad_vbuf],
            index_buffer: self.quad_ibuf,
            images: vec![tex_resolved],
        };
        self.ctx.begin_pass(Some(pass_bright), PassAction::Nothing);
        self.ctx.apply_viewport(0, 0, hw as i32, hh as i32);
        self.ctx.apply_pipeline(&self.pipe_bright);
        self.ctx.apply_uniforms(UniformsSource::table(&bright_u));
        self.ctx.apply_bindings(&scene_bindings);
        self.ctx.draw(0, 6, 1);
        self.ctx.end_render_pass();

        let blur_bindings_a = Bindings {
            vertex_buffers: vec![self.quad_vbuf],
            index_buffer: self.quad_ibuf,
            images: vec![tex_bloom_a],
        };
        let blur_bindings_b = Bindings {
            vertex_buffers: vec![self.quad_vbuf],
            index_buffer: self.quad_ibuf,
            images: vec![tex_bloom_b],
        };

        let blur_h_u = BlurUniforms {
            dir: [1.0 / hw as f32, 0.0],
        };
        self.ctx.begin_pass(Some(pass_blur_h), PassAction::Nothing);
        self.ctx.apply_viewport(0, 0, hw as i32, hh as i32);
        self.ctx.apply_pipeline(&self.pipe_blur);
        self.ctx.apply_uniforms(UniformsSource::table(&blur_h_u));
        self.ctx.apply_bindings(&blur_bindings_a);
        self.ctx.draw(0, 6, 1);
        self.ctx.end_render_pass();

        let blur_v_u = BlurUniforms {
            dir: [0.0, 1.0 / hh as f32],
        };
        self.ctx.begin_pass(Some(pass_blur_v), PassAction::Nothing);
        self.ctx.apply_viewport(0, 0, hw as i32, hh as i32);
        self.ctx.apply_pipeline(&self.pipe_blur);
        self.ctx.apply_uniforms(UniformsSource::table(&blur_v_u));
        self.ctx.apply_bindings(&blur_bindings_b);
        self.ctx.draw(0, 6, 1);
        self.ctx.end_render_pass();

        // ---- pass 5: composite to default framebuffer ----
        self.ctx.begin_default_pass(PassAction::Clear {
            color: None,
            depth: Some(1.0),
            stencil: None,
        });
        self.ctx.apply_viewport(0, 0, sw as i32, sh as i32);

        let comp_u = CompositeUniforms {
            strength: 1.4,
            vig: 0.55,
            texel: [1.0 / hw as f32, 1.0 / hh as f32],
        };
        let comp_bindings = Bindings {
            vertex_buffers: vec![self.quad_vbuf],
            index_buffer: self.quad_ibuf,
            images: vec![tex_resolved, tex_bloom_c],
        };
        self.ctx.apply_pipeline(&self.pipe_composite);
        self.ctx.apply_uniforms(UniformsSource::table(&comp_u));
        self.ctx.apply_bindings(&comp_bindings);
        self.ctx.draw(0, 6, 1);

        // ---- HUD on top ----
        self.draw_hud(game, overlay, sw, sh, &popup_screen, fade);

        self.ctx.end_render_pass();
        self.ctx.commit_frame();
    }

    fn draw_world(
        &mut self,
        uniforms: &mut Uniforms,
        time: f64,
        palette: &Palette,
        opts: &RenderOpts,
    ) {
        // sky
        let sky_u = SkyUniforms {
            time: time as f32,
            sky_a: palette.sky_a,
            sky_b: palette.sky_b,
        };
        let sky_bindings = Bindings {
            vertex_buffers: vec![self.quad_vbuf],
            index_buffer: self.quad_ibuf,
            images: vec![],
        };
        self.ctx.apply_pipeline(&self.pipe_sky);
        self.ctx.apply_uniforms(UniformsSource::table(&sky_u));
        self.ctx.apply_bindings(&sky_bindings);
        self.ctx.draw(0, 6, 1);

        let opaque_bindings = Bindings {
            vertex_buffers: vec![self.mesh_vbuf],
            index_buffer: self.mesh_ibuf,
            images: vec![],
        };
        self.ctx.apply_pipeline(&self.pipe_opaque);
        self.ctx.apply_uniforms(UniformsSource::table(uniforms));
        self.ctx.apply_bindings(&opaque_bindings);
        if self.mesh_idx_count > 0 {
            self.ctx.draw(0, self.mesh_idx_count, 1);
        }

        let line_bindings = Bindings {
            vertex_buffers: vec![self.line_vbuf],
            index_buffer: self.line_ibuf,
            images: vec![],
        };
        self.ctx.apply_pipeline(&self.pipe_lines);
        self.ctx.apply_uniforms(UniformsSource::table(uniforms));
        self.ctx.apply_bindings(&line_bindings);
        self.ctx.draw(0, self.line_count, 1);

        if self.ghost_idx_count > 0 && opts.ghost_alpha > 0.001 {
            uniforms.alpha = opts.ghost_alpha;
            let ghost_bindings = Bindings {
                vertex_buffers: vec![self.ghost_vbuf],
                index_buffer: self.ghost_ibuf,
                images: vec![],
            };
            self.ctx.apply_pipeline(&self.pipe_ghost);
            self.ctx.apply_uniforms(UniformsSource::table(uniforms));
            self.ctx.apply_bindings(&ghost_bindings);
            self.ctx.draw(0, self.ghost_idx_count, 1);
        }
    }

    fn draw_hud(
        &mut self,
        game: &Game,
        overlay: &HudOverlay,
        sw: f32,
        sh: f32,
        popups: &[(f32, f32, f32, String)],
        fade: f32,
    ) {
        self.hud_verts.clear();
        let white = [0.95, 0.96, 1.0];
        let dim = [0.50, 0.55, 0.68];
        let accent = [1.00, 0.40, 0.45];
        let gold = [1.00, 0.80, 0.35];

        if let Some(big) = &overlay.big {
            let scale = 8.0;
            let w = font::text_width(big, scale);
            font::push_text(
                &mut self.hud_verts,
                big,
                (sw - w) / 2.0,
                sh / 2.0 + 60.0,
                scale,
                white,
            );
        }
        if let Some(small) = &overlay.small {
            let scale = 3.0;
            let w = font::text_width(small, scale);
            font::push_text(&mut self.hud_verts, small, (sw - w) / 2.0, sh / 2.0 - 10.0, scale, gold);
        }
        if let Some(small2) = &overlay.small2 {
            let scale = 2.0;
            let w = font::text_width(small2, scale);
            font::push_text(
                &mut self.hud_verts,
                small2,
                (sw - w) / 2.0,
                sh / 2.0 - 48.0,
                scale,
                dim,
            );
        }
        for (i, line) in overlay.extra.iter().enumerate() {
            let scale = 2.0;
            let w = font::text_width(line, scale);
            let gold_line = line.starts_with('>');
            font::push_text(
                &mut self.hud_verts,
                line,
                (sw - w) / 2.0,
                sh / 2.0 - 70.0 - i as f32 * 22.0,
                scale,
                if gold_line { gold } else { dim },
            );
        }

        if overlay.big.is_none() {
            font::push_text(
                &mut self.hud_verts,
                &format!("SCORE: {}", game.score),
                24.0,
                sh - 24.0,
                4.0,
                white,
            );
            font::push_text(
                &mut self.hud_verts,
                &format!("LEVEL: {}", game.level),
                24.0,
                sh - 64.0,
                3.0,
                dim,
            );
            font::push_text(
                &mut self.hud_verts,
                &format!("LINES: {}", game.lines),
                24.0,
                sh - 92.0,
                3.0,
                dim,
            );
            if game.combo > 0 {
                let secs = (game.combo_deadline - game.now).max(0.0);
                let t = format!("COMBO x{} {:.0}s", game.combo, secs.ceil());
                let scale = 4.0;
                let w = font::text_width(&t, scale);
                font::push_text(&mut self.hud_verts, &t, sw - 24.0 - w, sh - 24.0, scale, gold);
            }
            if game.surge_on {
                let remain = (game.surge_interval() - game.surge_accum).max(0.0);
                let t = format!("SURGE T-{}", remain.ceil() as i32);
                let scale = 3.0;
                let w = font::text_width(&t, scale);
                font::push_text(
                    &mut self.hud_verts,
                    &t,
                    sw - 24.0 - w,
                    sh - 60.0,
                    scale,
                    accent,
                );
            }
        }

        font::push_text(
            &mut self.hud_verts,
            "A/D W/S OR ARROWS: MOVE   Q/E R/F T/G: ROTATE",
            24.0,
            80.0,
            2.0,
            dim,
        );
        font::push_text(
            &mut self.hud_verts,
            "SPACE: HARD DROP   SHIFT: SOFT DROP   C: HOLD   P: PAUSE",
            24.0,
            56.0,
            2.0,
            dim,
        );
        font::push_text(
            &mut self.hud_verts,
            "M: MUTE   ESC: BACK   PAD: A/X/Y/B   STICKS: MOVE+CAM",
            24.0,
            32.0,
            2.0,
            dim,
        );

        for p in popups {
            let (px, py, fade, text) = (p.0, p.1, p.2, &p.3);
            let scale = 3.0;
            let w = font::text_width(text, scale);
            let c = [
                0.95 * fade + 0.05,
                0.96 * fade + 0.05,
                1.00 * fade + 0.05,
            ];
            font::push_text(&mut self.hud_verts, text, px - w / 2.0, py, scale, c);
        }

        if game.game_over && overlay.big.is_none() {
            let t = "GAME OVER";
            let scale = 7.0;
            let w = font::text_width(t, scale);
            font::push_text(&mut self.hud_verts, t, (sw - w) / 2.0, sh / 2.0 + 60.0, scale, accent);
            let t2 = format!(
                "SCORE {}   LINES {}   LEVEL {}",
                game.score, game.lines, game.level
            );
            let scale = 3.0;
            let w = font::text_width(&t2, scale);
            font::push_text(&mut self.hud_verts, &t2, (sw - w) / 2.0, sh / 2.0 + 10.0, scale, white);
            let t3 = format!(
                "MAX COMBO x{}   PERFECTS {}   SURGES {}   PIECES {}",
                game.max_combo, game.perfects, game.surges, game.pieces
            );
            let scale = 2.0;
            let w = font::text_width(&t3, scale);
            font::push_text(&mut self.hud_verts, &t3, (sw - w) / 2.0, sh / 2.0 - 24.0, scale, dim);
            let t4 = if game.new_record {
                "NEW RECORD!   PRESS ENTER TO RESTART"
            } else {
                "PRESS ENTER TO RESTART"
            };
            let scale = 3.0;
            let w = font::text_width(t4, scale);
            let c = if game.new_record { gold } else { white };
            font::push_text(&mut self.hud_verts, t4, (sw - w) / 2.0, sh / 2.0 - 64.0, scale, c);
        }

        if !self.hud_verts.is_empty() {
            let hud_proj = Mat4::orthographic_rh_gl(0.0, sw, 0.0, sh, -1.0, 1.0);
            let uniforms = Uniforms {
                proj: mat_to_arr(hud_proj),
                view: mat_to_arr(Mat4::from_scale(Vec3::ONE)),
                view_inv: mat_to_arr(Mat4::from_scale(Vec3::ONE)),
                light: [0.0, 0.0, 0.0],
                cam: [0.0, 0.0, 0.0],
                fog: 0.0,
                alpha: fade,
                hud: 1.0,
                fogc: [0.0, 0.0, 0.0],
                contrast: 0.0,
            };
            let hud_count = (self.hud_verts.len() / 6) as i32 * 6;
            Self::upload(&mut self.ctx, self.hud_vbuf, &self.hud_verts);
            let hud_bindings = Bindings {
                vertex_buffers: vec![self.hud_vbuf],
                index_buffer: self.hud_ibuf,
                images: vec![],
            };
            self.ctx.apply_pipeline(&self.pipe_hud);
            self.ctx.apply_uniforms(UniformsSource::table(&uniforms));
            self.ctx.apply_bindings(&hud_bindings);
            self.ctx.draw(0, hud_count, 1);
        }
    }
}