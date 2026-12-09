use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::AppError,
    models::Photo,
    state::AppState,
};

const MAX_PHOTO_BYTES: usize = 10 * 1024 * 1024;

pub async fn upload(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(activity_id): Path<Uuid>,
    mut multipart: Multipart,
) -> Result<Json<Photo>, AppError> {
    let owns: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM activities WHERE id = $1 AND user_id = $2)",
    )
    .bind(activity_id)
    .bind(user_id)
    .fetch_one(&state.db)
    .await?;
    if !owns {
        return Err(AppError::NotFound);
    }

    let mut bytes: Option<Vec<u8>> = None;
    let mut file_name = String::from("photo.jpg");
    let mut caption: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::bad_request(format!("bad photo upload: {err}")))?
    {
        match field.name().unwrap_or_default() {
            "file" => {
                if let Some(name) = field.file_name() {
                    file_name = name.to_string();
                }
                let data = field
                    .bytes()
                    .await
                    .map_err(|err| AppError::bad_request(format!("could not read photo: {err}")))?;
                if data.len() > MAX_PHOTO_BYTES {
                    return Err(AppError::bad_request("photo must be 10 MB or smaller"));
                }
                bytes = Some(data.to_vec());
            }
            "caption" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| AppError::bad_request(format!("bad caption: {err}")))?;
                caption = Some(text);
            }
            _ => {}
        }
    }

    let bytes = bytes.ok_or_else(|| AppError::bad_request("missing photo file"))?;
    if bytes.is_empty() {
        return Err(AppError::bad_request("photo file is empty"));
    }

    let extension = file_name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .ok_or_else(|| AppError::bad_request("photo needs a file extension"))?;

    let content_type = match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => return Err(AppError::bad_request("photo must be jpg, png, or webp")),
    };

    let caption = caption
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if caption.as_ref().is_some_and(|value| value.chars().count() > 280) {
        return Err(AppError::bad_request("caption must be 280 characters or fewer"));
    }

    let key = format!(
        "public/activity-photos/{activity_id}/{}.{}",
        Uuid::new_v4(),
        extension
    );
    state.storage.put(&key, bytes, content_type).await?;
    let url = state.storage.public_url(&key);

    let photo: Photo = sqlx::query_as(
        r#"
        INSERT INTO activity_photos (activity_id, url, caption, storage_key)
        VALUES ($1, $2, $3, $4)
        RETURNING id, activity_id, url, caption, created_at
        "#,
    )
    .bind(activity_id)
    .bind(&url)
    .bind(caption)
    .bind(&key)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(photo))
}

pub async fn delete(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(photo_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let row: Option<(Option<String>,)> = sqlx::query_as(
        r#"
        DELETE FROM activity_photos p
        USING activities a
        WHERE p.id = $1
          AND p.activity_id = a.id
          AND a.user_id = $2
        RETURNING p.storage_key
        "#,
    )
    .bind(photo_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    let Some((storage_key,)) = row else {
        return Err(AppError::NotFound);
    };

    if let Some(key) = storage_key {
        if let Err(err) = state.storage.delete(&key).await {
            tracing::warn!(%err, %photo_id, "could not delete photo object");
        }
    }

    Ok(StatusCode::NO_CONTENT)
}
