use super::*;

#[test]
fn concurrent_first_open_keeps_every_row() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        let writers: Vec<_> = (0..8)
            .map(|i| {
                std::thread::spawn(move || {
                    emit(seen_emit(&format!("cmd{i}")));
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
        let rows = query(None, None, None, None, None, None).unwrap().rows;
        assert_eq!(rows.len(), 8);
        let status = verify_live().unwrap();
        assert!(status.ok, "{status:?}");
        assert_eq!(status.rows, 8);
    });
}

#[test]
fn verify_during_appends_never_reports_a_tampered_head() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        emit(seen_emit("first"));
        let writer = std::thread::spawn(|| {
            for i in 0..150 {
                emit(seen_emit(&format!("cmd{i}")));
            }
        });
        while !writer.is_finished() {
            let status = verify_live().unwrap();
            assert!(status.ok, "{status:?}");
        }
        writer.join().unwrap();
    });
}

#[test]
fn sqlite_edit_breaks_verify() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        emit(seen_emit("echo"));
        emit(seen_emit("ls"));
        assert!(verify_live().unwrap().ok);
        let conn = rusqlite::Connection::open(db_path()).unwrap();
        conn.execute(
            "UPDATE events SET command = 'rm' WHERE command = 'echo'",
            [],
        )
        .unwrap();
        let status = verify_live().unwrap();
        assert!(!status.ok, "{status:?}");
        assert_eq!(status.breaks.len(), 1);
        assert_eq!(status.breaks[0].command.as_deref(), Some("rm"));
        assert_eq!(status.breaks[0].before, 0);
        assert_eq!(status.breaks[0].seq, Some(1));
        let line = status.report_lines("events.db").join("\n");
        assert!(line.contains("0 rows before it"), "{line}");
        assert!(line.contains("1 row after it"), "{line}");
    });
}

#[test]
fn later_edit_keeps_earlier_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        emit(seen_emit("echo"));
        emit(seen_emit("ls"));
        emit(seen_emit("pwd"));
        let conn = rusqlite::Connection::open(db_path()).unwrap();
        conn.execute("UPDATE events SET command = 'rm' WHERE command = 'ls'", [])
            .unwrap();
        let status = verify_live().unwrap();
        assert_eq!(status.breaks.len(), 1);
        assert_eq!(status.breaks[0].before, 1);
        assert_eq!(status.breaks[0].seq, Some(2));
        let line = status.report_lines("events.db").join("\n");
        assert!(line.contains("1 row before it"), "{line}");
        assert!(line.contains("1 row after it"), "{line}");
    });
}

#[test]
fn two_edits_are_both_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        emit(seen_emit("echo"));
        emit(seen_emit("ls"));
        let conn = rusqlite::Connection::open(db_path()).unwrap();
        conn.execute("UPDATE events SET command = 'rm'", [])
            .unwrap();
        let status = verify_live().unwrap();
        assert_eq!(status.breaks.len(), 2, "{status:?}");
        assert_eq!(status.breaks[0].before, 0);
        assert_eq!(status.breaks[1].before, 0);
    });
}

#[test]
fn seq_gap_marks_the_row_after_the_hole() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        emit(seen_emit("echo"));
        emit(seen_emit("ls"));
        emit(seen_emit("pwd"));
        let conn = rusqlite::Connection::open(db_path()).unwrap();
        conn.execute("DROP TRIGGER events_no_delete", []).unwrap();
        conn.execute("DELETE FROM events WHERE command = 'ls'", [])
            .unwrap();
        let status = verify_live().unwrap();
        assert!(!status.ok, "{status:?}");
        assert!(
            status
                .breaks
                .iter()
                .any(|b| b.reason.contains("seq gap") || b.reason.contains("prev_hash")),
            "{status:?}"
        );
        assert_eq!(status.rows, 2);
    });
}

#[test]
fn a_removed_row_counts_the_rows_that_verify_after_the_hole() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        for command in ["echo", "ls", "pwd", "id", "date"] {
            emit(seen_emit(command));
        }
        let conn = rusqlite::Connection::open(db_path()).unwrap();
        conn.execute("DROP TRIGGER events_no_delete", []).unwrap();
        conn.execute("DELETE FROM events WHERE command = 'pwd'", [])
            .unwrap();
        let status = verify_live().unwrap();
        assert_eq!(status.breaks.len(), 1, "{status:?}");
        assert_eq!(status.breaks[0].seq, Some(4));
        let line = status.report_lines("events.db").join("\n");
        assert!(line.contains("2 rows before it"), "{line}");
        assert!(line.contains("1 row after it"), "{line}");
    });
}

