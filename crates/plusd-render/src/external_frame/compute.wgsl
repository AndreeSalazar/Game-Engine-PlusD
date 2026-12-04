struct Colors {
    even: vec4<f32>,
    odd: vec4<f32>,
}

@group(0) @binding(0) var output_image: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var<uniform> colors: Colors;

@compute @workgroup_size(8, 8)
fn fill(@builtin(global_invocation_id) index: vec3<u32>) {
    if any(index.xy >= textureDimensions(output_image)) {
        return;
    }
    let cell = index.xy / vec2<u32>(8);
    let odd = (cell.x + cell.y) % 2u == 1u;
    textureStore(output_image, vec2<i32>(index.xy), select(colors.even, colors.odd, odd));
}