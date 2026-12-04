
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};

use crate::services::school_profile::CachedSchoolProfile;

#[derive(Debug, Serialize)]
pub struct SchoolProfileResponse {
    pub country_header: String,
    pub school_name: Option<String>,
    pub ministry_header: String,
    pub tax_id: Option<String>,
    pub dea_code: Option<String>,
    pub location: Option<String>,
    pub has_logo: bool,
    pub updated_at: DateTimeWithTimeZone,
}

impl From<&CachedSchoolProfile> for SchoolProfileResponse {
    fn from(profile: &CachedSchoolProfile) -> Self {
        Self {
            country_header: profile.country_header.clone(),
            school_name: profile.school_name.clone(),
            ministry_header: profile.ministry_header.clone(),
            tax_id: profile.tax_id.clone(),
            dea_code: profile.dea_code.clone(),
            location: profile.location.clone(),
            has_logo: profile.has_logo(),
            updated_at: profile.updated_at,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateSchoolProfileRequest {
    #[serde(default)]
    pub country_header: Option<String>,
    #[serde(default)]
    pub school_name: Option<String>,
    #[serde(default)]
    pub ministry_header: Option<String>,
    #[serde(default)]
    pub tax_id: Option<String>,
    #[serde(default)]
    pub dea_code: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
}

impl UpdateSchoolProfileRequest {
    pub fn validate(&self) -> Result<(), String> {
        validate_field(&self.country_header, "country_header", 160, true)?;
        validate_field(&self.school_name, "school_name", 200, false)?;
        validate_field(&self.ministry_header, "ministry_header", 200, true)?;
        validate_field(&self.tax_id, "tax_id", 40, false)?;
        validate_field(&self.dea_code, "dea_code", 40, false)?;
        validate_field(&self.location, "location", 120, false)?;
        Ok(())
    }

    #[must_use]
    pub fn trimmed(&self) -> Self {
        let trim = |value: &Option<String>| value.as_deref().map(str::trim).map(ToOwned::to_owned);
        Self {
            country_header: trim(&self.country_header),
            school_name: trim(&self.school_name),
            ministry_header: trim(&self.ministry_header),
            tax_id: trim(&self.tax_id),
            dea_code: trim(&self.dea_code),
            location: trim(&self.location),
        }
    }
}

fn validate_field(
    value: &Option<String>,
    name: &str,
    max: usize,
    required: bool,
) -> Result<(), String> {
    let Some(value) = value else {
        return Ok(());
    };
    let trimmed = value.trim();
    if required && trimmed.is_empty() {
        return Err(format!("{name} must not be empty"));
    }
    if trimmed.chars().count() > max {
        return Err(format!("{name} must be at most {max} characters"));
    }
    Ok(())
}

impl From<&UpdateSchoolProfileRequest> for crate::services::school_profile::SchoolProfileTexts {
    fn from(req: &UpdateSchoolProfileRequest) -> Self {
        let trimmed = req.trimmed();
        Self {
            country_header: trimmed.country_header,
            school_name: trimmed.school_name,
            ministry_header: trimmed.ministry_header,
            tax_id: trimmed.tax_id,
            dea_code: trimmed.dea_code,
            location: trimmed.location,
        }
    }
}
