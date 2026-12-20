use super::{
    Failure, Source, Transfer, http,
    playlist::{self, Fragment},
};
use crate::engine::limiter::Limiter;
use reqwest::{Client, Url};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
    },
};
use tokio::{
    fs::File,
    io::{AsyncSeekExt, AsyncWriteExt, BufWriter},
    time::sleep,
};

async fn playlist_once(source: &Source, client: &Client) -> Result<(Url, String), Failure> {
    let mut reply = source.get(client, None, None).await?;
    if reply.response.status().as_u16() != 200 {
        return Err(Failure::fatal("The server returned a partial playlist."));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = reply.response.chunk().await? {
        if bytes.len() + chunk.len() > 8 * 1024 * 1024 {
            return Err(Failure::fatal("Media playlist exceeds 8 MiB."));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok((
        reply.response.url().clone(),
        String::from_utf8(bytes).map_err(|_| Failure::fatal("Invalid media playlist encoding."))?,
    ))
}

pub(super) async fn playlist(source: &Source) -> Result<(Url, String), Failure> {
    let client = http::client()?;
    for attempt in 0..http::TRIES {
        match playlist_once(source, &client).await {
            Err(e) if attempt + 1 < http::TRIES => {
                let Some(delay) = e.delay(attempt) else {
                    return Err(e);
                };
                sleep(delay).await;
            }
            result => return result,
        }
    }
    unreachable!()
}

pub(super) struct Pool {
    source: Source,
    client: Client,
    global: Arc<Limiter>,
    file: Arc<Limiter>,
    dir: PathBuf,
    pub bytes: AtomicU64,
    pub traffic: AtomicU64,
    pub active: AtomicU32,
}

impl Pool {
    pub fn new(transfer: &Transfer, source: Source) -> Result<Self, Failure> {
        Ok(Self {
            source,
            client: http::client()?,
            global: transfer.limiter.clone(),
            file: transfer.file_limiter.clone(),
            dir: transfer.record.download.save_dir.clone().into(),
            bytes: AtomicU64::new(transfer.record.download.downloaded_bytes),
            traffic: AtomicU64::new(0),
            active: AtomicU32::new(0),
        })
    }

    // Anonymous scratch files bound memory even when a DASH "fragment" is
    // a whole track. Dropping a failed or cancelled request removes its data.
    async fn attempt(&self, fragment: &Fragment, written: &mut u64) -> Result<File, Failure> {
        let source = playlist::target(&self.source, fragment.url.clone());
        let mut reply = source.get(&self.client, fragment.range, None).await?;
        let expected = if let Some((a, b)) = fragment.range {
            http::check_range(&reply.response, a, b, None, None)?;
            Some(b - a + 1)
        } else {
            if reply.response.status().as_u16() != 200 {
                return Err(Failure::fatal(
                    "The server returned an unexpected partial media fragment.",
                ));
            }
            reply.response.content_length()
        };
        let dir = self.dir.clone();
        let file = super::blocking(move || tempfile::tempfile_in(dir)).await?;
        let mut scratch = BufWriter::with_capacity(256 * 1024, File::from_std(file));
        while let Some(mut chunk) = reply.response.chunk().await? {
            while !chunk.is_empty() {
                let n = self
                    .global
                    .grant(&self.file, chunk.len().min(128 * 1024))
                    .await;
                scratch.write_all(&chunk.split_to(n)).await?;
                *written += n as u64;
                self.bytes.fetch_add(n as u64, Relaxed);
                self.traffic.fetch_add(n as u64, Relaxed);
            }
        }
        if *written == 0 || expected.is_some_and(|size| size != *written) {
            return Err(Failure::transient("Incomplete media fragment."));
        }
        scratch.flush().await?;
        let mut file = scratch.into_inner();
        file.rewind().await?;
        Ok(file)
    }

    pub async fn fetch(&self, fragment: Fragment) -> Result<File, Failure> {
        for attempt in 0..http::TRIES {
            let mut written = 0;
            self.active.fetch_add(1, Relaxed);
            let result = self.attempt(&fragment, &mut written).await;
            self.active.fetch_sub(1, Relaxed);
            match result {
                Ok(file) => return Ok(file),
                Err(e) => {
                    self.bytes.fetch_sub(written, Relaxed);
                    if attempt + 1 >= http::TRIES {
                        return Err(e);
                    }
                    let Some(delay) = e.delay(attempt) else {
                        return Err(e);
                    };
                    sleep(delay).await;
                }
            }
        }
        unreachable!()
    }
}
