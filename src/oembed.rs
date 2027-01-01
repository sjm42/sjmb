// oembed.rs

//! Title previews from the oEmbed endpoints of supported providers.

use std::borrow::Cow;

use serde::Deserialize;
use url::Url;

use crate::{
    html_title::{TITLE_BYTES, extract_x_embed},
    http_fetch::{HttpFetcher, MAX_URL_BYTES},
    util::irc_text,
};

#[derive(Clone, Copy)]
enum Provider {
    X,
    YouTube,
}

pub(crate) struct OEmbedRequest {
    provider: Provider,
    url: Url,
}

impl OEmbedRequest {
    pub(crate) fn for_url(input: &str) -> Option<Self> {
        if input.len() > MAX_URL_BYTES {
            return None;
        }
        let url = Url::parse(input).ok()?;
        if !matches!(url.scheme(), "http" | "https")
            || url.port().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return None;
        }

        let (provider, endpoint, target) = match url.host_str()? {
            "x.com" | "www.x.com" | "mobile.x.com" | "twitter.com" | "www.twitter.com" | "mobile.twitter.com" => (
                Provider::X,
                "https://publish.x.com/oembed?omit_script=true&hide_thread=true&dnt=true",
                x_post_url(&url)?,
            ),
            "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be" => (
                Provider::YouTube,
                "https://www.youtube.com/oembed?format=json",
                youtube_video_url(&url)?,
            ),
            _ => return None,
        };
        let mut url = Url::parse(endpoint).expect("valid oEmbed endpoint");
        url.query_pairs_mut().append_pair("url", &target);
        Some(Self { provider, url })
    }

    pub(crate) async fn preview(&self, http: &HttpFetcher) -> anyhow::Result<Option<String>> {
        Ok(http
            .get_json::<OEmbed>(self.url.as_str())
            .await?
            .and_then(|embed| embed.preview(self.provider)))
    }
}

fn x_post_url(url: &Url) -> Option<String> {
    let (account, path) = url.path().strip_prefix('/')?.split_once('/')?;
    if account.is_empty() || !account.bytes().all(|ch| ch.is_ascii_alphanumeric() || ch == b'_') {
        return None;
    }
    let path = if account == "i" {
        path.strip_prefix("web/").unwrap_or(path)
    } else {
        path
    };
    let id = path.strip_prefix("status/")?.split('/').next()?;
    if !id.bytes().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let id: u64 = id.parse().ok()?;
    Some(format!("https://x.com/i/status/{id}"))
}

fn youtube_video_url(url: &Url) -> Option<String> {
    let path = url.path().strip_prefix('/')?.trim_end_matches('/');
    let id = if url.host_str() == Some("youtu.be") {
        Cow::Borrowed(path)
    } else if path == "watch" {
        url.query_pairs().find(|(key, _)| key == "v")?.1
    } else {
        let (kind, id) = path.split_once('/')?;
        match kind {
            "shorts" | "live" | "embed" => Cow::Borrowed(id),
            _ => return None,
        }
    };
    if id.len() != 11
        || !id
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'))
    {
        return None;
    }
    Some(format!("https://www.youtube.com/watch?v={id}"))
}

#[derive(Deserialize)]
struct OEmbed {
    title: Option<String>,
    author_name: Option<String>,
    html: Option<String>,
}

impl OEmbed {
    fn preview(self, provider: Provider) -> Option<String> {
        match provider {
            Provider::X => self.x_preview(),
            Provider::YouTube => {
                let title = irc_text(self.title.as_deref()?, TITLE_BYTES);
                (!title.is_empty()).then_some(title)
            }
        }
    }

