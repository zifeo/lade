use aho_corasick::{AhoCorasick, AhoCorasickBuilder, MatchKind};
use rustc_hash::FxHashMap;
use std::{
    collections::HashMap,
    io::{self, Read, Write},
};

const CHUNK: usize = 64 * 1024;

pub struct Redactor {
    ac: AhoCorasick,
    patterns: Vec<Vec<u8>>,
    replacements: Vec<Vec<u8>>,
}

impl Redactor {
    /// `format` controls the replacement token; `{}` is substituted with the
    /// variable name. Omit `{}` for a static replacement (e.g. `"REDACTED"`).
    /// Returns `None` when there are no non-empty secrets to mask.
    pub fn new(secrets: &HashMap<String, String>, format: &str) -> Option<Self> {
        // § bjcpdnsd2.c@sw2yg
        let mut by_value: FxHashMap<&str, &str> = FxHashMap::default();
        let mut names: Vec<&str> = secrets.keys().map(String::as_str).collect();
        names.sort_unstable();
        for name in &names {
            let value = secrets[*name].as_str();
            if !value.is_empty() {
                by_value.entry(value).or_insert(name);
            }
        }
        // § end bjcpdnsd2.c
        if by_value.is_empty() {
            return None;
        }

        // § bjcpdnsd2.a@d95e5
        // Longer patterns first so LeftmostLongest picks the longer one when
        // a shorter secret is a prefix of a longer one.
        let mut pairs: Vec<(&str, &str)> = by_value.into_iter().collect();
        pairs.sort_unstable_by(|(a, _), (b, _)| b.len().cmp(&a.len()).then(a.cmp(b)));

        let mut patterns: Vec<Vec<u8>> = Vec::with_capacity(pairs.len());
        let mut replacements: Vec<Vec<u8>> = Vec::with_capacity(pairs.len());
        // § one bjcpdnsd2.b@yp34x
        for (value, name) in pairs {
            patterns.push(value.as_bytes().to_vec());
            replacements.push(format.replace("{}", name).into_bytes());
        }

        let ac = AhoCorasickBuilder::new()
            .match_kind(MatchKind::LeftmostLongest)
            .build(&patterns)
            .expect("aho-corasick build failed");
        // § end bjcpdnsd2.a

        Some(Self {
            ac,
            patterns,
            replacements,
        })
    }

    /// Where the tail that may be the start of a secret begins: the next read
    /// may complete it. Holding more would hide a prompt that has no newline.
    fn held_from(&self, buf: &[u8]) -> usize {
        // The longest pattern comes first.
        let longest = self.patterns[0].len();
        (buf.len().saturating_sub(longest - 1)..buf.len())
            .find(|&at| {
                let tail = &buf[at..];
                self.patterns
                    .iter()
                    .any(|pattern| pattern.len() > tail.len() && pattern.starts_with(tail))
            })
            .unwrap_or(buf.len())
    }

    pub fn stream<R: Read, W: Write>(&self, mut reader: R, mut writer: W) -> io::Result<()> {
        // § bjcpdnsd2.d@txkn1
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = vec![0u8; CHUNK];

        loop {
            let n = reader.read(&mut chunk)?;
            if n == 0 {
                self.replace_into(&buf, &mut writer)?;
                writer.flush()?;
                break;
            }

            buf.extend_from_slice(&chunk[..n]);

            // Only commit bytes before safe_end; a match spanning the boundary
            // is still processed in full, with the tail kept as carry.
            let safe_end = self.held_from(&buf);
            let mut pos = 0usize;

            // § bjcpdnsd2.e@ps5qg
            for mat in self.ac.find_iter(&buf) {
                if mat.start() >= safe_end {
                    break;
                }
                writer.write_all(&buf[pos..mat.start()])?;
                writer.write_all(&self.replacements[mat.pattern().as_usize()])?;
                pos = mat.end();
            }

            let commit = pos.max(safe_end);
            writer.write_all(&buf[pos..commit])?;
            // § end bjcpdnsd2.e
            buf.drain(..commit);

            // Defeat Rust's LineWriter on stdout TTYs: an interactive prompt
            // like tofu's `Enter a value: ` has no trailing newline, so
            // without an explicit flush it sits buffered and the user types
            // blind into an apparently-hung process.
            writer.flush()?;
        }
        Ok(())
    }

