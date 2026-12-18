uniform float noise;
uniform float saturation;
uniform vec4 bg_color;
// Brightness cap with a soft knee (0 = off; see BackgroundEffect::max_brightness).
uniform float max_brightness;

// Sin-less white noise by David Hoskins (MIT License).
// https://www.shadertoy.com/view/4djSRW
float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

vec3 saturate(vec3 color, float sat) {
    const vec3 w = vec3(0.2126, 0.7152, 0.0722);
    return mix(vec3(dot(color, w)), color, sat);
}

vec4 postprocess(vec4 color) {
    if (saturation != 1.0) {
        color.rgb = saturate(color.rgb, saturation);
    }

    if (max_brightness > 0.0 && color.a > 0.0) {
        // Premultiplied: work on the straight color's luminance.
        float lum = dot(color.rgb / color.a, vec3(0.2126, 0.7152, 0.0722));
        float knee = max_brightness * 0.6;
        if (lum > knee) {
            float room = max_brightness - knee;
            float target = knee + room * (1.0 - exp(-(lum - knee) / room));
            color.rgb *= target / lum;
        }
    }

    if (noise > 0.0) {
        vec2 uv = gl_FragCoord.xy;
        color.rgb += (hash12(uv) - 0.5) * noise;
    }

    // Mix bg_color behind the texture (both premultiplied alpha).
    color = color + bg_color * (1.0 - color.a);

    return color;
}
