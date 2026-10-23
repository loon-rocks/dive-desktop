use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag};

pub const BLOB_IMAGE: &str = "img[data-blob]";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn is_blob(url: &str) -> bool {
    url.starts_with("blob:sha256-")
        && url.len() > "blob:sha256-".len() + 64
        && url["blob:sha256-".len()..][..64]
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
}

pub fn to_html(text: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events = Vec::new();
    let mut image: Option<(String, String)> = None;
    for event in Parser::new_ext(text, options) {
        if let Some((_, alt)) = image.as_mut() {
            match event {
                Event::End(pulldown_cmark::TagEnd::Image) => {
                    let (url, alt) = image.take().unwrap_or_default();
                    events.push(Event::Html(CowStr::from(format!(
                        "<img class=\"md-image\" data-blob=\"{}\" alt=\"{}\">",
                        escape(&url),
                        escape(&alt)
                    ))));
                }
                Event::Text(part) | Event::Code(part) => alt.push_str(&part),
                _ => {}
            }
            continue;
        }
        events.push(match event {
            Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
            Event::Start(Tag::Image { dest_url, .. }) if is_blob(&dest_url) => {
                image = Some((dest_url.to_string(), String::new()));
                continue;
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                Event::Text(CowStr::from(format!("[image: {dest_url}]")))
            }
            Event::End(pulldown_cmark::TagEnd::Image) => Event::Text(CowStr::from("")),
            other => other,
        });
    }
    let mut out = String::new();
    html::push_html(&mut out, events.into_iter());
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

    const SHOT: &str =
        "blob:sha256-4466be3b7a0e51778f8634f5e984197ec35c748caf4c3b32763f89c577d29614.png";

    #[test]
    fn a_file_reference_image_becomes_a_placeholder_the_app_fills_in() {
        let out = to_html(&format!(
            "The page:\n\n![The **Acme** \"pricing\" page]({SHOT})\n"
        ));
        assert!(
            out.contains(&format!(
                "<img class=\"md-image\" data-blob=\"{SHOT}\" alt=\"The Acme &quot;pricing&quot; page\">"
            )),
            "{out}"
        );
        assert!(!out.contains(" src="), "{out}");
    }

    #[test]
    fn a_reference_that_is_not_a_full_hash_stays_text() {
        let out = to_html("![x](blob:sha256-abc.png)");
        assert!(!out.contains("<img"), "{out}");
    }

    #[test]
    fn images_never_load() {
        let out = to_html("![logo](https://example.com/x.png)");
        assert!(!out.contains("<img"), "{out}");
    }
}
