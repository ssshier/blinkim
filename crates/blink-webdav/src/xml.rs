//! WebDAV XML response builders (`PROPFIND` 207 Multi-Status and `LOCK` 200).

use crate::http::format_http_date;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use std::time::SystemTime;

/// RFC 3986 path segment safe characters (unreserved + sub-delims except `%`).
const PATH_SEGMENT_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

pub(crate) struct DavEntry {
    pub href: String,
    pub display_name: String,
    pub is_dir: bool,
    pub content_length: u64,
    pub content_type: Option<&'static str>,
    pub modified: SystemTime,
    pub etag: Option<String>,
}

/// Encodes virtual path segments into an RFC 3986 WebDAV `<D:href>` path.
pub(crate) fn encode_href(segments: &[String], is_dir: bool) -> String {
    if segments.is_empty() {
        return "/".to_string();
    }
    let mut out = String::new();
    for seg in segments {
        out.push('/');
        out.push_str(&utf8_percent_encode(seg, PATH_SEGMENT_ENCODE_SET).to_string());
    }
    if is_dir {
        out.push('/');
    }
    out
}

pub(crate) fn build_multistatus_xml(entries: &[DavEntry]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus xmlns:D=\"DAV:\">\n",
    );
    for entry in entries {
        let modified = format_http_date(entry.modified);
        xml.push_str("  <D:response>\n");
        xml.push_str(&format!("    <D:href>{}</D:href>\n", xml_escape(&entry.href)));
        xml.push_str("    <D:propstat>\n      <D:prop>\n");
        xml.push_str(&format!(
            "        <D:displayname>{}</D:displayname>\n",
            xml_escape(&entry.display_name)
        ));
        xml.push_str(&format!(
            "        <D:getlastmodified>{}</D:getlastmodified>\n",
            xml_escape(&modified)
        ));
        if entry.is_dir {
            xml.push_str("        <D:resourcetype><D:collection/></D:resourcetype>\n");
        } else {
            xml.push_str("        <D:resourcetype/>\n");
            xml.push_str(&format!(
                "        <D:getcontentlength>{}</D:getcontentlength>\n",
                entry.content_length
            ));
            if let Some(ct) = entry.content_type {
                xml.push_str(&format!(
                    "        <D:getcontenttype>{}</D:getcontenttype>\n",
                    xml_escape(ct)
                ));
            }
            if let Some(ref etag) = entry.etag {
                xml.push_str(&format!(
                    "        <D:getetag>{}</D:getetag>\n",
                    xml_escape(etag)
                ));
            }
        }
        xml.push_str("      </D:prop>\n      <D:status>HTTP/1.1 200 OK</D:status>\n    </D:propstat>\n");
        xml.push_str("  </D:response>\n");
    }
    xml.push_str("</D:multistatus>\n");
    xml
}

pub(crate) fn build_lock_xml(token: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
<D:prop xmlns:D=\"DAV:\">\n\
  <D:lockdiscovery>\n\
    <D:activelock>\n\
      <D:locktype><D:write/></D:locktype>\n\
      <D:lockscope><D:exclusive/></D:lockscope>\n\
      <D:depth>0</D:depth>\n\
      <D:timeout>Second-3600</D:timeout>\n\
      <D:locktoken><D:href>{}</D:href></D:locktoken>\n\
    </D:activelock>\n\
  </D:lockdiscovery>\n\
</D:prop>\n",
        xml_escape(token)
    )
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}
