use super::{Layer, SceneProbe, read_mesh};
use std::collections::BTreeMap;
use std::error::Error;

const CELL_SIZE: f32 = 4.0;
const MIN_CELL_AREA: f32 = 0.55;
const MIN_UP_NORMAL: f32 = 0.68;
const PROBE_LIFT: f32 = 0.45;
const PROBE_RADIUS: f32 = 10.0;
const PROBE_STRENGTH: f32 = 0.52;
const MIN_SPACING: f32 = 1.75;
const MAX_TRIANGLES: usize = 3_000_000;

#[derive(Default)]
struct Cell {
    area: f32,
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 3],
}

struct Candidate {
    source: usize,
    area: f32,
    probe: SceneProbe,
}

pub(super) fn from_layers(
    layers: &[Layer],
    budget: usize,
) -> Result<(Vec<SceneProbe>, usize), Box<dyn Error>> {
    if budget == 0 {
        return Ok((Vec::new(), 0));
    }

    let mut candidates = Vec::new();
    let mut triangle_count = 0usize;
    for (source, layer) in layers.iter().enumerate() {
        if !layer.irradiance_from_mesh {
            continue;
        }
        let mesh = read_mesh(&layer.path, false)?;
        triangle_count = triangle_count.saturating_add(mesh.indices.len() / 3);
        if triangle_count > MAX_TRIANGLES {
            return Err("las capas de irradiancia exceden 3 millones de triángulos".into());
        }

        let mut cells = BTreeMap::<(i32, i32, i32), Cell>::new();
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let Some(a) = mesh.vertices.get(triangle[0] as usize) else {
                continue;
            };
            let Some(b) = mesh.vertices.get(triangle[1] as usize) else {
                continue;
            };
            let Some(c) = mesh.vertices.get(triangle[2] as usize) else {
                continue;
            };
            if a.iter().chain(b).chain(c).any(|v| !v.is_finite()) {
                continue;
            }

            let mut normal = [0.0; 3];
            let mut color = [0.0; 3];
            for vertex in [a, b, c] {
                for axis in 0..3 {
                    normal[axis] += vertex[axis + 3] / 3.0;
                    color[axis] += vertex[axis + 6] / 3.0;
                }
            }
            let normal_length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            if normal_length < 0.0001 {
                continue;
            }
            for component in &mut normal {
                *component /= normal_length;
            }
            if normal[1] < MIN_UP_NORMAL {
                continue;
            }

            let edge_a = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let edge_b = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                edge_a[1] * edge_b[2] - edge_a[2] * edge_b[1],
                edge_a[2] * edge_b[0] - edge_a[0] * edge_b[2],
                edge_a[0] * edge_b[1] - edge_a[1] * edge_b[0],
            ];
            let area =
                0.5 * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
            if !area.is_finite() || area < 0.0001 {
                continue;
            }

            let center = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            let key = (
                (center[0] / CELL_SIZE).floor() as i32,
                (center[2] / CELL_SIZE).floor() as i32,
                (center[1] * 2.0).round() as i32,
            );
            let cell = cells.entry(key).or_default();
            cell.area += area;
            for axis in 0..3 {
                cell.position[axis] += center[axis] * area;
                cell.normal[axis] += normal[axis] * area;
                cell.color[axis] += color[axis] * area;
            }
        }

        for cell in cells
            .into_values()
            .filter(|cell| cell.area >= MIN_CELL_AREA)
        {
            let inverse_area = 1.0 / cell.area;
            let position = [
                cell.position[0] * inverse_area,
                cell.position[1] * inverse_area + PROBE_LIFT,
                cell.position[2] * inverse_area,
            ];
            let mut normal = cell.normal.map(|component| component * inverse_area);
            let normal_length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            if !normal_length.is_finite() || normal_length < 0.0001 {
                continue;
            }
            for component in &mut normal {
                *component /= normal_length;
            }
            let direction = [normal[0] * 0.35, normal[1] * 0.35 + 0.93, normal[2] * 0.35];
            let direction_length = (direction[0] * direction[0]
                + direction[1] * direction[1]
                + direction[2] * direction[2])
                .sqrt();
            let tint = cell
                .color
                .map(|component| (component * inverse_area).clamp(0.0, 1.0));
            candidates.push(Candidate {
                source,
                area: cell.area,
                probe: SceneProbe {
                    position,
                    radius: PROBE_RADIUS,
                    direction: direction.map(|component| component / direction_length),
                    strength: PROBE_STRENGTH,
                    tint: Some(tint),
                },
            });
        }
    }

    let candidate_count = candidates.len();
    candidates.sort_by(|a, b| {
        b.area
            .total_cmp(&a.area)
            .then_with(|| a.source.cmp(&b.source))
    });

    let mut selected = Vec::with_capacity(budget.min(candidates.len()));
    let mut used = vec![false; candidates.len()];

    // Seed every marked layer once before filling the remaining budget by coverage.
    for source in 0..layers.len() {
        if selected.len() == budget {
            break;
        }
        if let Some(index) = candidates
            .iter()
            .enumerate()
            .find_map(|(index, candidate)| {
                (!used[index] && candidate.source == source).then_some(index)
            })
        {
            used[index] = true;
            selected.push(index);
        }
    }

    while selected.len() < budget {
        let mut best: Option<(usize, f32)> = None;
        for (index, candidate) in candidates.iter().enumerate() {
            if used[index] {
                continue;
            }
            let nearest = selected
                .iter()
                .map(|&picked| {
                    distance(candidate.probe.position, candidates[picked].probe.position)
                })
                .fold(f32::INFINITY, f32::min);
            if nearest < MIN_SPACING {
                continue;
            }
            let spread = if nearest.is_finite() {
                0.45 + (nearest / 12.0).clamp(0.0, 1.5)
            } else {
                1.0
            };
            let score = candidate.area * spread;
            if best.is_none_or(|(_, current)| score > current) {
                best = Some((index, score));
            }
        }
        let Some((index, _)) = best else {
            break;
        };
        used[index] = true;
        selected.push(index);
    }

    Ok((
        selected
            .into_iter()
            .map(|index| candidates[index].probe.clone())
            .collect(),
        candidate_count,
    ))
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
