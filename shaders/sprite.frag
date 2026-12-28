#version 450

layout(location = 0) in vec2 in_uv;
layout(location = 1) in vec4 in_color;
layout(location = 2) flat in int in_tex_id;

layout(set = 0, binding = 0) uniform sampler2D textures[8];

layout(location = 0) out vec4 out_color;

void main() {
    // Procedural Anti-Aliased SDF Modern UI Primitives (negative tex_id -> zero extra pipelines!)
    if (in_tex_id < 0) {
        if (in_tex_id == -1) {
            // Smooth AA filled circle with subtle frosted glass top sheen
            vec2 p = in_uv - 0.5;
            float r = length(p);
            float aa = max(fwidth(r), 0.004);
            float a = 1.0 - smoothstep(0.485 - aa, 0.485 + aa, r);
            float sheen = smoothstep(0.12, -0.48, p.y) * 0.14;
            vec4 col = vec4(min(in_color.rgb + vec3(sheen), vec3(1.0)), in_color.a * a);
            if (col.a < 0.004) discard;
            out_color = col;
            return;
        }
        if (in_tex_id == -2) {
            // Soft circular drop shadow
            float r = length(in_uv - 0.5);
            float a = smoothstep(0.50, 0.18, r);
            vec4 col = vec4(in_color.rgb, in_color.a * a * a);
            if (col.a < 0.004) discard;
            out_color = col;
            return;
        }
        if (in_tex_id <= -2000 && in_tex_id >= -3000) {
            // Smooth AA circular radial arc / cooldown ring (clockwise from 12 o'clock)
            float pct = float(-in_tex_id - 2000) / 1000.0;
            vec2 p = in_uv - 0.5;
            float r = length(p);
            float px = max(fwidth(r), 0.004);
            float ring_d = abs(r - 0.452) - max(0.026, px * 1.45);
            float ring_a = 1.0 - smoothstep(-px, px, ring_d);
            float ang = atan(p.x, -p.y); // 0 at 12 o'clock, increases clockwise
            float ang01 = fract(ang / 6.2831853 + 1.0);
            float sweep = (pct >= 0.999) ? 1.0 : (1.0 - smoothstep(pct - 0.015, pct + 0.005, ang01));
            vec4 col = vec4(in_color.rgb, in_color.a * ring_a * sweep);
            if (col.a < 0.004) discard;
            out_color = col;
            return;
        }
        if (in_tex_id <= -10000) {
            // Smooth AA Rounded Rectangle / Capsule Pill (Filled Glass, Crisp Border, or Soft Shadow)
            int code = -in_tex_id - 10000;
            int mode = code % 4;
            code /= 4;
            int r_pct = code % 51;
            int aspect_x20 = code / 51;

            float aspect = max(float(aspect_x20) * 0.05, 0.05);
            vec2 p = (in_uv - 0.5) * vec2(aspect, 1.0);
            vec2 b = vec2(aspect * 0.5, 0.5);
            float rad = clamp(float(r_pct) * 0.01, 0.0, min(b.x, b.y));
            vec2 q = abs(p) - b + vec2(rad);
            float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
            float px = max(fwidth(p.y), 0.002);

            vec4 col = in_color;
            if (mode == 0) {
                // Filled glass rounded rect with soft top specular highlight
                float a = 1.0 - smoothstep(-px, px, d);
                float sheen = smoothstep(0.10, -0.50, p.y) * 0.08;
                col.rgb = min(col.rgb + vec3(sheen), vec3(1.0));
                col.a *= a;
            } else if (mode == 1) {
                // Crisp 1.75px hairline luminous border
                float bw = px * 1.85;
                float a = smoothstep(-bw - px, -bw + px, d) * (1.0 - smoothstep(-px, px, d));
                col.a *= a;
            } else if (mode == 2) {
                // Soft ambient drop shadow
                float blur = max(px * 12.0, 0.06);
                float a = 1.0 - smoothstep(-blur * 0.35, blur * 0.65, d);
                col.a *= a * a;
            } else {
                // Bold 3.0px accent border
                float bw = px * 3.1;
                float a = smoothstep(-bw - px, -bw + px, d) * (1.0 - smoothstep(-px, px, d));
                col.a *= a;
            }
            if (col.a < 0.004) discard;
            out_color = col;
            return;
        }
    }

    // Constant-indexed texture dispatch: 100% guaranteed on every Android Vulkan 1.1 GPU (Adreno/Mali/PowerVR)!
    vec4 tex = vec4(1.0);
    if (in_tex_id == 0)      tex = texture(textures[0], in_uv);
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
