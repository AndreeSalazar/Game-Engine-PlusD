// Fitted ACES-style output curve. Input and output are linear RGB; the
// sRGB swapchain performs the final display encoding.
vec3 filmicAces(vec3 hdr) {
    vec3 x = max(hdr, vec3(0.0));
    return clamp((x * (2.51 * x + 0.03)) /
                 (x * (2.43 * x + 0.59) + 0.14),
                 vec3(0.0), vec3(1.0));
}
