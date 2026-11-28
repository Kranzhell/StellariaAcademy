//! Planificación de la numeración automática de secciones.
//!
//! La letra de la sección no se elige en el formulario: se deriva de las
//! secciones hermanas del mismo `(school_year_id, academic_level_id)` dentro de
//! la transacción de alta. La primera sección es `U` (Única); al abrir una
//! segunda, la `U` se promueve a `A` y la nueva nace `B`; las siguientes toman
//! la primera letra libre de `A`..`Z`. Al borrar, si queda una sola sección
//! viva, se renumera a `U`.
//!
//! Este módulo es puro (sin base de datos ni HTTP) para que la regla sea
//! verificable y para que el frontend pueda espejarla en la vista previa.

use std::collections::BTreeSet;

/// Letra reservada para la sección única de un grado.
pub const UNIQUE_SECTION: &str = "U";

/// Letras disponibles para secciones numeradas: `A`..`T` y `V`..`Z`
/// (la `U` queda reservada para la sección única).
pub const LETTERED_SECTIONS: usize = 25;

/// Renombrado que el servicio debe aplicar a un curso hermano existente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionRename {
    /// Sección actual del curso hermano (normalizada a mayúsculas).
    pub current: String,
    /// Sección nueva que debe tomar.
    pub target: String,
}

/// Plan de numeración para el alta de un curso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionPlan {
    /// Renombrados a aplicar a hermanos existentes antes de insertar el nuevo.
    pub renames: Vec<SectionRename>,
    /// Sección que le corresponde al curso nuevo.
    pub new_section: String,
}

/// Indica que ya no quedan letras libres en `A`..`Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionLimitReached;

/// Calcula el plan de secciones a partir de los cursos hermanos activos.
///
/// Reglas:
/// - sin hermanos → el nuevo curso nace `U`;
/// - un único hermano `U` → ese pasa a `A` y el nuevo nace `B`;
/// - en cualquier otro caso se normaliza una `U` legada a la primera letra
///   libre y el nuevo curso toma la siguiente.
///
/// # Errors
///
/// [`SectionLimitReached`] cuando `A`..`Z` están todas ocupadas.
pub fn plan(
    existing: impl IntoIterator<Item = impl AsRef<str>>,
) -> Result<SectionPlan, SectionLimitReached> {
    let sections: Vec<String> = normalized(existing);

    if sections.is_empty() {
        return Ok(SectionPlan {
            renames: Vec::new(),
            new_section: UNIQUE_SECTION.to_string(),
        });
    }

    let Normalization { renames, occupied } = normalize_sections(&sections)?;
    let Some(next) = first_free(&occupied) else {
        return Err(SectionLimitReached);
    };

    Ok(SectionPlan {
        renames,
        new_section: next.to_string(),
    })
}

/// Resultado de normalizar las secciones ya existentes de un `(año, nivel)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Normalization {
    /// Renombrados a aplicar a cursos existentes antes de insertar otros.
    pub renames: Vec<SectionRename>,
    /// Letras ocupadas después de aplicar los renombrados. Puede conservar una
    /// `U` legada; `first_free` nunca la devuelve como letra nueva.
    pub occupied: BTreeSet<char>,
}

/// Normaliza las secciones existentes sin elegir una letra nueva.
///
/// La clonación de estructura necesita preservar las letras del año origen:
/// este helper detecta la única convivencia inválida (una `U` legada junto a
/// letras) y devuelve el renombrado que la resuelve, más el conjunto de letras
/// libres resultante. `plan` se apoya en él para el alta de un solo curso.
///
/// # Errors
///
/// [`SectionLimitReached`] cuando no queda ninguna letra libre para normalizar.
pub(crate) fn normalize_sections(
    sections: &[String],
) -> Result<Normalization, SectionLimitReached> {
    let mut occupied: BTreeSet<char> = sections
        .iter()
        .filter_map(|section| single_letter(section))
        .collect();
    let mut renames = Vec::new();

    // Una `U` conviviendo con otras secciones es un dato legado: la letra
    // reservada deja de tener sentido y se normaliza a la primera libre.
    if sections.iter().any(|section| section == UNIQUE_SECTION) {
        let Some(free) = first_free(&occupied) else {
            return Err(SectionLimitReached);
        };
        renames.push(SectionRename {
            current: UNIQUE_SECTION.to_string(),
            target: free.to_string(),
        });
        occupied.insert(free);
    }

    Ok(Normalization { renames, occupied })
}

