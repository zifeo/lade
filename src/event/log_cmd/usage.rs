use anyhow::Result;

use super::{fetch_events, filter_opt, query_window, repo_filter};
use crate::args::UsageCommand;
use crate::catalog;
use crate::config::{LadeFile, RuleTtl};
use crate::message_box;

pub fn run_usage(opts: UsageCommand) -> Result<()> {
    let (since, until, limit) =
        query_window(opts.since.as_deref(), opts.until.as_deref(), opts.limit)?;
    let cwd = std::env::current_dir()?;
    let audience = filter_opt(&opts.audience);
    let ttl = match opts.ttl.as_deref().map(RuleTtl::parse) {
        None => None,
        Some(Ok(RuleTtl::Window(ttl))) => Some(ttl),
        Some(Ok(RuleTtl::Off)) => anyhow::bail!("--ttl takes a duration, not `off`"),
        Some(Err(error)) => anyhow::bail!("--ttl: {error}"),
    };
    let repo = repo_filter(opts.all || opts.global, opts.path.as_deref(), &cwd);
    let events = fetch_events(
        &opts.source,
        since.as_ref(),
        until.as_ref(),
        None,
        audience,
        None,
        repo.as_deref(),
    )?;
    if let Some(ttl) = ttl {
        let mut rows = catalog::ttl_savings(&events, ttl);
        rows.truncate(limit.unwrap_or(rows.len()));
        return print_rows(opts.json, &rows, |row| {
            format!(
                "{} of {} fetches  {:.0}s  {}  {}",
                row.saved,
                row.fetches,
                row.saved_ms / 1000.0,
                row.rule,
                row.file
            )
        });
    }
    if opts.missed {
        let config = LadeFile::build(cwd)?;
        let mut rows = catalog::missed_rules(&events, &config)?;
        rows.truncate(limit.unwrap_or(rows.len()));
        return print_rows(opts.json, &rows, |row| {
            format!(
                "{}  {}  {}  e.g. {}",
                row.count, row.rule, row.file, row.example
            )
        });
    }
    let mut rows = catalog::group_rules(&events);
    if let Some(n) = limit {
        rows.truncate(n);
    }
    print_rows(opts.json, &rows, |row| {
        let tags = if row.tags.is_empty() {
            String::new()
        } else {
            format!("  {}", row.tags.join("+"))
        };
        format!("{}  {}  {}{tags}", row.count, row.rule, row.file)
    })
}

fn print_rows<T: serde::Serialize>(
    json: bool,
    rows: &[T],
    line: impl Fn(&T) -> String,
) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(rows)?);
    } else if rows.is_empty() {
        message_box::Report::new().line("no events").print();
    } else {
        for row in rows {
            println!("{}", line(row));
        }
    }
    Ok(())
}
