//! System fonts and pictures for the label design.

use katasymbol_core::label::Picture;
use katasymbol_core::text::{self, FontVec, VariableFont};

/// Embedded in the desktop app; fetched in the browser on first use.
#[cfg(not(target_arch = "wasm32"))]
macro_rules! extra_bytes {
    ($f:literal) => {
        include_bytes!(concat!("../assets/fonts/extra/", $f))
    };
}
#[cfg(target_arch = "wasm32")]
macro_rules! extra_bytes {
    ($f:literal) => {
        &[]
    };
}
macro_rules! extra {
    ($($fam:literal => $file:literal),* $(,)?) => {
        /// Extra fonts shipped with the app (OFL / Apache, see
        /// `assets/fonts/extra/LICENSES.txt`): family, file, data.
        pub const EXTRA: &[(&str, &str, &[u8])] = &[$(($fam, $file, extra_bytes!($file))),*];
    };
}
extra! {
    "Archivo" => "Archivo.ttf",
    "Roboto Condensed" => "RobotoCondensed.ttf",
    "Barlow Condensed" => "BarlowCondensed-Regular.ttf",
    "Barlow Condensed" => "BarlowCondensed-SemiBold.ttf",
    "Barlow Semi Condensed" => "BarlowSemiCondensed-Regular.ttf",
    "Barlow Semi Condensed" => "BarlowSemiCondensed-SemiBold.ttf",
    "Oswald" => "Oswald.ttf",
    "Bebas Neue" => "BebasNeue-Regular.ttf",
    "Anton" => "Anton-Regular.ttf",
    "Nunito" => "Nunito.ttf",
    "Comfortaa" => "Comfortaa.ttf",
    "Atkinson Hyperlegible" => "AtkinsonHyperlegible-Regular.ttf",
    "Atkinson Hyperlegible" => "AtkinsonHyperlegible-Bold.ttf",
    "Roboto Slab" => "RobotoSlab.ttf",
    "Playfair Display" => "PlayfairDisplay.ttf",
    "Courier Prime" => "CourierPrime-Regular.ttf",
    "Courier Prime" => "CourierPrime-Bold.ttf",
    "Special Elite" => "SpecialElite-Regular.ttf",
    "Black Ops One" => "BlackOpsOne-Regular.ttf",
    "Allerta Stencil" => "AllertaStencil-Regular.ttf",
    "Pacifico" => "Pacifico-Regular.ttf",
    "Dancing Script" => "DancingScript.ttf",
    "Caveat" => "Caveat.ttf",
    "Lobster" => "Lobster-Regular.ttf",
    "Press Start 2P" => "PressStart2P-Regular.ttf",
    "Permanent Marker" => "PermanentMarker-Regular.ttf",
}

/// System fonts, by family name.
pub struct Fonts {
    db: fontdb::Database,
    pub families: Vec<String>,
    /// Extra font files loaded so far (all of them natively).
    loaded: std::collections::HashSet<&'static str>,
}

impl Fonts {
    /// System fonts (native) or the bundled fonts (web), plus the bundled
    /// ones everywhere so saved designs look the same on every platform,
    /// plus the extra fonts (natively loaded, in the browser listed and
    /// fetched when chosen).
    pub fn system() -> Self {
        let mut db = fontdb::Database::new();
        #[cfg(not(target_arch = "wasm32"))]
        db.load_system_fonts();
        for data in BUNDLED {
            db.load_font_data(data.to_vec());
        }
        let mut loaded = std::collections::HashSet::new();
        for (_, file, data) in EXTRA {
            if !data.is_empty() {
                db.load_font_data(data.to_vec());
                loaded.insert(*file);
            }
        }
        let mut families: Vec<String> =
            db.faces().filter_map(|f| f.families.first().map(|(n, _)| n.clone())).collect();
        families.extend(EXTRA.iter().map(|(fam, _, _)| fam.to_string()));
        families.sort_by_key(|f| f.to_lowercase());
        families.dedup();
        Self { db, families, loaded }
    }

    /// Files of `family` still to fetch before it can be used.
    pub fn missing(&self, family: &str) -> Vec<&'static str> {
        EXTRA.iter().filter(|(fam, file, _)| *fam == family && !self.loaded.contains(file)).map(|(_, f, _)| *f).collect()
    }

    /// Add a fetched extra font file.
    pub fn add(&mut self, file: &'static str, data: Vec<u8>) {
        self.db.load_font_data(data);
        self.loaded.insert(file);
    }

    /// A sensible default family that exists on this system.
    pub fn default_family(&self) -> String {
        ["DejaVu Sans", "Noto Sans", "Liberation Sans", "Ubuntu", "Helvetica", "Arial"]
            .iter()
            .find(|f| self.families.iter().any(|g| g == *f))
            .map(|f| f.to_string())
            .or_else(|| self.families.first().cloned())
            .unwrap_or_default()
    }

    pub fn has(&self, family: &str) -> bool {
        self.families.iter().any(|f| f == family)
    }

    /// A font file the user opened: added for this run; returns its family.
    pub fn add_custom(&mut self, data: Vec<u8>) -> Option<String> {
        let before = self.db.len();
        self.db.load_font_data(data);
        let family = self.db.faces().skip(before).find_map(|f| f.families.first().map(|(n, _)| n.clone()))?;
        if !self.has(&family) {
            self.families.push(family.clone());
            self.families.sort_by_key(|f| f.to_lowercase());
        }
        Some(family)
    }

    pub fn load(&self, family: &str, bold: bool, italic: bool) -> Option<FontVec> {
        self.load_with(family, bold, italic, 0.0, 0.0)
    }

    /// [`Self::load`] with a weight (100–900, 0 = from `bold`) and a width
    /// (e.g. 75 = condensed, 0 = the font's own) for variable fonts.
    pub fn load_with(&self, family: &str, bold: bool, italic: bool, wght: f32, wdth: f32) -> Option<FontVec> {
        let mut font = self.load_plain(family, bold, italic)?;
        let axes = font.variations();
        if wght > 0.0 && axes.iter().any(|a| &a.tag == b"wght") {
            font.set_variation(b"wght", wght);
        }
        if wdth > 0.0 && axes.iter().any(|a| &a.tag == b"wdth") {
            font.set_variation(b"wdth", wdth);
        }
        Some(font)
    }

    fn load_plain(&self, family: &str, bold: bool, italic: bool) -> Option<FontVec> {
        let weight = if bold { fontdb::Weight::BOLD } else { fontdb::Weight::NORMAL };
        let style = if italic { fontdb::Style::Italic } else { fontdb::Style::Normal };
        let id = self.db.query(&fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight,
            style,
            ..Default::default()
        })?;
        let face_weight = self.db.face(id)?.weight;
        let mut font = self.db.with_face_data(id, |data, index| text::load_font(data.to_vec(), index).ok())??;
        // Variable fonts come as one face; select the weight on its axis.
        if face_weight != weight {
            font.set_variation(b"wght", f32::from(weight.0));
        }
        Some(font)
    }
}

