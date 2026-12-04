#[must_use]
pub fn trimmed_opt(value: &Option<String>) -> Option<String> {
    value.as_deref().and_then(trimmed_text)
}

#[must_use]
pub fn trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
