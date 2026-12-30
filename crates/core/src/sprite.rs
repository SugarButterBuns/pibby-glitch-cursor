//! A small RGBA image with just the operations the cursors need.

use std::io::Cursor;

pub type Rgba = [u8; 4];
pub const CLEAR: Rgba = [0, 0, 0, 0];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    width: usize,
    height: usize,
    pixels: Vec<Rgba>,
}

impl Sprite {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, pixels: vec![CLEAR; width * height] }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// All pixels as plain R, G, B, A bytes, row by row.
    pub fn bytes(&self) -> &[u8] {
        self.pixels.as_flattened()
    }

    pub fn get(&self, x: usize, y: usize) -> Rgba {
        self.row(y)[x]
    }

    pub fn set(&mut self, x: usize, y: usize, colour: Rgba) {
        self.row_mut(y)[x] = colour;
    }

    pub fn row(&self, y: usize) -> &[Rgba] {
        &self.pixels[y * self.width..][..self.width]
    }

    pub fn row_mut(&mut self, y: usize) -> &mut [Rgba] {
        &mut self.pixels[y * self.width..][..self.width]
    }

    /// The same image with every pixel changed by `f`.
    pub fn map(&self, f: impl FnMut(Rgba) -> Rgba) -> Self {
        Self { pixels: self.pixels.iter().copied().map(f).collect(), ..*self }
    }

    /// Smallest box around everything visible, as `(x0, y0, x1, y1)` with x1/y1 just outside it.
    pub fn bounds(&self) -> Option<(usize, usize, usize, usize)> {
        let visible = |x: usize, y: usize| self.get(x, y)[3] != 0;
        let mut columns = (0..self.width).filter(|&x| (0..self.height).any(|y| visible(x, y)));
        let mut rows = (0..self.height).filter(|&y| (0..self.width).any(|x| visible(x, y)));
        let (x0, y0) = (columns.next()?, rows.next()?);
        Some((x0, y0, columns.next_back().unwrap_or(x0) + 1, rows.next_back().unwrap_or(y0) + 1))
    }

    /// Copies `other` in at `(left, top)`, replacing what was there. Parts outside are cut off.
    pub fn paste(&mut self, other: &Self, left: usize, top: usize) {
        self.combine(other, left, top, |_, new| new);
    }

    /// Draws `other` over this image at `(left, top)`, blending see-through pixels.
    pub fn draw_over(&mut self, other: &Self, left: usize, top: usize) {
        self.combine(other, left, top, blend);
    }

    fn combine(&mut self, other: &Self, left: usize, top: usize, f: impl Fn(Rgba, Rgba) -> Rgba) {
        for y in 0..other.height.min(self.height.saturating_sub(top)) {
            let row = self.row_mut(top + y).iter_mut().skip(left);
            for (below, &above) in row.zip(other.row(y)) {
                *below = f(*below, above);
            }
        }
    }

    /// Exact enlargement: every pixel becomes a `factor` x `factor` block.
    pub fn enlarged(&self, factor: usize) -> Self {
        let mut out = Self::new(self.width * factor, self.height * factor);
        for y in 0..out.height {
            let source = self.row(y / factor);
            for (x, pixel) in out.row_mut(y).iter_mut().enumerate() {
                *pixel = source[x / factor];
            }
        }
        out
    }

    /// The image in the top-left corner of a transparent square. Windows stretches cursors to a
    /// square; padding first keeps the pixel art from being distorted.
    pub fn padded_square(&self, side: usize) -> Self {
        let mut out = Self::new(side, side);
        out.paste(self, 0, 0);
        out
    }

    pub fn from_png(data: &[u8]) -> Result<Self, png::DecodingError> {
        let mut decoder = png::Decoder::new(Cursor::new(data));
        decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = decoder.read_info()?;
        let size = reader.output_buffer_size().ok_or(png::DecodingError::LimitsExceeded)?;
        let mut buffer = vec![0; size];
        let info = reader.next_frame(&mut buffer)?;
        let pixels: Vec<Rgba> = match info.color_type {
            png::ColorType::GrayscaleAlpha => {
                buffer[..info.buffer_size()].as_chunks().0.iter().map(|&[v, a]| [v, v, v, a]).collect()
            }
            _ => buffer[..info.buffer_size()].as_chunks().0.to_vec(),
        };
        Ok(Self { width: info.width as usize, height: info.height as usize, pixels })
    }

    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        // Flat pixel art compresses best without a prediction filter
        encoder.set_filter(png::Filter::NoFilter);
        let mut writer = encoder.write_header().expect("writing to memory cannot fail");
        writer.write_image_data(self.bytes()).expect("the buffer matches the image size");
        writer.finish().expect("writing to memory cannot fail");
        out
    }
}

/// Puts `above` over `below` with the same whole-number rounding as Pillow's `alpha_composite`.
fn blend(below: Rgba, above: Rgba) -> Rgba {
    const PRECISION: u32 = 7;
    let div255 = |v: u32| ((v >> 8) + v) >> 8;
    let (below_a, above_a) = (u32::from(below[3]), u32::from(above[3]));
    if above_a == 0 {
        return below;
    }
    let alpha = above_a * 255 + below_a * (255 - above_a); // 255 times too big, for precision
    let above_part = above_a * 255 * 255 * (1 << PRECISION) / alpha;
    let below_part = 255 * (1 << PRECISION) - above_part;
    let mix = |i: usize| {
        let sum = u32::from(above[i]) * above_part + u32::from(below[i]) * below_part;
        (div255(sum + (0x80 << PRECISION)) >> PRECISION) as u8
    };
    [mix(0), mix(1), mix(2), div255(alpha + 0x80) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip_keeps_every_pixel() {
        let mut s = Sprite::new(3, 2);
        s.set(0, 0, [1, 2, 3, 4]);
        s.set(2, 1, [255, 0, 7, 255]);
        assert_eq!(Sprite::from_png(&s.to_png()).unwrap(), s);
    }

    #[test]
    fn bounds_and_paste_at_the_edges() {
        let mut dot = Sprite::new(1, 1);
        assert_eq!(dot.bounds(), None);
        dot.set(0, 0, [9, 9, 9, 1]);
        let mut s = Sprite::new(4, 3);
        s.paste(&dot, 3, 2);
        assert_eq!(s.bounds(), Some((3, 2, 4, 3)));
        s.paste(&dot, 4, 3); // completely outside
        s.paste(&dot.enlarged(4), 2, 1); // partly outside
        assert_eq!(s.bounds(), Some((2, 1, 4, 3)));
    }

    #[test]
    fn blending() {
        assert_eq!(blend([10, 20, 30, 255], CLEAR), [10, 20, 30, 255]);
        assert_eq!(blend([10, 20, 30, 255], [1, 2, 3, 255]), [1, 2, 3, 255]);
        assert_eq!(blend(CLEAR, [18, 28, 26, 126]), [18, 28, 26, 126]);
    }
}
