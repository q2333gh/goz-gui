//! gozd named-pipe client (P1).
//!
//! Framing is ported from `legacy/src/client.rs` using `goz-core::proto`
//! (`encode_request` / `FrameDecoder` / `decode_response_frame`).
//! Windows talks to `\\.\pipe\goz-v1`; other OSes keep a stub probe/search
//! while still exposing OS-agnostic mapping helpers for tests.

use goz_core::proto::{
    decode_response_frame, encode_request, DaemonStatus, QueryRequest, QueryResults, Request,
    Response, ResultItem,
};
use goz_core::types::SortSpec;

#[cfg(any(windows, test))]
use goz_core::proto::PROTO_VERSION;

#[cfg(windows)]
use goz_core::proto::{FrameDecoder, MAX_SERVER_FRAME, PIPE_NAME};

use crate::ResultRow;

/// Safety cap: abandon a query after this many `Results` pages.
pub const MAX_RESULT_PAGES: usize = 64;

/// Soft row budget passed as `QueryRequest.limit` (also bounds memory).
pub const MAX_QUERY_ROWS: u32 = 16_384;

/// Client id sent in `Request::Hello`.
pub const CLIENT_ID: &str = concat!("goz-gui-argus/", env!("CARGO_PKG_VERSION"));

/// FILETIME (100ns since 1601-01-01) → Unix epoch milliseconds.
pub fn filetime_to_unix_ms(ft: i64) -> u64 {
    const FILETIME_UNIX_EPOCH: i64 = 116_444_736_000_000_000;
    let ticks = ft.saturating_sub(FILETIME_UNIX_EPOCH);
    if ticks <= 0 {
        0
    } else {
        (ticks / 10_000) as u64
    }
}

/// Last path segment as the display name (`C:\a\b.txt` → `b.txt`).
pub fn name_from_path(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(path)
        .to_string()
}

/// Map one gozd `ResultItem` into a UI [`ResultRow`].
pub fn result_item_to_row(item: ResultItem) -> ResultRow {
    let path = match item.path_u16 {
        Some(units) if !units.is_empty() => String::from_utf16_lossy(&units),
        _ => item.path,
    };
    let name = name_from_path(&path);
    ResultRow {
        name,
        path,
        size: item.size.unwrap_or(0),
        modified_ms: item.mtime_ft.map(filetime_to_unix_ms).unwrap_or(0),
        is_dir: item.is_dir,
    }
}

/// Build the default P1 search request (size + mtime, capped rows).
pub fn query_request(query: &str) -> QueryRequest {
    query_request_with_options(query, false)
}

pub fn query_request_with_options(query: &str, match_case: bool) -> QueryRequest {
    QueryRequest {
        query: query.to_owned(),
        scope: None,
        sort: SortSpec::default(),
        offset: 0,
        limit: Some(MAX_QUERY_ROWS),
        want_size: true,
        want_mtime: true,
        match_case,
        ..QueryRequest::default()
    }
}

/// Encode a [`Request`] as a length-prefixed frame (testable without a pipe).
pub fn encode_request_frame(req: &Request) -> Vec<u8> {
    let mut out = Vec::new();
    encode_request(req, &mut out);
    out
}

/// Decode one tagged response frame payload (after the length prefix is stripped).
pub fn decode_one_response(frame: &[u8]) -> Result<Response, String> {
    decode_response_frame(frame).map_err(|e| e.to_string())
}

/// Fold `Results` pages into rows; stops when `!more` or the page cap hits.
pub fn collect_result_pages(
    pages: impl IntoIterator<Item = QueryResults>,
) -> Result<Vec<ResultRow>, String> {
    let mut rows = Vec::new();
    let mut saw_last = false;
    for (i, page) in pages.into_iter().enumerate() {
        if i >= MAX_RESULT_PAGES {
            return Err(format!(
                "gozd returned more than {MAX_RESULT_PAGES} result pages"
            ));
        }
        rows.extend(page.items.into_iter().map(result_item_to_row));
        if !page.more {
            saw_last = true;
            break;
        }
    }
    if !saw_last {
        return Err("gozd result stream ended without a final page".into());
    }
    Ok(rows)
}

