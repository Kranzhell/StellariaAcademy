use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{core::authz::Role, services::teaching::resolve};

pub async fn teacher_visible_courses(
    ctx: &AppContext,
    role: Option<Role>,
    employee_id: Option<Uuid>,
) -> Result<Option<Vec<Uuid>>> {
    if role != Some(Role::Teacher) {
        return Ok(None);
    }
    let Some(employee_id) = employee_id else {
        return Ok(Some(Vec::new()));
    };
    Ok(Some(resolve(ctx, employee_id).await?.visible_course_ids()))
}
