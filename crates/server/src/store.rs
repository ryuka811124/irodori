//! Pictures and films in MinIO, or any other storage that speaks the S3 protocol. Files are named by their
//! content, so a file never changes and the same file is stored once.
use std::ops::Range;
use std::path::Path;

use anyhow::{Context, Result};
use bytes::Bytes;
use chrono::{Duration, Utc};
use futures_util::stream::BoxStream;
use futures_util::{StreamExt, TryStreamExt};
use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::path::Path as Key;
use object_store::{GetOptions, GetRange, ObjectStore, ObjectStoreExt, WriteMultipart};
use tokio::io::AsyncReadExt;

pub struct Store {
    s3: AmazonS3,
    /// Folder inside the bucket, so that several installations can share one.
    folder: String,
}

pub struct Found {
    pub size: u64,
    pub range: Range<u64>,
    pub body: BoxStream<'static, object_store::Result<Bytes>>,
}

impl Store {
    pub fn connect(url: &str, bucket: &str, folder: &str, user: &str, password: &str) -> Result<Self> {
        let s3 = AmazonS3Builder::new().with_endpoint(url).with_allow_http(url.starts_with("http:")).with_bucket_name(bucket).with_region("us-east-1").with_access_key_id(user).with_secret_access_key(password).build()?;
        Ok(Self { s3, folder: folder.into() })
    }

    pub async fn put(&self, sha: &str, file: &Path) -> Result<()> {
        let mut file = tokio::fs::File::open(file).await?;
        let mut upload = WriteMultipart::new(self.s3.put_multipart(&self.key(sha)).await.context("the media storage does not answer")?);
        let mut buffer = vec![0; 1 << 20];
        loop {
            match file.read(&mut buffer).await? {
                0 => break,
                n => upload.write(&buffer[..n]),
            }
            upload.wait_for_capacity(4).await?;
        }
        upload.finish().await?;
        Ok(())
    }

    pub async fn get(&self, sha: &str, from: Option<u64>, to: Option<u64>) -> object_store::Result<Found> {
        let range = match (from, to) {
            (Some(a), Some(b)) => Some(GetRange::Bounded(a..b + 1)),
            (Some(a), None) => Some(GetRange::Offset(a)),
            _ => None,
        };
        let r = self.s3.get_opts(&self.key(sha), GetOptions { range, ..Default::default() }).await?;
        Ok(Found { size: r.meta.size, range: r.range.clone(), body: r.into_stream().boxed() })
    }

    /// Removes what `keep` does not want any more. Young files stay: one that has just been stored is not in the
    /// database yet.
    pub async fn sweep(&self, age: Duration, keep: impl Fn(&str) -> bool) -> Result<usize> {
        let all: Vec<_> = self.s3.list(Some(&Key::from(self.folder.as_str()))).try_collect().await?;
        let old = all.into_iter().filter(|o| o.last_modified < Utc::now() - age && o.location.filename().is_some_and(|f| !keep(f)));
        let mut removed = 0;
        for o in old {
            self.s3.delete(&o.location).await?;
            removed += 1;
        }
        Ok(removed)
    }

    fn key(&self, sha: &str) -> Key {
        Key::from(format!("{}/{sha}", self.folder))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sweeping_spares_wanted_and_young_files() {
        let env = |n: &str| std::env::var(n).expect("scripts/check.sh provides the storage");
        let store = Store::connect(&env("MINIO_URL"), "irodori", &crate::app::random(8), "irodori", &env("MINIO_PASSWORD")).unwrap();
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), b"0123456789").unwrap();
        for name in ["wanted", "old"] {
            store.put(name, file.path()).await.unwrap();
        }
        assert_eq!(store.sweep(Duration::hours(1), |f| f == "wanted").await.unwrap(), 0, "just stored");
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await; // the storage counts in whole seconds
        assert_eq!(store.sweep(Duration::zero(), |f| f == "wanted").await.unwrap(), 1);
        let part = store.get("wanted", Some(2), Some(4)).await.unwrap();
        assert_eq!((part.size, part.range, part.body.try_collect::<Vec<Bytes>>().await.unwrap().concat()), (10, 2..5, b"234".to_vec()));
        assert!(matches!(store.get("old", None, None).await, Err(object_store::Error::NotFound { .. })));
    }
}
