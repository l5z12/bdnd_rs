//! QR code PNG decoder and crisp Unicode half-block renderer for CLI and Ratatui.

use bdnd::{Error, Result};
use qrcode::{Color as QrColor, QrCode};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use std::io::Cursor;

/// Square boolean module grid (`true` = dark module).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    pub width: usize,
    pub height: usize,
    pub modules: Vec<bool>,
}

impl QrMatrix {
    /// Encode a payload string directly into a pixel-perfect module matrix.
    pub fn from_text(text: &str) -> Result<Self> {
        let code = QrCode::new(text.as_bytes())
            .map_err(|e| Error::Config(format!("QR encode failed: {e}")))?;
        let width = code.width();
        let modules = code
            .to_colors()
            .into_iter()
            .map(|c| matches!(c, QrColor::Dark))
            .collect();
        Ok(Self {
            width,
            height: width,
            modules,
        })
    }

    /// Decode a PNG QR image into a crisp [`QrMatrix`].
    ///
    /// First tries decoding the exact QR payload via `rqrr` and re-encoding it cleanly
    /// (eliminating any server-side logos/blur/JPEG-like artifacts). If no grid can be
    /// decoded, falls back to downsampling the dark bounding box of the PNG.
    pub fn from_png_bytes(bytes: &[u8]) -> Result<Self> {
        let (width, height, luma) = decode_png_to_luma(bytes)?;
        let mut prepared =
            rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| luma[y * width + x]);
        for grid in prepared.detect_grids() {
            if let Ok((_meta, content)) = grid.decode()
                && !content.is_empty()
                && let Ok(matrix) = Self::from_text(&content)
            {
                return Ok(matrix);
            }
        }
        downsample_fallback(width, height, &luma)
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> bool {
        if x < self.width && y < self.height {
            self.modules[y * self.width + x]
        } else {
            false
        }
    }

    fn padded_get(&self, x: usize, y: usize, quiet_zone: usize) -> bool {
        if x < quiet_zone || y < quiet_zone {
            return false;
        }
        self.get(x - quiet_zone, y - quiet_zone)
    }

    /// Render paired half-block rows without ANSI escape codes (for `NO_COLOR` / tests).
    pub fn render_plain(&self, quiet_zone: usize) -> String {
        let w = self.width + quiet_zone * 2;
        let h = self.height + quiet_zone * 2;
        let mut out = String::new();
        for y in (0..h).step_by(2) {
            for x in 0..w {
                let top = self.padded_get(x, y, quiet_zone);
                let bot = self.padded_get(x, y + 1, quiet_zone);
                out.push(half_block(top, bot));
            }
            out.push('\n');
        }
        out
    }

    /// Render paired half-block rows with explicit black-on-white ANSI colors so phone cameras
    /// scan reliably on both dark and light terminals.
    pub fn render_ansi(&self, quiet_zone: usize) -> String {
        let w = self.width + quiet_zone * 2;
        let h = self.height + quiet_zone * 2;
        let mut out = String::new();
        for y in (0..h).step_by(2) {
            out.push_str("\x1b[30;47m");
            for x in 0..w {
                let top = self.padded_get(x, y, quiet_zone);
                let bot = self.padded_get(x, y + 1, quiet_zone);
                out.push(half_block(top, bot));
            }
            out.push_str("\x1b[0m\n");
        }
        out
    }

    /// Convert into styled Ratatui lines (`fg = Black`, `bg = White`) for the TUI QR modal.
    pub fn to_ratatui_lines(&self, quiet_zone: usize) -> Vec<Line<'static>> {
        let w = self.width + quiet_zone * 2;
        let h = self.height + quiet_zone * 2;
        let style = Style::new().fg(Color::Black).bg(Color::White);
        let mut lines = Vec::with_capacity(h.div_ceil(2));
        for y in (0..h).step_by(2) {
            let mut row = String::with_capacity(w);
            for x in 0..w {
                let top = self.padded_get(x, y, quiet_zone);
                let bot = self.padded_get(x, y + 1, quiet_zone);
                row.push(half_block(top, bot));
            }
            lines.push(Line::from(Span::styled(row, style)));
        }
        lines
    }
}

#[inline]
fn half_block(top_dark: bool, bot_dark: bool) -> char {
    match (top_dark, bot_dark) {
        (true, true) => '█',
        (true, false) => '▀',
        (false, true) => '▄',
        (false, false) => ' ',
    }
}

