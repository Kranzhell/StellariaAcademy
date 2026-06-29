use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use crate::core::errors::AppError;

/// Límite por defecto cuando el cliente no especifica `limit`.
pub const DEFAULT_LIMIT: u32 = 20;
/// Límite máximo aceptado por el backend.
pub const MAX_LIMIT: u32 = 100;

/// Deserializa un valor opcional de query string como `Option<u32>`.
///
/// `serde_urlencoded` con `Option<u32>` dentro de un `#[serde(flatten)]`
/// falla con `"invalid type: string \"...\", expected u32"` cuando el
/// query string contiene otros campos además de `limit`. Este
/// deserializador primero lee el valor como `Option<String>` (que
/// `serde_urlencoded` maneja correctamente) y luego lo parsea a `u32`.
fn deserialize_optional_u32<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de::Error as _;
    let value: Option<String> = Option::deserialize(deserializer)?;
    value
        .map(|s| s.parse::<u32>().map_err(D::Error::custom))
        .transpose()
}

/// Parámetros de paginación recibidos en query string.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaginationParams {
    pub cursor: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_u32")]
    pub limit: Option<u32>,
}

impl PaginationParams {
    /// Devuelve el `limit` efectivo, con valores fuera de rango acotados a
    /// `[1, MAX_LIMIT]` y `DEFAULT_LIMIT` como valor por defecto.
    pub fn effective_limit(&self) -> u32 {
        self.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
    }
}

/// Página de resultados con cursor opcional para la siguiente página.
#[derive(Debug, Clone, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

/// Codifica un cursor opaco a partir de `(created_at, id)`. El formato es
/// base64 URL-safe sin padding de `"<RFC3339>|<uuid>"`.
pub fn encode_cursor(created_at: DateTime<Utc>, id: Uuid) -> String {
    let raw = format!("{}|{}", created_at.to_rfc3339(), id);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw.as_bytes())
}

/// Decodifica un cursor producido por [`encode_cursor`].
pub fn decode_cursor(cursor: &str) -> Result<(DateTime<Utc>, Uuid), AppError> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(cursor.as_bytes())
        .map_err(|_| AppError::Validation("invalid cursor".into()))?;
    let raw =
        String::from_utf8(bytes).map_err(|_| AppError::Validation("invalid cursor".into()))?;
    let (ts, id) = raw
        .split_once('|')
        .ok_or_else(|| AppError::Validation("invalid cursor".into()))?;
    let created_at = DateTime::parse_from_rfc3339(ts)
        .map_err(|_| AppError::Validation("invalid cursor".into()))?
        .with_timezone(&Utc);
    let id = Uuid::parse_str(id).map_err(|_| AppError::Validation("invalid cursor".into()))?;
    Ok((created_at, id))
}

/// Construye una [`Page`] a partir de los elementos devueltos por la base
/// de datos. El repositorio debe solicitar `limit + 1` elementos; si recibe
/// más de `limit`, se trunca a `limit` y se genera el cursor del último
/// elemento conservado.
pub fn build_page<T, F>(mut items: Vec<T>, limit: u32, cursor_of: F) -> Page<T>
where
    F: Fn(&T) -> (DateTime<Utc>, Uuid),
{
    let has_more = items.len() as u32 > limit;
    if has_more {
        items.truncate(limit as usize);
    }
    let next_cursor = if has_more {
        items.last().map(|item| {
            let (ts, id) = cursor_of(item);
            encode_cursor(ts, id)
        })
    } else {
        None
    };
    Page { items, next_cursor }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_limit_uses_default_when_none() {
        let p = PaginationParams::default();
        assert_eq!(p.effective_limit(), DEFAULT_LIMIT);
    }

    #[test]
    fn effective_limit_clamps_to_max() {
        let p = PaginationParams {
            cursor: None,
            limit: Some(500),
        };
        assert_eq!(p.effective_limit(), MAX_LIMIT);
    }

    #[test]
    fn effective_limit_clamps_to_one() {
        let p = PaginationParams {
            cursor: None,
            limit: Some(0),
        };
        assert_eq!(p.effective_limit(), 1);
    }

    #[test]
    fn cursor_roundtrip() {
        let ts = DateTime::parse_from_rfc3339("2026-06-29T12:00:00Z")
            .expect("hardcoded RFC3339 timestamp must parse")
            .with_timezone(&Utc);
        let id = Uuid::new_v4();
        let cursor = encode_cursor(ts, id);
        let (decoded_ts, decoded_id) =
            decode_cursor(&cursor).expect("roundtrip: encode_cursor output must decode");
        assert_eq!(decoded_ts, ts);
        assert_eq!(decoded_id, id);
    }

    #[test]
    fn decode_rejects_invalid_cursor() {
        assert!(decode_cursor("not-base64!").is_err());
        assert!(decode_cursor("aGVsbG8=").is_err()); // "hello" sin "|"
    }

    #[test]
    fn build_page_truncates_extra_item() {
        struct Row {
            ts: DateTime<Utc>,
            id: Uuid,
        }
        let a = Row {
            ts: Utc::now(),
            id: Uuid::new_v4(),
        };
        let b = Row {
            ts: Utc::now(),
            id: Uuid::new_v4(),
        };
        let c = Row {
            ts: Utc::now(),
            id: Uuid::new_v4(),
        };
        // limit=2, recibimos 3 → truncamos a 2 y emitimos next_cursor.
        let page = build_page(vec![a, b, c], 2, |r| (r.ts, r.id));
        assert_eq!(page.items.len(), 2);
        assert!(page.next_cursor.is_some());
    }

    #[test]
    fn build_page_no_cursor_when_under_limit() {
        struct Row {
            ts: DateTime<Utc>,
            id: Uuid,
        }
        let a = Row {
            ts: Utc::now(),
            id: Uuid::new_v4(),
        };
        let page = build_page(vec![a], 10, |r| (r.ts, r.id));
        assert!(page.next_cursor.is_none());
    }
}
