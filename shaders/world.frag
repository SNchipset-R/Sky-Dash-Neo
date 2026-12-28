#version 450

layout(location = 0) in vec2 in_uv;
layout(location = 1) in vec4 in_color;
layout(location = 2) flat in int in_tex_id;

layout(set = 0, binding = 0) uniform sampler2D textures[8];

layout(location = 0) out vec4 out_color;

// Ultra-fast mobile-GPU world sprite shader: ZERO SDF math, ZERO fwidth(), pure constant-indexed fetch!
void main() {
    vec4 tex = vec4(1.0);
    if (in_tex_id == 0)      tex = vec4(1.0);
    else if (in_tex_id == 1) tex = texture(textures[1], in_uv);
    else if (in_tex_id == 2) tex = texture(textures[2], in_uv);
    else if (in_tex_id == 3) tex = texture(textures[3], in_uv);
    else if (in_tex_id == 4) tex = texture(textures[4], in_uv);
    else if (in_tex_id == 5) tex = texture(textures[5], in_uv);
    else if (in_tex_id == 6) tex = texture(textures[6], in_uv);
    else                     tex = texture(textures[7], in_uv);

    vec4 col = tex * in_color;
    if (col.a < 0.004) discard;
    out_color = col;
}