fn decode_png_to_luma(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| Error::Config(format!("failed to decode QR PNG: {e}")))?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| Error::Config("QR PNG exceeds supported buffer size".into()))?;
    let mut buf = vec![0u8; buf_size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| Error::Config(format!("failed to read QR PNG frame: {e}")))?;
    let width = info.width as usize;
    let height = info.height as usize;
    let pixels = &buf[..info.buffer_size()];
    let mut luma = Vec::with_capacity(width * height);

    let composite_white = |v: u8, a: u8| -> u8 {
        let vf = u16::from(v);
        let af = u16::from(a);
        ((vf * af + 255 * (255 - af)) / 255) as u8
    };

    match info.color_type {
        png::ColorType::Grayscale => {
            luma.extend_from_slice(&pixels[..width * height]);
        }
        png::ColorType::GrayscaleAlpha => {
            for px in pixels.as_chunks::<2>().0.iter().take(width * height) {
                luma.push(composite_white(px[0], px[1]));
            }
        }
        png::ColorType::Rgb => {
            for px in pixels.as_chunks::<3>().0.iter().take(width * height) {
                let y = (299 * u32::from(px[0]) + 587 * u32::from(px[1]) + 114 * u32::from(px[2]))
                    / 1000;
                luma.push(y as u8);
            }
        }
        png::ColorType::Rgba => {
            for px in pixels.as_chunks::<4>().0.iter().take(width * height) {
                let r = composite_white(px[0], px[3]);
                let g = composite_white(px[1], px[3]);
                let b = composite_white(px[2], px[3]);
                let y = (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000;
                luma.push(y as u8);
            }
        }
        other => {
            return Err(Error::Config(format!(
                "unsupported QR PNG color type: {other:?}"
            )));
        }
    }
    Ok((width, height, luma))
}

fn downsample_fallback(width: usize, height: usize, luma: &[u8]) -> Result<QrMatrix> {
    if width == 0 || height == 0 || luma.len() < width * height {
        return Err(Error::Config("empty QR PNG image".into()));
    }
    let mut min_x = width;
    let mut max_x = 0usize;
    let mut min_y = height;
    let mut max_y = 0usize;
    let mut found = false;
    for y in 0..height {
        for x in 0..width {
            if luma[y * width + x] < 128 {
                found = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if !found {
        return Err(Error::Config("QR PNG contains no dark pixels".into()));
    }
    let box_w = max_x - min_x + 1;
    let box_h = max_y - min_y + 1;
    let side = box_w.max(box_h);
    let target = side.min(37);
    let mut modules = vec![false; target * target];
    for ty in 0..target {
        let sy = min_y + ((ty * box_h) / target).min(box_h - 1);
        for tx in 0..target {
            let sx = min_x + ((tx * box_w) / target).min(box_w - 1);
            modules[ty * target + tx] = luma[sy * width + sx] < 128;
        }
    }
    Ok(QrMatrix {
        width: target,
        height: target,
        modules,
    })
}

#[cfg(test)]
mod tests {
    use super::QrMatrix;

    fn encode_matrix_to_png(matrix: &QrMatrix, scale: usize, margin: usize) -> Vec<u8> {
        let side = (matrix.width + margin * 2) * scale;
        let mut pixels = vec![255u8; side * side];
        for y in 0..matrix.height {
            for x in 0..matrix.width {
                if matrix.get(x, y) {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = (x + margin) * scale + sx;
                            let py = (y + margin) * scale + sy;
                            pixels[py * side + px] = 0;
                        }
                    }
                }
            }
        }
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, side as u32, side as u32);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&pixels).unwrap();
        }
        png_bytes
    }

    #[test]
    fn test_qr_png_roundtrip_and_renderers() {
        let original = QrMatrix::from_text("https://passport.baidu.com/v2/qrcode/demo123").unwrap();
        let png = encode_matrix_to_png(&original, 4, 4);
        let decoded = QrMatrix::from_png_bytes(&png).unwrap();
        assert_eq!(decoded, original);

        let plain = decoded.render_plain(2);
        assert!(plain.contains('█') || plain.contains('▀') || plain.contains('▄'));
        let ansi = decoded.render_ansi(2);
        assert!(ansi.contains("\x1b[30;47m"));
        assert!(ansi.contains("\x1b[0m"));
        let lines = decoded.to_ratatui_lines(2);
        assert_eq!(lines.len(), (decoded.height + 4).div_ceil(2));
    }

    #[test]
    fn test_qr_fallback_non_qr_monochrome_png() {
        let side = 16usize;
        let mut pixels = vec![255u8; side * side];
        for y in 4..12 {
            for x in 4..12 {
                pixels[y * side + x] = 0;
            }
        }
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, side as u32, side as u32);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&pixels).unwrap();
        }
        let mat = QrMatrix::from_png_bytes(&png_bytes).unwrap();
        assert_eq!(mat.width, 8);
        assert_eq!(mat.height, 8);
        assert!(mat.get(0, 0));
    }
}
