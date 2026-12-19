use crate::models::{Track, TrackSource};
use serde_json::Value;
use tauri;
use tokio::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Bounded tail of stderr surfaced in error messages.
const STDERR_TAIL_CHARS: usize = 2000;

#[tauri::command]
pub async fn search(query: String) -> Result<Vec<Track>, String> {
    search_youtube(&query).await
}

#[tauri::command]
pub async fn search_soundcloud(query: String) -> Result<Vec<Track>, String> {
    search_soundcloud_impl(&query).await
}

async fn search_youtube(query: &str) -> Result<Vec<Track>, String> {
    let output = Command::new("yt-dlp")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "--flat-playlist",
            "--dump-json",
            "--no-warnings",
            "--ignore-errors",
            &format!("ytsearch10:{}", query),
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to execute yt-dlp: {}", e))?;

    if !output.status.success() {
        let stderr = stderr_tail(&output.stderr);
        return Err(format!("yt-dlp error: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tracks = Vec::new();

    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(line) {
            if let Some(track) = parse_youtube_result(&json) {
                tracks.push(track);
            }
        }
    }

    fail_if_silent_error(&tracks, &output.stderr)?;
    Ok(tracks)
}

async fn search_soundcloud_impl(query: &str) -> Result<Vec<Track>, String> {
    let output = Command::new("yt-dlp")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "--flat-playlist",
            "--dump-json",
            "--no-warnings",
            "--ignore-errors",
            &format!("scsearch10:{}", query),
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to execute yt-dlp: {}", e))?;

    if !output.status.success() {
        let stderr = stderr_tail(&output.stderr);
        return Err(format!("yt-dlp error: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tracks = Vec::new();

    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(line) {
            if let Some(track) = parse_soundcloud_result(&json) {
                tracks.push(track);
            }
        }
    }

    fail_if_silent_error(&tracks, &output.stderr)?;
    Ok(tracks)
}

/// `--no-warnings --ignore-errors` make yt-dlp exit 0 with empty stdout when an
/// extractor fails, which used to be reported to the user as "No results
/// found". Surface that stderr instead. Messages that only say "no results"
/// are still a genuine empty search, so a normal no-match query keeps working.
fn fail_if_silent_error(tracks: &[Track], stderr: &[u8]) -> Result<(), String> {
    if !tracks.is_empty() {
        return Ok(());
    }
    let stderr = stderr_tail(stderr);
    if stderr.is_empty() {
        return Ok(());
    }
    let all_benign = stderr
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .all(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("no result")
                || lower.contains("no match")
                || lower.contains("no video")
                || lower.contains("nothing to do")
        });
    if all_benign {
        return Ok(());
    }
    Err(format!(
        "Search returned no results and yt-dlp reported an error: {}",
        stderr
    ))
}

/// Return the last STDERR_TAIL_CHARS characters of stderr, trimmed.
fn stderr_tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let trimmed = text.trim();
    if trimmed.chars().count() <= STDERR_TAIL_CHARS {
        return trimmed.to_string();
    }
    let start = trimmed
        .char_indices()
        .rev()
        .nth(STDERR_TAIL_CHARS - 1)
        .map(|(i, _)| i)
        .unwrap_or(0);
    format!("…{}", &trimmed[start..])
}

fn pick_thumbnail(json: &Value, soundcloud: bool) -> Option<String> {
    let thumbnails = json.get("thumbnails").and_then(|v| v.as_array());

    if !soundcloud {
        // YouTube: widest entry in thumbnails[] (missing width counts as 0,
        // url used verbatim), then top-level thumbnail, then synthesized
        // hqdefault from the id.
        if let Some(entries) = thumbnails {
            let best = entries
                .iter()
                .filter_map(|e| {
                    let url = e
                        .get("url")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())?;
                    let width = e.get("width").and_then(|v| v.as_u64()).unwrap_or(0);
                    Some((width, url))
                })
                .max_by_key(|(width, _)| *width);
            if let Some((_, url)) = best {
                return Some(url.to_string());
            }
        }
        if let Some(url) = json
            .get("thumbnail")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            return Some(url.to_string());
        }
        let id = json
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())?;
        return Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", id));
    }

    // SoundCloud: t500x500 entry, else widest sized entry, then
    // artwork_url / thumbnail upgraded to t500x500.
    if let Some(entries) = thumbnails {
        fn valid_url<'a>(e: &'a Value) -> Option<&'a str> {
            e.get("url")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
        }

        if let Some(entry) = entries.iter().find(|e| {
            e.get("id").and_then(|v| v.as_str()) == Some("t500x500") && valid_url(e).is_some()
        }) {
            return valid_url(entry).map(|s| s.to_string());
        }

        // Max width among sized entries; dimension-less entries (no width)
        // are excluded unless one is the sole valid option.
        let best_sized = entries
            .iter()
            .filter_map(|e| {
                let url = valid_url(e)?;
                let width = e.get("width").and_then(|v| v.as_u64()).filter(|w| *w > 0)?;
                Some((width, url))
            })
            .max_by_key(|(width, _)| *width);
        if let Some((_, url)) = best_sized {
            return Some(url.to_string());
        }

        let valid: Vec<&str> = entries.iter().filter_map(|e| valid_url(e)).collect();
        if valid.len() == 1 {
            return Some(valid[0].to_string());
        }
    }

    if let Some(url) = json
        .get("artwork_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return Some(upgrade_soundcloud_thumbnail(url));
    }
    if let Some(url) = json
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return Some(upgrade_soundcloud_thumbnail(url));
    }
    None
}

