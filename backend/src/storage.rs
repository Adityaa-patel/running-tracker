use std::time::Duration;

use aws_sdk_s3::{
    config::{Credentials, Region},
    presigning::PresigningConfig,
    Client,
};

use crate::{config::Config, error::AppError};

#[derive(Clone)]
pub struct Storage {
    client: Client,
    bucket: String,
    public_endpoint: String,
}

impl Storage {
    pub async fn new(config: &Config) -> Self {
        let credentials = Credentials::new(
            &config.s3_access_key,
            &config.s3_secret_key,
            None,
            None,
            "veloce-static",
        );

        let s3_config = aws_sdk_s3::config::Builder::new()
            .behavior_version_latest()
            .region(Region::new(config.s3_region.clone()))
            .endpoint_url(config.s3_endpoint.clone())
            .credentials_provider(credentials)
            .force_path_style(true)
            .build();

        Self {
            client: Client::from_conf(s3_config),
            bucket: config.s3_bucket.clone(),
            public_endpoint: config.s3_public_url.trim_end_matches('/').to_string(),
        }
    }

    pub async fn ensure_bucket(&self) -> Result<(), AppError> {
        if self
            .client
            .head_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .is_ok()
        {
            return Ok(());
        }

        self.client
            .create_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(%err, "could not create bucket");
                AppError::Internal("object storage unavailable".into())
            })?;
        Ok(())
    }

    pub async fn put(
        &self,
        key: &str,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), AppError> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type(content_type)
            .body(body.into())
            .send()
            .await
            .map_err(|err| {
                tracing::error!(%err, key, "s3 put failed");
                AppError::Internal("could not store file".into())
            })?;
        Ok(())
    }

    pub async fn get(&self, key: &str) -> Result<Vec<u8>, AppError> {
        let output = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(%err, key, "s3 get failed");
                AppError::NotFound
            })?;

        let bytes = output.body.collect().await.map_err(|err| {
            tracing::error!(%err, key, "s3 body read failed");
            AppError::Internal("could not read stored file".into())
        })?;
        Ok(bytes.into_bytes().to_vec())
    }

    pub async fn delete(&self, key: &str) -> Result<(), AppError> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(%err, key, "s3 delete failed");
                AppError::Internal("could not delete stored file".into())
            })?;
        Ok(())
    }

    pub async fn presigned_get(&self, key: &str) -> Result<String, AppError> {
        let config = PresigningConfig::expires_in(Duration::from_secs(60 * 30))
            .map_err(|_| AppError::Internal("bad presign expiry".into()))?;

        let request = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .presigned(config)
            .await
            .map_err(|err| {
                tracing::error!(%err, key, "s3 presign failed");
                AppError::Internal("could not sign file url".into())
            })?;

        Ok(request.uri().to_string())
    }

    pub fn public_url(&self, key: &str) -> String {
        format!("{}/{}/{}", self.public_endpoint, self.bucket, key)
    }
}
