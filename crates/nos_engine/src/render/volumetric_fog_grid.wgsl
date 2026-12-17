// The volumetric fog's picture and how it's read (see `volumetric_fog.rs`):
// shared by what fills it, the surfaces (`nos_vertex_lit.wgsl`) and what's
// behind them.
//
// It's a flat picture of a block of cells in front of the view: `columns` by
// `lines` over the screen, `slices` deep, each slice a tile of the picture. For
// each cell it has the fog between the eye and the cell's far side: the light
// it sends to the eye (rgb) and how much of what's behind it it hides (a). Its
// first row says how the rest is laid out, so a surface's shader, which can't
// be given numbers for each view, finds it in the picture.

#define_import_path nos::volumetric_fog

struct FogGrid {
    columns: u32,
    lines: u32,
    slices: u32,
    // Tiles beside each other in the picture.
    across: u32,
    // How far the last slice ends from the eye, metres.
    reach: f32,
}

// Tells the picture from another one, or one not drawn yet.
const GRID_MARK: f32 = 1234.0;
const SLICE_GROWTH: f32 = 4.0;

// How far from the eye slice `slice` starts: each is a little deeper than the
// one before.
fn slice_start(grid: FogGrid, slice: f32) -> f32 {
    return grid.reach * (exp(SLICE_GROWTH * slice / f32(grid.slices)) - 1.0) / (exp(SLICE_GROWTH) - 1.0);
}

// The slice `distance` from the eye is in, and how far into it.
fn slice_at(grid: FogGrid, distance: f32) -> f32 {
    let share = clamp(distance / grid.reach, 0.0, 1.0);
    return f32(grid.slices) * log(1.0 + share * (exp(SLICE_GROWTH) - 1.0)) / SLICE_GROWTH;
}

// Where slice `slice`'s tile begins in the picture, under the first row.
fn tile_corner(grid: FogGrid, slice: u32) -> vec2<u32> {
    return vec2<u32>((slice % grid.across) * grid.columns, (slice / grid.across) * grid.lines + 1u);
}

// The first row: how the picture is laid out.
fn written_grid(grid: FogGrid, texel: u32) -> vec4<f32> {
    if texel == 0u {
        return vec4<f32>(GRID_MARK, grid.reach, f32(grid.slices), f32(grid.across));
    }
    return vec4<f32>(f32(grid.columns), f32(grid.lines), 0.0, GRID_MARK);
}

fn read_tile(picture: texture_2d<f32>, smooth_sampler: sampler, grid: FogGrid, uv: vec2<f32>, slice: u32) -> vec4<f32> {
    let size = vec2<f32>(f32(grid.columns), f32(grid.lines));
    // Never half of the next tile.
    let cell = clamp(uv * size, vec2<f32>(0.5), size - 0.5);
    let texel = vec2<f32>(tile_corner(grid, slice)) + cell;
    return textureSampleLevel(picture, smooth_sampler, texel / vec2<f32>(textureDimensions(picture)), 0.0);
}

// The fog between the eye and a place `distance` away, seen at `uv` of the
// view: rgb the light it sends, a how much of what's there it hides. None when
// `picture` isn't the fog's.
fn fog_at(picture: texture_2d<f32>, smooth_sampler: sampler, uv: vec2<f32>, distance: f32) -> vec4<f32> {
    if textureDimensions(picture).x < 2u {
        return vec4<f32>(0.0);
    }
    let first = textureLoad(picture, vec2<i32>(0, 0), 0);
    let second = textureLoad(picture, vec2<i32>(1, 0), 0);
    if first.x != GRID_MARK || second.w != GRID_MARK {
        return vec4<f32>(0.0);
    }
    let grid = FogGrid(u32(second.x), u32(second.y), u32(first.z), u32(first.w), first.y);
    let at = slice_at(grid, distance);
    let slice = min(u32(at), grid.slices - 1u);
    let end = read_tile(picture, smooth_sampler, grid, uv, slice);
    var start = vec4<f32>(0.0);
    if slice > 0u {
        start = read_tile(picture, smooth_sampler, grid, uv, slice - 1u);
    }
    return mix(start, end, at - f32(slice));
}
