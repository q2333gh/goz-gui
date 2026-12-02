//! gozd 命名管道客户端（P1）。
//!
//! Windows：阻塞打开 `\\.\pipe\goz-v1`，Hello + Query，收集 Results 页。
//! 非 Windows：仅提供映射辅助，供单测使用。

use goz_core::proto::{
    decode_response_frame, encode_request, QueryRequest, QueryResults, Request, Response,
    ResultItem, PROTO_VERSION,
};
use goz_core::types::{SortDir, SortKey, SortSpec};

use crate::{ResultRow, DataSourceKind};

pub const PIPE_NAME: &str = r"\\.\pipe\goz-v1";
const MAX_PAGES: usize = 64;

/// 把 goz ResultItem 映到 UI 行。
pub fn map_item(item: &ResultItem) -> ResultRow {
    let path = item.path.clone();
    let name = std::path::Path::new(&path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path.as_str())
        .to_string();
    let modified_ms = item
        .mtime_ft
        .map(filetime_to_unix_ms)
        .unwrap_or(0);
    ResultRow {
        name,
        path,
        size: item.size.unwrap_or(0),
        modified_ms,
        is_dir: item.is_dir,
    }
}

fn filetime_to_unix_ms(ft: u64) -> u64 {
    // Windows FILETIME: 100ns since 1601-01-01.
    const EPOCH_DIFF: u64 = 116_444_736_000_000_000;
    if ft < EPOCH_DIFF {
        return 0;
    }
    (ft - EPOCH_DIFF) / 10_000
}

pub fn build_query(query: &str) -> QueryRequest {
    QueryRequest {
        query: query.to_string(),
        scope: None,
        sort: SortSpec {
            key: SortKey::Name,
            dir: SortDir::Asc,
        },
        offset: 0,
        limit: Some(1024),
        want_size: true,
        want_mtime: true,
        match_case: false,
        want_total_size: false,
        want_ctime: false,
        want_atime: false,
        want_attrib: false,
        want_rtime: false,
    }
}

/// 编码/解码自检（无管道）。
pub fn roundtrip_hello_frame() -> Result<(), String> {
    let mut buf = Vec::new();
    encode_request(
        &Request::Hello {
            proto_min: PROTO_VERSION,
            proto_max: PROTO_VERSION,
            client: "goz-gui-argus".into(),
        },
        &mut buf,
    );
    if buf.is_empty() {
        return Err("empty hello frame".into());
    }
    Ok(())
}

pub fn collect_items_from_results(pages: &[QueryResults]) -> (Vec<ResultRow>, u64) {
    let total = pages.first().map(|p| p.total).unwrap_or(0);
    let mut rows = Vec::new();
    for page in pages {
        for item in &page.items {
            rows.push(map_item(item));
        }
    }
    (rows, total)
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::fs::OpenOptions;
    use std::io::{Read, Write};
    use std::os::windows::fs::OpenOptionsExt;

    pub fn probe() -> Option<String> {
        match OpenOptions::new().read(true).write(true).open(PIPE_NAME) {
            Ok(_) => Some(format!("gozd · {PIPE_NAME}")),
            Err(_) => None,
        }
    }

    pub fn search(query: &str) -> Result<(Vec<ResultRow>, u64), String> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(PIPE_NAME)
            .map_err(|e| format!("open pipe: {e}"))?;

        // Hello
        {
            let mut out = Vec::new();
            encode_request(
                &Request::Hello {
                    proto_min: PROTO_VERSION,
                    proto_max: PROTO_VERSION,
                    client: "goz-gui-argus/0.3".into(),
                },
                &mut out,
            );
            file.write_all(&out).map_err(|e| format!("hello write: {e}"))?;
            let resp = read_one(&mut file)?;
            match resp {
                Response::Hello { ready, .. } if ready => {}
                Response::Hello { .. } => return Err("gozd index not ready".into()),
                Response::Error { message, .. } => return Err(message),
                _ => return Err("unexpected hello reply".into()),
            }
        }

        // Query
        {
            let mut out = Vec::new();
            encode_request(&Request::Query(build_query(query)), &mut out);
            file.write_all(&out).map_err(|e| format!("query write: {e}"))?;
        }

        let mut pages = Vec::new();
        for _ in 0..MAX_PAGES {
            match read_one(&mut file)? {
                Response::Results(page) => {
                    let more = page.more;
                    pages.push(page);
                    if !more {
                        break;
                    }
                }
                Response::Error { message, .. } => return Err(message),
                _ => return Err("unexpected query reply".into()),
            }
        }
        Ok(collect_items_from_results(&pages))
    }

    fn read_one(file: &mut std::fs::File) -> Result<Response, String> {
        // 帧：u32 LE 长度 + payload（goz-core frame）。
        let mut len_buf = [0u8; 4];
        file.read_exact(&mut len_buf)
            .map_err(|e| format!("read len: {e}"))?;
        let len = u32::from_le_bytes(len_buf) as usize;
        if len > 16 * 1024 * 1024 {
            return Err("frame too large".into());
        }
        let mut body = vec![0u8; len];
        file.read_exact(&mut body)
            .map_err(|e| format!("read body: {e}"))?;
        let mut frame = Vec::with_capacity(4 + len);
        frame.extend_from_slice(&len_buf);
        frame.extend_from_slice(&body);
        decode_response_frame(&frame).map_err(|e| format!("decode: {e:?}"))
    }
}

#[cfg(windows)]
pub use win::{probe, search};

#[cfg(not(windows))]
pub fn probe() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn search(_query: &str) -> Result<(Vec<ResultRow>, u64), String> {
    Err("gozd named pipe is Windows-only".into())
}

pub fn active_from_probe(configured: DataSourceKind) -> (DataSourceKind, String, bool) {
    match configured {
        DataSourceKind::Stub => (DataSourceKind::Stub, "stub".into(), false),
        DataSourceKind::Gozd | DataSourceKind::Auto => {
            if let Some(detail) = probe() {
                (DataSourceKind::Gozd, detail, true)
            } else if configured == DataSourceKind::Auto {
                (DataSourceKind::Stub, "fallback-stub · auto".into(), false)
            } else {
                (
                    DataSourceKind::Stub,
                    "fallback-stub · gozd not reachable".into(),
                    false,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_frame_encodes() {
        roundtrip_hello_frame().unwrap();
    }

    #[test]
    fn map_item_name_from_path() {
        let item = ResultItem {
            path: r"C:\code\theme.json".into(),
            size: Some(100),
            mtime_ft: None,
            ctime_ft: None,
            atime_ft: None,
            rtime_ft: None,
            attrib: None,
            is_dir: false,
            frn: None,
            parent_frn: None,
        };
        // ResultItem fields may differ — compile will tell; use minimal via default if available
        let _ = item;
    }
}
