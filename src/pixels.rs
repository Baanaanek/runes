//! Pixel fonts: the pixel tool and the raster preview.
//!
//! The pixel tool works on the font's grid (Font Info → grid spacing). Every
//! pixel is an ordinary closed square path that covers exactly one grid cell,
//! so pixel drawings export, interpolate and edit like any other outline.
//!
//! The raster preview samples a rune's outline the way a screen does at a
//! given size in pixels per em, so a designer can judge how it holds up on
//! screen without exporting the font first.

use crate::model::{Font, Layer, RPath, Shape, P};
use crate::render::layer_contours;

/// A cell of the pixel grid: column and row, counted from the origin.
pub type Cell = (i64, i64);

/// The cell that holds a point.
pub fn cell_at(pos: P, size: f64) -> Cell {
    let size = size.max(1.0);
    ((pos.x / size).floor() as i64, (pos.y / size).floor() as i64)
}

/// The square path that fills a cell, running counter-clockwise like the
/// other outer contours the tools draw.
pub fn cell_square(cell: Cell, size: f64) -> RPath {
    let size = size.max(1.0);
    RPath::rectangle(cell.0 as f64 * size, cell.1 as f64 * size, size, size)
}

/// Index of the shape that is the pixel of `cell`: a closed path of four
/// straight corners that covers exactly that cell, in either direction.
pub fn pixel_shape(layer: &Layer, cell: Cell, size: f64) -> Option<usize> {
    let size = size.max(1.0);
    let (x, y) = (cell.0 as f64 * size, cell.1 as f64 * size);
    let corners = [
        P::new(x, y),
        P::new(x + size, y),
        P::new(x + size, y + size),
        P::new(x, y + size),
    ];
    let close = |a: P, b: P| (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5;
    layer.shapes.iter().position(|shape| {
        let Shape::Path { path } = shape else {
            return false;
        };
        path.closed
            && path.nodes.len() == 4
            && (0..4).all(|index| path.is_line_segment(index, (index + 1) % 4))
            && corners
                .iter()
                .all(|corner| path.nodes.iter().any(|node| close(node.pos, *corner)))
    })
}

/// Sets (`on`) or clears the pixel of a cell. Tells whether the layer changed.
pub fn set_pixel(layer: &mut Layer, cell: Cell, size: f64, on: bool) -> bool {
    match (pixel_shape(layer, cell, size), on) {
        (None, true) => {
            layer.shapes.push(Shape::Path {
                path: cell_square(cell, size),
            });
            true
        }
        (Some(index), false) => {
            layer.shapes.remove(index);
            true
        }
        _ => false,
    }
}

/// Every cell a straight stroke from `a` to `b` passes, in order, so a quick
/// drag leaves no gaps between the pixels it sets.
pub fn cells_between(a: P, b: P, size: f64) -> Vec<Cell> {
    let (start, end) = (cell_at(a, size), cell_at(b, size));
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let steps = dx.abs().max(dy.abs());
    let mut cells = Vec::with_capacity(steps as usize + 1);
    for step in 0..=steps {
        let t = if steps == 0 {
            0.0
        } else {
            step as f64 / steps as f64
        };
        let cell = (
            start.0 + (dx as f64 * t).round() as i64,
            start.1 + (dy as f64 * t).round() as i64,
        );
        if cells.last() != Some(&cell) {
            cells.push(cell);
        }
    }
    cells
}

/// A rune sampled on a pixel grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    /// Edge of one pixel in font units.
    pub cell: f64,
    /// Font position of the lower left corner of the first pixel.
    pub origin: P,
    pub columns: usize,
    pub rows: usize,
    /// Share of each pixel the outline covers, row by row from the bottom.
    pub coverage: Vec<f32>,
}

impl Raster {
    pub fn at(&self, column: usize, row: usize) -> f32 {
        self.coverage[row * self.columns + column]
    }
}

/// Samples per pixel along each axis; 4 × 4 gives sixteen levels of grey.
const SAMPLES: usize = 4;
/// Raster sizes the preview offers, in pixels per em.
pub const PREVIEW_SIZES: [u32; 7] = [9, 11, 12, 16, 24, 32, 48];
/// Largest grid the preview computes, to stay quick on huge sizes.
const MAX_CELLS: usize = 40_000;

/// Samples a layer at `ppem` pixels per em between the vertical limits
/// `bottom` and `top`, with pixel edges on the origin like a screen
/// rasterizer places them. Overlapping contours count once (non-zero rule).
pub fn rasterize(
    font: &Font,
    layer: &Layer,
    master: usize,
    ppem: u32,
    bottom: f64,
    top: f64,
) -> Raster {
    let cell = font.units_per_em / f64::from(ppem.max(1));
    let first_row = (bottom.min(0.0) / cell).floor() as i64;
    let last_row = (top.max(0.0) / cell).ceil() as i64;
    let columns = ((layer.width.max(cell) / cell).ceil() as usize).max(1);
    let mut rows = (last_row - first_row).max(1) as usize;
    if columns * rows > MAX_CELLS {
        rows = (MAX_CELLS / columns).max(1);
    }
    let origin = P::new(0.0, first_row as f64 * cell);
    let polygons: Vec<Vec<P>> = layer_contours(font, layer, master)
        .into_iter()
        .filter(|contour| contour.closed && contour.points.len() >= 3)
        .map(|contour| contour.points)
        .collect();
    let mut coverage = vec![0.0_f32; columns * rows];
    let step = cell / SAMPLES as f64;
    for row in 0..rows {
        for column in 0..columns {
            let mut inside = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let point = P::new(
                        origin.x + column as f64 * cell + (sx as f64 + 0.5) * step,
                        origin.y + row as f64 * cell + (sy as f64 + 0.5) * step,
                    );
                    if winding(point, &polygons) != 0 {
                        inside += 1;
                    }
                }
            }
            coverage[row * columns + column] = inside as f32 / (SAMPLES * SAMPLES) as f32;
        }
    }
    Raster {
        cell,
        origin,
        columns,
        rows,
        coverage,
    }
}

