//! What is written in a picture, as text that can be searched and copied. Windows finds the words; how they go together is
//! decided here.
use crate::secrets::looks_secret;

/// A line as Windows found it: how high it stands in the picture, and its words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub y: f32,
    pub h: f32,
    pub words: Vec<String>,
}

/// How much of it is kept. A picture full of small print has less.
pub const MOST: usize = 20_000;

/// Written without spaces between the words: Chinese and Japanese. Korean has them.
fn close(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

/// The words of a line with spaces between them, where the language has any.
fn joined(words: &[String]) -> String {
    let mut s = String::new();
    for w in words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()) {
        if s.chars().next_back().is_some_and(|a| !(close(a) && w.starts_with(close))) {
            s.push(' ');
        }
        s += w;
    }
    s
}

/// All lines, with an empty one where the picture has a gap or goes on elsewhere. A line that opens a door is left out: it was
/// shown once, and should not be found by looking for it.
pub fn text(lines: &[Line]) -> String {
    let mut out = String::new();
    let mut end = None;
    for l in lines {
        let line = joined(&l.words);
        if line.is_empty() || looks_secret(&line) {
            continue;
        }
        if let Some(end) = end {
            let gap = l.y - end;
            // Lines of a paragraph stand closer than a line is high.
            out += if gap > l.h || gap < -2.0 * l.h { "\n\n" } else { "\n" };
        }
        if out.len() + line.len() > MOST {
            break;
        }
        out += &line;
        end = Some(l.y + l.h);
    }
    out.truncate(out.trim_end().len());
    out
}

/// By how much to enlarge a picture before it is read: small letters are read badly, and a large picture takes long. Never beyond
/// the longest side that can be read; one that is longer gets smaller.
pub fn zoom(w: u32, h: u32, longest: u32) -> f32 {
    const PLENTY: f32 = 4_000_000.0;
    let (w, h, longest) = (w.max(1) as f32, h.max(1) as f32, longest.max(1) as f32);
    let fits = longest / w.max(h);
    if w * h <= PLENTY {
        fits.min(2.0)
    } else {
        fits.min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(y: f32, words: &[&str]) -> Line {
        Line { y, h: 20.0, words: words.iter().map(|w| w.to_string()).collect() }
    }

    #[test]
    fn lines_and_paragraphs() {
        let l = [line(0.0, &["Opening", "hours"]), line(24.0, &["from", "eight"]), line(90.0, &["Second", "pier"]), line(8.0, &["Another", "column"])];
        assert_eq!(text(&l), "Opening hours\nfrom eight\n\nSecond pier\n\nAnother column");
        assert_eq!(text(&[]), "");
        assert_eq!(text(&[line(0.0, &["", " "])]), "");
    }
    #[test]
    fn words_of_chinese_and_japanese_stand_together() {
        assert_eq!(text(&[line(0.0, &["設", "定", "を", "開", "く"])]), "設定を開く");
        assert_eq!(text(&[line(0.0, &["設定", "Wi-Fi", "開く"])]), "設定 Wi-Fi 開く");
        assert_eq!(text(&[line(0.0, &["설정", "열기"])]), "설정 열기");
    }
    #[test]
    fn a_password_in_a_picture_is_not_read() {
        let l = [line(0.0, &["Your", "app", "password"]), line(24.0, &["abcd", "efgh", "ijkl", "mnop"]), line(48.0, &["Done"])];
        assert_eq!(text(&l), "Your app password\n\nDone");
    }
    #[test]
    fn a_book_is_cut() {
        let l: Vec<Line> = (0..2000).map(|i| line(i as f32 * 24.0, &["thirty", "letters", "in", "a", "line", "or", "more"])).collect();
        let t = text(&l);
        assert!(t.len() <= MOST && t.len() > MOST - 100 && t.ends_with("more"));
    }
    #[test]
    fn small_pictures_are_enlarged_and_long_ones_fit() {
        assert_eq!(zoom(800, 600, 10_000), 2.0);
        assert_eq!(zoom(3840, 2160, 10_000), 1.0);
        for (w, h) in [(1, 1), (0, 0), (9000, 40), (40, 30_000), (12_000, 12_000), (u32::MAX, 1)] {
            let z = zoom(w, h, 10_000);
            assert!(z.is_finite() && z > 0.0 && w.max(h) as f32 * z <= 10_001.0, "{w}x{h}: {z}");
        }
    }
    #[test]
    fn anything_that_comes_back_is_taken() {
        let mut seed = 7u64;
        let mut roll = |n: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        for _ in 0..2000 {
            let odd = [f32::NAN, f32::INFINITY, -5.0, 0.0, 1e9, 12.0];
            let mut l = vec![];
            for _ in 0..roll(6) {
                let words = (0..roll(4)).map(|_| ["a", "", "é ", "漢", "\n", "\u{0}"][roll(6)].to_string()).collect();
                l.push(Line { y: odd[roll(6)], h: odd[roll(6)], words });
            }
            let t = text(&l);
            assert_eq!(t, t.trim_end());
        }
    }
}
