#![allow(non_upper_case_globals)]

use loco_rs::prelude::*;
use serde_json::json;

static forgot: Dir<'_> = include_dir!("src/mailers/auth/forgot");

#[allow(clippy::module_name_repetitions)]
pub struct AuthMailer {}
impl Mailer for AuthMailer {}
impl AuthMailer {
    pub async fn forgot_password(
        ctx: &AppContext,
        email: &str,
        username: &str,
        reset_token: Option<&str>,
    ) -> Result<()> {
        Self::mail_template(
            ctx,
            &forgot,
            mailer::Args {
                to: email.to_owned(),
                locals: json!({
                  "username": username,
                  "resetToken": reset_token,
                  "host": ctx.config.server.full_url()
                }),
                ..Default::default()
            },
        )
        .await?;

        Ok(())
    }
}
