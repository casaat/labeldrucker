//! A label design — text or image, pictograms, frame — rendered to a [`Page`].
//!
//! Layout across the head (top to bottom) is the 96-dot printable band; along
//! the tape the label is `length` dots long. Inside the frame the content row
//! is: `[icon] [separator] text-or-image [separator] [icon]`.

use crate::Page;
use crate::draw::{Canvas, Rect};
pub use crate::frames::{Category, Frame, FrameStyle};
use crate::page::{DOTS_PER_MM, HEAD_DOTS};
use crate::text::{self, Align, Font, VAlign};

/// A grayscale picture as the label's content instead of text.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Row-major, 0 = black.
    pub gray: Vec<u8>,
    /// Darker than this prints.
    pub threshold: u8,
    /// Error-diffused grays (photos) instead of the threshold (drawings).
    pub dither: bool,
}

/// Everything that makes up a label.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Label {
    /// Length along the tape, in dots.
    pub length: usize,
    pub text: String,
    pub align: Align,
    /// Top, middle or bottom of the text area.
    pub valign: VAlign,
    /// Letters stacked one below the other for a label stuck upright:
    /// 0 = normal text along the tape, 90 = the first letter at the start
    /// of the tape, 270 = at its end. Each letter stands upright then.
    pub rotate: u16,
    /// Two lines: size of the second line against the first (1 = same).
    pub line2_scale: f32,
    /// Two lines: gap between them, as a share of the first line's height.
    pub line_gap: f32,
    /// Fixed font size in dots; `None` fits the text to the space.
    pub size_px: Option<f32>,
    pub icon_left: Option<char>,
    pub icon_right: Option<char>,
    /// Icon size as a fraction of the content height.
    pub icon_scale: f32,
    /// A thin line between icons and text.
    pub separator: bool,
    pub frame: Frame,
    pub invert: bool,
    /// Blank space at the start and end of the label (the cut edges), dots.
    pub end_margin: f32,
    /// Top of the content area across the band, as a fraction of the band
    /// (0 = top edge). Lets text sit in one half, e.g. for folded tab labels.
    pub area_from: f32,
    /// Bottom of the content area across the band, as a fraction (1 = bottom edge).
    pub area_to: f32,
    /// Dots across the printed band: the printer's, not part of the design.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub height: usize,
    /// The user's own pictures used as icons, by their code point (see
    /// [`crate::icons::custom`]): supplied by the app, not part of the design.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub custom_icons: Vec<(char, std::sync::Arc<Picture>)>,
}

impl Default for Label {
    fn default() -> Self {
        Self {
            length: 40 * DOTS_PER_MM,
            text: String::new(),
            align: Align::Center,
            valign: VAlign::Center,
            rotate: 0,
            line2_scale: 1.0,
            line_gap: 0.15,
            size_px: None,
            icon_left: None,
            icon_right: None,
            icon_scale: 0.9,
            separator: false,
            frame: Frame::default(),
            invert: false,
            end_margin: DEFAULT_END_MARGIN,
            area_from: 0.0,
            area_to: 1.0,
            height: HEAD_DOTS,
            custom_icons: Vec::new(),
        }
    }
}

/// Default blank space at each cut edge: 2 mm.
pub const DEFAULT_END_MARGIN: f32 = 0.5 * DOTS_PER_MM as f32;

/// Where things go, for a given length.
struct Layout {
    icons: [Option<(char, Rect)>; 2],
    separators: Vec<Rect>,
    body: Rect,
}

impl Label {
    /// The band height in dots (a deserialized label has none: E16's).
    fn band(&self) -> usize {
        if self.height == 0 { HEAD_DOTS } else { self.height.min(crate::page::MAX_DOTS) }
    }

    /// The text with one letter per line (a space leaves a gap), for
    /// stacked letters.
    fn stacked(&self) -> String {
        self.text.chars().filter(|c| *c != '\n' && *c != '\r').map(|c| if c == ' ' { String::new() } else { c.to_string() }).collect::<Vec<_>>().join("\n")
    }

    /// The two lines, when the text has exactly two (and runs along the tape).
    pub fn two_lines(&self) -> Option<(String, String)> {
        if matches!(self.rotate, 90 | 270) {
            return None;
        }
        let lines: Vec<&str> = self.text.trim_end_matches(['\n', '\r']).lines().collect();
        (lines.len() == 2 && !lines.iter().all(|l| l.trim().is_empty())).then(|| (lines[0].to_string(), lines[1].to_string()))
    }

