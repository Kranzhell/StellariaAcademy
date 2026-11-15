//! DTOs genéricos compartidos por todos los dominios.
//!
//! Toda la capa de contratos vive en `views/`: no se serializan entidades
//! SeaORM directamente en los endpoints.

use loco_rs::model::query::PageResponse;

/// Una página de resultados: los items con la metadata de paginación de Loco
/// aplanada al lado.
///
/// Los nombres de campo son los de `PagerMeta` (`page`, `page_size`,
/// `total_pages`, `total_items`), para que la app tenga un solo vocabulario de
/// paginación. Se construye con [`Page::from_query`] en lugar de a mano.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: u64,
    pub page_size: u64,
    pub total_pages: u64,
    pub total_items: u64,
}

impl<T> Page<T> {
    /// Construye una página desde una consulta paginada (`query::paginate`,
    /// `query::fetch_page`), mapeando cada modelo a su DTO.
    #[must_use]
    pub fn from_query<M>(res: PageResponse<M>) -> Self
    where
        T: From<M>,
    {
        Self::map(res, T::from)
    }

    /// Construye una página mapeando cada elemento con una función, para
    /// consultas que devuelven tuplas (joins) u otras formas sin `From`.
    #[must_use]
    pub fn map<M, F>(res: PageResponse<M>, mut f: F) -> Self
    where
        F: FnMut(M) -> T,
    {
        Self {
            items: res.page.into_iter().map(&mut f).collect(),
            page: res.meta.page,
            page_size: res.meta.page_size,
            total_pages: res.meta.total_pages,
            total_items: res.meta.total_items,
        }
    }
}
