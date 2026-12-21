uniform float noise;
uniform float saturation;
uniform vec4 bg_color;
// Brightness cap with a soft knee (0 = off; see BackgroundEffect::max_brightness).
uniform float max_brightness;
// Brightness floor (0 = off). Set: squeeze brightness into min..max (see
// BackgroundEffect::min_brightness).
uniform float min_brightness;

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

    if (min_brightness > 0.0 && color.a > 0.0) {
        // Premultiplied: work on the straight color.
        vec3 c = color.rgb / color.a;
        float lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
        float hi = max_brightness > 0.0 ? max(max_brightness, min_brightness) : 1.0;
        float target = mix(min_brightness, hi, clamp(lum, 0.0, 1.0));
        // Same hue around the new brightness; colorfulness kept, scaled down only as much
        // as needed to stay in 0..1.
        vec3 d = c - lum;
        float k = 1.0;
        float dmax = max(d.r, max(d.g, d.b));
        float dmin = min(d.r, min(d.g, d.b));
        if (dmax > 0.0) k = min(k, (1.0 - target) / dmax);
        if (dmin < 0.0) k = min(k, target / -dmin);
        color.rgb = (target + d * k) * color.a;
    } else if (max_brightness > 0.0 && color.a > 0.0) {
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