    /// Two lines in `w` × `h`: font size of line 1, height of line 1, gap,
    /// height of line 2. Both lines share one ink height (capitals only:
    /// no room for descenders), so they fill the box top to bottom.
    fn two_line_metrics(&self, font: &impl Font, w: f32, h: f32) -> (f32, f32, f32, f32) {
        const P: f32 = 100.0;
        let (a, b) = self.two_lines().unwrap_or_default();
        let r = self.line2_scale.clamp(0.3, 1.5);
        let g = self.line_gap.clamp(0.0, 1.0);
        let (up, down) = text::ink(font, &format!("{a}{b}"), P);
        let unit = (up + down) / P; // ink height per px of font size
        let s = self.size_px.unwrap_or_else(|| {
            let by_h = h / (unit * (1.0 + g + r));
            let w1 = text::measure(font, &a, P).0 / P;
            let w2 = text::measure(font, &b, P).0 / P * r;
            let by_w = if w1.max(w2) > 0.0 { w / w1.max(w2) } else { by_h };
            by_h.min(by_w)
        });
        let h1 = unit * s;
        (s, h1, g * h1, h1 * r)
    }

    /// The rows of the band the content may use (top, bottom), in dots.
    fn rows(&self) -> (f32, f32) {
        let b = self.band() as f32;
        let (a, z) = (self.area_from.clamp(0.0, 1.0) * b, self.area_to.clamp(0.0, 1.0) * b);
        if z - a >= 8.0 { (a, z) } else { (0.0, b) }
    }

    fn custom(&self, ch: char) -> Option<&Picture> {
        self.custom_icons.iter().find(|(c, _)| *c == ch).map(|(_, p)| &**p)
    }

    /// Width / height of icon `ch`.
    fn icon_aspect(&self, ch: char) -> f32 {
        match self.custom(ch) {
            Some(p) if p.height > 0 => p.width as f32 / p.height as f32,
            Some(_) => 1.0,
            None => crate::icons::aspect(ch),
        }
    }

    fn icon_gap(&self) -> f32 {
        self.frame.padding.max(4.0) * if self.separator { 2.0 } else { 1.0 }
    }

    fn layout(&self, content: Rect) -> Layout {
        let side = (content.h() * self.icon_scale).min(content.w() / 2.0).max(0.0);
        let gap = self.icon_gap();
        let sep_w = self.frame.thickness.clamp(1.0, 3.0);
        let mut body = content;
        let mut icons = [None, None];
        let mut separators = Vec::new();
        // Wide pictograms get their width (at most half the content each),
        // a narrower box then shrinks them in height.
        let size = |ch: char| {
            let a = self.icon_aspect(ch).max(0.1);
            let w = (side * a).min(content.w() / 2.0);
            (w, w / a)
        };
        if let Some(ch) = self.icon_left {
            let (w, h) = size(ch);
            let y0 = content.y0 + (content.h() - h) / 2.0;
            icons[0] = Some((ch, Rect::new(content.x0, y0, content.x0 + w, y0 + h)));
            body.x0 += w + gap;
            if self.separator {
                let x = content.x0 + w + gap / 2.0 - sep_w / 2.0;
                separators.push(Rect::new(x, content.y0, x + sep_w, content.y1));
            }
        }
        if let Some(ch) = self.icon_right {
            let (w, h) = size(ch);
            let y0 = content.y0 + (content.h() - h) / 2.0;
            icons[1] = Some((ch, Rect::new(content.x1 - w, y0, content.x1, y0 + h)));
            body.x1 -= w + gap;
            if self.separator {
                let x = content.x1 - w - gap / 2.0 - sep_w / 2.0;
                separators.push(Rect::new(x, content.y0, x + sep_w, content.y1));
            }
        }
        Layout { icons, separators, body }
    }

    /// Render to a printable page. `font` sets the text, `icons` the
    /// pictograms ([`crate::icons::font`]); `picture` replaces the text.
    pub fn render(&self, font: &impl Font, icons: &impl Font, picture: Option<&Picture>) -> Page {
        self.canvas(font, icons, picture).to_page()
    }

