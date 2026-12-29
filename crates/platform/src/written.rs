//! Reads what is written in a picture, with the reader Windows has for that. It works on this PC, without asking anybody.
use crate::image::{scaled, Pixels};
use smooth_core::written::{text, zoom, Line};
use windows::core::Result;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

/// Smaller than this and Windows does not look at it.
const LEAST: u32 = 64;

pub struct Reader(OcrEngine);

impl Reader {
    /// For one of the languages the user has, or else for any that Windows can read. Nothing if there is none.
    pub fn new() -> Option<Self> {
        let any = || OcrEngine::AvailableRecognizerLanguages().ok()?.into_iter().find_map(|l| OcrEngine::TryCreateFromLanguage(&l).ok());
        OcrEngine::TryCreateFromUserProfileLanguages().ok().or_else(any).map(Self)
    }
    /// What is written there, an empty text for nothing.
    pub fn read(&self, p: &Pixels) -> Result<String> {
        let k = zoom(p.w, p.h, OcrEngine::MaxImageDimension()?);
        let size = |n: u32| ((n as f32 * k).round() as u32).max(1);
        let larger;
        let p = if k == 1.0 {
            p
        } else {
            larger = scaled(p, size(p.w), size(p.h))?;
            &larger
        };
        let p = &*padded(p);
        let w = DataWriter::new()?;
        w.WriteBytes(&p.bgra)?;
        let b = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32, BitmapAlphaMode::Premultiplied)?;
        let found = self.0.RecognizeAsync(&b)?.join()?;
        let mut lines = vec![];
        for l in found.Lines()? {
            let mut line = Line::default();
            for w in l.Words()? {
                let r = w.BoundingRect()?;
                let (top, end) = if line.words.is_empty() { (r.Y, r.Y + r.Height) } else { (line.y.min(r.Y), (line.y + line.h).max(r.Y + r.Height)) };
                (line.y, line.h) = (top, end - top);
                line.words.push(w.Text()?.to_string_lossy());
            }
            lines.push(line);
        }
        Ok(text(&lines))
    }
}

/// With a margin in the colour of its corner, if it is too small to be looked at.
fn padded(p: &Pixels) -> std::borrow::Cow<'_, Pixels> {
    use std::borrow::Cow;
    let (w, h) = (p.w.max(LEAST), p.h.max(LEAST));
    let Some(corner) = p.bgra.first_chunk::<4>().filter(|_| (w, h) != (p.w, p.h)) else { return Cow::Borrowed(p) };
    let mut bgra = corner.repeat((w * h) as usize);
    let (x, y) = ((w - p.w) / 2, (h - p.h) / 2);
    for (i, row) in p.bgra.chunks_exact(p.w as usize * 4).enumerate() {
        let at = ((y as usize + i) * w as usize + x as usize) * 4;
        bgra[at..at + row.len()].copy_from_slice(row);
    }
    Cow::Owned(Pixels { w, h, bgra })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_small_picture_gets_a_margin() {
        for (w, h) in [(1, 1), (10, 200), (200, 7), (63, 63)] {
            let p = Pixels { w, h, bgra: (0..w * h).flat_map(|i| [9, 8, 7, i as u8]).collect() };
            let q = padded(&p);
            assert_eq!((q.w, q.h, q.bgra.len()), (w.max(64), h.max(64), (w.max(64) * h.max(64) * 4) as usize));
            let (x, y) = ((q.w - w) / 2, (q.h - h) / 2);
            for (i, row) in p.bgra.chunks_exact(w as usize * 4).enumerate() {
                let at = ((y as usize + i) * q.w as usize + x as usize) * 4;
                assert_eq!(&q.bgra[at..at + row.len()], row);
            }
        }
        let p = Pixels { w: 64, h: 70, bgra: vec![1; 64 * 70 * 4] };
        assert!(matches!(padded(&p), std::borrow::Cow::Borrowed(_)));
        assert_eq!(padded(&Pixels { w: 0, h: 0, bgra: vec![] }).w, 0);
    }
    /// Windows brings its reader, but not everywhere (Server, Wine).
    #[test]
    fn reads_nothing_in_an_empty_picture() {
        if let Some(r) = Reader::new() {
            assert_eq!(r.read(&Pixels { w: 200, h: 100, bgra: vec![255; 200 * 100 * 4] }).unwrap(), "");
        }
    }
}