/// Probe whether gozd is reachable and ready.
pub fn probe() -> Option<String> {
    #[cfg(windows)]
    {
        session_hello().ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Run a search against gozd (Windows). Non-Windows always errors.
pub fn search(query: &str) -> Result<Vec<ResultRow>, String> {
    search_with_options(query, false)
}

pub fn search_with_options(query: &str, match_case: bool) -> Result<Vec<ResultRow>, String> {
    #[cfg(windows)]
    {
        search_windows(query, match_case)
    }
    #[cfg(not(windows))]
    {
        let _ = (query, match_case);
        Err("gozd named pipe is Windows-only".into())
    }
}

/// Ask gozd for per-volume index status.
pub fn fetch_status() -> Result<DaemonStatus, String> {
    #[cfg(windows)]
    {
        let mut pipe = PipeConn::open()?;
        let _ = pipe.hello()?;
        pipe.send(&Request::Status)?;
        match pipe.next_response()? {
            Response::Status(s) => Ok(s),
            Response::Error { message, .. } => Err(format!("gozd status refused: {message}")),
            other => Err(format!("unexpected gozd status reply: {other:?}")),
        }
    }
    #[cfg(not(windows))]
    {
        Err("gozd named pipe is Windows-only".into())
    }
}

/// Format [`DaemonStatus`] for the Index Status dialog.
pub fn format_daemon_status(s: &DaemonStatus) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "volumes: {} · incomplete={}",
        s.volumes.len(),
        s.volumes_incomplete
    ));
    if s.process_working_set > 0 || s.process_private_bytes > 0 {
        lines.push(format!(
            "memory · working_set={} · private={}",
            s.process_working_set, s.process_private_bytes
        ));
    }
    for v in &s.volumes {
        let mounts = if v.mounts.is_empty() {
            "(no mount)".into()
        } else {
            v.mounts.join(", ")
        };
        lines.push(format!(
            "{mounts} · {} · entries={} · gen={} · meta_pending={}",
            v.phase, v.entries, v.generation, v.metadata_pending
        ));
    }
    if lines.len() == 1 {
        lines.push("(no volumes)".into());
    }
    lines.join("\n")
}

#[cfg(windows)]
fn session_hello() -> Result<String, String> {
    let mut pipe = PipeConn::open()?;
    let hello = pipe.hello()?;
    Ok(format!(
        "gozd · {} · {} · proto {} · ready={}",
        PIPE_NAME, hello.server, hello.proto, hello.ready
    ))
}

#[cfg(windows)]
fn search_windows(query: &str, match_case: bool) -> Result<Vec<ResultRow>, String> {
    let mut pipe = PipeConn::open()?;
    let _ = pipe.hello()?;
    pipe.send(&Request::Query(query_request_with_options(
        query, match_case,
    )))?;

    let mut pages = Vec::new();
    loop {
        if pages.len() >= MAX_RESULT_PAGES {
            return Err(format!(
                "gozd returned more than {MAX_RESULT_PAGES} result pages"
            ));
        }
        match pipe.next_response()? {
            Response::Results(page) => {
                let more = page.more;
                pages.push(page);
                if !more {
                    break;
                }
            }
            Response::Error { message, .. } => {
                return Err(format!("gozd refused query: {message}"));
            }
            other => {
                return Err(format!("unexpected gozd reply during query: {other:?}"));
            }
        }
    }
    collect_result_pages(pages)
}

#[cfg(windows)]
struct HelloInfo {
    proto: u16,
    server: String,
    ready: bool,
}

#[cfg(windows)]
struct PipeConn {
    file: std::fs::File,
    decoder: FrameDecoder,
    read_buf: Vec<u8>,
}