    /// The part of a label `width` dots long inside the end margins.
    fn area(&self, width: usize) -> Rect {
        let m = self.end_margin.clamp(0.0, width as f32 / 4.0);
        let (y0, y1) = self.rows();
        Rect::new(m, y0, width as f32 - m, y1)
    }

    pub fn canvas(&self, font: &impl Font, icons: &impl Font, picture: Option<&Picture>) -> Canvas {
        let mut c = Canvas::new(self.length.max(8), self.band());
        let area = self.area(c.width);
        let content = self.frame.draw(&mut c, area, icons);
        let l = self.layout(content);
        for (ch, r) in l.icons.iter().flatten() {
            match self.custom(*ch) {
                Some(p) => c.picture(p, *r, 0),
                None => crate::icons::draw(&mut c, icons, *ch, *r),
            }
        }
        for s in &l.separators {
            c.fill_rect(*s, 1.0);
        }
        match picture {
            Some(p) => {
                let align = match self.align {
                    Align::Left => -1,
                    Align::Center => 0,
                    Align::Right => 1,
                };
                c.picture(p, l.body, align);
            }
            None if !self.text.trim().is_empty() && matches!(self.rotate, 90 | 270) => {
                // Stack the letters in a box turned by 90°, then turn it in: the
        // letters come out upright for a label stuck on edge.
                let b = l.body;
                let (tw, th) = (b.h().max(1.0) as usize, b.w().max(1.0) as usize);
                let mut t = Canvas::new(tw, th);
                let stacked = self.stacked();
                text::draw_v(&mut t, font, &stacked, Rect::new(0.0, 0.0, tw as f32, th as f32), self.size_px, self.align, self.valign);
                let (x0, y0, x1, y1) = (b.x0.round() as i32, b.y0.round() as i32, b.x1.round() as i32, b.y1.round() as i32);
                for ty in 0..th {
                    for tx in 0..tw {
                        let v = t.get(tx, ty);
                        if v > 0.0 {
                            let (x, y) = if self.rotate == 90 {
                                (x0 + ty as i32, y1 - 1 - tx as i32)
                            } else {
                                (x1 - 1 - ty as i32, y0 + tx as i32)
                            };
                            c.add(x, y, v);
                        }
                    }
                }
            }
            None if self.two_lines().is_some() => {
                let (a, b) = self.two_lines().unwrap_or_default();
                let (s, h1, gap, h2) = self.two_line_metrics(font, l.body.w(), l.body.h());
                let r = self.line2_scale.clamp(0.3, 1.5);
                let block = h1 + gap + h2;
                let free = (l.body.h() - block).max(0.0);
                let y0 = l.body.y0
                    + match self.valign {
                        VAlign::Top => 0.0,
                        VAlign::Center => free / 2.0,
                        VAlign::Bottom => free,
                    };
                let r1 = Rect::new(l.body.x0, y0, l.body.x1, y0 + h1);
                let r2 = Rect::new(l.body.x0, y0 + h1 + gap, l.body.x1, y0 + h1 + gap + h2);
                text::draw_v(&mut c, font, &a, r1, Some(s), self.align, VAlign::Center);
                text::draw_v(&mut c, font, &b, r2, Some(s * r), self.align, VAlign::Center);
            }
            None if !self.text.trim().is_empty() => {
                text::draw_v(&mut c, font, &self.text, l.body, self.size_px, self.align, self.valign);
            }
            None => {}
        }
        if self.invert {
            c.invert();
        }
        c
    }

