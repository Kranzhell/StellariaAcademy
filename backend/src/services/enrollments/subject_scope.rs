//! Alcance de una materia en el pensum, sin columnas nuevas.
//!
//! El catálogo `subjects` no tiene etapa ni nivel. El alcance viaja codificado
//! en `subjects.code` como sufijos estructurados tras el mnemónico:
//!
//! - `PRE` → Preescolar;
//! - `PRI` → Primaria;
//! - `BAC` → Bachillerato completo (1.º–5.º);
//! - `BAC{n}` → Bachillerato desde el año `n`;
//! - `BAC{n}-{m}` → Bachillerato del año `n` al `m`.
//!
//! Ejemplos: `MAT.PRI.BAC` (Matemática de Primaria y todo Bachillerato),
//! `FIS.BAC3` (Física desde 3.er año), `LEN.PRE.PRI` (Lengua de Preescolar y
//! Primaria). Un código sin sufijos —o una materia sin código— es **global**:
//! se muestra al final del selector y puede asociarse a cualquier curso.

use crate::models::_entities::sea_orm_active_enums::AcademicStage;

/// Primer año de Bachillerato.
pub const HIGH_SCHOOL_FIRST_YEAR: i16 = 1;
/// Último año de Bachillerato.
pub const HIGH_SCHOOL_LAST_YEAR: i16 = 5;
/// Años de la etapa `BAC` sin rango explícito.
const HIGH_SCHOOL_FULL: YearSpan = YearSpan {
    from: HIGH_SCHOOL_FIRST_YEAR,
    to: HIGH_SCHOOL_LAST_YEAR,
};

/// Rango de años de Bachillerato en el que aplica una materia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YearSpan {
    pub from: i16,
    pub to: i16,
}

/// Alcance derivado del `code` de una materia.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SubjectScope {
    /// Sin restricción: visible en cualquier etapa y año.
    #[default]
    Global,
    /// Restringida a una o más etapas, con rango opcional en Bachillerato.
    Scoped {
        preschool: bool,
        primary: bool,
        high_school: Option<YearSpan>,
    },
}

impl SubjectScope {
    /// Interpreta el `code` de una materia.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error` cuando un sufijo no es un
    /// alcance oficial o el rango de años es inválido.
    pub fn parse(code: Option<&str>) -> Result<Self, String> {
        let Some(code) = code.map(str::trim).filter(|code| !code.is_empty()) else {
            return Ok(Self::Global);
        };
        let mut segments = code.split('.');
        let mnemonic = segments.next().unwrap_or_default().trim();
        if mnemonic.is_empty() {
            return Err("code must start with a mnemonic".to_string());
        }

        let mut scope = Self::Global;
        for segment in segments {
            let token = segment.trim().to_ascii_uppercase();
            match token.as_str() {
                "" => return Err("code has an empty scope segment".to_string()),
                "PRE" => scope.enable_preschool(),
                "PRI" => scope.enable_primary(),
                "BAC" => scope.enable_high_school(HIGH_SCHOOL_FULL),
                other => {
                    let span = parse_high_school_span(other)?;
                    scope.enable_high_school(span);
                }
            }
        }
        Ok(scope)
    }

    /// Indica si la materia aplica a cualquier nivel de la etapa.
    #[must_use]
    pub fn matches_stage(&self, stage: AcademicStage) -> bool {
        match self {
            Self::Global => true,
            Self::Scoped {
                preschool,
                primary,
                high_school,
            } => match stage {
                AcademicStage::Preschool => *preschool,
                AcademicStage::Primary => *primary,
                AcademicStage::HighSchool => high_school.is_some(),
            },
        }
    }

    /// Indica si la materia aplica a un nivel concreto (etapa + número).
    #[must_use]
    pub fn matches_level(&self, stage: AcademicStage, level_number: i16) -> bool {
        match self {
            Self::Global => true,
            Self::Scoped { high_school, .. } => match stage {
                AcademicStage::HighSchool => high_school
                    .is_some_and(|span| span.from <= level_number && level_number <= span.to),
                _ => self.matches_stage(stage),
            },
        }
    }

    /// Etiqueta corta en español para chips y agrupaciones de UI.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Global => "Global".to_string(),
            Self::Scoped {
                preschool,
                primary,
                high_school,
            } => {
                let mut parts = Vec::new();
                if *preschool {
                    parts.push("Preescolar".to_string());
                }
                if *primary {
                    parts.push("Primaria".to_string());
                }
                if let Some(span) = high_school {
                    parts.push(high_school_label(*span));
                }
                parts.join(" · ")
            }
        }
    }

    fn enable_preschool(&mut self) {
        if matches!(self, Self::Global) {
            *self = Self::Scoped {
                preschool: true,
                primary: false,
                high_school: None,
            };
        }
        if let Self::Scoped { preschool, .. } = self {
            *preschool = true;
        }
    }

    fn enable_primary(&mut self) {
        if matches!(self, Self::Global) {
            *self = Self::Scoped {
                preschool: false,
                primary: true,
                high_school: None,
            };
        }
        if let Self::Scoped { primary, .. } = self {
            *primary = true;
        }
    }

    fn enable_high_school(&mut self, span: YearSpan) {
        if matches!(self, Self::Global) {
            *self = Self::Scoped {
                preschool: false,
                primary: false,
                high_school: Some(span),
            };
        }
        if let Self::Scoped { high_school, .. } = self {
            *high_school = Some(match *high_school {
                Some(existing) => YearSpan {
                    from: existing.from.min(span.from),
                    to: existing.to.max(span.to),
                },
                None => span,
            });
        }
    }
}