fn upgrade_soundcloud_thumbnail(url: &str) -> String {
    const SIZE_TOKENS: [&str; 8] = [
        "mini",
        "tiny",
        "small",
        "badge",
        "t67x67",
        "large",
        "t300x300",
        "crop",
    ];
    let dot = match url.rfind('.') {
        Some(dot) => dot,
        None => return url.to_string(),
    };
    if !url[dot..].eq_ignore_ascii_case(".jpg") {
        return url.to_string();
    }
    let dash = match url[..dot].rfind('-') {
        Some(dash) => dash,
        None => return url.to_string(),
    };
    let token = &url[dash + 1..dot];
    if SIZE_TOKENS.contains(&token) {
        format!("{}-t500x500{}", &url[..dash], &url[dot..])
    } else {
        url.to_string()
    }
}

/// Flat Bili/Nico stubs have no thumbnail. Never synthesize the bogus
/// YouTube `i.ytimg.com` URL for them — return None instead.
fn pick_flat_thumbnail(json: &Value) -> Option<String> {
    if let Some(entries) = json.get("thumbnails").and_then(|v| v.as_array()) {
        let best = entries
            .iter()
            .filter_map(|e| {
                let url = e.get("url")?.as_str()?.trim();
                if url.is_empty() {
                    return None;
                }
                let width = e.get("width").and_then(|v| v.as_u64()).unwrap_or(0);
                Some((width, url.to_string()))
            })
            .max_by_key(|(width, _)| *width);
        if let Some((_, url)) = best {
            return Some(url);
        }
    }
    json.get("thumbnail")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

/// Pick the artist from whichever key yt-dlp populated. Flat-playlist search
/// results use `channel` (YouTube) or `artist`/`user` (SoundCloud), often with
/// no `uploader` at all — reading only `uploader` yields "Unknown Artist".
fn pick_artist(json: &Value) -> String {
    const KEYS: [&str; 6] = [
        "uploader", "channel", "artist", "creator", "uploader_id", "user",
    ];
    for key in KEYS {
        if let Some(v) = json.get(key).and_then(|v| v.as_str()) {
            let s = v.trim();
            if !s.is_empty()
                && !s.eq_ignore_ascii_case("unknown artist")
                && !s.eq_ignore_ascii_case("unknown")
            {
                return s.to_string();
            }
        }
    }
    // Last resort: many titles are "Artist - Song" / "Artist – Song".
    if let Some(title) = json.get("title").and_then(|v| v.as_str()) {
        for sep in [" - ", " – ", " — "] {
            if let Some((artist, song)) = title.split_once(sep) {
                if !artist.trim().is_empty() && !song.trim().is_empty() {
                    return artist.trim().to_string();
                }
            }
        }
    }
    "Unknown Artist".to_string()
}

fn parse_youtube_result(json: &Value) -> Option<Track> {
    let id = json.get("id")?.as_str()?.to_string();
    let title = json.get("title")?.as_str()?.to_string();
    let artist = pick_artist(json);
    let url = format!("https://www.youtube.com/watch?v={}", id);
    let thumbnail = pick_thumbnail(json, false);
    let duration = json.get("duration").and_then(|v| v.as_u64());
    let upload_date = json
        .get("upload_date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let view_count = json.get("view_count").and_then(|v| v.as_u64());

    Some(Track {
        id,
        title,
        artist,
        url,
        thumbnail,
        duration,
        source: TrackSource::YouTube,
        upload_date,
        view_count,
    })
}

fn parse_soundcloud_result(json: &Value) -> Option<Track> {
    let id = json.get("id").and_then(|v| {
        v.as_str()
            .map(|s| s.to_string())
            .or_else(|| v.as_u64().map(|n| n.to_string()))
    })?;
    let title = json.get("title")?.as_str()?.to_string();
    let artist = pick_artist(json);
    let url = json.get("webpage_url")?.as_str()?.to_string();
    let thumbnail = pick_thumbnail(json, true);
    let duration = json.get("duration").and_then(|v| v.as_u64());
    let upload_date = json
        .get("upload_date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let view_count = json.get("view_count").and_then(|v| v.as_u64());

    Some(Track {
        id,
        title,
        artist,
        url,
        thumbnail,
        duration,
        source: TrackSource::SoundCloud,
        upload_date,
        view_count,
    })
}

/// Parse a flat-playlist search entry from sources whose results are
/// `url_result` stubs (id/title/url, optional uploader/thumbnail/duration).
/// Bilibili and Niconico search results use this shape.
fn parse_generic_result(json: &Value, source: TrackSource) -> Option<Track> {
    let id = json
        .get("id")
        .and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| derive_id_from_url(json))?;
    // Search stubs (bilisearch/nicosearch) often carry only id + url; fall
    // back to the id for the title so the entry is not silently dropped.
    let title = json
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&id)
        .to_string();
    let url = json
        .get("webpage_url")
        .or_else(|| json.get("url"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&id)
        .to_string();
    let artist = pick_artist(json);
    let thumbnail = pick_flat_thumbnail(json);
    let duration = json.get("duration").and_then(|v| v.as_u64());
    let upload_date = json
        .get("upload_date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let view_count = json.get("view_count").and_then(|v| v.as_u64());

    Some(Track {
        id,
        title,
        artist,
        url,
        thumbnail,
        duration,
        source,
        upload_date,
        view_count,
    })
}

/// Last-resort id recovery for Bili/Nico stubs whose `id` is absent: pull a
/// `BV...` / `av<number>` (or generic last path segment) out of the URL.
fn derive_id_from_url(json: &Value) -> Option<String> {
    let url = json
        .get("webpage_url")
        .or_else(|| json.get("url"))?
        .as_str()?;
    if let Some(idx) = url.find("BV") {
        let rest = &url[idx..];
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(rest.len());
        if end > 2 {
            return Some(rest[..end].to_string());
        }
    }
    if let Some(idx) = url.find("av") {
        let rest = &url[idx + 2..];
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        if end > 0 {
            return Some(format!("av{}", &rest[..end]));
        }
    }
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty() && *s != "watch")
        .map(|s| s.to_string())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOptions {
    pub limit: Option<u32>,
    pub date_after: Option<String>,
    pub language: Option<String>,
    pub region: Option<String>,
    pub music_only: Option<bool>,
    pub safe_search: Option<bool>,
}

#[tauri::command]
pub async fn search_query(
    command: String,
    query: String,
    options: Option<SearchOptions>,
) -> Result<Vec<Track>, String> {
    // The command slot is a fixed prefix whitelist, never a free-form CLI value.
    // Each prefix maps to the parser that understands its result shape.
    #[derive(Clone, Copy)]
    enum Kind {
        YouTube,
        SoundCloud,
        Bilibili,
        Niconico,
    }
    let (kind, is_youtube, is_soundcloud) = match command.as_str() {
        "ytsearch" | "ytsearchdate" => (Kind::YouTube, true, false),
        "scsearch" => (Kind::SoundCloud, false, true),
        "bilisearch" => (Kind::Bilibili, false, false),
        "nicosearch" | "nicosearchdate" => (Kind::Niconico, false, false),
        _ => return Err(format!("Unsupported search command: {}", command)),
    };

    if query.trim().is_empty() {
        return Err("Search query is empty".to_string());
    }
    let query: String = query.chars().take(200).collect();

    // Niconico's yt-dlp extractor is broken (the site removed `data-video-id`
    // and the public API is CloudFront-blocked), so `nicosearch:` yields zero
    // items. Read the SSR payload embedded in the search-page HTML instead.
    if matches!(kind, Kind::Niconico) {
        return search_niconico_ssr(&query, options.as_ref()).await;
    }

    // yt-dlp search URLs need a colon between prefix and term: "bilisearch:song".
    let target = format!("{}:{}", command, query);
    // Date/filter flags are meaningless for flat Bili/Nico stubs; only YouTube
    // and (where sensible) SoundCloud understand them. --playlist-end stays on
    // every source.
    let allow_filters = is_youtube || is_soundcloud;

    let mut optional: Vec<String> = Vec::new();
    if let Some(opts) = &options {
        if let Some(limit) = opts.limit {
            optional.push("--playlist-end".to_string());
            optional.push(limit.clamp(1, 50).to_string());
        }
        if allow_filters {
            if let Some(date) = &opts.date_after {
                if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) {
                    optional.push("--dateafter".to_string());
                    optional.push(date.clone());
                }
            }
            if opts.music_only == Some(true) {
                optional.push("--match-filters".to_string());
                optional.push("duration<?3600&duration>?30".to_string());
            }
        }
        if is_youtube {
            if let Some(lang) = &opts.language {
                if lang.len() == 2 && lang.bytes().all(|b| b.is_ascii_alphabetic()) {
                    optional.push("--extractor-args".to_string());
                    optional.push(format!("youtube:lang={}", lang));
                }
            }
            if let Some(region) = &opts.region {
                if region.len() == 2 && region.bytes().all(|b| b.is_ascii_alphabetic()) {
                    optional.push("--geo-bypass-country".to_string());
                    optional.push(region.clone());
                }
            }
            if opts.safe_search == Some(true) {
                optional.push("--age-limit".to_string());
                optional.push("21".to_string());
            }
        }
    }

    // This machine's proxy breaks Bilibili (HTTP 412 / timeouts); clear proxy
    // env vars on the yt-dlp child so it reaches the site directly.
    let clear_proxy = matches!(kind, Kind::Bilibili);
    let mut output = run_ytdlp(&optional, &target, clear_proxy).await?;
    let first_stderr = output.stderr.clone();
    let first_empty = !String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| !line.trim().is_empty());
    // Optional flags vary by yt-dlp build; retry on base args when one is
    // rejected, and also when the first attempt produced no stdout (a failure
    // hidden by --ignore-errors). Keep stderr from BOTH attempts.
    if (!output.status.success() && !optional.is_empty()) || first_empty {
        let mut retry = run_ytdlp(&[], &target, clear_proxy).await?;
        let mut merged = first_stderr;
        merged.extend_from_slice(&retry.stderr);
        retry.stderr = merged;
        output = retry;
    }

    if !output.status.success() {
        let stderr = stderr_tail(&output.stderr);
        return Err(format!("yt-dlp error: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tracks = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(line) {
            let parsed = match kind {
                Kind::YouTube => parse_youtube_result(&json),
                Kind::SoundCloud => parse_soundcloud_result(&json),
                Kind::Bilibili => parse_generic_result(&json, TrackSource::Bilibili),
                Kind::Niconico => parse_generic_result(&json, TrackSource::Niconico),
            };
            if let Some(track) = parsed {
                tracks.push(track);
            }
        }
    }

    fail_if_silent_error(&tracks, &output.stderr)?;
    Ok(tracks)
}

async fn run_ytdlp(
    extra: &[String],
    target: &str,
    clear_proxy: bool,
) -> Result<std::process::Output, String> {
    let mut cmd = Command::new("yt-dlp");
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("--flat-playlist")
        .arg("--dump-json")
        .arg("--no-warnings")
        .arg("--ignore-errors");
    for arg in extra {
        cmd.arg(arg);
    }
    cmd.arg(target);
    if clear_proxy {
        clear_proxy_env(&mut cmd);
    }
    cmd.output()
        .await
        .map_err(|e| format!("Failed to execute yt-dlp: {}", e))
}

/// Bilibili returns HTTP 412 / hangs through this machine's local proxy. Drop
/// the proxy variables for this child only; everything else is unaffected.
fn clear_proxy_env(cmd: &mut Command) {
    for key in [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "FTP_PROXY",
        "FOCUSCODE_PROXY",
    ] {
        cmd.env_remove(key);
        cmd.env_remove(&key.to_ascii_lowercase());
    }
}

/// Fetch `https://www.nicovideo.jp/search/<query>` and read the single
/// `<meta name="server-response" content="...">` SSR payload.
async fn search_niconico_ssr(
    query: &str,
    options: Option<&SearchOptions>,
) -> Result<Vec<Track>, String> {
    let url = format!("https://www.nicovideo.jp/search/{}", url_encode(query));
    let output = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-sS", "-L", "--max-time", "20", url.as_str()])
        .output()
        .await
        .map_err(|e| format!("Failed to fetch Niconico search results: {}", e))?;

    if !output.status.success() {
        let stderr = stderr_tail(&output.stderr);
        return Err(format!(
            "Niconico search request failed: {}",
            if stderr.is_empty() { "unknown error" } else { stderr.as_str() }
        ));
    }

    let html = String::from_utf8_lossy(&output.stdout);
    let raw_meta = extract_meta_content(&html, "server-response")
        .ok_or_else(|| nico_unavailable())?;
    let unescaped = html_unescape(&raw_meta);
    let payload: Value =
        serde_json::from_str(&unescaped).map_err(|_| nico_unavailable())?;

    let items = payload
        .get("data")
        .and_then(|v| v.get("response"))
        .and_then(|v| v.get("$getSearchVideoV2"))
        .and_then(|v| v.get("data"))
        .and_then(|v| v.get("items"))
        .and_then(|v| v.as_array())
        .ok_or_else(nico_unavailable)?;

    let limit = options
        .and_then(|o| o.limit)
        .map(|l| l.clamp(1, 50) as usize)
        .unwrap_or(usize::MAX);
    let mut tracks = Vec::new();
    for item in items.iter().take(limit) {
        if let Some(track) = parse_niconico_item(item) {
            tracks.push(track);
        }
    }
    Ok(tracks)
}

fn nico_unavailable() -> String {
    "Niconico search is temporarily unavailable (site response changed)".to_string()
}

/// Build a Track from one item of
/// `data.response["$getSearchVideoV2"].data.items[]`.
fn parse_niconico_item(item: &Value) -> Option<Track> {
    let id = item.get("id")?.as_str()?.trim();
    if id.is_empty() {
        return None;
    }
    let title = item
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(id);
    let thumbnail = item.get("thumbnail").and_then(|t| {
        t.get("largeUrl")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                t.get("url")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
            })
    })
    .map(|s| s.to_string());
    let duration = item
        .get("duration")
        .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f as u64)));
    let view_count = item.get("count").and_then(|c| c.get("view")).and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_f64().map(|f| f as u64))
            .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
    });
    let upload_date = item
        .get("registeredAt")
        .and_then(|v| v.as_str())
        .map(|s| {
            s.chars()
                .take(10)
                .filter(|c| *c != '-')
                .collect::<String>()
        })
        .filter(|s| !s.is_empty());
    let artist = item
        .get("owner")
        .and_then(|o| o.get("name"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Unknown Artist")
        .to_string();

    Some(Track {
        id: id.to_string(),
        title: title.to_string(),
        artist,
        url: format!("https://www.nicovideo.jp/watch/{}", id),
        thumbnail,
        duration,
        source: TrackSource::Niconico,
        upload_date,
        view_count,
    })
}

/// Extract the `content` attribute of `<meta name="..." content="...">`,
/// tolerant of attribute order within the tag.
fn extract_meta_content(html: &str, name: &str) -> Option<String> {
    let needle = format!("name=\"{}\"", name);
    let pos = html.find(&needle)?;
    let tag_start = html[..pos].rfind("<meta").unwrap_or(pos);
    // Do not use `>` as the tag delimiter: the JSON payload may contain a raw
    // `>`, which would truncate the value. Locate the `content="` attribute in
    // this meta tag and stop at its closing quote instead. Quotes inside the
    // value are HTML-escaped (e.g. &quot;) and decoded later by html_unescape,
    // so the first raw `"` after `content="` is the real end of the value.
    let content_rel = html[tag_start..].find("content=\"")?;
    let value_start = tag_start + content_rel + "content=\"".len();
    let value_end_rel = html[value_start..].find('"')?;
    Some(html[value_start..value_start + value_end_rel].to_string())
}

/// Minimal percent-encoder for a URL path segment (RFC 3986 unreserved set).
fn url_encode(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0f) as usize] as char);
            }
        }
    }
    out
}

/// Single-pass HTML entity decoder for the meta `content`. A single pass makes
/// ordering safe (notably `&amp;` must not be re-escaped after `&quot;`).
fn html_unescape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel) = input[i + 1..].find(';') {
                let end = i + 1 + rel;
                let entity = &input[i + 1..end];
                let decoded = match entity {
                    "quot" => Some('"'),
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "apos" | "#39" | "#x27" | "#X27" => Some('\''),
                    "sol" | "#x2F" | "#x2f" | "#X2F" => Some('/'),
                    "nbsp" => Some('\u{a0}'),
                    _ => {
                        if let Some(hex) = entity
                            .strip_prefix("#x")
                            .or_else(|| entity.strip_prefix("#X"))
                        {
                            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                        } else if let Some(dec) = entity.strip_prefix('#') {
                            dec.parse::<u32>().ok().and_then(char::from_u32)
                        } else {
                            None
                        }
                    }
                };
                if let Some(ch) = decoded {
                    out.push(ch);
                    i = end + 1;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}
