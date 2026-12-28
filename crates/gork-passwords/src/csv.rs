//! RFC-4180 parser for Apple Passwords / Safari CSV exports.

use crate::vault::Credential;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CsvImportError {
    #[error("CSV is empty")]
    Empty,
    #[error("CSV is missing a header row")]
    MissingHeader,
    #[error("CSV header must include URL, Username, and Password columns")]
    MissingRequiredColumns,
}

/// Parse an Apple Passwords / Safari CSV export.
///
/// Handles quoted fields, embedded commas, escaped quotes (`""`), UTF-8 BOM,
/// CRLF/LF line endings, and missing optional columns.
pub fn parse_apple_passwords_csv(input: &str) -> Result<Vec<Credential>, CsvImportError> {
    let text = strip_bom(input);
    if text.trim().is_empty() {
        return Err(CsvImportError::Empty);
    }
    let rows = parse_rfc4180(text);
    let mut rows = rows.into_iter();
    let header = rows.next().ok_or(CsvImportError::MissingHeader)?;
    let columns = HeaderMap::from_row(&header)?;
    let mut out = Vec::new();
    for row in rows {
        if row.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        let url = columns.get(&row, columns.url).unwrap_or("").trim();
        let username = columns.get(&row, columns.username).unwrap_or("").trim();
        let password = columns.get(&row, columns.password).unwrap_or("");
        if url.is_empty() || password.is_empty() {
            continue;
        }
        out.push(Credential {
            title: columns
                .get(&row, columns.title)
                .unwrap_or("")
                .trim()
                .to_string(),
            url: url.to_string(),
            username: username.to_string(),
            password: password.to_string(),
            notes: columns.get(&row, columns.notes).unwrap_or("").to_string(),
            otp_auth: columns
                .get(&row, columns.otp_auth)
                .unwrap_or("")
                .trim()
                .to_string(),
            totp_secret: String::new(),
        });
    }
    Ok(out)
}

fn strip_bom(input: &str) -> &str {
    input.strip_prefix('\u{feff}').unwrap_or(input)
}

struct HeaderMap {
    title: Option<usize>,
    url: Option<usize>,
    username: Option<usize>,
    password: Option<usize>,
    notes: Option<usize>,
    otp_auth: Option<usize>,
}

impl HeaderMap {
    fn from_row(header: &[String]) -> Result<Self, CsvImportError> {
        let mut map = Self {
            title: None,
            url: None,
            username: None,
            password: None,
            notes: None,
            otp_auth: None,
        };
        for (index, name) in header.iter().enumerate() {
            match normalize_header(name).as_str() {
                "title" => map.title = Some(index),
                "url" => map.url = Some(index),
                "username" => map.username = Some(index),
                "password" => map.password = Some(index),
                "notes" => map.notes = Some(index),
                "otpauth" | "otp_auth" | "otp-auth" => map.otp_auth = Some(index),
                _ => {}
            }
        }
        if map.url.is_none() || map.username.is_none() || map.password.is_none() {
            return Err(CsvImportError::MissingRequiredColumns);
        }
        Ok(map)
    }

    fn get<'a>(&self, row: &'a [String], index: Option<usize>) -> Option<&'a str> {
        index.and_then(|i| row.get(i).map(String::as_str))
    }
}

fn normalize_header(name: &str) -> String {
    name.trim()
        .trim_start_matches('\u{feff}')
        .to_ascii_lowercase()
        .replace(' ', "")
}

fn parse_rfc4180(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut chars = input.chars().peekable();
    let mut in_quotes = false;
    let mut saw_any = false;

    while let Some(ch) = chars.next() {
        saw_any = true;
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        match ch {
            '"' => in_quotes = true,
            ',' => {
                row.push(std::mem::take(&mut field));
            }
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(ch),
        }
    }
    if saw_any && (in_quotes || !field.is_empty() || !row.is_empty()) {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_commas_escaped_quotes_bom_and_crlf() {
        let csv = "\u{feff}Title,URL,Username,Password,Notes,OTPAuth\r\n\
\"Example, Inc\",https://example.com,\"user,name\",\"p\"\"ass,word\",\"line1\nline2\",\r\n\
Bare,https://other.test,alice,secret,,otpauth://totp/x\n";
        let rows = parse_apple_passwords_csv(csv).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title, "Example, Inc");
        assert_eq!(rows[0].username, "user,name");
        assert_eq!(rows[0].password, "p\"ass,word");
        assert_eq!(rows[0].notes, "line1\nline2");
        assert_eq!(rows[1].username, "alice");
        assert_eq!(rows[1].otp_auth, "otpauth://totp/x");
    }

    #[test]
    fn missing_optional_columns_and_malformed_rows_are_tolerated() {
        let csv =
            "URL,Username,Password\nhttps://example.com,bob,pw\n,,\nhttps://skip.test,only-user,\n";
        let rows = parse_apple_passwords_csv(csv).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].username, "bob");
        assert!(rows[0].title.is_empty());
        assert!(rows[0].notes.is_empty());
    }

    #[test]
    fn rejects_missing_required_columns() {
        let err = parse_apple_passwords_csv("Title,Notes\nA,B\n").unwrap_err();
        assert_eq!(err, CsvImportError::MissingRequiredColumns);
    }
}
