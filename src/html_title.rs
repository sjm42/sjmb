// html_title.rs

//! Bounded page titles and embed text without building a DOM.

use std::cell::RefCell;

use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, EndTag, StartTag, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer,
    states::RawKind,
};

// Leave room for an ellipsis and the surrounding quotes in the IRC payload.
pub(crate) const TITLE_BYTES: usize = 394;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TitleSource {
    #[default]
    Page,
    XEmbed,
}

#[derive(Default)]
struct TitleState {
    source: TitleSource,
    max_bytes: usize,
    in_embed: bool,
    ignore_raw_text: bool,
    active: bool,
    done: bool,
    pending_space: bool,
    truncated: bool,
    title: String,
}

impl TitleState {
    fn process_token(&mut self, token: Token) -> TokenSinkResult<()> {
        if self.done {
            return TokenSinkResult::Continue;
        }
        match token {
            TagToken(tag) if tag.kind == StartTag => match tag.name.as_ref() {
                "title" if self.source == TitleSource::Page => {
                    self.active = true;
                    return TokenSinkResult::RawData(RawKind::Rcdata);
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
                        (TitleSource::Page, "title") | (TitleSource::XEmbed, "p" | "blockquote")
                    )
                {
                    self.done = true;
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
                            self.done = true;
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

    fn ignore_raw(&mut self, kind: RawKind) -> TokenSinkResult<()> {
        self.ignore_raw_text = true;
        TokenSinkResult::RawData(kind)
    }
}

struct TitleSink(RefCell<TitleState>);

impl TokenSink for TitleSink {
    type Handle = ();

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        self.0.borrow_mut().process_token(token)
    }
}

pub fn extract_title(body: &str) -> Option<String> {
    extract(body, TitleSource::Page, TITLE_BYTES)
}

pub(crate) fn extract_x_embed(body: &str, max_bytes: usize) -> Option<String> {
    extract(body, TitleSource::XEmbed, max_bytes)
}

fn extract(body: &str, source: TitleSource, max_bytes: usize) -> Option<String> {
    let sink = TitleSink(RefCell::new(TitleState {
        source,
        max_bytes,
        ..Default::default()
    }));
    let tokenizer = Tokenizer::new(sink, Default::default());
    // Feed small chunks so a title near the start avoids scanning the remaining body.
    let mut offset = 0;
    let queue = BufferQueue::default();
    while offset < body.len() && !tokenizer.sink.0.borrow().done {
        let end = body.floor_char_boundary((offset + 4096).min(body.len()));
        queue.push_back(body[offset..end].into());
        let _ = tokenizer.feed(&queue);
        offset = end;
    }
    tokenizer.end();
    let sink = tokenizer.sink.0.into_inner();
    if sink.title.is_empty() {
        None
    } else if sink.truncated {
        Some(format!("{}...", sink.title))
    } else {
        Some(sink.title)
    }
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
}
// EOF
