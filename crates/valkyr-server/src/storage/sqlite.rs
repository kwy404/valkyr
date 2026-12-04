//! SQLite connection (bundled SQLite, no system library needed).

use super::sql::{Conn, Dialect, SqlStorage, Val};
use super::StorageError;
use crate::config::StorageBackend;
use rusqlite::types::{ToSqlOutput, Value, ValueRef};
use rusqlite::{Connection, ToSql};
use std::path::Path;

struct SqliteConn(Connection);

fn err(e: rusqlite::Error) -> StorageError {
    StorageError::new("sqlite", e)
}

impl ToSql for Val {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Owned(match self {
            Val::Int(Some(v)) => Value::Integer(*v),
            Val::Real(Some(v)) => Value::Real(*v),
            Val::Text(Some(v)) => Value::Text(v.clone()),
            Val::Int(None) | Val::Real(None) | Val::Text(None) => Value::Null,
        }))
    }
}

impl Conn for SqliteConn {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn batch(&mut self, sql: &str) -> Result<(), StorageError> {
        self.0.execute_batch(sql).map_err(err)
    }

    fn exec(&mut self, sql: &str, params: &[Val]) -> Result<u64, StorageError> {
        let mut st = self.0.prepare_cached(sql).map_err(err)?;
        st.execute(rusqlite::params_from_iter(params.iter()))
            .map(|n| n as u64)
            .map_err(err)
    }

    fn query(&mut self, sql: &str, params: &[Val]) -> Result<Vec<Vec<Val>>, StorageError> {
        let mut st = self.0.prepare_cached(sql).map_err(err)?;
        let n = st.column_count();
        let mut rows = st
            .query(rusqlite::params_from_iter(params.iter()))
            .map_err(err)?;
        let mut out = Vec::new();
        while let Some(r) = rows.next().map_err(err)? {
            let mut row = Vec::with_capacity(n);
            for i in 0..n {
                row.push(match r.get_ref(i).map_err(err)? {
                    ValueRef::Null => Val::Text(None),
                    ValueRef::Integer(v) => Val::Int(Some(v)),
                    ValueRef::Real(v) => Val::Real(Some(v)),
                    ValueRef::Text(t) | ValueRef::Blob(t) => {
                        Val::Text(Some(String::from_utf8_lossy(t).into_owned()))
                    }
                });
            }
            out.push(row);
        }
        Ok(out)
    }
}

/// Opens (and creates) a database file, or an in memory database for
/// `None`.
pub(crate) fn open(path: Option<&Path>) -> Result<SqlStorage, StorageError> {
    let c = match path {
        Some(p) => {
            if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)
                    .map_err(|e| StorageError::new(&format!("create {}", dir.display()), e))?;
            }
            Connection::open(p)
                .map_err(|e| StorageError::new(&format!("open {}", p.display()), e))?
        }
        None => Connection::open_in_memory().map_err(err)?,
    };
    // WAL keeps readers and the periodic save from blocking each other;
    // NORMAL sync is durable across application crashes.
    c.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON; \
         PRAGMA busy_timeout = 5000;",
    )
    .map_err(err)?;
    Ok(SqlStorage::new(
        StorageBackend::Sqlite,
        Box::new(SqliteConn(c)),
    ))
}
