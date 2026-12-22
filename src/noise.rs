//! "Randomness" that is always the same for the same position. The maps use
//! it for rough edges, and the material patterns for cracks and speckles.

/// A number from 0 to 1 that looks random, but is always the same for the
/// same x, y and seed.
pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    // Multiplying by big odd numbers and mixing the bits scrambles the
    // input. `wrapping_mul` lets the numbers overflow (wrap around), which
    // Rust otherwise reports as an error in debug builds.
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth noise from 0 to 1: a value from `hash` every `size` cells, and
/// smooth blends in between. Neighboring cells get similar values, so it
/// makes blobs instead of salt and pepper. Always the same for the same input.
pub fn noise(x: i32, y: i32, size: i32, seed: u32) -> f32 {
    // The grid square (x, y) is in, and where in it (0 to 1).
    let (gx, gy) = (x.div_euclid(size), y.div_euclid(size));
    let fx = x.rem_euclid(size) as f32 / size as f32;
    let fy = y.rem_euclid(size) as f32 / size as f32;
    // Smoothstep: blends slowly near the grid points, so there are no
    // visible creases.
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let top = hash(gx, gy, seed) * (1.0 - sx) + hash(gx + 1, gy, seed) * sx;
    let bottom = hash(gx, gy + 1, seed) * (1.0 - sx) + hash(gx + 1, gy + 1, seed) * sx;
    top * (1.0 - sy) + bottom * sy
}
