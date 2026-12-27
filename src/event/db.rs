use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{Connection, params};
use rusqlite_migration::{M, Migrations};
use serde_json::{Value, json};

use super::{
    BUSY_MS, EVENTS_AGENT_DDL, EVENTS_ARGV_DDL, EVENTS_DDL, Event, LogInfo, OPEN_ATTEMPTS,
    OPEN_RETRY_MS, SHRINK_BUSY_MS, chain, db_path,
};

fn migrations() -> Migrations<'static> {
    // § eqyjmph9x.c@vhhgc
    Migrations::new(vec![
        M::up(EVENTS_DDL),
        M::up(EVENTS_AGENT_DDL),
        M::up(EVENTS_ARGV_DDL),
        M::up(chain::EVENTS_CHAIN_DDL),
    ])
}

fn map_migrate_err(err: rusqlite_migration::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(err.to_string())))
}

fn is_open_race(err: &rusqlite::Error) -> bool {
    match err {
        rusqlite::Error::SqliteFailure(e, _) => matches!(
            e.code,
            rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
        ),
        rusqlite::Error::ToSqlConversionFailure(_) => true,
        _ => false,
    }
}

/// `user_version` once `EVENTS_CHAIN_DDL`, the fourth migration, has run.
const CHAINED_SCHEMA: i64 = 4;

fn user_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
}

fn open_once(path: &std::path::Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_millis(BUSY_MS))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    let before = user_version(&conn)?;
    let migrations = migrations();
    if let Err(err) = migrations.to_latest(&mut conn) {
        // Peer already committed the schema. We read user_version=0
        // before their lock, then CREATE TABLE hit "already exists".
        if migrations.pending_migrations(&conn).ok() != Some(0) {
            return Err(map_migrate_err(err));
        }
    }
    // § eqyjmph9x.e@x6jk0
    if before < CHAINED_SCHEMA && user_version(&conn)? >= CHAINED_SCHEMA {
        chain::backfill(&mut conn)?;
    }
    Ok(conn)
}

pub fn open() -> rusqlite::Result<Connection> {
    let path = db_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // § mzce8bpjn.d@3jt1t
    for attempt in 0..OPEN_ATTEMPTS {
        match open_once(&path) {
            Ok(conn) => return Ok(conn),
            Err(err) if attempt + 1 < OPEN_ATTEMPTS && is_open_race(&err) => {
                std::thread::sleep(Duration::from_millis(OPEN_RETRY_MS));
            }
            Err(err) => return Err(err),
        }
    }
    unreachable!("OPEN_ATTEMPTS is not zero")
}

/// The rows of a query, and whether each verifies in a chain with no hole.
pub struct Checked {
    pub rows: Vec<Event>,
    pub intact: bool,
}

pub fn query(
    since: Option<&DateTime<Utc>>,
    until: Option<&DateTime<Utc>>,
    limit: Option<usize>,
    audience: Option<&str>,
    kind: Option<&str>,
    repo: Option<&str>,
) -> rusqlite::Result<Checked> {
    // § ck86fwnt7.b@31eev
    let conn = open()?;
    // One snapshot for the rows and the chain's ends, as in `chain::verify`.
    let conn = conn.unchecked_transaction()?;
    let mut sql = format!(
        "SELECT {}, seq, prev_hash, row_hash, seal_ver,
                (SELECT p.row_hash FROM events p WHERE p.seq = events.seq - 1)
         FROM events WHERE 1=1",
        super::EVENT_COLS
    );
    if since.is_some() {
        sql.push_str(" AND ts >= ?");
    }
    if until.is_some() {
        sql.push_str(" AND ts <= ?");
    }
    if audience.is_some() {
        sql.push_str(" AND audience = ?");
    }
    if kind.is_some() {
        sql.push_str(" AND kind = ?");
    }
    if repo.is_some() {
        sql.push_str(" AND repo = ?");
    }
    sql.push_str(" ORDER BY ts DESC");
    if limit.is_some() {
        sql.push_str(" LIMIT ?");
    }
    let mut stmt = conn.prepare(&sql)?;
    let mut idx = 1;
    if let Some(ts) = since {
        stmt.raw_bind_parameter(idx, ts.to_rfc3339_opts(SecondsFormat::Millis, true))?;
        idx += 1;
    }
    if let Some(ts) = until {
        stmt.raw_bind_parameter(idx, ts.to_rfc3339_opts(SecondsFormat::Millis, true))?;
        idx += 1;
    }
    if let Some(a) = audience {
        stmt.raw_bind_parameter(idx, a)?;
        idx += 1;
    }
    if let Some(k) = kind {
        stmt.raw_bind_parameter(idx, k)?;
        idx += 1;
    }
    if let Some(r) = repo {
        stmt.raw_bind_parameter(idx, r)?;
        idx += 1;
    }
    if let Some(n) = limit {
        stmt.raw_bind_parameter(idx, n as i64)?;
    }
    let rows = stmt.raw_query();
    let mut out = Vec::new();
    let mut rows = rows;
    // § bqy4mdd5m.e@asmeb
    let mut intact = chain::is_whole(&conn)?;
    while let Some(row) = rows.next()? {
        let event = event_from_row(row)?;
        intact = intact && chain::row_verifies(row, &event)?;
        out.push(event);
    }
    // § end bqy4mdd5m.e
    Ok(Checked { rows: out, intact })
}

