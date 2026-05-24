use crate::extractor::pre_processors::pre_processor::PreProcessor;
use crate::scanner::pre_process_input;
use bstr::ByteSlice;
use regex::Regex;
use std::sync;

static TEMPLATE_REGEX: sync::LazyLock<Regex> = sync::LazyLock::new(|| {
    Regex::new(r#"<template lang=['"]([^"']*)['"]>([\s\S]*)<\/template>"#).unwrap()
});

#[derive(Debug, Default)]
pub struct Vue;

impl PreProcessor for Vue {
    fn process(&self, content: &[u8]) -> Vec<u8> {
        // The caller can hand us a chunk whose boundary splits a multi-byte
        // UTF-8 sequence (observed under parallel-glob scans on Linux arm64,
        // produces an Utf8Error with valid_up_to in the middle of the slice).
        // Bail out gracefully instead of panicking - the next pass will pick
        // up whatever templates we missed.
        let Ok(content_as_str) = std::str::from_utf8(content) else {
            return content.to_vec();
        };
        let mut result = content.to_vec();
        for (_, [lang, body]) in TEMPLATE_REGEX
            .captures_iter(content_as_str)
            .map(|c| c.extract())
        {
            let replaced = pre_process_input(body.as_bytes().to_vec(), lang);
            result = result.replace(body, replaced);
        }

        result
    }
}

#[cfg(test)]
mod tests {
    use super::Vue;
    use crate::extractor::pre_processors::pre_processor::PreProcessor;

    #[test]
    fn test_vue_template_pug() {
        let input = r#"
            <template lang="pug">
            .bg-neutral-900.text-red-500 This is a test.
            </template>
        "#;

        Vue::test_extract_contains(input, vec!["bg-neutral-900", "text-red-500"]);
    }

    #[test]
    fn test_vue_does_not_panic_on_truncated_utf8() {
        // Simulate a chunk that ends mid-way through a multi-byte UTF-8
        // sequence. '\xE2\x80\x93' is the en-dash; truncating to '\xE2\x80'
        // is invalid UTF-8 and used to trigger from_utf8().unwrap() panic.
        let mut bytes: Vec<u8> = b"<template>hello </template>".to_vec();
        bytes.extend_from_slice(&[0xE2, 0x80]); // truncated en-dash
        let out = Vue.process(&bytes);
        // No panic. Output is the original bytes unchanged.
        assert_eq!(out, bytes);
    }
}
