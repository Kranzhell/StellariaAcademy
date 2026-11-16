//! Alcance de una materia en el pensum, sin columnas nuevas.
//!
//! El catálogo `subjects` no tiene etapa ni nivel. El alcance viaja codificado
//! en `subjects.code` como sufijos estructurados tras el mnemónico:
//!
//! - `PRE` → Preescolar;
//! - `PRI` → Primaria.
//!
//! **Etapa 6:** Bachillerato está apagado. Los sufijos `BAC`, `BAC{n}` y
//! `BAC{n}-{m}` están reservados para cuando la etapa vuelva y hoy el parser
//! los rechaza (`400 validation_error`). Las materias legacy que ya tengan un
//! alcance `BAC*` en la base conservan su estructura (`SubjectScope::Scoped`)
//! y siguen etiquetándose/matcheándose como antes.
//!
//! Ejemplos: `LEN.PRE.PRI` (Lengua de Preescolar y Primaria), `MAT.PRI`
//! (Matemática solo de Primaria). Un código sin sufijos —o una materia sin
//! código— es **global**: se muestra al final del selector y puede asociarse a
//! cualquier curso.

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
                // Etapa 6: Bachillerato apagado. `BAC`, `BAC{n}` y `BAC{n}-{m}`
                // quedan reservados para el TODO de reactivación; el parser
                // solo admite Preescolar y Primaria.
                other if other.starts_with("BAC") => {
                    return Err(format!("high school scope '{other}' is disabled"));
                }
                other => return Err(format!("unknown subject scope '{other}'")),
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
    use super::{HIGH_SCHOOL_LAST_YEAR, SubjectScope, YearSpan};

    #[test]
    fn codes_without_scope_are_global() {
        assert_eq!(SubjectScope::parse(None), Ok(SubjectScope::Global));
        assert_eq!(SubjectScope::parse(Some("MAT")), Ok(SubjectScope::Global));
        assert_eq!(SubjectScope::parse(Some("  ")), Ok(SubjectScope::Global));
    }

    #[test]
    fn preschool_and_primary_codes_are_parsed() {
        assert_eq!(
            SubjectScope::parse(Some("LEN.PRE.PRI")),
            Ok(SubjectScope::Scoped {
                preschool: true,
                primary: true,
                high_school: None,
            })
        );
        assert_eq!(
            SubjectScope::parse(Some("MAT.PRI")),
            Ok(SubjectScope::Scoped {
                preschool: false,
                primary: true,
                high_school: None,
            })
        );
        assert_eq!(
            SubjectScope::parse(Some("CNA.PRE")),
            Ok(SubjectScope::Scoped {
                preschool: true,
                primary: false,
                high_school: None,
            })
        );
    }

    #[test]
    fn high_school_tokens_are_disabled() {
        for code in [
            "MAT.BAC",
            "FIS.BAC3",
            "HVE.BAC1-2",
            "MAT.PRI.BAC",
            "MAT.BAC9",
            "MAT.BAC5-3",
        ] {
            assert!(
                SubjectScope::parse(Some(code)).is_err(),
                "el alcance {code} debe rechazarse en la Etapa 6"
            );
        }
    }

    #[test]
    fn invalid_tokens_are_rejected() {
        assert!(SubjectScope::parse(Some("MAT.FOO")).is_err());
        assert!(SubjectScope::parse(Some("MAT.")).is_err());
    }

    #[test]
    fn scope_matches_stage_and_level() {
        let scope = SubjectScope::parse(Some("LEN.PRE.PRI")).expect("valid scope");
        assert!(scope.matches_stage(super::AcademicStage::Preschool));
        assert!(scope.matches_stage(super::AcademicStage::Primary));
        assert!(!scope.matches_stage(super::AcademicStage::HighSchool));
        assert!(scope.matches_level(super::AcademicStage::Primary, 4));
    }

    #[test]
    fn legacy_high_school_scopes_keep_matching_and_labeling() {
        // Las materias ya sembradas con alcance BAC conservan su estructura.
        let legacy = SubjectScope::Scoped {
            preschool: false,
            primary: false,
            high_school: Some(YearSpan {
                from: 3,
                to: HIGH_SCHOOL_LAST_YEAR,
            }),
        };
        assert_eq!(legacy.label(), "Bachillerato 3.º–5.º");
        assert!(legacy.matches_level(super::AcademicStage::HighSchool, 4));
        assert!(!legacy.matches_level(super::AcademicStage::HighSchool, 2));
    }

    #[test]
    fn labels_are_human_readable() {
        assert_eq!(
            SubjectScope::parse(Some("LEN.PRE.PRI"))
                .expect("valid")
                .label(),
            "Preescolar · Primaria"
        );
        assert_eq!(SubjectScope::Global.label(), "Global");
    }
}
