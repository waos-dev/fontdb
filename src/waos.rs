//! The system's fonts on WaOS, listed through `wasdk::fonts` and read on first use.
//!
//! `load_system_fonts` asks WaOS for every installed family and its faces and records their
//! metadata without opening any font file. Each face's `Source::Binary` holds a `FontFile`
//! shared by every face with the same `file_id`, so a font collection is read once, the first
//! time fontdb asks for its bytes.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use wasdk::fonts::{self, Slant, Typeface};

use crate::{Database, FaceInfo, Language, Source, Stretch, Style, Weight, ID};

pub(crate) fn load_system_fonts(db: &mut Database) {
    let mut files: HashMap<u64, Arc<dyn AsRef<[u8]> + Sync + Send>> = HashMap::new();

    for family in fonts::families() {
        for typeface in fonts::family(&family) {
            db.push_face_info(face_info(typeface, &mut files));
        }
    }
}

fn face_info(
    typeface: Typeface,
    files: &mut HashMap<u64, Arc<dyn AsRef<[u8]> + Sync + Send>>,
) -> FaceInfo {
    let index = typeface.index();
    let style = typeface.style();
    let family = typeface.family();
    let file_id = typeface.file_id();

    let file = files
        .entry(file_id)
        .or_insert_with(|| Arc::new(FontFile::new(typeface)))
        .clone();

    FaceInfo {
        id: ID::dummy(),
        source: Source::Binary(file),
        index,
        families: vec![(family, Language::English_UnitedStates)],
        // WaOS names a face by its family and style without reading OpenType tables up front.
        post_script_name: String::new(),
        style: style_from_slant(style.slant),
        weight: Weight(style.weight),
        stretch: stretch_from_width(style.width),
        monospaced: false,
    }
}

struct FontFile {
    typeface: Typeface,
    bytes: OnceLock<Vec<u8>>,
}

impl FontFile {
    fn new(typeface: Typeface) -> Self {
        Self {
            typeface,
            bytes: OnceLock::new(),
        }
    }
}

impl AsRef<[u8]> for FontFile {
    fn as_ref(&self) -> &[u8] {
        self.bytes.get_or_init(|| match self.typeface.read_bytes() {
            Ok(bytes) => bytes,
            Err(err) => {
                log::warn!(
                    "Failed to read WaOS font '{}': {}.",
                    self.typeface.family(),
                    err
                );
                Vec::new()
            }
        })
    }
}

fn style_from_slant(slant: Slant) -> Style {
    match slant {
        Slant::Upright => Style::Normal,
        Slant::Italic => Style::Italic,
        Slant::Oblique => Style::Oblique,
    }
}

fn stretch_from_width(width: f32) -> Stretch {
    if !width.is_finite() {
        return Stretch::Normal;
    }
    const STOPS: [(f32, Stretch); 9] = [
        (50.0, Stretch::UltraCondensed),
        (62.5, Stretch::ExtraCondensed),
        (75.0, Stretch::Condensed),
        (87.5, Stretch::SemiCondensed),
        (100.0, Stretch::Normal),
        (112.5, Stretch::SemiExpanded),
        (125.0, Stretch::Expanded),
        (150.0, Stretch::ExtraExpanded),
        (200.0, Stretch::UltraExpanded),
    ];
    STOPS
        .iter()
        .copied()
        .min_by(|(a, _), (b, _)| (width - a).abs().total_cmp(&(width - b).abs()))
        .map(|(_, stretch)| stretch)
        .unwrap_or(Stretch::Normal)
}