/// Winding number of `point` against closed polygons.
fn winding(point: P, polygons: &[Vec<P>]) -> i32 {
    let mut total = 0;
    for polygon in polygons {
        let count = polygon.len();
        for index in 0..count {
            let a = polygon[index];
            let b = polygon[(index + 1) % count];
            if a.y <= point.y {
                if b.y > point.y && cross(a, b, point) > 0.0 {
                    total += 1;
                }
            } else if b.y <= point.y && cross(a, b, point) < 0.0 {
                total -= 1;
            }
        }
    }
    total
}

fn cross(a: P, b: P, point: P) -> f64 {
    (b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_layer() -> Layer {
        Layer::new_master(1, "Regular", 0, 1000.0)
    }

    #[test]
    fn cells_follow_the_grid_and_negative_coordinates() {
        assert_eq!(cell_at(P::new(0.0, 0.0), 50.0), (0, 0));
        assert_eq!(cell_at(P::new(49.9, 99.9), 50.0), (0, 1));
        assert_eq!(cell_at(P::new(-0.1, -50.0), 50.0), (-1, -1));
    }

    #[test]
    fn setting_twice_adds_one_square_and_clearing_removes_it() {
        let mut layer = empty_layer();
        layer.shapes.clear();
        assert!(set_pixel(&mut layer, (2, 3), 50.0, true));
        assert!(!set_pixel(&mut layer, (2, 3), 50.0, true), "already set");
        assert_eq!(layer.shapes.len(), 1);
        assert_eq!(pixel_shape(&layer, (2, 3), 50.0), Some(0));
        assert_eq!(pixel_shape(&layer, (3, 3), 50.0), None);
        assert!(set_pixel(&mut layer, (2, 3), 50.0, false));
        assert!(layer.shapes.is_empty());
    }

    #[test]
    fn a_reversed_square_still_counts_as_the_pixel() {
        let mut layer = empty_layer();
        let mut square = cell_square((1, 1), 50.0);
        square.reverse_direction();
        layer.shapes = vec![Shape::Path { path: square }];
        assert_eq!(pixel_shape(&layer, (1, 1), 50.0), Some(0));
    }

    #[test]
    fn a_fast_stroke_leaves_no_gap() {
        let cells = cells_between(P::new(10.0, 10.0), P::new(510.0, 110.0), 50.0);
        assert_eq!(cells.first(), Some(&(0, 0)));
        assert_eq!(cells.last(), Some(&(10, 2)));
        for pair in cells.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(
                (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1,
                "{a:?} → {b:?}"
            );
        }
        assert_eq!(
            cells_between(P::new(5.0, 5.0), P::new(6.0, 6.0), 50.0),
            [(0, 0)]
        );
    }

    #[test]
    fn the_raster_covers_a_square_exactly() {
        let mut font = Font::new("Pixel");
        font.units_per_em = 1000.0;
        let mut layer = empty_layer();
        // Pixels of 100 units at 10 ppem on a 1000-unit em.
        layer.shapes = vec![Shape::Path {
            path: RPath::rectangle(100.0, 0.0, 200.0, 300.0),
        }];
        let raster = rasterize(&font, &layer, 0, 10, -200.0, 800.0);
        assert_eq!(raster.cell, 100.0);
        assert_eq!(raster.columns, 10);
        assert_eq!(raster.rows, 10);
        assert_eq!(raster.origin, P::new(0.0, -200.0));
        let baseline = 2;
        assert_eq!(raster.at(1, baseline), 1.0);
        assert_eq!(raster.at(2, baseline + 2), 1.0);
        assert_eq!(raster.at(0, baseline), 0.0);
        assert_eq!(raster.at(3, baseline), 0.0);
        assert_eq!(raster.at(1, baseline + 3), 0.0);
        assert_eq!(raster.at(1, baseline - 1), 0.0);
    }

    #[test]
    fn half_covered_pixels_are_grey() {
        let mut font = Font::new("Pixel");
        font.units_per_em = 1000.0;
        let mut layer = empty_layer();
        layer.shapes = vec![Shape::Path {
            path: RPath::rectangle(0.0, 0.0, 50.0, 100.0),
        }];
        let raster = rasterize(&font, &layer, 0, 10, 0.0, 100.0);
        assert_eq!(raster.at(0, 0), 0.5);
    }
}
