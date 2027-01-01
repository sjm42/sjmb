// db_util.rs

use sqlx::{
    Acquire, Pool, Postgres, Row,
    postgres::{PgArguments, PgConnectOptions, PgPoolOptions},
    query::Query,
};

use crate::html_title::PreviewMetadata;
use crate::*;

const DB_JOB_TIMEOUT: Duration = Duration::from_secs(8);
const DB_MAX_CONNECTIONS: u32 = 4;

#[derive(Debug, sqlx::FromRow)]
pub struct DbUrl {
    pub id: i64,
    pub seen: i64,
    pub channel: String,
    pub nick: String,
    pub url: String,
}

#[derive(Clone)]
pub struct DbCtx {
    pub dbc: Pool<Postgres>,
}

impl fmt::Debug for DbCtx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DbCtx").finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub struct UrlCtx {
    pub ts: i64,
    pub chan: String,
    pub nick: String,
    pub url: String,
}

pub async fn start_db<S>(db_url: S) -> anyhow::Result<DbCtx>
where
    S: AsRef<str>,
{
    debug!("start_db(): creating pool");
    let options = db_url
        .as_ref()
        .parse::<PgConnectOptions>()?
        .options([("statement_timeout", "5000"), ("lock_timeout", "1000")]);
    let dbc = PgPoolOptions::new()
        .max_connections(DB_MAX_CONNECTIONS)
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy_with(options);
    let db = DbCtx { dbc };
    debug!("start_db(): pool created");
    Ok(db)
}

const SQL_INSERT_URL: &str = "insert into url (seen, channel, nick, url) values ($1, $2, $3, $4)";
const SQL_INSERT_URL_RETURNING_ID: &str =
    "insert into url (seen, channel, nick, url) values ($1, $2, $3, $4) returning id::bigint";
const SQL_INSERT_META: &str = "insert into url_meta (url_id, lang, title, descr) values ($1, $2, $3, $4)";

pub async fn db_add_url(db: &DbCtx, ur: &UrlCtx) -> anyhow::Result<u64> {
    debug!("db_add_url({ur:?})");
    timeout(DB_JOB_TIMEOUT, db_add_url_once(db, ur))
        .await
        .context("URL insert timed out")?
        .with_context(|| format!("URL insert failed for channel {}", ur.chan))
}

async fn db_add_url_once(db: &DbCtx, ur: &UrlCtx) -> anyhow::Result<u64> {
    let res = url_insert(SQL_INSERT_URL, ur).execute(&db.dbc).await?;

    info!("Urllog: inserted {} row(s) into url", res.rows_affected());
    Ok(res.rows_affected())
}

fn url_insert<'a>(sql: &'static str, ur: &'a UrlCtx) -> Query<'a, Postgres, PgArguments> {
    sqlx::query(sql).bind(ur.ts).bind(&ur.chan).bind(&ur.nick).bind(&ur.url)
}

pub(crate) async fn db_add_url_with_metadata(
    db: &DbCtx,
    ur: &UrlCtx,
    metadata: &PreviewMetadata,
) -> anyhow::Result<()> {
    let (url_id, metadata_rows) = timeout(DB_JOB_TIMEOUT, async {
        let mut transaction = db.dbc.begin().await?;
        let row = url_insert(SQL_INSERT_URL_RETURNING_ID, ur)
            .fetch_one(&mut *transaction)
            .await?;
        let id: i64 = row.try_get(0)?;

        // A recoverable metadata error should still leave the sighting for urllog_meta.
        let mut savepoint = transaction.begin().await?;
        let result = sqlx::query(SQL_INSERT_META)
            .bind(id)
            .bind(metadata.lang.as_deref().unwrap_or("(N/A)"))
            .bind(&metadata.title)
            .bind(metadata.description.as_deref().unwrap_or("(N/A)"))
            .execute(&mut *savepoint)
            .await;
        let metadata_rows = match result {
            Ok(result) => {
                savepoint.commit().await?;
                result.rows_affected()
            }
            Err(error) => {
                warn!("URL metadata insert failed in {}: {error:#}", ur.chan);
                savepoint.rollback().await?;
                0
            }
        };
        transaction.commit().await?;
        Ok::<_, sqlx::Error>((id, metadata_rows))
    })
    .await
    .context("URL insert with metadata timed out")?
    .with_context(|| format!("URL insert with metadata failed for channel {}", ur.chan))?;

    info!(
        url_id,
        "Urllog: inserted 1 row into url and {metadata_rows} into url_meta"
    );
    Ok(())
}

#[derive(Debug, sqlx::FromRow)]
pub struct CheckUrl {
    pub cnt: i64,
    pub first: Option<i64>,
    pub last: Option<i64>,
}

const SQL_CHECK_URL: &str = "select count(id) as cnt, min(seen) as first, max(seen) as last \
     from url \
     where url = $1 and channel = $2 and seen > $3";

pub async fn db_check_url(db: &DbCtx, url: &str, chan: &str, expire_s: i64) -> anyhow::Result<Option<CheckUrl>> {
    debug!("db_check_url(): url {url}");
    let since = Timestamp::now()
        .as_second()
        .checked_sub(expire_s)
        .context("URL expiry timestamp overflow")?;
    let res = timeout(
        DB_JOB_TIMEOUT,
        sqlx::query_as::<_, CheckUrl>(SQL_CHECK_URL)
            .bind(url)
            .bind(chan)
            .bind(since)
            .fetch_optional(&db.dbc),
    )
    .await
    .context("URL duplicate check timed out")??;

    info!("db_check_url: {res:?}");
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires SJMB_TEST_DATABASE_URL pointing at a disposable PostgreSQL database"]
    async fn url_metadata_is_attached_to_the_exact_sighting_and_errors_leave_it_pending() {
        let url = env::var("SJMB_TEST_DATABASE_URL").unwrap();
        let dbc = PgPoolOptions::new().max_connections(1).connect(&url).await.unwrap();
        sqlx::raw_sql(
            "create temporary table url (
                 id serial primary key, seen bigint, channel text, nick text, url text
             );
             create temporary table url_meta (
                 url_id integer unique references url(id), lang text,
                 title text check (title <> 'Rejected'), descr text
             );",
        )
        .execute(&dbc)
        .await
        .unwrap();
        let db = DbCtx { dbc };
        let mut sighting = UrlCtx {
            ts: 123,
            chan: "#test".into(),
            nick: "alice".into(),
            url: "https://example.com/".into(),
        };
        db_add_url(&db, &sighting).await.unwrap();
        sighting.nick = "bob".into();
        let metadata = PreviewMetadata {
            title: "Some title".into(),
            lang: Some("en".into()),
            description: None,
        };
        db_add_url_with_metadata(&db, &sighting, &metadata).await.unwrap();
        sighting.nick = "carol".into();
        db_add_url_with_metadata(&db, &sighting, &"Rejected".to_owned().into())
            .await
            .unwrap();

        let stored: (String, String, String, String) =
            sqlx::query_as("select nick, lang, title, descr from url join url_meta on url.id = url_meta.url_id")
                .fetch_one(&db.dbc)
                .await
                .unwrap();
        assert_eq!(stored, ("bob".into(), "en".into(), "Some title".into(), "(N/A)".into()));

        let pending: Vec<String> = sqlx::query_scalar(
            "select nick from url where not exists (select from url_meta where url.id = url_meta.url_id) order by nick",
        )
        .fetch_all(&db.dbc)
        .await
        .unwrap();
        assert_eq!(pending, ["alice", "carol"]);
    }
}
// EOF
