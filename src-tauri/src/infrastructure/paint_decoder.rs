/// Decodificador de pintura multicolor por triangulo (`paint_color` / `slic3rpe:mmu_segmentation`)
/// y segmentacion horizontal por altura de capa (`custom_gcode_per_layer.xml`).

#[derive(Debug, Clone)]
pub struct PaintedSubTriangle {
    pub verts: [[f64; 3]; 3],
    pub extruder: usize,
}

#[derive(Debug, Clone)]
pub struct LayerColorBand {
    pub top_z: f64,
    pub extruder: Option<usize>,
    pub color_hex: Option<String>,
}

const MAX_PAINT_SUBDIV_DEPTH: usize = 6;

fn parse_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

struct ReverseHexCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> ReverseHexCursor<'a> {
    fn new(hex: &'a str) -> Self {
        let trimmed = hex.trim().as_bytes();
        Self {
            bytes: trimmed,
            pos: trimmed.len(),
        }
    }

    fn next_nibble(&mut self) -> Option<u8> {
        while self.pos > 0 {
            self.pos -= 1;
            if let Some(n) = parse_nibble(self.bytes[self.pos]) {
                return Some(n);
            }
        }
        None
    }
}

fn mid(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        (a[0] + b[0]) * 0.5,
        (a[1] + b[1]) * 0.5,
        (a[2] + b[2]) * 0.5,
    ]
}

fn child_triangles(tri: [[f64; 3]; 3], split_sides: u8, special_side: usize) -> Vec<[[f64; 3]; 3]> {
    let a = tri[special_side % 3];
    let b = tri[(special_side + 1) % 3];
    let c = tri[(special_side + 2) % 3];
    let mab = mid(a, b);
    let mbc = mid(b, c);
    let mca = mid(c, a);

    match split_sides {
        1 => vec![[c, a, mab], [mab, b, c]],
        2 => vec![[a, b, mbc], [a, mbc, mca], [mca, mbc, c]],
        _ => vec![[a, mab, mca], [mab, b, mbc], [mca, mbc, c], [mab, mbc, mca]],
    }
}

fn skip_subtree(cursor: &mut ReverseHexCursor<'_>, default_extruder: usize) -> usize {
    let Some(code) = cursor.next_nibble() else {
        return default_extruder;
    };
    let split_sides = code & 0b0011;
    if split_sides == 0 {
        let upper = (code >> 2) & 0b0011;
        return match upper {
            0 => default_extruder,
            1 => 1,
            2 => 2,
            _ => cursor
                .next_nibble()
                .map(|ext| 3 + ext as usize)
                .unwrap_or(default_extruder),
        };
    }

    let child_count = (split_sides as usize) + 1;
    let mut first_ext = default_extruder;
    for i in 0..child_count {
        let ext = skip_subtree(cursor, default_extruder);
        if i == 0 {
            first_ext = ext;
        }
    }
    first_ext
}

fn decode_node(
    cursor: &mut ReverseHexCursor<'_>,
    tri: [[f64; 3]; 3],
    default_extruder: usize,
    depth: usize,
    out: &mut Vec<PaintedSubTriangle>,
) {
    let Some(code) = cursor.next_nibble() else {
        out.push(PaintedSubTriangle {
            verts: tri,
            extruder: default_extruder,
        });
        return;
    };

    let split_sides = code & 0b0011;
    let upper = (code >> 2) & 0b0011;

    if split_sides == 0 {
        let extruder = match upper {
            0 => default_extruder,
            1 => 1,
            2 => 2,
            _ => cursor
                .next_nibble()
                .map(|ext| 3 + ext as usize)
                .unwrap_or(default_extruder),
        };
        out.push(PaintedSubTriangle {
            verts: tri,
            extruder,
        });
        return;
    }

    let special_side = (upper as usize) % 3;
    let children = child_triangles(tri, split_sides, special_side);

    if depth >= MAX_PAINT_SUBDIV_DEPTH {
        let mut first_ext = default_extruder;
        for (i, _) in children.into_iter().rev().enumerate() {
            let ext = skip_subtree(cursor, default_extruder);
            if i == 0 {
                first_ext = ext;
            }
        }
        out.push(PaintedSubTriangle {
            verts: tri,
            extruder: first_ext,
        });
        return;
    }

    for child in children.into_iter().rev() {
        decode_node(cursor, child, default_extruder, depth + 1, out);
    }
}

/// Comprueba de forma rapida si `paint_color` corresponde a un triangulo hoja sin subdivision.
pub fn is_simple_unsplit_paint_color(hex: &str, default_extruder: usize) -> Option<usize> {
    let mut cursor = ReverseHexCursor::new(hex);
    let Some(code) = cursor.next_nibble() else {
        return Some(default_extruder);
    };
    let split_sides = code & 0b0011;
    if split_sides != 0 {
        return None;
    }
    let upper = (code >> 2) & 0b0011;
    let ext = match upper {
        0 => default_extruder,
        1 => 1,
        2 => 2,
        _ => cursor
            .next_nibble()
            .map(|e| 3 + e as usize)
            .unwrap_or(default_extruder),
    };
    Some(ext)
}