fn normalized(existing: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<String> {
    existing
        .into_iter()
        .map(|section| section.as_ref().trim().to_ascii_uppercase())
        .collect()
}

fn single_letter(section: &str) -> Option<char> {
    let mut chars = section.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), None) if letter.is_ascii_uppercase() => Some(letter),
        _ => None,
    }
}

fn first_free(occupied: &BTreeSet<char>) -> Option<char> {
    // `U` nunca se reparte como letra de sección: significa «Única».
    ('A'..='Z').find(|letter| *letter != 'U' && !occupied.contains(letter))
}

#[cfg(test)]
mod tests {
    use super::{Normalization, SectionPlan, SectionRename, normalize_sections, plan};

    fn rename(current: &str, target: &str) -> SectionRename {
        SectionRename {
            current: current.to_string(),
            target: target.to_string(),
        }
    }

    #[test]
    fn first_section_is_unique() {
        let plan = plan(Vec::<String>::new()).expect("no limit");
        assert!(plan.renames.is_empty());
        assert_eq!(plan.new_section, "U");
    }

    #[test]
    fn second_section_promotes_unique_to_a_and_creates_b() {
        let plan = plan(["U"]).expect("no limit");
        assert_eq!(plan.renames, vec![rename("U", "A")]);
        assert_eq!(plan.new_section, "B");
    }

    #[test]
    fn third_section_takes_first_free_letter() {
        let plan = plan(["A", "B"]).expect("no limit");
        assert!(plan.renames.is_empty());
        assert_eq!(plan.new_section, "C");
    }

    #[test]
    fn legacy_unique_is_normalized_before_the_new_section() {
        let plan = plan(["U", "A"]).expect("no limit");
        assert_eq!(plan.renames, vec![rename("U", "B")]);
        assert_eq!(plan.new_section, "C");
    }

    #[test]
    fn legacy_lowercase_sections_are_normalized() {
        let plan = plan(["a", "b"]).expect("no limit");
        assert!(plan.renames.is_empty());
        assert_eq!(plan.new_section, "C");
    }

    #[test]
    fn unique_letter_is_skipped_in_numbering() {
        let first_twenty: Vec<String> = ('A'..='T').map(|letter| letter.to_string()).collect();
        let plan = plan(first_twenty).expect("no limit");
        assert!(plan.renames.is_empty());
        assert_eq!(plan.new_section, "V");
    }

    #[test]
    fn full_alphabet_is_rejected() {
        let all: Vec<String> = ('A'..='Z').map(|letter| letter.to_string()).collect();
        assert!(plan(all).is_err());
    }

    #[test]
    fn single_lettered_section_gets_the_next_free() {
        let plan = plan(["A"]).expect("no limit");
        assert!(plan.renames.is_empty());
        assert_eq!(plan.new_section, "B");
    }

    #[test]
    fn normalization_reserves_u_and_exposes_the_occupied_letters() {
        let normalized = normalize_sections(&["U".to_string(), "A".to_string()]).expect("no limit");
        assert_eq!(normalized.renames, vec![rename("U", "B")]);
        assert!(normalized.occupied.contains(&'A'));
        assert!(normalized.occupied.contains(&'B'));
        assert!(normalized.occupied.contains(&'U'));
        assert_eq!(
            normalized,
            Normalization {
                renames: vec![rename("U", "B")],
                occupied: ['U', 'A', 'B'].into_iter().collect(),
            }
        );
    }

    #[test]
    fn plan_is_deterministic_regardless_of_order() {
        let first = plan(["B", "A"]).expect("no limit");
        let second = plan(["A", "B"]).expect("no limit");
        assert_eq!(first, second);
        assert_eq!(
            first,
            SectionPlan {
                renames: Vec::new(),
                new_section: "C".to_string(),
            }
        );
    }
}
