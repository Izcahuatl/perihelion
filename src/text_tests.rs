use super::clean_transcription;

#[test]
fn transcription_cleanup_preserves_existing_results() {
    let cases = [
        ("", ""),
        (" \n hello world \t", "hello world"),
        ("日本語のテスト 🌞", "日本語のテスト 🌞"),
        ("<|en|><|asr|><|text|>hello", "hello"),
        ("language English<asr_text>Hello", "Hello"),
        ("LANGUAGE Japanese<asr_text>こんにちは", "こんにちは"),
        ("I like language learning.", "I like language learning."),
        ("<asr_text>spoken text", "<asr_text>spoken text"),
    ];
    for (input, expected) in cases {
        assert_eq!(clean_transcription(input), expected, "{input:?}");
    }
}
