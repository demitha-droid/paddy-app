use std::ffi::c_void;
use std::ptr;

type HInternet = *mut c_void;

const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
const WINHTTP_ADDREQ_FLAG_REPLACE: u32 = 0x8000_0000;

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        psz_agent_w: *const u16,
        dw_access_type: u32,
        psz_proxy_w: *const u16,
        psz_proxy_bypass_w: *const u16,
        dw_flags: u32,
    ) -> HInternet;
    fn WinHttpSetTimeouts(
        h_internet: HInternet,
        n_resolve_timeout: i32,
        n_connect_timeout: i32,
        n_send_timeout: i32,
        n_receive_timeout: i32,
    ) -> i32;
    fn WinHttpConnect(
        h_session: HInternet,
        pswz_server_name: *const u16,
        n_server_port: u16,
        dw_reserved: u32,
    ) -> HInternet;
    fn WinHttpOpenRequest(
        h_connect: HInternet,
        pwsz_verb: *const u16,
        pwsz_object_name: *const u16,
        pwsz_version: *const u16,
        pwsz_referrer: *const u16,
        ppwsz_accept_types: *const *const u16,
        dw_flags: u32,
    ) -> HInternet;
    fn WinHttpAddRequestHeaders(
        h_request: HInternet,
        lpsz_headers: *const u16,
        dw_headers_length: u32,
        dw_modifiers: u32,
    ) -> i32;
    fn WinHttpSendRequest(
        h_request: HInternet,
        lpsz_headers: *const u16,
        dw_headers_length: u32,
        lp_optional: *const c_void,
        dw_optional_length: u32,
        dw_total_length: u32,
        dw_context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(h_request: HInternet, lp_reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        h_request: HInternet,
        dw_info_level: u32,
        pwsz_name: *const u16,
        lp_buffer: *mut c_void,
        lpdw_buffer_length: *mut u32,
        lpdw_index: *mut u32,
    ) -> i32;
    fn WinHttpQueryDataAvailable(
        h_request: HInternet,
        lpdw_number_of_bytes_available: *mut u32,
    ) -> i32;
    fn WinHttpReadData(
        h_request: HInternet,
        lp_buffer: *mut c_void,
        dw_number_of_bytes_to_read: u32,
        lpdw_number_of_bytes_read: *mut u32,
    ) -> i32;
    fn WinHttpCloseHandle(h_internet: HInternet) -> i32;
}

struct HandleGuard(HInternet);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct ParsedUrl {
    pub host: String,
    pub port: u16,
    pub path: String,
    pub https: bool,
}

pub fn parse_url(url: &str) -> Result<ParsedUrl, String> {
    let (https, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(format!("Unsupported URL scheme: {}", url));
    };

    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (
            h.to_string(),
            p.parse::<u16>()
                .map_err(|_| format!("Invalid port in URL: {}", url))?,
        ),
        None => (host_port.to_string(), if https { 443 } else { 80 }),
    };

    Ok(ParsedUrl {
        host,
        port,
        path: path.to_string(),
        https,
    })
}

pub fn http_request(
    method: &str,
    url: &str,
    bearer_token: Option<&str>,
    body: Option<&str>,
    timeout_ms: i32,
) -> Result<(u16, String), String> {
    let parsed = parse_url(url)?;
    let agent = to_wide("PaddyStore/1.16");
    let session = unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        )
    };
    if session.is_null() {
        return Err("WinHttpOpen failed".to_string());
    }
    let _s_guard = HandleGuard(session);

    unsafe {
        WinHttpSetTimeouts(session, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
    }

    let host_w = to_wide(&parsed.host);
    let conn = unsafe { WinHttpConnect(session, host_w.as_ptr(), parsed.port, 0) };
    if conn.is_null() {
        return Err(format!("WinHttpConnect failed for {}", parsed.host));
    }
    let _c_guard = HandleGuard(conn);

    let verb_w = to_wide(method);
    let path_w = to_wide(&parsed.path);
    let flags = if parsed.https { WINHTTP_FLAG_SECURE } else { 0 };
    let req = unsafe {
        WinHttpOpenRequest(
            conn,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            flags,
        )
    };
    if req.is_null() {
        return Err("WinHttpOpenRequest failed".to_string());
    }
    let _r_guard = HandleGuard(req);

    let mut headers = String::from("Content-Type: application/json\r\nAccept: application/json\r\n");
    if let Some(tok) = bearer_token {
        headers.push_str(&format!("Authorization: Bearer {}\r\n", tok));
    }
    let hdr_w = to_wide(&headers);
    unsafe {
        WinHttpAddRequestHeaders(
            req,
            hdr_w.as_ptr(),
            u32::MAX,
            WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
        );
    }

    let body_bytes = body.map(|b| b.as_bytes()).unwrap_or(&[]);
    let body_ptr = if body_bytes.is_empty() {
        ptr::null()
    } else {
        body_bytes.as_ptr() as *const c_void
    };
    let send_ok = unsafe {
        WinHttpSendRequest(
            req,
            ptr::null(),
            0,
            body_ptr,
            body_bytes.len() as u32,
            body_bytes.len() as u32,
            0,
        )
    };
    if send_ok == 0 {
        return Err("Network request failed (offline or unreachable)".to_string());
    }

    if unsafe { WinHttpReceiveResponse(req, ptr::null_mut()) } == 0 {
        return Err("No HTTP response received".to_string());
    }

    let mut status_code: u32 = 0;
    let mut len: u32 = std::mem::size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            &mut status_code as *mut u32 as *mut c_void,
            &mut len,
            ptr::null_mut(),
        );
    }

    let mut out = Vec::new();
    loop {
        let mut avail: u32 = 0;
        if unsafe { WinHttpQueryDataAvailable(req, &mut avail) } == 0 || avail == 0 {
            break;
        }
        let mut chunk = vec![0u8; avail as usize];
        let mut read: u32 = 0;
        if unsafe {
            WinHttpReadData(
                req,
                chunk.as_mut_ptr() as *mut c_void,
                avail,
                &mut read,
            )
        } == 0
            || read == 0
        {
            break;
        }
        out.extend_from_slice(&chunk[..read as usize]);
    }

    let text = String::from_utf8_lossy(&out).to_string();
    Ok((status_code as u16, text))
}
