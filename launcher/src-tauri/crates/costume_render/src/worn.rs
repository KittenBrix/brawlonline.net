//! Things skins put on a fighter that the game draws fine but look wrong in a picture: glasses and chains.

use crate::model::Part;
use std::collections::HashMap;

/// Goes by the name of the material, the file has nothing else that says its glasses.
pub fn is_glasses(name: &[u8]) -> bool {
    let name = name.to_ascii_lowercase();
    [&b"shades"[..], b"glasses"].iter().any(|word| name.windows(word.len()).any(|w| w == *word))
}

/// How wide a chain is, None if the part isnt one: a flat ring of loose links that all hang from one bone.
pub fn chain_size(part: &Part) -> Option<f32> {
    const LINKS: usize = 8;
    let first = part.points.first()?;
    if part.points.iter().any(|p| p.node != first.node) {
        return None;
    }
    let places: Vec<[f32; 3]> = part.points.iter().map(|p| [p.position.x, p.position.y, p.position.z]).collect();
    let side = |k: usize| places.iter().fold((f32::MAX, f32::MIN), |(low, high), p| (low.min(p[k]), high.max(p[k])));
    let sides = [side(0), side(1), side(2)];
    let size = sides.map(|(low, high)| high - low);
    let mut order = [0, 1, 2];
    order.sort_by(|&a, &b| size[a].total_cmp(&size[b]));
    let [thin, across, long] = order;
    if size[thin] > 0.6 * size[long] || size[across] < 0.5 * size[long] {
        return None;
    }
    // Nothing in the middle, thats where the neck goes.
    let from_middle = |p: &[f32; 3], k: usize| (p[k] - (sides[k].0 + sides[k].1) / 2.0) / (size[k] / 2.0);
    if places.iter().any(|p| from_middle(p, across).hypot(from_middle(p, long)) < 0.4) {
        return None;
    }
    (count_pieces(&places, &part.triangles) >= LINKS).then_some(size[across])
}

/// How many pieces dont touch each other.
fn count_pieces(places: &[[f32; 3]], triangles: &[[u32; 3]]) -> usize {
    let mut same: HashMap<[u32; 3], usize> = HashMap::new();
    let id: Vec<usize> = places.iter().enumerate().map(|(i, p)| *same.entry(p.map(f32::to_bits)).or_insert(i)).collect();
    let mut up: Vec<usize> = (0..places.len()).collect();
    fn top(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    for t in triangles {
        let [a, b, c] = t.map(|i| id[i as usize]);
        for other in [b, c] {
            let (x, y) = (top(&mut up, a), top(&mut up, other));
            up[x] = y;
        }
    }
    let mut tops: Vec<usize> = triangles.iter().map(|t| top(&mut up, id[t[0] as usize])).collect();
    tops.sort_unstable();
    tops.dedup();
    tops.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Point, UV_SLOTS};
    use crate::vec3::vec3;

    /// Links around a neck, each a little triangle.
    fn links(count: usize, node: impl Fn(usize) -> i32) -> Part {
        let mut points = Vec::new();
        for i in 0..count {
            let turn = i as f32 / count as f32 * std::f32::consts::TAU;
            for (out, up) in [(1.0, 0.0), (1.1, 0.0), (1.0, 0.1)] {
                let position = vec3(turn.cos() * out, up, turn.sin() * out);
                points.push(Point { position, normal: position, uv: [0.0; UV_SLOTS], alpha: 1.0, node: node(i) });
            }
        }
        let triangles = (0..count as u32).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
        Part { material: 0, bone: 0, late: false, has_colours: false, points, triangles }
    }

    #[test]
    fn a_chain_is_found_and_other_things_are_not() {
        assert!(chain_size(&links(16, |_| 0)).is_some_and(|size| (2.0..2.3).contains(&size)));
        assert_eq!(chain_size(&links(4, |_| 0)), None, "not enough links");
        assert_eq!(chain_size(&links(16, |i| i as i32 % 2)), None, "bends with the body");
        let mut filled = links(16, |_| 0);
        filled.points[0].position = vec3(0.0, 0.0, 0.0);
        assert_eq!(chain_size(&filled), None, "no hole for a neck");
        let mut ring = links(16, |_| 0);
        ring.triangles = (0..15).map(|i| [3 * i, 3 * i + 1, 3 * i + 3]).collect();
        assert_eq!(chain_size(&ring), None, "one piece");
    }

    #[test]
    fn glasses_go_by_name() {
        assert!(is_glasses(b"Shades") && is_glasses(b"SunGlasses_M"));
        assert!(!is_glasses(b"Visor") && !is_glasses(b"ShdSonic") && !is_glasses(b""));
    }
}
