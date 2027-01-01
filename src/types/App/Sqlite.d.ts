/**
 * 应用层 SQLite 相关类型定义
 * @since Beta v0.14.4
 */

declare namespace TGApp.App.Sqlite {
  /**
   * 事务 SQL 语句
   * @since Beta v0.12.0
   */
  type SqlStatement = {
    /** SQL 语句 */
    query: string;
    /** 绑定参数 */
    values?: Array<unknown>;
  };

  /**
   * 事务步骤，可执行普通语句或要求查询至少命中一行，否则回滚并返回 SQL_PRECONDITION_FAILED。
   * @since Beta v0.14.4
   */
  type TransactionStep = SqlStatement | { requireRow: string; values?: Array<unknown> };
}
