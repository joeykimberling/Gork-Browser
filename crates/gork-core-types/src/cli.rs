use std::path::PathBuf;

use thiserror::Error;

/// Parsed `gork-browser` command line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CliArgs {
    pub qa_mode: bool,
    pub user_data_dir: Option<PathBuf>,
    pub crash_dump_dir: Option<PathBuf>,
    pub feedback_endpoint: Option<String>,
    pub qa_crash_ui: bool,
    pub qa_crash_web: bool,
    pub qa_adblock_verify: Option<PathBuf>,
    pub private_window: bool,
    pub url: Option<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CliError {
    #[error("unknown flag: {0}")]
    UnknownFlag(String),
    #[error("{0} requires a value")]
    MissingValue(&'static str),
    #[error("--engine is not supported; Gork Browser is WebKit-only")]
    EngineFlagRejected,
    #[error("{0} is only valid with --qa-mode")]
    QaOnlyFlag(&'static str),
    #[error("unexpected extra argument: {0}")]
    ExtraArgument(String),
}

/// Parse argv without the executable name.
pub fn parse_cli<I, S>(args: I) -> Result<CliArgs, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut parsed = CliArgs::default();
    let mut iter = args.into_iter().map(|s| s.as_ref().to_string());

    while let Some(arg) = iter.next() {
        if arg == "--" {
            if let Some(url) = iter.next() {
                set_url(&mut parsed, url)?;
            }
            if let Some(extra) = iter.next() {
                return Err(CliError::ExtraArgument(extra));
            }
            break;
        }

        if let Some(flag) = arg.strip_prefix("--") {
            let (name, inline) = split_flag(flag);
            match name {
                "qa-mode" => parsed.qa_mode = true,
                "private" => parsed.private_window = true,
                "qa-crash-ui" => parsed.qa_crash_ui = true,
                "qa-crash-web" => parsed.qa_crash_web = true,
                "qa-adblock-verify" => {
                    parsed.qa_adblock_verify = Some(PathBuf::from(take_value(
                        "qa-adblock-verify",
                        inline,
                        &mut iter,
                    )?))
                }
                "user-data-dir" => {
                    parsed.user_data_dir = Some(PathBuf::from(take_value(
                        "user-data-dir",
                        inline,
                        &mut iter,
                    )?))
                }
                "crash-dump-dir" => {
                    parsed.crash_dump_dir = Some(PathBuf::from(take_value(
                        "crash-dump-dir",
                        inline,
                        &mut iter,
                    )?))
                }
                "feedback-endpoint" => {
                    parsed.feedback_endpoint =
                        Some(take_value("feedback-endpoint", inline, &mut iter)?)
                }
                "engine" => return Err(CliError::EngineFlagRejected),
                other => return Err(CliError::UnknownFlag(format!("--{other}"))),
            }
            continue;
        }

        if arg.starts_with('-') {
            return Err(CliError::UnknownFlag(arg));
        }

        set_url(&mut parsed, arg)?;
    }

    if parsed.feedback_endpoint.is_some() && !parsed.qa_mode {
        return Err(CliError::QaOnlyFlag("--feedback-endpoint"));
    }
    if parsed.qa_crash_ui && !parsed.qa_mode {
        return Err(CliError::QaOnlyFlag("--qa-crash-ui"));
    }
    if parsed.qa_crash_web && !parsed.qa_mode {
        return Err(CliError::QaOnlyFlag("--qa-crash-web"));
    }

    Ok(parsed)
}

fn split_flag(flag: &str) -> (&str, Option<&str>) {
    match flag.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (flag, None),
    }
}

fn take_value(
    name: &'static str,
    inline: Option<&str>,
    iter: &mut impl Iterator<Item = String>,
) -> Result<String, CliError> {
    if let Some(value) = inline {
        if value.is_empty() {
            return Err(CliError::MissingValue(name));
        }
        return Ok(value.to_string());
    }
    match iter.next() {
        Some(value) if !value.starts_with('-') => Ok(value),
        _ => Err(CliError::MissingValue(name)),
    }
}

fn set_url(parsed: &mut CliArgs, url: String) -> Result<(), CliError> {
    if parsed.url.is_some() {
        return Err(CliError::ExtraArgument(url));
    }
    parsed.url = Some(url);
    Ok(())
}
