#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform float niri_scale;

uniform vec2 geo_size;
uniform vec4 corner_radius;
uniform mat3 input_to_geo;
// Fade-in width from the geometry edge, logical px (0 = hard edge). Only set
// by the postprocess_and_clip program (feathered background effects).
uniform float feather;

float niri_rounding_alpha(vec2 coords, vec2 size, vec4 corner_radius);
vec4 postprocess(vec4 color);

void main() {
    vec3 coords_geo = input_to_geo * vec3(v_coords, 1.0);

    // Sample the texture.
    vec4 color = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif

    color = postprocess(color);

    if (coords_geo.x < 0.0 || 1.0 < coords_geo.x || coords_geo.y < 0.0 || 1.0 < coords_geo.y) {
        // Clip outside geometry.
        color = vec4(0.0);
    } else {
        // Apply corner rounding inside geometry.
        color = color * niri_rounding_alpha(coords_geo.xy * geo_size, geo_size, corner_radius);

        if (feather > 0.0) {
            // Distance inside the rounded geometry (top-left radius for all corners).
            vec2 half_size = geo_size * 0.5;
            float r = min(corner_radius.x, min(half_size.x, half_size.y));
            vec2 q = abs(coords_geo.xy * geo_size - half_size) - (half_size - vec2(r));
            float inside = r - length(max(q, 0.0)) - min(max(q.x, q.y), 0.0);
            // Ease-in (t^2): a faint blurred layer over sharp content already
            // reads as blurry, so opacity has to start very low for the
            // blur to look like it builds up evenly.
            float t = clamp(inside / feather, 0.0, 1.0);
            color = color * (t * t);
        }
    }

    // Apply final alpha and tint.
    color = color * alpha;

#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif

    gl_FragColor = color;
}
