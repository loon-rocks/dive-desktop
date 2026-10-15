use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag};

pub fn to_html(text: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let events = Parser::new_ext(text, options).map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
        Event::Start(Tag::Image { dest_url, .. }) => {
            Event::Text(CowStr::from(format!("[image: {dest_url}]")))
        }
        Event::End(pulldown_cmark::TagEnd::Image) => Event::Text(CowStr::from("")),
        other => other,
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_lists_and_code_render() {
        let out = to_html("## Short answer\n\n- one\n- `two`\n");
        assert!(out.contains("<h2>Short answer</h2>"), "{out}");
        assert!(out.contains("<li><code>two</code></li>"), "{out}");
    }

    #[test]
    fn raw_html_is_shown_as_text_not_markup() {
        let out = to_html("<script>alert(1)</script> and <b>bold</b>");
        assert!(!out.contains("<script>"), "{out}");
        assert!(!out.contains("<b>"), "{out}");
        assert!(out.contains("&lt;b&gt;"), "{out}");
    }

    #[test]
    fn images_never_load() {
        let out = to_html("![logo](https://example.com/x.png)");
        assert!(!out.contains("<img"), "{out}");
    }
}
