//! Parallel, verified downloads.
//!
//! * Files already on disk with the right SHA-1 are skipped (no network).
//! * Downloads go to `<file>.part` and are renamed only after the hash checks
//!   out, so a crash never leaves a half-written jar behind.
//! * Concurrency is bounded so the launcher stays light on CPU and sockets.

use crate::error::IoContext;
use crate::{Error, Result};
use futures_util::StreamExt;
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone)]
pub struct Job {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

/// Snapshot of progress, cheap to clone and send to the UI.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Progress {
    pub files_done: usize,
    pub files_total: usize,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub skipped: usize,
}

pub type ProgressFn = Arc<dyn Fn(Progress) + Send + Sync>;

pub struct Downloader {
    client: reqwest::Client,
    concurrency: usize,
    retries: u32,
}

impl Downloader {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            concurrency: 16,
            retries: 3,
        }
    }

    pub fn concurrency(mut self, n: usize) -> Self {
        self.concurrency = n.max(1);
        self
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    /// Download every job. Fails on the first job that still fails after retries.
    pub async fn run(&self, jobs: Vec<Job>, progress: Option<ProgressFn>) -> Result<Progress> {
        let total = jobs.len();
        let bytes_total: u64 = jobs.iter().filter_map(|j| j.size).sum();
        let done = Arc::new(AtomicUsize::new(0));
        let skipped = Arc::new(AtomicUsize::new(0));
        let bytes = Arc::new(AtomicU64::new(0));

        let report = {
            let (done, skipped, bytes, progress) =
                (done.clone(), skipped.clone(), bytes.clone(), progress.clone());
            move || {
                if let Some(p) = &progress {
                    p(Progress {
                        files_done: done.load(Ordering::Relaxed),
                        files_total: total,
                        bytes_done: bytes.load(Ordering::Relaxed),
                        bytes_total,
                        skipped: skipped.load(Ordering::Relaxed),
                    })
                }
            }
        };

        let results = futures_util::stream::iter(jobs.into_iter().map(|job| {
            let (done, skipped, bytes, report) =
                (done.clone(), skipped.clone(), bytes.clone(), report.clone());
            async move {
                let fetched = self.fetch_one(&job).await?;
                if fetched {
                    bytes.fetch_add(job.size.unwrap_or(0), Ordering::Relaxed);
                } else {
                    skipped.fetch_add(1, Ordering::Relaxed);
                    bytes.fetch_add(job.size.unwrap_or(0), Ordering::Relaxed);
                }
                done.fetch_add(1, Ordering::Relaxed);
                report();
                Ok::<(), Error>(())
            }
        }))
        .buffer_unordered(self.concurrency)
        .collect::<Vec<_>>()
        .await;

        for r in results {
            r?;
        }
        Ok(Progress {
            files_done: done.load(Ordering::Relaxed),
            files_total: total,
            bytes_done: bytes.load(Ordering::Relaxed),
            bytes_total,
            skipped: skipped.load(Ordering::Relaxed),
        })
    }

    /// Returns `Ok(true)` if downloaded, `Ok(false)` if an up-to-date file was already present.
    pub async fn fetch_one(&self, job: &Job) -> Result<bool> {
        if is_up_to_date(&job.dest, job.sha1.as_deref()).await? {
            return Ok(false);
        }
        let mut last_err = None;
        for attempt in 0..=self.retries {
            match self.try_fetch(job).await {
                Ok(()) => return Ok(true),
                // A wrong hash will not fix itself on retry.
                Err(e @ Error::HashMismatch { .. }) => return Err(e),
                Err(e @ Error::Status { status: 404, .. }) => return Err(e),
                Err(e) => {
                    last_err = Some(e);
                    if attempt < self.retries {
                        tokio::time::sleep(std::time::Duration::from_millis(400 << attempt)).await;
                    }
                }
            }
        }
        Err(last_err.expect("at least one attempt"))
    }

    async fn try_fetch(&self, job: &Job) -> Result<()> {
        if let Some(parent) = job.dest.parent() {
            tokio::fs::create_dir_all(parent).await.at(parent)?;
        }
        let resp = self.client.get(&job.url).send().await?;
        if !resp.status().is_success() {
            return Err(Error::Status {
                status: resp.status().as_u16(),
                url: job.url.clone(),
            });
        }
        let part = part_path(&job.dest);
        let mut file = tokio::fs::File::create(&part).await.at(&part)?;
        let mut hasher = Sha1::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            hasher.update(&chunk);
            file.write_all(&chunk).await.at(&part)?;
        }
        file.flush().await.at(&part)?;
        drop(file);

        let actual = hex::encode(hasher.finalize());
        if let Some(expected) = &job.sha1 {
            if !expected.eq_ignore_ascii_case(&actual) {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(Error::HashMismatch {
                    path: job.dest.display().to_string(),
                    expected: expected.clone(),
                    actual,
                });
            }
        }
        tokio::fs::rename(&part, &job.dest).await.at(&job.dest)?;
        Ok(())
    }

    /// GET a URL and parse JSON.
    pub async fn json<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T> {
        let resp = self.client.get(url).send().await?;
        if !resp.status().is_success() {
            return Err(Error::Status {
                status: resp.status().as_u16(),
                url: url.to_string(),
            });
        }
        Ok(resp.json().await?)
    }
}

fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

/// True if the file exists and (when a hash is known) matches it.
pub async fn is_up_to_date(path: &Path, sha1: Option<&str>) -> Result<bool> {
    if !tokio::fs::try_exists(path).await.unwrap_or(false) {
        return Ok(false);
    }
    match sha1 {
        None => Ok(true),
        Some(expected) => Ok(sha1_file(path).await?.eq_ignore_ascii_case(expected)),
    }
}

pub async fn sha1_file(path: &Path) -> Result<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let mut f = std::fs::File::open(&path).at(&path)?;
        let mut h = Sha1::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = f.read(&mut buf).at(&path)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
        }
        Ok(hex::encode(h.finalize()))
    })
    .await
    .expect("hash task")
}

pub fn sha1_bytes(bytes: &[u8]) -> String {
    hex::encode(Sha1::digest(bytes))
}
