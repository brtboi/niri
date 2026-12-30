precision highp float;

#if defined(DEBUG_FLAGS)
uniform float niri_tint;
#endif

uniform float niri_alpha;
uniform float niri_scale;

uniform vec2 niri_size;
varying vec2 niri_v_coords;

uniform sampler2D niri_tex;

// Element coords (0..1 across the output) to homogeneous workspace coords (logical px). The
// inverse of the workspace's move/scale/tilt, so a tilt is a true perspective warp.
uniform mat3 out_to_ws;
// Workspace coords to texture coords.
uniform mat3 ws_to_tex;
// Visible part of the workspace after cropping: x0, y0, x1, y1 in workspace coords.
uniform vec4 crop_rect;
uniform float corner_radius;
uniform float opacity;

float niri_rounding_alpha(vec2 coords, vec2 size, vec4 corner_radius);

void main() {
    vec3 h = out_to_ws * vec3(niri_v_coords, 1.0);
    // Behind the camera.
    if (h.z <= 0.0) {
        gl_FragColor = vec4(0.0);
        return;
    }

    vec2 p = h.xy / h.z;
    if (p.x < crop_rect.x || p.y < crop_rect.y || p.x > crop_rect.z || p.y > crop_rect.w) {
        gl_FragColor = vec4(0.0);
        return;
    }

    vec2 tex = (ws_to_tex * vec3(p, 1.0)).st;
    vec4 color = vec4(0.0);
    if (0.0 <= tex.x && tex.x <= 1.0 && 0.0 <= tex.y && tex.y <= 1.0)
        color = texture2D(niri_tex, tex);

    color *= niri_rounding_alpha(p - crop_rect.xy, crop_rect.zw - crop_rect.xy, vec4(corner_radius));
    color *= opacity * niri_alpha;

#if defined(DEBUG_FLAGS)
    if (niri_tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif

    gl_FragColor = color;
}