    fn x_preview(self) -> Option<String> {
        // Leave most of the title budget for the post, even if the author name is long.
        let author = irc_text(self.author_name.as_deref().unwrap_or_default(), 100);
        let prefix = if author.is_empty() {
            String::new()
        } else {
            format!("{author} on X: ")
        };
        let text = extract_x_embed(self.html.as_deref()?, TITLE_BYTES - prefix.len())?;
        Some(prefix + &text)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn canonicalizes_x_post_links_for_oembed() {
        for input in [
            "https://x.com/author/status/2138667887971778773?s=20#fragment",
            "https://mobile.twitter.com/author/status/2138667887971778773/photo/1",
            "https://x.com/i/status/2138667887971778773",
            "https://x.com/i/web/status/2138667887971778773",
        ] {
            let request = OEmbedRequest::for_url(input).unwrap();
            assert!(matches!(request.provider, Provider::X));
            assert_eq!(request.url.host_str(), Some("publish.x.com"));
            assert_eq!(request.url.path(), "/oembed");
            let query: HashMap<_, _> = request.url.query_pairs().collect();
            assert_eq!(query["url"], "https://x.com/i/status/2138667887971778773");
            for flag in ["omit_script", "hide_thread", "dnt"] {
                assert_eq!(query[flag], "true");
            }
        }
    }

    #[test]
    fn canonicalizes_youtube_video_links_for_oembed() {
        for input in [
            "https://www.youtube.com/watch?list=PLexample&v=Abc12_def-3&t=25#fragment",
            "https://youtu.be/Abc12_def-3?si=tracking",
            "https://youtube.com/shorts/Abc12_def-3",
            "https://m.youtube.com/live/Abc12_def-3",
            "https://www.youtube.com/embed/Abc12_def-3/",
            "https://music.youtube.com/watch?v=Abc12_def-3",
        ] {
            let request = OEmbedRequest::for_url(input).unwrap();
            assert!(matches!(request.provider, Provider::YouTube));
            assert_eq!(request.url.host_str(), Some("www.youtube.com"));
            assert_eq!(request.url.path(), "/oembed");
            let query: HashMap<_, _> = request.url.query_pairs().collect();
            assert_eq!(query["url"], "https://www.youtube.com/watch?v=Abc12_def-3");
            assert_eq!(query["format"], "json");
        }
    }

    #[test]
    fn skips_oembed_for_other_urls() {
        for input in [
            "https://x.com/author",
            "https://x.com/author/status/not-a-post",
            "https://x.com/author/status/",
            "https://x.com.example/author/status/123",
            "https://user:pass@x.com/author/status/123",
            "https://x.com:444/author/status/123",
            "ftp://x.com/author/status/123",
            "https://youtube.com/playlist?list=PLexample",
            "https://youtube.com/watch?v=too-short",
            "https://youtube.com/watch?v=Abc12!def-3",
            "https://youtube.com.example/watch?v=Abc12_def-3",
            "https://user:pass@youtube.com/watch?v=Abc12_def-3",
            "https://youtube.com:444/watch?v=Abc12_def-3",
            "https://youtu.be/Abc12_def-3/other",
        ] {
            assert!(OEmbedRequest::for_url(input).is_none(), "{input}");
        }
    }

    #[test]
    fn formats_only_the_embedded_post_and_bounds_its_preview() {
        let embed: OEmbed = serde_json::from_str(
            r#"{
                "author_name": "A\nPerson",
                "html": "<p>Elsewhere</p><blockquote class='twitter-tweet'><p>Fish &amp; <a href='#'>chips</a><br>Lunch<script>ignored</script></p>Attribution</blockquote>"
            }"#,
        )
        .unwrap();
        assert_eq!(
            embed.preview(Provider::X).as_deref(),
            Some("A Person on X: Fish & chips Lunch")
        );

        let long = OEmbed {
            title: None,
            author_name: None,
            html: Some(format!(
                "<blockquote class='twitter-tweet'><p>{}</p></blockquote>",
                "é".repeat(300)
            )),
        }
        .preview(Provider::X)
        .unwrap();
        assert!(long.len() <= TITLE_BYTES + 3);
        assert!(long.ends_with("..."));

        let without_post = OEmbed {
            title: None,
            author_name: Some("A Person".into()),
            html: Some("<blockquote class='twitter-tweet'><a href='#'>Attribution only</a></blockquote>".into()),
        };
        assert!(without_post.preview(Provider::X).is_none());
    }

    #[test]
    fn formats_and_bounds_the_youtube_title() {
        let embed: OEmbed = serde_json::from_str(
            r#"{"title":"  Fish & chips\nLunch\u0001  ","author_name":"A Person","html":"<iframe></iframe>"}"#,
        )
        .unwrap();
        assert_eq!(embed.preview(Provider::YouTube).as_deref(), Some("Fish & chips Lunch"));

        let long = OEmbed {
            title: Some("é".repeat(300)),
            author_name: None,
            html: None,
        };
        assert_eq!(long.preview(Provider::YouTube).unwrap().len(), TITLE_BYTES);
    }

    #[test]
    fn skips_oembed_responses_without_preview_text() {
        for (provider, response) in [
            (Provider::X, r#"{"author_name":"A Person"}"#),
            (Provider::YouTube, r#"{"html":"<iframe></iframe>"}"#),
            (Provider::YouTube, r#"{"title":"  \u0001 "}"#),
        ] {
            let embed: OEmbed = serde_json::from_str(response).unwrap();
            assert!(embed.preview(provider).is_none());
        }
    }
}

// EOF
