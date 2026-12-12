//! The `.stomp` project file: gzip-compressed JSON. Plain JSON, as written by
//! earlier versions, is still read.

use crate::model::Project;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::io::{Read, Write};
use std::path::Path;

pub const EXTENSION: &str = "stomp";

/// Far more than any real project, including its artwork.
const LIMIT: u64 = 100 * 1024 * 1024;

pub fn encode(p: &Project) -> std::io::Result<Vec<u8>> {
    let mut out = GzEncoder::new(Vec::new(), Compression::default());
    out.write_all(&serde_json::to_vec(p)?)?;
    out.finish()
}

pub fn decode(data: &[u8]) -> Result<Project, String> {
    let mut json = Vec::new();
    if data.starts_with(&[0x1f, 0x8b]) {
        GzDecoder::new(data).take(LIMIT + 1).read_to_end(&mut json).map_err(|e| format!("the file is damaged ({e})"))?;
        if json.len() as u64 > LIMIT {
            return Err("the file is too large".into());
        }
    } else {
        json.extend_from_slice(data);
    }
    serde_json::from_slice(&json).map_err(|e| format!("this is not a StompForge project ({e})"))
}

pub fn read(path: &Path) -> Result<Project, String> {
    decode(&std::fs::read(path).map_err(|e| e.to_string())?)
}

/// Write to a temporary file first, so a failed save keeps the old copy.
pub fn write(path: &Path, p: &Project) -> std::io::Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    std::fs::write(&temp, encode(p)?)?;
    std::fs::rename(&temp, path)
}