pub(crate) fn event_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Event> {
    let matches_raw: String = row.get(11)?;
    let matches = serde_json::from_str(&matches_raw).unwrap_or(json!([]));
    let agent = json_col(row, 12);
    let argv = json_col(row, 13);
    Ok(Event {
        id: row.get(0)?,
        ts: row.get(1)?,
        kind: row.get(2)?,
        via: row.get(3)?,
        audience: row.get(4)?,
        actor: row.get(5)?,
        repo: row.get(6)?,
        git_commit: row.get(7)?,
        command: row.get(8)?,
        command_truncated: row.get::<_, i64>(9)? != 0,
        argv,
        hydrate_ms: row.get(10)?,
        matches,
        agent,
    })
}

fn json_col(row: &rusqlite::Row<'_>, idx: usize) -> Option<Value> {
    row.get::<_, Option<String>>(idx)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .filter(|value: &Value| !value.is_null())
}

pub struct Pruned {
    pub deleted: usize,
    /// Whether the file gave the freed space back to the disk.
    pub shrunk: rusqlite::Result<()>,
}

pub fn prune_before(ts: &DateTime<Utc>, repo: Option<&str>) -> rusqlite::Result<Pruned> {
    let mut conn = open()?;
    let cutoff = ts.to_rfc3339_opts(SecondsFormat::Millis, true);
    let deleted = chain::prune_and_reseal(&mut conn, &cutoff, repo)?;
    Ok(Pruned {
        deleted,
        shrunk: shrink(&conn),
    })
}

/// SQLite keeps freed pages in the file, and in WAL mode the rewritten file
/// reaches the disk at a checkpoint alone.
fn shrink(conn: &Connection) -> rusqlite::Result<()> {
    // § eqyjmph9x.g@6kbpz
    conn.busy_timeout(Duration::from_millis(SHRINK_BUSY_MS))?;
    conn.execute_batch("VACUUM")?;
    let busy: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
    if busy != 0 {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            Some("another lade is reading the diary".into()),
        ));
    }
    Ok(())
}

pub fn verify_live() -> rusqlite::Result<super::ChainStatus> {
    chain::verify(&open()?)
}

pub fn info_for_repo(repo: Option<&str>) -> LogInfo {
    let path = db_path();
    if !path.is_file() {
        return LogInfo {
            path,
            events: 0,
            total_events: 0,
            bytes: 0,
        };
    }
    let (events, total_events) = open()
        .and_then(|conn| {
            let total: i64 = conn.query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))?;
            let here = match repo {
                Some(repo) => conn.query_row(
                    "SELECT COUNT(*) FROM events WHERE repo = ?1",
                    params![repo],
                    |row| row.get(0),
                )?,
                None => total,
            };
            Ok((here, total))
        })
        .unwrap_or((0, 0));
    let mut bytes = 0u64;
    for suffix in ["", "-wal", "-shm"] {
        let p = PathBuf::from(format!("{}{suffix}", path.display()));
        if let Ok(meta) = std::fs::metadata(&p) {
            bytes += meta.len();
        }
    }
    LogInfo {
        path,
        events,
        total_events,
        bytes,
    }
}
