//! Screenshots that hold something worth not keeping around: a card number,
//! an API key, a one-time code, a password written out. For `has:secret`,
//! which lists them so they can be looked over and moved to the trash.
//!
//! Each rule needs more than a look-alike shape, since a false alarm here
//! sits one key away from the trash: a card number has to pass its checksum
//! and start like a real card, a key has to start the way its issuer starts
//! them, a code needs the words that come with codes on the same line or
//! the next. What's found is only ever counted, never logged or shown.

/// The flag stored per shot (`shots.has`), next to the ones in `links`.
pub const SECRET: i64 = 4;

/// Whether the text of a screenshot, one line per line read, holds any.
pub fn found(text: &str) -> bool {
    kind(text).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Card,
    Key,
    Code,
    Password,
}

/// The first kind found, for tests and for measuring the rules.
pub fn kind(text: &str) -> Option<Kind> {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if key(line) {
            return Some(Kind::Key);
        }
        if card(line) {
            return Some(Kind::Card);
        }
        if password(line) {
            return Some(Kind::Password);
        }
        // The code is often on the line under the words about it.
        if says_code(line) && (code(line) || lines.get(i + 1).is_some_and(|next| code(next))) {
            return Some(Kind::Code);
        }
    }
    None
}

// How secrets from the services people screenshot most begin, with how many
// more characters of the right kind have to follow.
const KEY_STARTS: [(&str, usize); 14] = [
    ("sk-", 20),
    ("sk_live_", 16),
    ("rk_live_", 16),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("github_pat_", 30),
    ("glpat-", 16),
    ("xoxb-", 20),
    ("xoxp-", 20),
    ("AKIA", 16),
    ("AIza", 30),
    ("npm_", 30),
];

fn key(line: &str) -> bool {
    if line.contains("PRIVATE KEY-----") {
        return true;
    }
    line.split(|c: char| c.is_whitespace() || "\"'`=:,()[]{}<>".contains(c))
        .any(|word| {
            KEY_STARTS.iter().any(|(start, more)| {
                word.strip_prefix(start).is_some_and(|rest| {
                    rest.len() >= *more
                        && rest
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                })
            }) || jwt(word)
        })
}

