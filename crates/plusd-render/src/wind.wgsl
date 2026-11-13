fn wind_offset(height: f32, origin: vec2<f32>, cutoff: f32, strength: f32, phase: f32) -> vec3<f32> {
    if strength <= 0.0 || cutoff < 0.0 {
        return vec3(0.0);
    }
    let breeze = sin(phase * 18.8495559 + dot(origin, vec2(0.41, 0.28)));
    return vec3(0.21, 0.0, 0.12) * breeze * strength * height;
}
