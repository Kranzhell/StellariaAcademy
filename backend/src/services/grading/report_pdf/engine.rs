//! Motor Typst embebido: compila la plantilla del boletín en memoria.
//!
//! No hay procesos hijos, Chromium, `lopdf` ni acceso a disco en caliente:
//! fuentes (Carlito) se incrustan en el binario y se sirven desde un
//! `World` determinista. Los datos viajan como JSON por una ruta virtual
//! (`/data.json`), de modo que no hay que escapar literales de Typst.

use std::path::PathBuf;
use std::sync::LazyLock;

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

const FONTS: [&[u8]; 4] = [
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

/// Mundo determinista con los únicos tres archivos que la plantilla consume.
struct EmbeddedWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
    data: Bytes,
    today: Datetime,
}

impl EmbeddedWorld {
    fn new(data_json: String, today: chrono::NaiveDate) -> Self {
        let fonts: Vec<Font> = FONTS
            .iter()
            .map(|bytes| Font::new(Bytes::new(*bytes), 0).expect("fuente Carlito válida"))
            .collect();
        let book = FontBook::from_fonts(&fonts);
        let today = Datetime::from_ymd(
            today.year(),
            u8::try_from(today.month()).unwrap_or(1),
            u8::try_from(today.day()).unwrap_or(1),
        )
        .unwrap_or_else(|| Datetime::from_ymd(2026, 1, 1).expect("fecha válida"));
        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
            main: Source::detached(TEMPLATE),
            data: Bytes::from_string(data_json),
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
pub fn render_pdf(data_json: String, today: chrono::NaiveDate) -> Result<Vec<u8>, String> {
    let world = EmbeddedWorld::new(data_json, today);
    let document = typst::compile(&world)
        .output
        .map_err(|errors| format!("fallo al compilar el boletín: {errors:?}"))?;
    typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default())
        .map_err(|errors| format!("fallo al exportar el PDF: {errors:?}"))
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    fn sample(kind: &str, compact: &str) -> String {
        format!(
            r#"{{
              "date": "17/11/2026",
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
        )
        .expect("compilación del boletín parcial");
        assert!(pdf.starts_with(b"%PDF-"), "cabecera PDF inesperada");
    }

    #[test]
    fn compiles_final_report_in_strong_compact_mode() {
        let pdf = render_pdf(
            sample("final", "strong"),
            NaiveDate::from_ymd_opt(2026, 11, 17).expect("fecha válida"),
        )
        .expect("compilación del boletín final");
        assert!(pdf.starts_with(b"%PDF-"), "cabecera PDF inesperada");
    }
}