/// A signed token: three runs of base64 joined by dots, the first two
/// starting the way encoded JSON does.
fn jwt(word: &str) -> bool {
    let parts: Vec<&str> = word.split('.').collect();
    parts.len() == 3
        && parts[0].starts_with("eyJ")
        && parts[1].starts_with("eyJ")
        && parts.iter().all(|p| {
            p.len() >= 16
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// A run of 15 or 16 digits, in groups or not, that starts like a card from
/// one of the big networks and passes the checksum they all use.
fn card(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() || (i > 0 && chars[i - 1].is_ascii_alphanumeric()) {
            i += 1;
            continue;
        }
        // Digits with single spaces or dashes between groups, and where each
        // group ends, since an expiry date or a CVC often follows the number
        // on the same line ("4242 4242 4242 4242 12/29").
        let mut digits = Vec::new();
        let mut group_ends = Vec::new();
        let mut j = i;
        while j < chars.len() {
            if chars[j].is_ascii_digit() {
                digits.push(chars[j] as u8 - b'0');
            } else if (chars[j] == ' ' || chars[j] == '-')
                && chars.get(j + 1).is_some_and(|c| c.is_ascii_digit())
            {
                group_ends.push(digits.len());
            } else {
                break;
            }
            j += 1;
        }
        if !chars.get(j).is_some_and(|c| c.is_ascii_alphanumeric()) {
            group_ends.push(digits.len());
        }
        if group_ends.iter().any(|&end| is_card(&digits[..end])) {
            return true;
        }
        i = j.max(i + 1);
    }
    false
}

fn is_card(d: &[u8]) -> bool {
    let network = match d {
        [4, ..] => d.len() == 16,
        [5, 1..=5, ..] | [2, 2..=7, ..] | [6, ..] => d.len() == 16,
        [3, 4 | 7, ..] => d.len() == 15,
        _ => false,
    };
    // All one digit, or counting up, is a placeholder or a ruler.
    let varied = d.windows(2).any(|w| w[0] != w[1]);
    network && varied && luhn(d)
}

fn luhn(d: &[u8]) -> bool {
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &n)| {
            let n = n as u32;
            match (i % 2, n * 2) {
                (0, _) => n,
                (_, double) if double > 9 => double - 9,
                (_, double) => double,
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// "password: hunter2", with something that isn't a row of dots after it.
fn password(line: &str) -> bool {
    let lower = line.to_lowercase();
    // The word is looked for with zeros read as o, which is how
    // `DB_PASSWORD` comes off a screenshot (`DB_PASSW0RD`) as often as not.
    // One byte for one byte, so what's found there is at the same place in
    // `lower`, where the value keeps its real digits.
    let word_in = lower.replace('0', "o");
    ["password", "passwd", "passphrase"].iter().any(|word| {
        word_in.find(word).is_some_and(|at| {
            // From the lowered copy, whose offsets these are: lowering can
            // change how many bytes a letter takes.
            let rest = lower[at + word.len()..].trim_start();
            let Some(value) = rest.strip_prefix([':', '=']) else {
                return false;
            };
            let value = value.trim().trim_matches(['"', '\'', '`']);
            value.chars().count() >= 6
                && !value.contains(' ')
                && value.chars().any(|c| c.is_alphanumeric())
                && !value.chars().all(|c| c.is_alphabetic())
        })
    })
}

fn says_code(line: &str) -> bool {
    let lower = line.to_lowercase();
    [
        "otp",
        "one-time",
        "one time",
        "verification code",
        "security code",
        "login code",
        "passcode",
        "your code",
        "code is",
        "2fa",
    ]
    .iter()
    .any(|said| {
        lower.find(said).is_some_and(|at| {
            // "otp" inside "laptop" isn't one.
            let before = lower[..at].chars().next_back();
            !before.is_some_and(|c| c.is_alphanumeric())
        })
    })
}

/// A number of 4 to 8 digits standing on its own, or two groups of three.
fn code(line: &str) -> bool {
    let words: Vec<&str> = line
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .collect();
    let digits = |w: &str, n: std::ops::RangeInclusive<usize>| {
        n.contains(&w.len()) && w.chars().all(|c| c.is_ascii_digit())
    };
    words.iter().any(|w| {
        digits(w, 4..=8)
            || w.split_once('-')
                .is_some_and(|(a, b)| digits(a, 3..=3) && digits(b, 3..=3))
    }) || words
        .windows(2)
        .any(|pair| digits(pair[0], 3..=3) && digits(pair[1], 3..=3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_numbers_need_a_network_and_the_checksum() {
        // The networks' published test numbers.
        for text in [
            "4242 4242 4242 4242",
            "Card 5555-5555-5555-4444 exp 12/29",
            "378282246310005",
            "6011111111111117",
            "4242 4242 4242 4242 12/29 123",
        ] {
            assert_eq!(kind(text), Some(Kind::Card), "{text}");
        }
        for text in [
            "4242 4242 4242 4241",          // fails the checksum
            "1234 5678 9012 3456",          // no network starts with 1
            "0000 0000 0000 0000",          // a placeholder
            "order 4242424242424242999",    // part of something longer
            "tracking 9400111899223197428", // too long to be a card
            "id4242424242424242",           // glued to a word
            "1733312345678",                // a timestamp
            "+91 98765 43210",              // a phone number
        ] {
            assert_eq!(kind(text), None, "{text}");
        }
    }

    #[test]
    fn keys_are_known_by_how_they_start() {
        let long = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";
        for text in [
            format!("OPENAI_API_KEY=sk-{long}"),
            format!("token: ghp_{long}"),
            format!("\"github_pat_{long}\""),
            "AKIAIOSFODNN7EXAMPLE1".to_string(),
            "-----BEGIN OPENSSH PRIVATE KEY-----".to_string(),
            format!(
                "Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.{long}"
            ),
        ] {
            assert_eq!(kind(&text), Some(Kind::Key), "{text}");
        }
        for text in [
            "sk-short",
            "risk-assessment-of-the-new-deployment-plan",
            "ghp_ is how github tokens start",
            "-----BEGIN PUBLIC KEY-----",
            "eyJ.eyJ.sig",
            "pk_live_a1B2c3D4e5F6g7H8i9J0",
        ] {
            assert_eq!(kind(text), None, "{text}");
        }
    }

    #[test]
    fn codes_need_the_words_that_come_with_them() {
        for text in [
            "Your OTP is 482913",
            "482913 is your verification code",
            "Your verification code\n482 913",
            "Use one-time passcode 4829",
            "Login code: 123-456",
        ] {
            assert_eq!(kind(text), Some(Kind::Code), "{text}");
        }
        for text in [
            "482913",
            "Order 482913 has shipped",
            "my laptop cost 48291",
            "enter the code we sent you",
            "Your verification code\nwas sent to your phone",
            "2026 was a good year",
        ] {
            assert_eq!(kind(text), None, "{text}");
        }
    }

    #[test]
    fn passwords_written_out_count_and_fields_dont() {
        for text in [
            "password: hunter2go",
            "DB_PASSWORD=s3cr3t-value",
            // As the text reader gave it back from a dark editor.
            "DB_PASSW0RD=s3cr3t-value-99",
            "Passwd = \"Tr0ub4dor&3\"",
        ] {
            assert_eq!(kind(text), Some(Kind::Password), "{text}");
        }
        for text in [
            "Password",
            "Password: ••••••••",
            "Password: ********",
            "password: required",
            "Forgot password?",
            "password: must be at least 8 characters",
            "Enter your password to continue",
        ] {
            assert_eq!(kind(text), None, "{text}");
        }
    }
}
