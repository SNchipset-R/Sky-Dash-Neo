#version 450

layout(location = 0) in vec2 in_pos_px;
layout(location = 1) in vec2 in_uv;
layout(location = 2) in vec4 in_color;
layout(location = 3) in float in_tex_id;

layout(push_constant) uniform Push {
    vec2 inv_screen;
} pc;

layout(location = 0) out vec2 out_uv;
layout(location = 1) out vec4 out_color;
layout(location = 2) flat out int out_tex_id;

void main() {
    vec2 ndc = in_pos_px * pc.inv_screen * 2.0 - 1.0;
    gl_Position = vec4(ndc, 0.0, 1.0);
    out_uv = in_uv;
    out_color = in_color;
    out_tex_id = int(round(in_tex_id));
}
