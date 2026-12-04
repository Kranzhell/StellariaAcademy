#[must_use]
pub fn trimmed_opt(value: &Option<String>) -> Option<String> {
    value.as_deref().and_then(trimmed_text)
}

#[must_use]
pub fn trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

#[must_use]
pub fn optional_text(value: Option<String>) -> Option<String> {
    value.map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
}

#[must_use]
pub fn normalized_tax_id(value: Option<String>) -> Option<String> {
    optional_text(value).map(|value| {
        value
            .trim_start_matches("RIF.")
            .trim_start_matches("rif.")
            .trim()
            .to_owned()
    })
}
