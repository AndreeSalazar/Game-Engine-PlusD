// The host validates ranges against the active index buffer before upload.
struct View {
    eye_aspect: vec4<f32>,
    right_culling: vec4<f32>,
    up_budget: vec4<f32>,
    forward_height: vec4<f32>,
    projection: vec4<f32>,
}

struct Page {
    min_error1: vec4<f32>,
    max_error2: vec4<f32>,
    full_lod1: vec4<u32>,
    lod2_history: vec4<u32>,
}

struct Draw {
    count: u32,
    instances: u32,
    first: u32,
    base: i32,
    first_instance: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read_write> pages: array<Page>;
@group(0) @binding(2) var<storage, read_write> draws: array<Draw>;

fn support(normal: vec3<f32>, low: vec3<f32>, high: vec3<f32>) -> vec3<f32> {
    return select(low, high, normal >= vec3<f32>(0.0));
}

fn intersects(normal: vec3<f32>, offset: f32, low: vec3<f32>, high: vec3<f32>) -> bool {
    let p = support(normal, low, high) * normal;
    return p.x + p.y + p.z + offset >= -0.001 * (1.0 + dot(abs(p), vec3<f32>(1.0)) + abs(offset));
}

fn visible(low: vec3<f32>, high: vec3<f32>) -> bool {
    let inv_focal = 1.0 / view.projection.x;
    let forward = view.forward_height.xyz;
    let x = forward * (view.eye_aspect.w * inv_focal);
    let y = forward * inv_focal;
    let right = view.right_culling.xyz;
    let up = view.up_budget.xyz;
    return intersects(x + right, 0.0, low, high)
        && intersects(x - right, 0.0, low, high)
        && intersects(y + up, 0.0, low, high)
        && intersects(y - up, 0.0, low, high)
        && intersects(forward, -view.projection.y, low, high)
        && intersects(-forward, view.projection.z, low, high);
}

fn level(page: Page, low: vec3<f32>, high: vec3<f32>) -> u32 {
    let closest = clamp(vec3<f32>(0.0), low, high);
    let budget = view.up_budget.w;
    let forward = view.forward_height.xyz;
    let depth = dot(forward, support(-forward, low, high));
    if budget == 0.0 || dot(closest.xz, closest.xz) <= 1600.0 || depth <= view.projection.y {
        return 0u;
    }
    let scale = view.projection.x * view.forward_height.w * 0.5 / depth;
    // History stores level + 1. Zero represents a page with no visible sample yet.
    let history = page.lod2_history.z;
    if page.max_error2.w * scale <= budget * select(1.0, 0.8, history > 0u && history < 3u) {
        return 2u;
    }
    if page.min_error1.w * scale <= budget * select(1.0, 0.8, history == 1u) {
        return 1u;
    }
    return 0u;
}

@compute @workgroup_size(64)
fn select_terrain(@builtin(global_invocation_id) id: vec3<u32>) {
    let slot = id.x;
    if slot >= arrayLength(&pages) || slot >= arrayLength(&draws) {
        return;
    }
    let page = pages[slot];
    let low = page.min_error1.xyz - view.eye_aspect.xyz;
    let high = page.max_error2.xyz - view.eye_aspect.xyz;
    if view.right_culling.w != 0.0 && !visible(low, high) {
        draws[slot] = Draw(0u, 0u, 0u, 0, 0u);
        return;
    }
    let lod = level(page, low, high);
    var range = page.full_lod1.xy;
    switch lod {
        case 1u: { range = page.full_lod1.zw; }
        case 2u: { range = page.lod2_history.xy; }
        default: {}
    }
    pages[slot].lod2_history.z = lod + 1u;
    draws[slot] = Draw(range.y, 1u, range.x, 0, 0u);
}