    /// The length (in dots) at which the content fits snugly: text at its
    /// set size (or as large as the height allows), plus icons and frame.
    pub fn natural_length(&self, font: &impl Font, icons: &impl Font, picture: Option<&Picture>) -> usize {
        // The frame's horizontal overhead does not depend on the length.
        const PROBE: usize = 2000;
        let mut probe = Canvas::new(PROBE, self.band());
        let (y0, y1) = self.rows();
        let area = Rect::new(self.end_margin, y0, PROBE as f32 - self.end_margin, y1);
        let content = self.frame.draw(&mut probe, area, icons);
        let l = self.layout(content);
        let overhead = PROBE as f32 - l.body.w();
        let body = match picture {
            Some(p) if p.height > 0 => p.width as f32 * l.body.h() / p.height as f32,
            Some(_) => 0.0,
            None if self.text.trim().is_empty() => 0.0,
            None if self.two_lines().is_some() => {
                let (a, b) = self.two_lines().unwrap_or_default();
                let (s, ..) = self.two_line_metrics(font, f32::MAX / 4.0, l.body.h());
                let r = self.line2_scale.clamp(0.3, 1.5);
                text::measure(font, &a, s).0.max(text::measure(font, &b, s * r).0)
            }
            None if matches!(self.rotate, 90 | 270) => {
                // Stacked: the widest letter spans the band, the lines run along the tape.
                let stacked = self.stacked();
                let size = self.size_px.unwrap_or_else(|| text::fit_size(font, &stacked, l.body.h(), f32::MAX / 4.0));
                text::measure(font, &stacked, size).1
            }
            None => {
                let size = self.size_px.unwrap_or_else(|| text::fit_size(font, &self.text, f32::MAX / 4.0, l.body.h()));
                text::measure(font, &self.text, size).0
            }
        };
        (overhead + body + 2.0).ceil().max(self.band() as f32 / 2.0) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons;

    fn font() -> Option<crate::text::FontVec> {
        let data = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf").ok()?;
        crate::text::load_font(data, 0).ok()
    }

    #[test]
    fn every_frame_style_renders_inside_the_page() {
        let icon_font = icons::font();
        for &style in FrameStyle::ALL {
            let label = Label {
                length: 320,
                frame: Frame { style, ..Frame::default() },
                icon_left: Some('\u{f015}'),
                ..Label::default()
            };
            let c = label.canvas(&icon_font, &icon_font, None);
            let inked = (0..c.height).flat_map(|y| (0..c.width).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) >= 0.5).count();
            assert!(inked > 100, "{style:?} drew only {inked} dots");
            if style != FrameStyle::None {
                // The frame keeps its margins: outermost rows and the end margins stay blank.
                assert!((0..c.width).all(|x| c.get(x, 0) < 0.5), "{style:?} touches the top edge");
                let m = DEFAULT_END_MARGIN as usize;
                for x in (0..m).chain(c.width - m..c.width) {
                    assert!((0..c.height).all(|y| c.get(x, y) < 0.5), "{style:?} draws into the end margin at x={x}");
                }
            }
        }
    }

    #[test]
    fn custom_pictures_work_as_icons() {
        // A wide picture: black left half, mid gray right half.
        let (w, h) = (60, 20);
        let gray = (0..w * h).map(|i| if i % w < w / 2 { 0 } else { 128 }).collect();
        let mut pic = Picture { width: w, height: h, gray, threshold: 128, dither: false };
        let ch = icons::custom(3);
        let label = |pic: &Picture| Label {
            length: 800,
            icon_left: Some(ch),
            custom_icons: vec![(ch, std::sync::Arc::new(pic.clone()))],
            ..Label::default()
        };
        let i = icons::font();
        let c = label(&pic).canvas(&i, &i, None);
        let ink = |c: &Canvas, x0: usize, x1: usize| (x0..x1).flat_map(|x| (0..c.height).map(move |y| (x, y))).filter(|&(x, y)| c.get(x, y) >= 0.5).count();
        // Laid out with its 3:1 aspect: ~86 dots high -> ~258 wide, from the end margin.
        let m = DEFAULT_END_MARGIN as usize;
        let solid = ink(&c, m + 10, m + 100);
        assert!(solid > 80 * 80, "black half: {solid}");
        // Thresholded at 128 the gray half stays white, dithered it is about half black.
        let right = ink(&c, m + 150, m + 240);
        assert!(right < 100, "thresholded gray: {right}");
        pic.dither = true;
        let c = label(&pic).canvas(&i, &i, None);
        let right = ink(&c, m + 150, m + 240) as f32 / (90.0 * 86.0);
        assert!((0.35..0.65).contains(&right), "dithered gray covers {right}");
    }

