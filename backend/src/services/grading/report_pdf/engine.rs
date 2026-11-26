//! Motor Typst embebido: compila la plantilla del boletín en memoria.
//!
//! No hay procesos hijos, Chromium, `lopdf` ni acceso a disco en caliente:
//! fuentes (Carlito) se incrustan en el binario y se sirven desde un
//! `World` determinista. Los datos viajan como JSON por una ruta virtual
//! (`/data.json`), de modo que no hay que escapar literales de Typst.

use std::path::PathBuf;
use std::sync::LazyLock;

use crate::services::school_profile::LogoAsset;

use chrono::Datelike;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

// Rutas ancladas en `CARGO_MANIFEST_DIR` (= `backend/`): siguen siendo
// relativas al crate en tiempo de compilación, pero no se rompen si este
// módulo se reubica dentro de `src/`. Los bytes quedan embebidos en el binario.
const TEMPLATE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/templates/boletin.typ"
));

const FONT_BYTES: [&[u8]; 4] = [
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/fonts/Carlito-Regular.ttf"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/fonts/Carlito-Bold.ttf"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/fonts/Carlito-Italic.ttf"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/fonts/Carlito-BoldItalic.ttf"
    )),
];

fn virtual_file(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("ruta virtual constante válida");
    FileId::new(RootedPath::new(VirtualRoot::Project, vpath))
}

static MAIN_FILE: LazyLock<FileId> = LazyLock::new(|| virtual_file("/boletin.typ"));
static DATA_FILE: LazyLock<FileId> = LazyLock::new(|| virtual_file("/data.json"));

/// Recursos inmutables compartidos por todas las compilaciones. Se construyen
/// una sola vez: la plantilla no se reparsea ni las fuentes se reindexan en
/// cada boletín. Los datos del lote siguen siendo específicos de cada request.
static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| LazyHash::new(Library::default()));
static FONTS: LazyLock<Vec<Font>> = LazyLock::new(|| {
    FONT_BYTES
        .iter()
        .map(|bytes| Font::new(Bytes::new(bytes), 0).expect("fuente Carlito válida"))
        .collect()
});
static FONT_BOOK: LazyLock<LazyHash<FontBook>> =
    LazyLock::new(|| LazyHash::new(FontBook::from_fonts(FONTS.iter())));
static MAIN_SOURCE: LazyLock<Source> = LazyLock::new(|| Source::detached(TEMPLATE));

/// Mundo determinista con los únicos tres archivos que la plantilla consume.
struct EmbeddedWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
    data: Bytes,
    /// Logo del plantel, servido desde el mismo `Arc` que la caché HTTP.
    logo: Option<(FileId, Bytes)>,
    today: Datetime,
}

impl EmbeddedWorld {
    fn new(data_json: String, today: chrono::NaiveDate, logo: Option<LogoAsset>) -> Self {
        let logo = logo.map(|asset| (virtual_file(asset.path), Bytes::new(asset.bytes)));
        let today = Datetime::from_ymd(
            today.year(),
            u8::try_from(today.month()).unwrap_or(1),
            u8::try_from(today.day()).unwrap_or(1),
        )
        .unwrap_or_else(|| Datetime::from_ymd(2026, 1, 1).expect("fecha válida"));
        Self {
            library: LIBRARY.clone(),
            book: FONT_BOOK.clone(),
            fonts: FONTS.clone(),
            main: MAIN_SOURCE.clone(),
            data: Bytes::from_string(data_json),
            logo,
            today,
        }
    }
}

impl World for EmbeddedWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        *MAIN_FILE
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == *MAIN_FILE {
            Ok(self.main.clone())
        } else {
            Err(FileError::NotFound(PathBuf::from(
                id.vpath().get_with_slash(),
            )))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == *DATA_FILE {
            Ok(self.data.clone())
        } else if let Some((logo_id, bytes)) = &self.logo {
            if *logo_id == id {
                Ok(bytes.clone())
            } else if id == *MAIN_FILE {
                Ok(Bytes::from_string(self.main.text().to_owned()))
            } else {
                Err(FileError::NotFound(PathBuf::from(
                    id.vpath().get_with_slash(),
                )))
            }
        } else if id == *MAIN_FILE {
            Ok(Bytes::from_string(self.main.text().to_owned()))
        } else {
            Err(FileError::NotFound(PathBuf::from(
                id.vpath().get_with_slash(),
            )))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        Some(self.today)
    }
}

/// Compila el boletín y devuelve los bytes del PDF.
///
/// # Errors
///
/// Mensaje diagnóstico cuando la compilación Typst o la exportación PDF falla.
pub fn render_pdf(
    data_json: String,
    today: chrono::NaiveDate,
    logo: Option<LogoAsset>,
) -> Result<Vec<u8>, String> {
    let world = EmbeddedWorld::new(data_json, today, logo);
    let document = typst::compile(&world)
        .output
        .map_err(|errors| format!("fallo al compilar el boletín: {errors:?}"))?;
    typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default())
        .map_err(|errors| format!("fallo al exportar el PDF: {errors:?}"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::NaiveDate;

    use super::*;

    const PNG_1X1: [u8; 69] = [
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8,
        0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0xc9, 0xfe, 0x92, 0xef, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    fn sample(kind: &str, compact: &str) -> String {
        format!(
            r#"{{
              "date": "17/11/2026",
              "institution": {{
                "country_header": "República Bolivariana de Venezuela",
                "school_name": "Escuela Demo",
                "ministry_header": "Ministerio de Educación",
                "tax_id": "J-1",
                "dea_code": null,
                "location": "Caracas",
                "has_logo": false,
                "logo_path": ""
              }},
              "reports": [
                {{
                  "kind": "{kind}",
                  "student_name": "Ana Pérez",
                  "student_document": "EST-0001",
                  "school_year": "Año Escolar 2026-2027",
                  "grade": "4.to Grado",
                  "section": "A",
                  "moment": "Primer Momento",
                  "month_start": "Septiembre",
                  "month_end": "Diciembre",
                  "teacher_name": "Laura Gómez",
                  "teacher_document": "12345678",
                  "director_name": "Carmen Ruiz",
                  "director_document": "87654321",
                  "final_value": "A",
                  "compact": "{compact}",
                  "subjects": [
                    {{ "name": "Matemática", "indicators": [{{ "label": "Indicador 1", "value": "Excelente" }}], "observation": null }},
                    {{ "name": "Lengua", "indicators": [], "observation": null }}
                  ]
                }}
              ]
            }}"#
        )
    }

    #[test]
    fn compiles_partial_report_as_pdf_bytes() {
        let pdf = render_pdf(
            sample("parcial", ""),
            NaiveDate::from_ymd_opt(2026, 11, 17).expect("fecha válida"),
            None,
        )
        .expect("compilación del boletín parcial");
        assert!(pdf.starts_with(b"%PDF-"), "cabecera PDF inesperada");
    }

    #[test]
    fn compiles_final_report_in_strong_compact_mode_with_logo() {
        let mut json = sample("final", "strong");
        json = json.replace("\"has_logo\": false", "\"has_logo\": true");
        json = json.replace("\"logo_path\": \"\"", "\"logo_path\": \"/logo.png\"");
        let pdf = render_pdf(
            json,
            NaiveDate::from_ymd_opt(2026, 11, 17).expect("fecha válida"),
            Some(LogoAsset {
                path: "/logo.png",
                bytes: Arc::from(&PNG_1X1[..]),
            }),
        )
        .expect("compilación del boletín final");
        assert!(pdf.starts_with(b"%PDF-"), "cabecera PDF inesperada");
    }
}