/// Fonts shipped with the app (in the web build the only ones available).
#[cfg(target_arch = "wasm32")]
const BUNDLED: &[&[u8]] = &[
    include_bytes!("../assets/fonts/DejaVuSans.ttf"),
    include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf"),
    include_bytes!("../assets/fonts/LiberationSans-Regular.ttf"),
    include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"),
    include_bytes!("../assets/fonts/LiberationSans-Italic.ttf"),
    include_bytes!("../assets/fonts/LiberationSans-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf"),
    include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf"),
    include_bytes!("../assets/fonts/LiberationMono-Regular.ttf"),
    include_bytes!("../assets/fonts/LiberationMono-Bold.ttf"),
];
#[cfg(not(target_arch = "wasm32"))]
const BUNDLED: &[&[u8]] = &[];

/// Longest sides a picture is kept at: plenty for the 96–128 dot heads.
const MAX_W: u32 = 480;
const MAX_H: u32 = 240;

/// Decode an image as grayscale (transparent areas count as white), trim
/// the blank border and downscale it. Pictures with many mid-grays
/// (photos, renderings) default to dithering, drawings to the threshold.
pub fn picture_from_bytes(bytes: &[u8]) -> Result<Picture, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("kein lesbares Bild ({e})"))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut gray = image::GrayImage::new(w, h);
    for (x, y, p) in rgba.enumerate_pixels() {
        let [r, g, b, a] = p.0.map(u32::from);
        let l = (r * 299 + g * 587 + b * 114) / 1000;
        gray.put_pixel(x, y, image::Luma([(255 - (255 - l) * a / 255) as u8]));
    }
    // Trim rows and columns that are (nearly) white.
    let ink = |x: u32, y: u32| gray.get_pixel(x, y).0[0] < 245;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if ink(x, y) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return Err("das Bild ist leer (nur Weiß)".into());
    }
    let mut gray = image::imageops::crop_imm(&gray, x0, y0, x1 - x0, y1 - y0).to_image();
    let (w, h) = gray.dimensions();
    let s = (MAX_W as f32 / w as f32).min(MAX_H as f32 / h as f32);
    if s < 1.0 {
        let (nw, nh) = (((w as f32 * s).round() as u32).max(1), ((h as f32 * s).round() as u32).max(1));
        gray = image::imageops::resize(&gray, nw, nh, image::imageops::FilterType::Triangle);
    }
    let (w, h) = gray.dimensions();
    let mids = gray.pixels().filter(|p| (40..=215).contains(&p.0[0])).count();
    let dither = mids * 4 > (w * h) as usize;
    Ok(Picture { width: w as usize, height: h as usize, gray: gray.into_raw(), threshold: 128, dither })
}

/// A picture's grays as PNG (for keeping it in the settings).
pub fn encode_gray_png(p: &Picture) -> Result<Vec<u8>, String> {
    let img = image::GrayImage::from_raw(p.width as u32, p.height as u32, p.gray.clone()).ok_or("Bildgröße passt nicht")?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

pub fn decode_gray_png(bytes: &[u8]) -> Result<Picture, String> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?.to_luma8();
    let (w, h) = img.dimensions();
    Ok(Picture { width: w as usize, height: h as usize, gray: img.into_raw(), threshold: 128, dither: false })
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// Archivo is offered under that name and really changes its width and weight.
    #[test]
    fn archivo_is_adjustable() {
        let fonts = Fonts::system();
        assert!(fonts.has("Archivo"));
        let ink = |wght, wdth| {
            let f = fonts.load_with("Archivo", false, false, wght, wdth).unwrap();
            let gray = text::render(&f, "Nebenkosten", 2000, 60, Some(60.0));
            let cols = (0..2000).filter(|x| (0..60).any(|y| gray[y * 2000 + x] < 128)).count();
            (cols, gray.iter().filter(|g| **g < 128).count())
        };
        let (narrow, normal, wide) = (ink(400.0, 62.0), ink(400.0, 100.0), ink(400.0, 125.0));
        assert!(narrow.0 < normal.0 && normal.0 < wide.0, "{narrow:?} {normal:?} {wide:?}");
        assert!(ink(100.0, 100.0).1 < normal.1 && normal.1 < ink(900.0, 100.0).1);
        // No weight chosen = regular, although the file's own default is 600.
        assert_eq!(ink(0.0, 100.0), normal);
    }
}
