#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
precision highp int;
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

// What the color is turned from and to. This is what `Conversion::apply` of
// `backend::renderer::colorspace` does, and it has to give the same.
// The transfer functions: 0 linear, 1 sRGB, 2 gamma 2.2, 3 PQ.
uniform mat3 color_matrix;
uniform int src_transfer;
uniform int dst_transfer;
uniform float src_nits_per_unit;
uniform float dst_nits_per_unit;

// SMPTE ST 2084
const float PQ_M1 = 0.1593017578125;
const float PQ_M2 = 78.84375;
const float PQ_C1 = 0.8359375;
const float PQ_C2 = 18.8515625;
const float PQ_C3 = 18.6875;

float to_linear(int transfer, float encoded) {
    float e = max(encoded, 0.0);
    if (transfer == 1) {
        return e <= 0.04045 ? e / 12.92 : pow((e + 0.055) / 1.055, 2.4);
    }
    if (transfer == 2) {
        return pow(e, 2.2);
    }
    if (transfer == 3) {
        float p = pow(min(e, 1.0), 1.0 / PQ_M2);
        return pow(max(p - PQ_C1, 0.0) / (PQ_C2 - PQ_C3 * p), 1.0 / PQ_M1);
    }
    return e;
}

float from_linear(int transfer, float light) {
    float l = max(light, 0.0);
    if (transfer == 1) {
        return l <= 0.0031308 ? l * 12.92 : 1.055 * pow(l, 1.0 / 2.4) - 0.055;
    }
    if (transfer == 2) {
        return pow(l, 1.0 / 2.2);
    }
    if (transfer == 3) {
        // the formula gives 7e-7 for no light; black has to be black
        if (l <= 0.0) {
            return 0.0;
        }
        float p = pow(min(l, 1.0), PQ_M1);
        return pow((PQ_C1 + PQ_C2 * p) / (1.0 + PQ_C3 * p), PQ_M2);
    }
    return l;
}

void main() {
    vec4 color = texture2D(tex, v_coords);

#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif

    // the textures are premultiplied: the color is converted without the alpha
    vec3 rgb = color.a > 0.0 ? color.rgb / color.a : vec3(0.0);
    vec3 light = vec3(
        to_linear(src_transfer, rgb.r),
        to_linear(src_transfer, rgb.g),
        to_linear(src_transfer, rgb.b)
    ) * src_nits_per_unit;
    vec3 nits = max(color_matrix * light, 0.0) / dst_nits_per_unit;
    rgb = vec3(
        from_linear(dst_transfer, nits.r),
        from_linear(dst_transfer, nits.g),
        from_linear(dst_transfer, nits.b)
    );
    color = vec4(rgb * color.a, color.a) * alpha;

#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif

    gl_FragColor = color;
}