    fn replace_into(&self, data: &[u8], writer: &mut impl Write) -> io::Result<()> {
        // § bjcpdnsd2.e@789qb
        let mut pos = 0;
        for mat in self.ac.find_iter(data) {
            writer.write_all(&data[pos..mat.start()])?;
            writer.write_all(&self.replacements[mat.pattern().as_usize()])?;
            pos = mat.end();
        }
        writer.write_all(&data[pos..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const DEFAULT_FMT: &str = "${{}:-REDACTED}";

    fn redact_fmt(secrets: &[(&str, &str)], input: &[u8], fmt: &str) -> Vec<u8> {
        let map: HashMap<String, String> = secrets
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let r = Redactor::new(&map, fmt).expect("expected a redactor");
        let mut out = Vec::new();
        r.stream(Cursor::new(input), &mut out).unwrap();
        out
    }

    fn redact(secrets: &[(&str, &str)], input: &[u8]) -> Vec<u8> {
        redact_fmt(secrets, input, DEFAULT_FMT)
    }

    #[test]
    fn test_basic_replacement() {
        let out = redact(&[("KEY", "abc123")], b"prefix abc123 suffix");
        assert_eq!(out, b"prefix ${KEY:-REDACTED} suffix");
    }

    #[test]
    fn test_empty_value_ignored() {
        let map: HashMap<String, String> =
            [("KEY".to_string(), "".to_string())].into_iter().collect();
        assert!(Redactor::new(&map, DEFAULT_FMT).is_none());
    }

    #[test]
    fn test_all_empty_returns_none() {
        assert!(Redactor::new(&HashMap::new(), DEFAULT_FMT).is_none());
    }

    #[test]
    fn test_duplicate_value_picks_sorted_first_name() {
        // Both vars share the same value; alphabetically first name wins.
        let out = redact(&[("B_VAR", "secret"), ("A_VAR", "secret")], b"secret");
        assert_eq!(out, b"${A_VAR:-REDACTED}");
    }

    #[test]
    fn test_longer_pattern_wins_over_prefix() {
        let out = redact(&[("SHORT", "abc"), ("LONG", "abcdef")], b"abcdef");
        assert_eq!(out, b"${LONG:-REDACTED}");
    }

    #[test]
    fn test_static_format() {
        let out = redact_fmt(&[("KEY", "abc123")], b"abc123 abc123", "REDACTED");
        assert_eq!(out, b"REDACTED REDACTED");
    }

    #[test]
    fn test_custom_format_with_name() {
        let out = redact_fmt(&[("KEY", "abc123")], b"abc123", "[REDACTED:{}]");
        assert_eq!(out, b"[REDACTED:KEY]");
    }

    #[test]
    fn test_boundary_split_across_reads() {
        // One-byte-at-a-time reader forces the carry buffer to reassemble a
        // secret that spans consecutive read calls.
        struct OneByte<'a> {
            data: &'a [u8],
            pos: usize,
        }
        impl Read for OneByte<'_> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.pos >= self.data.len() {
                    return Ok(0);
                }
                buf[0] = self.data[self.pos];
                self.pos += 1;
                Ok(1)
            }
        }
        let map: HashMap<String, String> = [("TOKEN".to_string(), "abcdef".to_string())]
            .into_iter()
            .collect();
        let r = Redactor::new(&map, DEFAULT_FMT).unwrap();
        let mut out = Vec::new();
        r.stream(
            OneByte {
                data: b"xabcdefx",
                pos: 0,
            },
            &mut out,
        )
        .unwrap();
        assert_eq!(out, b"x${TOKEN:-REDACTED}x");
    }

    /// Reads `data` in pieces of the given sizes, over and over.
    struct Pieces<'a> {
        data: &'a [u8],
        sizes: std::iter::Cycle<std::slice::Iter<'a, usize>>,
    }
    impl Read for Pieces<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = (*self.sizes.next().unwrap()).min(self.data.len());
            buf[..n].copy_from_slice(&self.data[..n]);
            self.data = &self.data[n..];
            Ok(n)
        }
    }

    #[test]
    fn any_split_masks_as_one_read_does() {
        // Values that start, end or hold one another.
        let map: HashMap<String, String> = ["aab", "aabaac", "baa", "ca", "abcabd"]
            .iter()
            .map(|v| (v.to_uppercase(), v.to_string()))
            .collect();
        let r = Redactor::new(&map, DEFAULT_FMT).unwrap();
        let mut seed = 7u32;
        let data: Vec<u8> = (0..4000)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                b"aaabcd"[(seed >> 16) as usize % 6]
            })
            .collect();
        let mut whole = Vec::new();
        r.replace_into(&data, &mut whole).unwrap();
        for sizes in [&[1][..], &[2], &[3, 1], &[5, 2, 7], &[64, 1]] {
            let mut out = Vec::new();
            let pieces = Pieces {
                data: &data,
                sizes: sizes.iter().cycle(),
            };
            r.stream(pieces, &mut out).unwrap();
            assert_eq!(out, whole, "{sizes:?}");
        }
    }

    #[test]
    fn only_what_may_start_a_secret_is_held() {
        let secret = "s3cr3t-of-forty-characters-or-about-that".to_string();
        let map = HashMap::from([("K".to_string(), secret)]);
        let r = Redactor::new(&map, DEFAULT_FMT).unwrap();
        assert_eq!(r.held_from(b"Enter a value: "), 15);
        assert_eq!(r.held_from(b"token s3cr3"), 6);
    }

    #[test]
    fn bytes_outside_a_masked_value_pass_unchanged_in_any_encoding() {
        let mut input = vec![0xff, 0xfe, 0x00, b'\r', b'\n', 0xc3];
        input.extend_from_slice(b"s3cr3t");
        input.extend_from_slice(&[0x80, 0xe2, 0x82]);
        let mut expected = vec![0xff, 0xfe, 0x00, b'\r', b'\n', 0xc3];
        expected.extend_from_slice(b"${K:-REDACTED}");
        expected.extend_from_slice(&[0x80, 0xe2, 0x82]);
        assert_eq!(redact(&[("K", "s3cr3t")], &input), expected);
        let binary: Vec<u8> = (0..=255u8).cycle().take(4096).collect();
        assert_eq!(redact(&[("K", "s3cr3t")], &binary), binary);
    }

    #[test]
    fn test_multiple_occurrences() {
        let out = redact(&[("K", "s3cr3t")], b"s3cr3t foo s3cr3t");
        assert_eq!(out, b"${K:-REDACTED} foo ${K:-REDACTED}");
    }

    #[test]
    fn no_match_megabyte_stays_under_a_second() {
        let secrets: HashMap<String, String> = (0..50)
            .map(|i| (format!("SECRET_{i:02}"), format!("deadbeef{i:024x}")))
            .collect();
        let redactor = Redactor::new(&secrets, DEFAULT_FMT).unwrap();
        let payload = vec![b'a'; 1024 * 1024];
        let started = std::time::Instant::now();
        let mut sink = Vec::with_capacity(payload.len());
        redactor.stream(Cursor::new(payload), &mut sink).unwrap();
        let elapsed = started.elapsed();
        assert_eq!(sink.len(), 1024 * 1024);
        assert!(
            elapsed.as_millis() < 1000,
            "redact no-match 1MiB took {elapsed:?}"
        );
    }
}
