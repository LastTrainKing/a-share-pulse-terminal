//! 存储层：SQLite（WAL）连接、Schema、迁移。

pub mod dao;
pub mod retention;

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// 数据库句柄（路径 + 读写连接工厂）。
#[derive(Clone)]
pub struct Db {
    pub path: PathBuf,
}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> AppResult<Db> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = writer_connection(&path)?;
        ensure_schema(&conn)?;
        Ok(Db { path })
    }

    pub fn writer(&self) -> AppResult<Connection> {
        writer_connection(&self.path)
    }

    pub fn reader(&self) -> AppResult<Connection> {
        let conn = Connection::open_with_flags(
            &self.path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        Ok(conn)
    }

    pub fn checkpoint(&self) -> AppResult<()> {
        let conn = self.writer()?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
}

fn writer_connection(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_millis(8000))?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         PRAGMA temp_store=MEMORY;
         PRAGMA cache_size=-32000;
         PRAGMA foreign_keys=ON;",
    )?;
    Ok(conn)
}

pub const SCHEMA_VERSION: &str = "1";

pub fn ensure_schema(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT NOT NULL);

        CREATE TABLE IF NOT EXISTS trading_day(
            day TEXT PRIMARY KEY,
            is_trading INTEGER NOT NULL DEFAULT 1,
            note TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sector(
            code TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sector_minute(
            day TEXT NOT NULL,
            minute TEXT NOT NULL,
            code TEXT NOT NULL,
            kind TEXT NOT NULL,
            pct REAL NOT NULL,
            amount REAL NOT NULL,
            up INTEGER NOT NULL,
            down INTEGER NOT NULL,
            limit_up INTEGER NOT NULL,
            big_gain INTEGER NOT NULL,
            heat REAL NOT NULL,
            pct_score REAL NOT NULL,
            score REAL NOT NULL,
            surge REAL NOT NULL,
            coverage TEXT NOT NULL DEFAULT 'none',
            PRIMARY KEY(day, minute, code)
        ) WITHOUT ROWID;

        CREATE TABLE IF NOT EXISTS market_minute(
            day TEXT NOT NULL,
            minute TEXT NOT NULL,
            up INTEGER NOT NULL,
            down INTEGER NOT NULL,
            flat INTEGER NOT NULL,
            limit_up INTEGER NOT NULL,
            limit_down INTEGER NOT NULL,
            broken INTEGER NOT NULL,
            touched INTEGER NOT NULL,
            high5 INTEGER NOT NULL,
            high8 INTEGER NOT NULL,
            amount REAL NOT NULL,
            coverage REAL NOT NULL,
            PRIMARY KEY(day, minute)
        ) WITHOUT ROWID;

        CREATE TABLE IF NOT EXISTS pool_member(
            day TEXT NOT NULL,
            minute TEXT NOT NULL,
            pool TEXT NOT NULL,
            code TEXT NOT NULL,
            name TEXT NOT NULL,
            price REAL NOT NULL,
            pct REAL NOT NULL,
            first_time INTEGER NOT NULL,
            last_time INTEGER NOT NULL,
            open_count INTEGER NOT NULL,
            seal_fund REAL,
            industry TEXT NOT NULL,
            consecutive INTEGER NOT NULL,
            PRIMARY KEY(day, minute, pool, code)
        ) WITHOUT ROWID;

        CREATE TABLE IF NOT EXISTS big_member(
            day TEXT NOT NULL,
            minute TEXT NOT NULL,
            code TEXT NOT NULL,
            name TEXT NOT NULL,
            pct REAL NOT NULL,
            amount REAL NOT NULL,
            industry TEXT NOT NULL,
            PRIMARY KEY(day, minute, code)
        ) WITHOUT ROWID;

        CREATE TABLE IF NOT EXISTS event(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            day TEXT NOT NULL,
            ts INTEGER NOT NULL,
            minute TEXT NOT NULL,
            kind TEXT NOT NULL,
            level TEXT NOT NULL,
            object_code TEXT NOT NULL,
            object_name TEXT NOT NULL,
            before REAL NOT NULL,
            after REAL NOT NULL,
            text TEXT NOT NULL,
            source TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_event_day ON event(day, ts);

        CREATE TABLE IF NOT EXISTS watchlist(
            code TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            group_name TEXT NOT NULL DEFAULT '默认分组',
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS layout(
            id INTEGER PRIMARY KEY,
            json TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS concept_member(
            sector_code TEXT NOT NULL,
            stock_code TEXT NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY(sector_code, stock_code)
        ) WITHOUT ROWID;
        CREATE INDEX IF NOT EXISTS idx_concept_stock ON concept_member(stock_code);
        "#,
    )?;
    conn.execute(
        "INSERT INTO meta(k, v) VALUES('schema_version', ?1)
         ON CONFLICT(k) DO UPDATE SET v=excluded.v",
        [SCHEMA_VERSION],
    )?;
    Ok(())
}

pub fn db_path(dir: &Path, override_path: Option<&str>) -> PathBuf {
    match override_path {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => dir.join("market.db"),
    }
}

pub fn backup_dir(dir: &Path) -> PathBuf {
    dir.join("backups")
}

pub fn export_dir(dir: &Path) -> PathBuf {
    dir.join("exports")
}

pub fn backup_file(db_path: &Path, dir: &Path) -> AppResult<PathBuf> {
    let target_dir = backup_dir(dir);
    std::fs::create_dir_all(&target_dir)?;
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S").to_string();
    let target = target_dir.join(format!("market_{stamp}.db"));
    if let Ok(conn) = Connection::open(db_path) {
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(FULL);");
    }
    std::fs::copy(db_path, &target)?;
    Ok(target)
}

pub fn restore_file(db_path: &Path, source: &str) -> AppResult<()> {
    let src = Path::new(source);
    if !src.exists() {
        return Err(AppError::other("备份文件不存在"));
    }
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // 先移走 WAL/SHM，避免旧日志污染新库
    for suffix in ["-wal", "-shm"] {
        let p = PathBuf::from(format!("{}{}", db_path.display(), suffix));
        let _ = std::fs::remove_file(p);
    }
    std::fs::copy(src, db_path)?;
    Ok(())
}
