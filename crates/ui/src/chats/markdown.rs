use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag};

pub const BLOB_IMAGE: &str = "img[data-blob]";

pub const BLOB_FILE: &str = "[data-file]";

const INLINE_IMAGES: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "avif", "bmp"];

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

fn extension(url: &str) -> &str {
    url.rsplit_once('.').map_or("", |(_, extension)| extension)
}

fn shows_inline(url: &str) -> bool {
    INLINE_IMAGES.contains(&extension(url).to_ascii_lowercase().as_str())
}

fn file_row(url: &str, label: &str) -> String {
    let kind = extension(url).to_ascii_uppercase();
    let label = if label.trim().is_empty() {
        format!("{kind} file")
    } else {
        label.to_string()
    };
    format!(
        "<button type=\"button\" class=\"md-file\" data-file=\"{}\"><span class=\"md-file-name\">{}</span><span class=\"md-file-type\">{}</span></button>",
        escape(url),
        escape(&label),
        escape(&kind)
    )
}

pub fn to_html(text: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events = Vec::new();
    let mut pending: Option<(String, String)> = None;
    for event in Parser::new_ext(text, options) {
        if let Some((url, label)) = pending.as_mut() {
            match event {
                Event::End(pulldown_cmark::TagEnd::Image) if shows_inline(url) => {
                    events.push(Event::Html(CowStr::from(format!(
                        "<img class=\"md-image\" data-blob=\"{}\" alt=\"{}\">",
                        escape(url),
                        escape(label)
                    ))));
                    pending = None;
                }
                Event::End(pulldown_cmark::TagEnd::Image | pulldown_cmark::TagEnd::Link) => {
                    events.push(Event::Html(CowStr::from(file_row(url, label))));
                    pending = None;
                }
                Event::Text(part) | Event::Code(part) => label.push_str(&part),
                _ => {}
            }
            continue;
        }
        events.push(match event {
            Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
            Event::Start(Tag::Image { dest_url, .. } | Tag::Link { dest_url, .. })
                if is_blob(&dest_url) =>
            {
                pending = Some((dest_url.to_string(), String::new()));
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

    const BACKUP: &str =
        "blob:sha256-4466be3b7a0e51778f8634f5e984197ec35c748caf4c3b32763f89c577d29614.json";

    #[test]
    fn a_file_that_is_not_an_image_becomes_a_row_that_opens_it() {
        let out = to_html(&format!("Saved: ![The backup]({BACKUP})"));
        assert!(
            out.contains(&format!(
                "<button type=\"button\" class=\"md-file\" data-file=\"{BACKUP}\"><span class=\"md-file-name\">The backup</span><span class=\"md-file-type\">JSON</span></button>"
            )),
            "{out}"
        );
        assert!(!out.contains("<img"), "{out}");
    }

    #[test]
    fn a_link_to_a_file_becomes_the_same_row() {
        let out = to_html(&format!(
            "See [the **backup**]({BACKUP}) and [the image]({SHOT})."
        ));
        assert!(
            out.contains("<span class=\"md-file-name\">the backup</span>"),
            "{out}"
        );
        assert!(
            out.contains("<span class=\"md-file-type\">PNG</span>"),
            "{out}"
        );
        assert!(!out.contains("href=\"blob:"), "{out}");
    }

    #[test]
    fn a_file_row_without_a_label_names_the_type() {
        let out = to_html(&format!("![]({BACKUP})"));
        assert!(out.contains("JSON file</span>"), "{out}");
    }

    #[test]
    fn images_never_load() {
        let out = to_html("![logo](https://example.com/x.png)");
        assert!(!out.contains("<img"), "{out}");
    }
}
