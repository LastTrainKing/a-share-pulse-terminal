//! 历史保留策略：按交易日裁剪分钟序列与事件，随后 VACUUM 回收空间。
//!
//! - 以 `trading_day` 表记录的交易日为序，保留最近 `retention_days` 个交易日；
//! - 清理动作只在收盘后（默认 15:35）执行一次，避免盘中锁库；
//! - 清理后执行 `VACUUM`，压缩 WAL 残留空间。

use rusqlite::Connection;

use crate::error::AppResult;

use super::dao;

/// 裁剪历史并压缩数据库，返回删除的交易日数量。
pub fn prune_and_compact(conn: &mut Connection, retention_days: u32) -> AppResult<usize> {
    let removed = dao::prune_old(conn, retention_days)?;
    if removed > 0 {
        let _ = dao::vacuum(conn);
    }
    Ok(removed)
}
