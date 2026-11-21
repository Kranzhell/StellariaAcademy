//! Queries del directorio: personas.
//!
//! Solo consultas, scopes y normalización de persistencia. La orquestación
//! (crear persona + rol, validar duplicados de negocio) vive en
//! `services/directory/`.

pub use super::_entities::people::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, paginate as paginate_query};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

use super::_entities::sea_orm_active_enums::DocumentType;

pub type People = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if !insert && self.updated_at.is_unchanged() {
            let mut this = self;
            this.updated_at = sea_orm::ActiveValue::Set(chrono::Utc::now().into());
            Ok(this)
        } else {
            Ok(self)
        }
    }
}

/// Normaliza un número de documento según su tipo antes de validar/persistir:
///
/// * `V`/`E` (cédula): solo dígitos (sin puntos, guiones ni espacios).
/// * `P` (pasaporte): `trim` + mayúsculas.
#[must_use]
pub fn normalize_document(document_type: DocumentType, raw: &str) -> String {
    match document_type {
        DocumentType::V | DocumentType::E => raw.chars().filter(char::is_ascii_digit).collect(),
        DocumentType::P => raw.trim().to_uppercase(),
    }
}

impl Model {
    /// Busca una persona activa (sin soft-delete) por id.
    ///
    /// # Errors
    ///
    /// Cuando no existe o está borrada.
    pub async fn find_active_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca personas activas por documento exacto o por texto libre.
    ///
    /// Con documento se compara el valor normalizado (el mismo que se
    /// persiste). Con `q` se busca por nombre, apellido o documento con
    /// `ILIKE`. El orden final y el límite de 10 los aplica el servicio.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn search(
        db: &impl ConnectionTrait,
        document_type: Option<DocumentType>,
        document_number: Option<&str>,
        q: Option<&str>,
    ) -> ModelResult<Vec<Self>> {
        if let (Some(document_type), Some(document_number)) = (document_type, document_number) {
            return Ok(Entity::find()
                .filter(Column::DeletedAt.is_null())
                .filter(Column::DocumentType.eq(document_type))
                .filter(Column::DocumentNumber.eq(document_number))
                .order_by_asc(Column::LastNames)
                .order_by_asc(Column::FirstNames)
                .all(db)
                .await?);
        }

        let term = q.unwrap_or_default();
        let pattern = format!("%{term}%");
        let normalized = normalize_document(DocumentType::V, term);
        let mut condition = sea_orm::Condition::any()
            .add(Column::FirstNames.ilike(pattern.clone()))
            .add(Column::LastNames.ilike(pattern.clone()))
            .add(Column::DocumentNumber.ilike(pattern));
        if normalized.len() >= 5 {
            condition = condition.add(Column::DocumentNumber.eq(normalized));
        }
        Ok(Entity::find()
            .filter(Column::DeletedAt.is_null())
            .filter(condition)
            .order_by_asc(Column::LastNames)
            .order_by_asc(Column::FirstNames)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    /// Lista personas activas paginadas por apellido y nombre.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active(
        db: &DatabaseConnection,
        query: &PaginationQuery,
    ) -> Result<PageResponse<Self>> {
        let select = Entity::find()
            .filter(Column::DeletedAt.is_null())
            .order_by_asc(Column::LastNames)
            .order_by_asc(Column::FirstNames)
            .order_by_asc(Column::Id);
        paginate_query(db, select, None, query).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cedulas_keep_only_digits() {
        assert_eq!(
            normalize_document(DocumentType::V, "V-12.345.678"),
            "12345678"
        );
        assert_eq!(
            normalize_document(DocumentType::E, " 08 123 456 "),
            "08123456"
        );
        assert_eq!(normalize_document(DocumentType::V, "V-"), "");
    }

    #[test]
    fn passports_are_trimmed_and_uppercased() {
        assert_eq!(normalize_document(DocumentType::P, "  ab-123 "), "AB-123");
        assert_eq!(normalize_document(DocumentType::P, " p 001 "), "P 001");
    }
}