    #[test]
    fn natural_length_grows_with_text_and_icons() {
        let Some(f) = font() else { return };
        let short = Label { text: "Hi".into(), ..Label::default() };
        let long = Label { text: "Hallo Welt".into(), ..Label::default() };
        let with_icon = Label { icon_left: Some('\u{f015}'), ..long.clone() };
        let i = icons::font();
        let (a, b, c) = (short.natural_length(&f, &i, None), long.natural_length(&f, &i, None), with_icon.natural_length(&f, &i, None));
        assert!(a < b && b < c, "{a} {b} {c}");
        // The fitted text must then fit without shrinking much.
        let fitted = Label { length: b, ..long };
        let page = fitted.render(&f, &icons::font(), None);
        let first = (0..page.width()).find(|&x| (0..HEAD_DOTS).any(|y| page.get(x, y))).unwrap();
        assert!(first < DEFAULT_END_MARGIN as usize + 16, "text starts at {first}");
        assert!(first >= DEFAULT_END_MARGIN as usize, "text inside the end margin: {first}");
    }

    #[test]
    fn text_area_keeps_text_in_its_half() {
        let Some(font) = font() else { return };
        let icon_font = icons::font();
        for (a, z) in [(0.0, 0.46), (0.54, 1.0)] {
            let label = Label { length: 600, text: "Ergo gjpq".into(), area_from: a, area_to: z, ..Label::default() };
            let c = label.canvas(&font, &icon_font, None);
            let rows: Vec<usize> = (0..c.height).filter(|&y| (0..c.width).any(|x| c.get(x, y) >= 0.5)).collect();
            let (lo, hi) = (*rows.first().unwrap(), *rows.last().unwrap());
            let (y0, y1) = (a * 96.0, z * 96.0);
            assert!(lo as f32 >= y0 - 1.0 && hi as f32 <= y1 + 1.0, "ink {lo}..{hi} outside {y0}..{y1}");
            // Fitted to the area: the text fills most of its height.
            assert!((hi - lo) as f32 > (y1 - y0) * 0.75, "text too small: {lo}..{hi} in {y0}..{y1}");
            let n = label.natural_length(&font, &icon_font, None);
            assert!(n < 600, "natural length {n}");
        }
    }

    #[test]
    fn capitals_fill_the_area() {
        let Some(font) = font() else { return };
        let icon_font = icons::font();
        let label = Label { length: 600, text: "BKK".into(), area_from: 0.0, area_to: 0.46, ..Label::default() };
        let c = label.canvas(&font, &icon_font, None);
        let rows: Vec<usize> = (0..c.height).filter(|&y| (0..c.width).any(|x| c.get(x, y) >= 0.5)).collect();
        let (lo, hi) = (*rows.first().unwrap(), *rows.last().unwrap());
        assert!((hi - lo) as f32 > 0.46 * 96.0 * 0.85, "capitals {lo}..{hi} do not fill 0..44");
    }

    #[test]
    fn upright_text_turns_and_fits() {
        let Some(font) = font() else { return };
        let icon_font = icons::font();
        for rot in [90u16, 270] {
            let mut label = Label { text: "ABC".into(), rotate: rot, ..Label::default() };
            label.length = label.natural_length(&font, &icon_font, None);
            let c = label.canvas(&font, &icon_font, None);
            let ink: Vec<(usize, usize)> = (0..c.height).flat_map(|y| (0..c.width).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) >= 0.5).collect();
            assert!(!ink.is_empty(), "nothing drawn at {rot}");
            let h = ink.iter().map(|p| p.1).max().unwrap() - ink.iter().map(|p| p.1).min().unwrap();
            let w = ink.iter().map(|p| p.0).max().unwrap() - ink.iter().map(|p| p.0).min().unwrap();
            // "ABC" stacked: three letters one after another along the tape.
            assert!(w > h, "{rot}: {w}x{h}");
            assert!(label.length < 600, "{rot}: length {}", label.length);
        }
    }

    #[test]
    fn two_lines_fill_and_stack() {
        let Some(font) = font() else { return };
        let icon_font = icons::font();
        let mut label = Label { text: "BKK\nRENTE".into(), ..Label::default() };
        label.length = label.natural_length(&font, &icon_font, None);
        let c = label.canvas(&font, &icon_font, None);
        let rows: Vec<usize> = (0..c.height).filter(|&y| (0..c.width).any(|x| c.get(x, y) >= 0.5)).collect();
        assert!(rows[0] <= 6 && *rows.last().unwrap() >= 89, "two lines {}..{}", rows[0], rows.last().unwrap());
        // A gap with no ink between the lines.
        assert!((20..76).any(|y| !rows.contains(&y)), "no gap between the lines");
    }
}