fn accumulate_leaf_counts(
    cursor: &mut ReverseHexCursor<'_>,
    default_extruder: usize,
    counts: &mut [u32; 16],
    overflow: &mut (usize, u32),
) {
    let Some(code) = cursor.next_nibble() else {
        let slot = default_extruder.min(15);
        counts[slot] += 1;
        return;
    };
    let split_sides = code & 0b0011;
    let upper = (code >> 2) & 0b0011;
    if split_sides == 0 {
        let ext = match upper {
            0 => default_extruder,
            1 => 1,
            2 => 2,
            _ => cursor
                .next_nibble()
                .map(|e| 3 + e as usize)
                .unwrap_or(default_extruder),
        };
        if ext < 16 {
            counts[ext] += 1;
        } else {
            overflow.1 += 1;
            overflow.0 = ext;
        }
        return;
    }

    let child_count = (split_sides as usize) + 1;
    for _ in 0..child_count {
        accumulate_leaf_counts(cursor, default_extruder, counts, overflow);
    }
}

/// Obtiene el extrusor dominante de `paint_color` sin asignar sub-triangulos (para previews simplificadas).
pub fn dominant_paint_extruder(hex: &str, default_extruder: usize) -> usize {
    if hex.trim().is_empty() {
        return default_extruder;
    }
    if let Some(ext) = is_simple_unsplit_paint_color(hex, default_extruder) {
        return ext;
    }
    let mut cursor = ReverseHexCursor::new(hex);
    let mut counts = [0u32; 16];
    let mut overflow = (default_extruder, 0u32);
    accumulate_leaf_counts(&mut cursor, default_extruder, &mut counts, &mut overflow);

    let mut best_ext = default_extruder;
    let mut best_count = 0u32;
    for (ext, &cnt) in counts.iter().enumerate() {
        if cnt > best_count {
            best_count = cnt;
            best_ext = ext;
        }
    }
    if overflow.1 > best_count {
        best_ext = overflow.0;
    }
    if best_ext == 0 {
        default_extruder
    } else {
        best_ext
    }
}

/// Decodifica la cadena hexadecimal `paint_color` de Bambu Studio / OrcaSlicer / PrusaSlicer
/// en uno o mas sub-triangulos etiquetados con su extrusor (base 1).
pub fn decode_paint_color(
    hex: &str,
    tri: [[f64; 3]; 3],
    default_extruder: usize,
) -> Vec<PaintedSubTriangle> {
    if hex.trim().is_empty() {
        return vec![PaintedSubTriangle {
            verts: tri,
            extruder: default_extruder,
        }];
    }

    if let Some(ext) = is_simple_unsplit_paint_color(hex, default_extruder) {
        return vec![PaintedSubTriangle {
            verts: tri,
            extruder: ext,
        }];
    }

    let mut cursor = ReverseHexCursor::new(hex);
    let mut out = Vec::with_capacity(8);
    decode_node(&mut cursor, tri, default_extruder, 0, &mut out);
    out
}

fn lerp_point(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn clip_triangle_at_z(
    tri: [[f64; 3]; 3],
    z_offset: f64,
    z_cut: f64,
) -> (Vec<[[f64; 3]; 3]>, Vec<[[f64; 3]; 3]>) {
    const EPS: f64 = 1e-6;
    let d = [
        (tri[0][2] - z_offset) - z_cut,
        (tri[1][2] - z_offset) - z_cut,
        (tri[2][2] - z_offset) - z_cut,
    ];

    if d[0] <= EPS && d[1] <= EPS && d[2] <= EPS {
        return (vec![tri], Vec::new());
    }
    if d[0] >= -EPS && d[1] >= -EPS && d[2] >= -EPS {
        return (Vec::new(), vec![tri]);
    }

    let above_flags = [d[0] > 0.0, d[1] > 0.0, d[2] > 0.0];
    let above_count = above_flags.iter().filter(|&&f| f).count();

    let lone_above = above_count == 1;
    let i0 = if lone_above {
        above_flags.iter().position(|&f| f).unwrap_or(0)
    } else {
        above_flags.iter().position(|&f| !f).unwrap_or(0)
    };
    let i1 = (i0 + 1) % 3;
    let i2 = (i0 + 2) % 3;

    let denom01 = d[i0] - d[i1];
    let denom02 = d[i0] - d[i2];
    let t01 = if denom01.abs() > 1e-12 {
        (d[i0] / denom01).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let t02 = if denom02.abs() > 1e-12 {
        (d[i0] / denom02).clamp(0.0, 1.0)
    } else {
        0.5
    };

    let p01 = lerp_point(tri[i0], tri[i1], t01);
    let p02 = lerp_point(tri[i0], tri[i2], t02);

    let lone_tri = [tri[i0], p01, p02];
    let quad_t1 = [p01, tri[i1], tri[i2]];
    let quad_t2 = [p01, tri[i2], p02];

    if lone_above {
        (vec![quad_t1, quad_t2], vec![lone_tri])
    } else {
        (vec![lone_tri], vec![quad_t1, quad_t2])
    }
}

/// Recorta un triangulo en bandas horizontales segun los cambios de color por altura `top_z`.
/// `bands` debe estar ordenado ascendentemente por `top_z`.
pub fn split_triangle_by_z_bands(
    tri: [[f64; 3]; 3],
    z_offset: f64,
    bands: &[LayerColorBand],
) -> Vec<([[f64; 3]; 3], Option<usize>)> {
    if bands.is_empty() {
        return vec![(tri, None)];
    }

    let mut result = Vec::new();
    let mut current = vec![tri];

    for (idx, band) in bands.iter().enumerate().rev() {
        let mut next_below = Vec::new();
        for t in current {
            let (below, above) = clip_triangle_at_z(t, z_offset, band.top_z);
            for a in above {
                result.push((a, Some(idx)));
            }
            next_below.extend(below);
        }
        current = next_below;
        if current.is_empty() {
            break;
        }
    }

    for rem in current {
        result.push((rem, None));
    }

    result
}
