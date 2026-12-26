//! Where items go in Grid, Masonry, and List, and how they move there. Plain numbers, no GPUI.

mod motion;

pub use motion::{Frame, Motion};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The rectangle spanned by two corners, in any order.
    pub fn from_corners(first: (f32, f32), second: (f32, f32)) -> Self {
        Self {
            x: first.0.min(second.0),
            y: first.1.min(second.1),
            width: (first.0 - second.0).abs(),
            height: (first.1 - second.1).abs(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Grid,
    Masonry,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub mode: Mode,
    pub width: f32,
    /// Target column width in Grid and Masonry; in List it scales the row height.
    pub size: f32,
    pub spacing: f32,
    /// Extra height under each Grid or Masonry tile for its name, tags, and colors.
    pub caption_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// Aspect ratios are kept within these so one odd picture cannot fill a whole column.
const NARROWEST: f32 = 0.3;
const WIDEST: f32 = 3.5;

#[derive(Clone, Debug, Default)]
pub struct Layout {
    /// One per item, in the given order. Tops never decrease along the list.
    pub rects: Vec<Rect>,
    pub columns: usize,
    pub content_height: f32,
    tallest: f32,
}

pub fn list_row_height(size: f32) -> f32 {
    (size / 4.0).clamp(36.0, 96.0).round()
}

pub fn column_count(width: f32, size: f32, spacing: f32) -> usize {
    (((width + spacing) / (size + spacing).max(1.0)).floor() as usize).max(1)
}

impl Layout {
    /// `aspect_ratios` are width divided by height, one per item.
    pub fn new(aspect_ratios: &[f32], options: Options) -> Layout {
        let width = options.width.max(1.0);
        let spacing = options.spacing.max(0.0);
        if options.mode == Mode::List {
            let row = list_row_height(options.size);
            let gap = (spacing / 4.0).round();
            let rects: Vec<Rect> =
                (0..aspect_ratios.len()).map(|index| Rect::new(0.0, index as f32 * (row + gap), width, row)).collect();
            let content_height = rects.last().map_or(0.0, Rect::bottom);
            return Layout { rects, columns: 1, content_height, tallest: row };
        }

        let columns = column_count(width, options.size, spacing);
        let column_width = ((width - spacing * (columns - 1) as f32) / columns as f32).max(1.0);
        let mut heights = vec![0.0f32; columns];
        let mut rects = Vec::with_capacity(aspect_ratios.len());
        let mut tallest = 0.0f32;
        for (index, aspect_ratio) in aspect_ratios.iter().enumerate() {
            let (column, top, height) = if options.mode == Mode::Grid {
                let height = column_width + options.caption_height;
                let row = index / columns;
                (index % columns, row as f32 * (height + spacing), height)
            } else {
                let column =
                    heights.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(column, _)| column);
                let ratio = if aspect_ratio.is_finite() { aspect_ratio.clamp(NARROWEST, WIDEST) } else { 1.0 };
                (column, heights[column], column_width / ratio + options.caption_height)
            };
            rects.push(Rect::new(column as f32 * (column_width + spacing), top, column_width, height));
            heights[column] = top + height + spacing;
            tallest = tallest.max(height);
        }
        let content_height = (heights.iter().fold(0.0f32, |a, b| a.max(*b)) - spacing).max(0.0);
        Layout { rects, columns, content_height, tallest }
    }

    /// Indices of items that touch the band from `top` to `bottom`.
    pub fn visible(&self, top: f32, bottom: f32) -> Vec<usize> {
        let start = self.rects.partition_point(|rect| rect.y + self.tallest < top);
        let end = self.rects.partition_point(|rect| rect.y < bottom);
        (start..end.max(start)).filter(|&index| self.rects[index].bottom() > top).collect()
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.visible(y, y + 1.0).into_iter().find(|&index| self.rects[index].contains(x, y))
    }

    /// Indices touched by a selection box.
    pub fn intersecting(&self, area: Rect) -> Vec<usize> {
        self.visible(area.y, area.bottom() + 1.0)
            .into_iter()
            .filter(|&index| self.rects[index].intersects(&area))
            .collect()
    }

    /// The item the arrow keys move to.
    pub fn neighbor(&self, from: usize, direction: Direction) -> Option<usize> {
        let current = *self.rects.get(from)?;
        let center = current.x + current.width / 2.0;
        let middle = current.y + current.height / 2.0;
        match direction {
            Direction::Left | Direction::Right if self.columns == 1 => None,
            Direction::Left | Direction::Right => {
                // Nearest item in the column next door, by vertical middle.
                let step = current.width;
                let beside = |rect: &Rect| {
                    let offset = rect.x - current.x;
                    if direction == Direction::Right {
                        offset > step * 0.5 && offset < step * 1.5 + 64.0
                    } else {
                        -offset > step * 0.5 && -offset < step * 1.5 + 64.0
                    }
                };
                (0..self.rects.len()).filter(|&index| beside(&self.rects[index])).min_by(|&a, &b| {
                    let distance = |index: usize| (self.rects[index].y + self.rects[index].height / 2.0 - middle).abs();
                    distance(a).total_cmp(&distance(b))
                })
            }
            Direction::Up | Direction::Down => {
                let same_column = |rect: &Rect| (rect.x + rect.width / 2.0 - center).abs() < current.width * 0.5;
                let candidates =
                    (0..self.rects.len()).filter(|&index| index != from && same_column(&self.rects[index]));
                if direction == Direction::Down {
                    candidates
                        .filter(|&index| self.rects[index].y > current.y)
                        .min_by(|&a, &b| self.rects[a].y.total_cmp(&self.rects[b].y))
                } else {
                    candidates
                        .filter(|&index| self.rects[index].y < current.y)
                        .max_by(|&a, &b| self.rects[a].y.total_cmp(&self.rects[b].y))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(mode: Mode) -> Options {
        Options { mode, width: 640.0, size: 200.0, spacing: 10.0, caption_height: 0.0 }
    }

    #[test]
    fn columns_fill_the_width_exactly() {
        let layout = Layout::new(&[1.0; 7], options(Mode::Grid));
        assert_eq!(layout.columns, 3);
        assert_eq!(layout.rects[2].right(), 640.0);
        assert_eq!(layout.rects[3].y, layout.rects[0].bottom() + 10.0);
        assert_eq!(layout.content_height, layout.rects[6].bottom());
    }

    #[test]
    fn masonry_places_each_item_in_the_shortest_column_and_never_overlaps() {
        let ratios: Vec<f32> = (0..500).map(|index| 0.5 + (index % 7) as f32 * 0.3).collect();
        let layout = Layout::new(&ratios, options(Mode::Masonry));
        for pair in layout.rects.windows(2) {
            assert!(pair[1].y >= pair[0].y);
        }
        for (index, rect) in layout.rects.iter().enumerate() {
            for other in &layout.rects[index + 1..(index + 12).min(layout.rects.len())] {
                assert!(!rect.intersects(other), "{rect:?} {other:?}");
            }
        }
    }

    #[test]
    fn visible_returns_exactly_the_items_in_the_band() {
        let ratios: Vec<f32> = (0..5000).map(|index| 0.4 + (index % 11) as f32 * 0.25).collect();
        let layout = Layout::new(&ratios, options(Mode::Masonry));
        let (top, bottom) = (12_345.0, 13_100.0);
        let band = Rect::new(0.0, top, 640.0, bottom - top);
        let expected: Vec<usize> = (0..ratios.len()).filter(|&index| layout.rects[index].intersects(&band)).collect();
        assert_eq!(layout.visible(top, bottom), expected);
        assert!(expected.len() < 40);
    }

    #[test]
    fn arrows_move_through_the_grid() {
        let layout = Layout::new(&[1.0; 8], options(Mode::Grid));
        assert_eq!(layout.neighbor(0, Direction::Right), Some(1));
        assert_eq!(layout.neighbor(0, Direction::Left), None);
        assert_eq!(layout.neighbor(1, Direction::Down), Some(4));
        assert_eq!(layout.neighbor(4, Direction::Up), Some(1));
        assert_eq!(layout.neighbor(7, Direction::Down), None);
    }

    #[test]
    fn list_rows_stack_and_extreme_ratios_are_tamed() {
        let list = Layout::new(&[1.0; 3], options(Mode::List));
        assert_eq!(list.rects[1].width, 640.0);
        assert!(list.rects[1].y >= list.rects[0].bottom());
        assert_eq!(list.neighbor(0, Direction::Right), None);
        assert_eq!(list.neighbor(0, Direction::Down), Some(1));
        let masonry = Layout::new(&[0.01, f32::NAN], options(Mode::Masonry));
        assert!(masonry.rects[0].height <= masonry.rects[0].width / NARROWEST + 0.01);
        assert!(masonry.rects[1].height.is_finite());
    }

    #[test]
    fn a_selection_box_takes_what_it_touches() {
        let layout = Layout::new(&[1.0; 6], options(Mode::Grid));
        let area = Rect::from_corners((250.0, 250.0), (10.0, 10.0));
        assert_eq!(layout.intersecting(area), [0, 1, 3, 4]);
        assert_eq!(layout.hit(5.0, 5.0), Some(0));
        assert_eq!(layout.hit(207.0, 5.0), None);
    }
}
