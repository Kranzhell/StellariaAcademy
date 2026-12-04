
use loco_rs::model::query::PageResponse;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: u64,
    pub page_size: u64,
    pub total_pages: u64,
    pub total_items: u64,
}

impl<T> Page<T> {
    #[must_use]
    pub fn from_query<M>(res: PageResponse<M>) -> Self
    where
        T: From<M>,
    {
        Self::map(res, T::from)
    }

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
