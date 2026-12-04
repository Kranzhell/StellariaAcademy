
use std::sync::Arc;

use loco_rs::prelude::*;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use tokio::sync::RwLock;

use crate::models::school_profile;

#[derive(Debug, Clone)]
pub struct LogoAsset {
    pub path: &'static str,
    pub bytes: Arc<[u8]>,
}

#[derive(Debug, Clone)]
pub struct CachedSchoolProfile {
    pub country_header: String,
    pub school_name: Option<String>,
    pub ministry_header: String,
    pub tax_id: Option<String>,
    pub dea_code: Option<String>,
    pub location: Option<String>,
    pub logo: Option<LogoAsset>,
    pub updated_at: DateTimeWithTimeZone,
}

impl From<&school_profile::Model> for CachedSchoolProfile {
    fn from(model: &school_profile::Model) -> Self {
        let logo = match (&model.logo_bytes, &model.logo_mime_type) {
            (Some(bytes), Some(mime)) => {
                let path = if mime == "image/jpeg" {
                    "/logo.jpg"
                } else {
                    "/logo.png"
                };
                Some(LogoAsset {
                    path,
                    bytes: Arc::from(bytes.as_slice()),
                })
            }
            _ => None,
        };
        Self {
            country_header: model.country_header.clone(),
            school_name: model.school_name.clone(),
            ministry_header: model.ministry_header.clone(),
            tax_id: model.tax_id.clone(),
            dea_code: model.dea_code.clone(),
            location: model.location.clone(),
            logo,
            updated_at: model.updated_at,
        }
    }
}

impl CachedSchoolProfile {
    #[must_use]
    pub fn has_logo(&self) -> bool {
        self.logo.is_some()
    }

    #[must_use]
    pub fn etag(&self) -> String {
        let nanos = self.updated_at.timestamp_nanos_opt().unwrap_or_default();
        let len = self.logo.as_ref().map_or(0, |logo| logo.bytes.len());
        format!("\"sp-{nanos}-{len}\"")
    }
}

#[derive(Clone, Default)]
pub struct SchoolProfileCache(Arc<RwLock<Option<Arc<CachedSchoolProfile>>>>);

impl SchoolProfileCache {
    #[must_use]
    pub async fn get(&self) -> Option<Arc<CachedSchoolProfile>> {
        self.0.read().await.clone()
    }

    pub async fn set(&self, profile: Arc<CachedSchoolProfile>) {
        *self.0.write().await = Some(profile);
    }

    pub async fn clear(&self) {
        *self.0.write().await = None;
    }
}

#[must_use]
pub fn handle(ctx: &AppContext) -> SchoolProfileCache {
    if let Some(cache) = ctx.shared_store.get::<SchoolProfileCache>() {
        return cache;
    }
    let cache = SchoolProfileCache::default();
    ctx.shared_store.insert(cache.clone());
    cache
}

pub async fn cached(ctx: &AppContext) -> Result<Arc<CachedSchoolProfile>> {
    let cache = handle(ctx);
    if let Some(profile) = cache.get().await {
        return Ok(profile);
    }
    let mut guard = cache.0.write().await;
    if let Some(profile) = guard.clone() {
        return Ok(profile);
    }
    let profile = Arc::new(load_from_db(&ctx.db).await?);
    *guard = Some(profile.clone());
    Ok(profile)
}

pub async fn replace(ctx: &AppContext, model: &school_profile::Model) -> Arc<CachedSchoolProfile> {
    let profile = Arc::new(CachedSchoolProfile::from(model));
    handle(ctx).set(profile.clone()).await;
    profile
}

async fn load_from_db(db: &impl ConnectionTrait) -> Result<CachedSchoolProfile> {
    let model = school_profile::Model::load(db).await?;
    Ok(CachedSchoolProfile::from(&model))
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use sea_orm::entity::prelude::DateTimeWithTimeZone;

    use super::*;

    fn model(mime: Option<&str>, updated: DateTimeWithTimeZone) -> school_profile::Model {
        school_profile::Model {
            id: school_profile::SCHOOL_PROFILE_ID,
            country_header: "República Bolivariana de Venezuela".to_owned(),
            school_name: Some("Escuela Demo".to_owned()),
            ministry_header: "Ministerio".to_owned(),
            tax_id: Some("J-1".to_owned()),
            dea_code: None,
            location: None,
            logo_bytes: mime.map(|_| vec![0x89, 0x50, 0x4E, 0x47]),
            logo_mime_type: mime.map(ToOwned::to_owned),
            updated_at: updated,
        }
    }

    fn date(nanos: i64) -> DateTimeWithTimeZone {
        Utc.timestamp_opt(1_700_000_000, nanos.try_into().expect("nanos"))
            .single()
            .expect("fecha válida")
            .into()
    }

    #[tokio::test]
    async fn cache_returns_the_same_arc_while_populated() {
        let cache = SchoolProfileCache::default();
        let profile = Arc::new(CachedSchoolProfile::from(&model(
            Some("image/png"),
            date(0),
        )));
        cache.set(profile.clone()).await;
        let first = cache.get().await.expect("perfil cacheado");
        let second = cache.get().await.expect("perfil cacheado");
        assert!(Arc::ptr_eq(&first, &profile));
        assert!(Arc::ptr_eq(&first, &second));
        assert!(Arc::ptr_eq(
            &first.logo.as_ref().expect("logo").bytes,
            &profile.logo.as_ref().expect("logo").bytes,
        ));
    }

    #[tokio::test]
    async fn invalidate_clears_the_cached_profile() {
        let cache = SchoolProfileCache::default();
        cache
            .set(Arc::new(CachedSchoolProfile::from(&model(None, date(0)))))
            .await;
        cache.clear().await;
        assert!(cache.get().await.is_none());
    }

    #[test]
    fn logo_path_follows_the_mime_type() {
        let png = CachedSchoolProfile::from(&model(Some("image/png"), date(0)));
        assert_eq!(png.logo.expect("logo").path, "/logo.png");
        let jpeg = CachedSchoolProfile::from(&model(Some("image/jpeg"), date(0)));
        assert_eq!(jpeg.logo.expect("logo").path, "/logo.jpg");
        let none = CachedSchoolProfile::from(&model(None, date(0)));
        assert!(!none.has_logo());
    }

    #[test]
    fn etag_changes_with_timestamp_and_logo_length() {
        let first = CachedSchoolProfile::from(&model(Some("image/png"), date(0)));
        let same = CachedSchoolProfile::from(&model(Some("image/png"), date(0)));
        let newer = CachedSchoolProfile::from(&model(Some("image/png"), date(1000)));
        assert_eq!(first.etag(), same.etag());
        assert_ne!(first.etag(), newer.etag());
        assert!(first.etag().starts_with("\"sp-"));
    }
}
