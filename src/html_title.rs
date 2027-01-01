// html_title.rs

//! Bounded page titles and embed text without building a DOM.

use std::cell::RefCell;

use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, EndTag, StartTag, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer,
    states::RawKind,
};

use crate::util::irc_text;

// Leave room for an ellipsis and the surrounding quotes in the IRC payload.
pub(crate) const TITLE_BYTES: usize = 394;
const LANGUAGE_BYTES: usize = 128;
const DESCRIPTION_BYTES: usize = 4096;

pub(crate) struct PreviewMetadata {
    pub title: String,
    pub lang: Option<String>,
    pub description: Option<String>,
}

impl From<String> for PreviewMetadata {
    fn from(title: String) -> Self {
        Self {
            title,
            lang: None,
            description: None,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TitleSource {
    #[default]
    Page,
    PageMetadata,
    XEmbed,
}

#[derive(Default)]
struct TitleState {
    source: TitleSource,
    prefer_open_graph: bool,
    max_bytes: usize,
    in_embed: bool,
    ignore_raw_text: bool,
    active: bool,
    title_finished: bool,
    pending_space: bool,
    truncated: bool,
    title: String,
    open_graph_title: Option<String>,
    lang: Option<String>,
    description: Option<String>,
}

impl TitleState {
    fn process_token(&mut self, token: Token) -> TokenSinkResult<()> {
        if self.done() {
            return TokenSinkResult::Continue;
        }
        match token {
            TagToken(tag) if tag.kind == StartTag => match tag.name.as_ref() {
                "title" if self.source != TitleSource::XEmbed && !self.title_finished => {
                    self.active = true;
                    return TokenSinkResult::RawData(RawKind::Rcdata);
                }
                "html" | "body" if self.source == TitleSource::PageMetadata => {
                    if let Some(attr) = tag.attrs.iter().find(|attr| &*attr.name.local == "lang") {
                        self.lang = metadata_text(&attr.value, LANGUAGE_BYTES);
                    }
                }
                "meta" if self.prefer_open_graph || self.source == TitleSource::PageMetadata => {
                    let name = ["property", "name", "http-equiv"]
                        .iter()
                        .find_map(|name| tag.attrs.iter().find(|attr| &*attr.name.local == *name));
                    if let Some(name) = name
                        && let Some(attr) = tag.attrs.iter().find(|attr| &*attr.name.local == "content")
                    {
                        if self.prefer_open_graph
                            && self.open_graph_title.is_none()
                            && name.value.eq_ignore_ascii_case("og:title")
                        {
                            self.open_graph_title = metadata_text(&attr.value, self.max_bytes).filter(|title| {
                                !["Instagram", "Instagram photos and videos", "Log in • Instagram"]
                                    .iter()
                                    .any(|generic| title.eq_ignore_ascii_case(generic))
                            });
                        } else if self.source == TitleSource::PageMetadata
                            && name.value.eq_ignore_ascii_case("description")
                        {
                            self.description = metadata_text(&attr.value, DESCRIPTION_BYTES);
                        }
                    }
                }
                "blockquote" if self.source == TitleSource::XEmbed => {
                    self.in_embed = tag.attrs.iter().any(|attr| {
                        &*attr.name.local == "class"
                            && attr
                                .value
                                .split_ascii_whitespace()
                                .any(|class| class == "twitter-tweet")
                    });
                }
                "p" if self.in_embed => self.active = true,
                "br" if self.active => self.pending_space = !self.title.is_empty(),
                "script" => return self.ignore_raw(RawKind::ScriptData),
                "style" | "xmp" | "iframe" | "noembed" | "noframes" => return self.ignore_raw(RawKind::Rawtext),
                "title" | "textarea" => return self.ignore_raw(RawKind::Rcdata),
                "plaintext" => {
                    self.ignore_raw_text = true;
                    return TokenSinkResult::Plaintext;
                }
                _ => {}
            },
            TagToken(tag) if tag.kind == EndTag => {
                self.ignore_raw_text = false;
                if self.active
                    && matches!(
                        (self.source, tag.name.as_ref()),
                        (TitleSource::Page | TitleSource::PageMetadata, "title")
                            | (TitleSource::XEmbed, "p" | "blockquote")
                    )
                {
                    self.finish_title();
                }
                if &*tag.name == "blockquote" {
                    self.in_embed = false;
                }
            }
            CharacterTokens(text) if self.active && !self.ignore_raw_text => {
                for ch in text.chars() {
                    if ch.is_whitespace() {
                        self.pending_space = !self.title.is_empty();
                    } else if !ch.is_control() {
                        let needed = ch.len_utf8() + usize::from(self.pending_space);
                        if self.title.len() + needed > self.max_bytes {
                            self.truncated = true;
                            self.finish_title();
                            break;
                        }
                        if self.pending_space {
                            self.title.push(' ');
                            self.pending_space = false;
                        }
                        self.title.push(ch);
                    }
                }
            }
            _ => {}
        }
        TokenSinkResult::Continue
    }

    fn finish_title(&mut self) {
        self.active = false;
        self.title_finished = true;
    }

    fn done(&self) -> bool {
        self.source != TitleSource::PageMetadata
            && if self.prefer_open_graph {
                self.open_graph_title.is_some()
            } else {
                self.title_finished
            }
    }

    fn ignore_raw(&mut self, kind: RawKind) -> TokenSinkResult<()> {
        self.ignore_raw_text = true;
        TokenSinkResult::RawData(kind)
    }
}

fn metadata_text(value: &str, max_bytes: usize) -> Option<String> {
    let text = irc_text(value, max_bytes);
    (!text.is_empty()).then_some(text)
}

struct TitleSink(RefCell<TitleState>);

impl TokenSink for TitleSink {
    type Handle = ();

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        self.0.borrow_mut().process_token(token)
    }
}

pub fn extract_title(body: &str) -> Option<String> {
    extract_page_preview(body, false, false).map(|metadata| metadata.title)
}

pub(crate) fn extract_page_preview(
    body: &str,
    include_metadata: bool,
    prefer_open_graph: bool,
) -> Option<PreviewMetadata> {
    let source = if include_metadata {
        TitleSource::PageMetadata
    } else {
        TitleSource::Page
    };
    extract(body, source, TITLE_BYTES, prefer_open_graph)
}

pub(crate) fn extract_x_embed(body: &str, max_bytes: usize) -> Option<String> {
    extract(body, TitleSource::XEmbed, max_bytes, false).map(|metadata| metadata.title)
}

fn extract(body: &str, source: TitleSource, max_bytes: usize, prefer_open_graph: bool) -> Option<PreviewMetadata> {
    let sink = TitleSink(RefCell::new(TitleState {
        source,
        max_bytes,
        prefer_open_graph,
        ..Default::default()
    }));
    let tokenizer = Tokenizer::new(sink, Default::default());
    // Feed small chunks so a title near the start avoids scanning the remaining body.
    let mut offset = 0;
    let queue = BufferQueue::default();
    while offset < body.len() && !tokenizer.sink.0.borrow().done() {
        let end = body.floor_char_boundary((offset + 4096).min(body.len()));
        queue.push_back(body[offset..end].into());
        let _ = tokenizer.feed(&queue);
        offset = end;
    }
    tokenizer.end();
    let TitleState {
        mut title,
        truncated,
        open_graph_title,
        lang,
        description,
        ..
    } = tokenizer.sink.0.into_inner();
    let title = match open_graph_title {
        Some(open_graph_title) => open_graph_title,
        None if title.is_empty() => return None,
        None => {
            if truncated {
                title.push_str("...");
            }
            title
        }
    };
    Some(PreviewMetadata {
        title,
        lang,
        description,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_real_title_with_entities_and_collapsed_space() {
        assert_eq!(
            extract_title(
                "<!-- <title>fake</title> --><script>'<title>fake</title>'</script><TITLE> Fish &amp;\n chips </TITLE>"
            ),
            Some("Fish & chips".into())
        );
    }

    #[test]
    fn ignores_unicode_metadata_and_deep_nesting() {
        let html = format!(
            "<meta property='og:image' content='x'><meta property='og:imageé' content='x'>{}<title>safe</title>{}",
            "<div>".repeat(10_000),
            "</div>".repeat(10_000)
        );
        assert_eq!(extract_title(&html), Some("safe".into()));
    }

    #[test]
    fn bounds_unicode_output_and_accepts_a_truncated_page() {
        let title = extract_title(&format!("<title>{}", "é".repeat(1000))).unwrap();
        assert!(title.len() <= 400);
        assert!(title.ends_with("..."));
        assert_eq!(extract_title("<title>partial"), Some("partial".into()));
        assert_eq!(extract_title("<body>no title"), None);
    }

    #[test]
    fn preserves_entities_and_tags_across_feed_boundaries() {
        for padding in 4080..4100 {
            let html = format!("{}<title>A &amp; B</title>", " ".repeat(padding));
            assert_eq!(extract_title(&html), Some("A & B".into()), "padding={padding}");
        }
    }

    #[test]
    fn collects_bounded_metadata_after_the_first_title() {
        let body = format!(
            "<html lang='fi'><title>{}</title><script>'<meta name=description content=fake>'</script>\
             <meta name='description' content='Fish &amp; {}'><title>Ignored</title><body lang='en'>",
            "é".repeat(300),
            "ö".repeat(3000)
        );
        let metadata = extract_page_preview(&body, true, false).unwrap();
        assert_eq!(Some(metadata.title), extract_title(&body));
        assert_eq!(metadata.lang.as_deref(), Some("en"));
        let description = metadata.description.unwrap();
        assert!(description.starts_with("Fish & ö"));
        assert!(description.len() <= DESCRIPTION_BYTES);
        assert!(description.len() >= DESCRIPTION_BYTES - 1);
        assert!(extract_page_preview("<html lang=fi><meta name=description content=text>", true, false).is_none());
    }

    #[test]
    fn instagram_prefers_open_graph_title_with_and_without_metadata_logging() {
        let body = "<html lang='en'><head><title>Instagram</title>\
            <script>\"<meta property='og:title' content='Fake'>\"</script>\
            <meta name='description' content='2 likes: Fireworks &amp; friends'>\
            <meta property='og:title' content='Alex on Instagram: &quot;Fireworks &amp; friends&quot;'>\
            </head>";
        let title = "Alex on Instagram: \"Fireworks & friends\"";

        assert_eq!(extract_title(body).as_deref(), Some("Instagram"));
        assert_eq!(extract_page_preview(body, false, true).unwrap().title, title);
        let metadata = extract_page_preview(body, true, true).unwrap();
        assert_eq!(metadata.title, title);
        assert_eq!(metadata.lang.as_deref(), Some("en"));
        assert_eq!(metadata.description.as_deref(), Some("2 likes: Fireworks & friends"));
    }

    #[test]
    fn instagram_falls_back_to_html_title_and_bounds_open_graph_title() {
        for meta in [
            "",
            "<meta property='og:title' content='  '>",
            "<meta property='og:title' content='Instagram'>",
        ] {
            let body = format!("<title>Page title</title>{meta}");
            assert_eq!(extract_page_preview(&body, false, true).unwrap().title, "Page title");
        }

        let body = format!("<meta property='og:title' content='{}'>", "é".repeat(TITLE_BYTES));
        assert_eq!(
            extract_page_preview(&body, false, true).unwrap().title.len(),
            TITLE_BYTES
        );
    }
}
// EOF
