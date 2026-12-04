//! PostgreSQL connection (synchronous client, reconnects after errors).
//!
//! There is no TLS client in the service on purpose: reach the database
//! over a private network, a Unix socket or a local TLS tunnel, and use
//! `sslmode=disable` or `prefer` in the URL.

use super::sql::{Conn, Dialect, SqlStorage, Val};
use super::StorageError;
use crate::config::StorageBackend;
use postgres::types::{ToSql, Type};
use postgres::{Client, NoTls};

struct PgConn {
    url: String,
    schema: Option<String>,
    client: Option<Client>,
}

fn err(e: postgres::Error) -> StorageError {
    StorageError::new("postgres", e)
}

/// `?` placeholders to `$1, $2, ...` (no statement here has a literal `?`).
fn numbered(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len() + 8);
    let mut n = 0;
    for ch in sql.chars() {
        if ch == '?' {
            n += 1;
            out.push('$');
            out.push_str(&n.to_string());
        } else {
            out.push(ch);
        }
    }
    out
}

impl PgConn {
    fn connect(&mut self) -> Result<&mut Client, StorageError> {
        if self.client.as_ref().map_or(true, Client::is_closed) {
            let mut c = Client::connect(&self.url, NoTls).map_err(err)?;
            if let Some(s) = &self.schema {
                // The name is validated by the configuration (a-z, 0-9, _).
                c.batch_execute(&format!(
                    "CREATE SCHEMA IF NOT EXISTS {s}; SET search_path TO {s}"
                ))
                .map_err(err)?;
            }
            self.client = Some(c);
        }
        Ok(self.client.as_mut().expect("connected above"))
    }

    fn run<T>(
        &mut self,
        f: impl Fn(&mut Client) -> Result<T, postgres::Error>,
    ) -> Result<T, StorageError> {
        let c = self.connect()?;
        let r = f(c);
        if r.is_err() && self.client.as_ref().map_or(true, Client::is_closed) {
            self.client = None;
        }
        r.map_err(err)
    }
}

fn params(p: &[Val]) -> Vec<&(dyn ToSql + Sync)> {
    p.iter()
        .map(|v| -> &(dyn ToSql + Sync) {
            match v {
                Val::Int(x) => x,
                Val::Real(x) => x,
                Val::Text(x) => x,
            }
        })
        .collect()
}

impl Conn for PgConn {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn batch(&mut self, sql: &str) -> Result<(), StorageError> {
        self.run(|c| c.batch_execute(sql))
    }

    fn exec(&mut self, sql: &str, p: &[Val]) -> Result<u64, StorageError> {
        let sql = numbered(sql);
        self.run(|c| c.execute(sql.as_str(), &params(p)))
    }

    fn query(&mut self, sql: &str, p: &[Val]) -> Result<Vec<Vec<Val>>, StorageError> {
        let sql = numbered(sql);
        let rows = self.run(|c| c.query(sql.as_str(), &params(p)))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let mut row = Vec::with_capacity(r.len());
            for (i, col) in r.columns().iter().enumerate() {
                let t = col.type_();
                let v = if *t == Type::INT8 {
                    Val::Int(r.try_get::<_, Option<i64>>(i).map_err(err)?)
                } else if *t == Type::INT4 {
                    Val::Int(r.try_get::<_, Option<i32>>(i).map_err(err)?.map(i64::from))
                } else if *t == Type::FLOAT8 {
                    Val::Real(r.try_get::<_, Option<f64>>(i).map_err(err)?)
                } else {
                    Val::Text(r.try_get::<_, Option<String>>(i).map_err(err)?)
                };
                row.push(v);
            }
            out.push(row);
        }
        Ok(out)
    }
}

/// Connects to `url`, optionally inside `schema`.
pub(crate) fn open(url: &str, schema: Option<&str>) -> Result<SqlStorage, StorageError> {
    let mut c = PgConn {
        url: url.to_string(),
        schema: schema.map(String::from),
        client: None,
    };
    c.connect()?;
    Ok(SqlStorage::new(StorageBackend::Postgres, Box::new(c)))
}
