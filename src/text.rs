pub const STRIP_TAGS: &[&str] = &[
    "<|en|>", "<|zh|>", "<|ja|>", "<|ko|>", "<|fr|>", "<|de|>", "<|it|>", "<|es|>", "<|ru|>",
    "<|asr|>", "<|text|>",
];

fn find_ascii_ignore_case(haystack: &str, needle: &str) -> Option<usize> {
    let needle_bytes = needle.as_bytes();
    if needle_bytes.is_empty() {
        return Some(0);
    }
    haystack
        .as_bytes()
        .windows(needle_bytes.len())
        .position(|window| window.eq_ignore_ascii_case(needle_bytes))
}

pub fn clean_transcription(text: &str) -> String {
    let has_tag = STRIP_TAGS.iter().any(|tag| text.contains(tag));
    let has_lang_pattern = find_ascii_ignore_case(text, "language ").is_some()
        && find_ascii_ignore_case(text, "<asr_text>").is_some();

    if !has_tag && !has_lang_pattern {
        let trimmed = text.trim();
        if trimmed.len() == text.len() {
            return text.to_string();
        }
        return trimmed.to_string();
    }

    let mut result = text.to_string();
    if has_tag {
        for tag in STRIP_TAGS {
            result = result.replace(tag, "");
        }
    }

    let mut search_pos = 0;
    while let Some(start_idx) = find_ascii_ignore_case(&result[search_pos..], "language ") {
        let abs_start = search_pos + start_idx;
        if let Some(end_offset) = find_ascii_ignore_case(&result[abs_start..], "<asr_text>")
            && end_offset < 40
        {
            let actual_end = abs_start + end_offset + "<asr_text>".len();
            result.replace_range(abs_start..actual_end, "");
            continue;
        }
        search_pos = abs_start + "language ".len();
    }

    result.trim().to_string()
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