fn parse_high_school_span(token: &str) -> Result<YearSpan, String> {
    let Some(rest) = token.strip_prefix("BAC") else {
        return Err(format!("unknown subject scope '{token}'"));
    };
    if rest.is_empty() {
        return Ok(HIGH_SCHOOL_FULL);
    }
    if let Some((from, to)) = rest.split_once('-') {
        let from = parse_year(from)?;
        let to = parse_year(to)?;
        if to < from {
            return Err(format!("invalid high school year range '{token}'"));
        }
        return Ok(YearSpan { from, to });
    }
    let from = parse_year(rest)?;
    Ok(YearSpan {
        from,
        to: HIGH_SCHOOL_LAST_YEAR,
    })
}

fn parse_year(raw: &str) -> Result<i16, String> {
    let year: i16 = raw
        .parse()
        .map_err(|_| format!("invalid high school year '{raw}'"))?;
    if !(HIGH_SCHOOL_FIRST_YEAR..=HIGH_SCHOOL_LAST_YEAR).contains(&year) {
        return Err(format!(
            "high school year must be between {HIGH_SCHOOL_FIRST_YEAR} and {HIGH_SCHOOL_LAST_YEAR}"
        ));
    }
    Ok(year)
}

fn high_school_label(span: YearSpan) -> String {
    if span == HIGH_SCHOOL_FULL {
        return "Bachillerato".to_string();
    }
    if span.from == span.to {
        return format!("Bachillerato {}.º", span.from);
    }
    format!("Bachillerato {}.º–{}.º", span.from, span.to)
}

#[cfg(test)]
mod tests {
    use super::{HIGH_SCHOOL_FIRST_YEAR, HIGH_SCHOOL_LAST_YEAR, SubjectScope, YearSpan};

    #[test]
    fn codes_without_scope_are_global() {
        assert_eq!(SubjectScope::parse(None), Ok(SubjectScope::Global));
        assert_eq!(SubjectScope::parse(Some("MAT")), Ok(SubjectScope::Global));
        assert_eq!(SubjectScope::parse(Some("  ")), Ok(SubjectScope::Global));
    }

    #[test]
    fn multi_stage_codes_are_parsed() {
        assert_eq!(
            SubjectScope::parse(Some("MAT.PRI.BAC")),
            Ok(SubjectScope::Scoped {
                preschool: false,
                primary: true,
                high_school: Some(YearSpan {
                    from: HIGH_SCHOOL_FIRST_YEAR,
                    to: HIGH_SCHOOL_LAST_YEAR,
                }),
            })
        );
    }

    #[test]
    fn high_school_year_ranges_are_parsed() {
        assert_eq!(
            SubjectScope::parse(Some("FIS.BAC3")),
            Ok(SubjectScope::Scoped {
                preschool: false,
                primary: false,
                high_school: Some(YearSpan { from: 3, to: 5 }),
            })
        );
        assert_eq!(
            SubjectScope::parse(Some("HVE.BAC1-2")),
            Ok(SubjectScope::Scoped {
                preschool: false,
                primary: false,
                high_school: Some(YearSpan { from: 1, to: 2 }),
            })
        );
    }

    #[test]
    fn invalid_tokens_are_rejected() {
        assert!(SubjectScope::parse(Some("MAT.BAC9")).is_err());
        assert!(SubjectScope::parse(Some("MAT.BAC5-3")).is_err());
        assert!(SubjectScope::parse(Some("MAT.FOO")).is_err());
        assert!(SubjectScope::parse(Some("MAT.")).is_err());
    }

    #[test]
    fn scope_matches_stage_and_level() {
        let scope = SubjectScope::parse(Some("MAT.PRI.BAC3-4")).expect("valid scope");
        assert!(!scope.matches_stage(super::AcademicStage::Preschool));
        assert!(scope.matches_stage(super::AcademicStage::Primary));
        assert!(scope.matches_level(super::AcademicStage::HighSchool, 3));
        assert!(scope.matches_level(super::AcademicStage::HighSchool, 4));
        assert!(!scope.matches_level(super::AcademicStage::HighSchool, 2));
        assert!(scope.matches_level(super::AcademicStage::Primary, 4));
    }

    #[test]
    fn labels_are_human_readable() {
        assert_eq!(
            SubjectScope::parse(Some("FIS.BAC3"))
                .expect("valid")
                .label(),
            "Bachillerato 3.º–5.º"
        );
        assert_eq!(
            SubjectScope::parse(Some("LEN.PRE.PRI"))
                .expect("valid")
                .label(),
            "Preescolar · Primaria"
        );
        assert_eq!(SubjectScope::Global.label(), "Global");
    }
}