#[cfg(windows)]
impl PipeConn {
    fn open() -> Result<Self, String> {
        use std::fs::OpenOptions;
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::Duration;

        // SECURITY_SQOS_PRESENT | SecurityAnonymous (0) — same posture as legacy
        // anonymous open; full trust check via goz-winfs is a later gap.
        const SECURITY_SQOS_PRESENT: u32 = 0x0010_0000;

        let mut last_err = None;
        for attempt in 0..8u32 {
            match OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(0)
                .security_qos_flags(SECURITY_SQOS_PRESENT)
                .open(PIPE_NAME)
            {
                Ok(file) => {
                    return Ok(Self {
                        file,
                        decoder: FrameDecoder::new(MAX_SERVER_FRAME),
                        read_buf: vec![0u8; 256 * 1024],
                    });
                }
                Err(e) => {
                    let code = e.raw_os_error().unwrap_or(0) as u32;
                    // ERROR_PIPE_BUSY = 231
                    if code == 231 && attempt < 7 {
                        std::thread::sleep(Duration::from_millis(250));
                        last_err = Some(e);
                        continue;
                    }
                    return Err(format!("cannot open {PIPE_NAME}: {e}"));
                }
            }
        }
        Err(format!(
            "cannot open {PIPE_NAME}: {}",
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "busy".into())
        ))
    }

    fn hello(&mut self) -> Result<HelloInfo, String> {
        self.send(&Request::Hello {
            proto_min: PROTO_VERSION,
            proto_max: PROTO_VERSION,
            client: CLIENT_ID.into(),
        })?;
        match self.next_response()? {
            Response::Hello {
                proto,
                server,
                ready,
                ..
            } => Ok(HelloInfo {
                proto,
                server,
                ready,
            }),
            Response::Error { message, .. } => Err(format!("gozd refused this client: {message}")),
            other => Err(format!("unexpected gozd hello reply: {other:?}")),
        }
    }

    fn send(&mut self, request: &Request) -> Result<(), String> {
        use std::io::Write;
        let frame = encode_request_frame(request);
        self.file
            .write_all(&frame)
            .map_err(|e| format!("cannot write to gozd: {e}"))
    }

    fn next_response(&mut self) -> Result<Response, String> {
        use std::io::Read;
        loop {
            match self.decoder.next_frame() {
                Ok(Some(frame)) => {
                    return decode_one_response(&frame);
                }
                Ok(None) => {}
                Err(e) => return Err(e.to_string()),
            }
            let n = self
                .file
                .read(&mut self.read_buf)
                .map_err(|e| format!("gozd closed the connection: {e}"))?;
            if n == 0 {
                return Err("gozd closed the connection".into());
            }
            self.decoder.feed(&self.read_buf[..n]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use goz_core::proto::{encode_response_frame, QueryResults};

    #[test]
    fn name_from_path_windows_and_unix() {
        assert_eq!(name_from_path(r"C:\code\goz\README.md"), "README.md");
        assert_eq!(name_from_path("/tmp/foo/bar"), "bar");
        assert_eq!(name_from_path("lonely"), "lonely");
    }

    #[test]
    fn filetime_maps_to_unix_ms() {
        // 2024-01-18 approx: goz-core fixture style FILETIME.
        let ft: i64 = 133_500_000_000_000_000;
        let ms = filetime_to_unix_ms(ft);
        assert!(ms > 1_700_000_000_000);
        assert!(ms < 1_800_000_000_000);
        assert_eq!(filetime_to_unix_ms(0), 0);
    }

    #[test]
    fn result_item_maps_fields() {
        let row = result_item_to_row(ResultItem {
            path: r"C:\Program Files\goz\gozd.exe".into(),
            size: Some(3_145_728),
            mtime_ft: Some(133_500_000_000_000_000),
            is_dir: false,
            ..ResultItem::default()
        });
        assert_eq!(row.name, "gozd.exe");
        assert_eq!(row.path, r"C:\Program Files\goz\gozd.exe");
        assert_eq!(row.size, 3_145_728);
        assert!(!row.is_dir);
        assert!(row.modified_ms > 0);
    }

    #[test]
    fn encode_hello_is_length_prefixed_json() {
        let req = Request::Hello {
            proto_min: PROTO_VERSION,
            proto_max: PROTO_VERSION,
            client: CLIENT_ID.into(),
        };
        let wire = encode_request_frame(&req);
        assert!(wire.len() > 4);
        let len = u32::from_le_bytes(wire[0..4].try_into().unwrap()) as usize;
        assert_eq!(wire.len(), 4 + len);
        let body = std::str::from_utf8(&wire[4..]).expect("utf8 json");
        assert!(body.contains("Hello") || body.contains(r#""t":"Hello""#));
        assert!(body.contains("proto_min"));
    }

    #[test]
    fn encode_query_sets_want_size_and_mtime() {
        let req = Request::Query(query_request("*.rs"));
        let wire = encode_request_frame(&req);
        let body = std::str::from_utf8(&wire[4..]).expect("utf8");
        assert!(body.contains("want_size"));
        assert!(body.contains("want_mtime"));
        assert!(body.contains("*.rs"));
    }

    #[test]
    fn collect_pages_until_not_more() {
        let pages = vec![
            QueryResults {
                total: 3,
                items: vec![
                    ResultItem {
                        path: r"C:\a.txt".into(),
                        size: Some(1),
                        is_dir: false,
                        ..ResultItem::default()
                    },
                    ResultItem {
                        path: r"C:\b.txt".into(),
                        size: Some(2),
                        is_dir: false,
                        ..ResultItem::default()
                    },
                ],
                more: true,
                volumes_incomplete: false,
                metadata_pending: false,
                generation: 0,
                total_size: None,
            },
            QueryResults {
                total: 3,
                items: vec![ResultItem {
                    path: r"C:\c".into(),
                    size: None,
                    is_dir: true,
                    ..ResultItem::default()
                }],
                more: false,
                volumes_incomplete: false,
                metadata_pending: false,
                generation: 0,
                total_size: None,
            },
        ];
        let rows = collect_result_pages(pages).expect("pages");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].name, "c");
        assert!(rows[2].is_dir);
    }

    #[test]
    fn decode_tagged_hello_response_frame() {
        let mut payload = Vec::new();
        encode_response_frame(
            &Response::Hello {
                proto: PROTO_VERSION,
                server: "gozd-test".into(),
                ready: true,
                features: vec![],
            },
            &mut payload,
        );
        // strip length prefix → feed decoder path via decode_one_response on body
        let len = u32::from_le_bytes(payload[0..4].try_into().unwrap()) as usize;
        let frame = &payload[4..4 + len];
        match decode_one_response(frame).expect("decode") {
            Response::Hello { server, ready, .. } => {
                assert_eq!(server, "gozd-test");
                assert!(ready);
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