#[test]
fn delete_trigger_blocks_raw_sql() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        emit(seen_emit("echo"));
        let conn = rusqlite::Connection::open(db_path()).unwrap();
        let err = conn
            .execute("DELETE FROM events WHERE command = 'echo'", [])
            .unwrap_err();
        assert!(err.to_string().contains("append-only"), "{err}");
        assert!(verify_live().unwrap().ok);
    });
}

#[test]
fn opening_the_diary_never_scans_every_row() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        emit(seen_emit("echo"));
        let conn = open().unwrap();
        let plan: Vec<String> = conn
            .prepare(&format!("EXPLAIN QUERY PLAN {}", chain::UNSEALED_PROBE))
            .unwrap()
            .query_map([], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(
            !plan.iter().any(|detail| detail.starts_with("SCAN events")),
            "{plan:?}"
        );
    });
}

#[test]
fn open_seals_rows_an_older_lade_left_unsealed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        let conn = rusqlite::Connection::open(db_path()).unwrap();
        conn.execute_batch(&format!(
            "{EVENTS_DDL}; {EVENTS_AGENT_DDL}; {EVENTS_ARGV_DDL}; PRAGMA user_version = 3;"
        ))
        .unwrap();
        for (id, ts, command) in [
            ("1", "2026-09-05T00:00:00.000Z", "echo"),
            ("2", "2026-09-05T00:00:01.000Z", "ls"),
        ] {
            conn.execute(
                "INSERT INTO events (id, ts, kind, command, command_truncated, matches)
                 VALUES (?1, ?2, 'seen', ?3, 0, jsonb('[]'))",
                rusqlite::params![id, ts, command],
            )
            .unwrap();
        }
        drop(conn);
        emit(seen_emit("pwd"));
        let status = verify_live().unwrap();
        assert!(status.ok, "{status:?}");
        assert_eq!(status.rows, 3);
    });
}

#[test]
fn an_unsealed_row_in_a_chained_diary_is_a_break() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        emit(seen_emit("echo"));
        emit(seen_emit("ls"));
        let conn = rusqlite::Connection::open(db_path()).unwrap();
        conn.execute(
            "UPDATE events SET seq = NULL, prev_hash = NULL, row_hash = NULL, seal_ver = NULL
             WHERE command = 'ls'",
            [],
        )
        .unwrap();
        drop(conn);
        emit(seen_emit("pwd"));
        let status = verify_live().unwrap();
        assert!(!status.ok, "{status:?}");
        assert!(
            status
                .breaks
                .iter()
                .any(|b| b.command.as_deref() == Some("ls")),
            "{status:?}"
        );
    });
}

/// A read answers for the rows it returns and for the shape of the chain,
/// without walking the rows it leaves out.
#[test]
fn a_query_checks_the_rows_it_returns_and_every_hole() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        for command in ["echo", "ls", "pwd", "id"] {
            emit(seen_emit(command));
        }
        let last = || query(None, None, Some(1), None, None, None).unwrap().intact;
        let all = || query(None, None, None, None, None, None).unwrap().intact;
        assert!(last() && all());

        let conn = rusqlite::Connection::open(db_path()).unwrap();
        let edit = |sql: &str| conn.execute(sql, []).unwrap();
        edit("UPDATE events SET command = 'rm' WHERE seq = 1");
        assert!(last(), "the edited row is not in the answer");
        assert!(!all());
        edit("UPDATE events SET command = 'echo' WHERE seq = 1");
        assert!(all());

        edit("UPDATE events SET seq = 9 WHERE seq = 2");
        assert!(!last());
        edit("UPDATE events SET seq = 2 WHERE seq = 9");
        assert!(last());

        edit("DROP TRIGGER events_no_delete");
        edit("DELETE FROM events WHERE seq = 2");
        assert!(!last(), "a removed row is seen from any read");
    });
}

#[test]
fn a_prune_gives_the_space_back_to_the_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("events.db");
    temp_env::with_var("LADE_EVENTS_PATH", Some(path.to_str().unwrap()), || {
        for i in 0..300 {
            let mut row = seen_emit("echo");
            row.argv = Some(json!([format!("{i} {}", "word ".repeat(150))]));
            emit(row);
        }
        let conn = open().unwrap();
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .unwrap();
        drop(conn);
        let before = std::fs::metadata(&path).unwrap().len();
        let pruned = prune_before(&chrono::Utc::now(), None).unwrap();
        assert_eq!(pruned.deleted, 300);
        pruned.shrunk.unwrap();
        let after = std::fs::metadata(&path).unwrap().len();
        assert!(after < before / 2, "{before} then {after}");
        assert!(verify_live().unwrap().ok);
        emit(seen_emit("ls"));
        assert!(verify_live().unwrap().ok);
    });
}
