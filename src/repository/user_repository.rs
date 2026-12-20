use std::sync::Arc;

use async_trait::async_trait;
use chrono::NaiveDate;

use crate::models::user::UserData;

#[async_trait]
pub trait UserRepository {
    async fn create_user(&self) -> anyhow::Result<uuid::Uuid>;

    async fn link_discord_id(&self, user_id: uuid::Uuid, discord_id: u64) -> anyhow::Result<()>;
    async fn get_user_id_by_discord_id(
        &self,
        discord_id: u64,
    ) -> anyhow::Result<Option<uuid::Uuid>>;

    async fn find_user_data_by_discord_id(&self, discord_id: u64) -> anyhow::Result<UserData>;

    async fn set_birthdate(&self, user_id: uuid::Uuid, birthdate: NaiveDate) -> anyhow::Result<()>;
}

/// Returns the internal user id for `discord_id`, creating the user if needed.
pub async fn get_or_create_user(
    repository: &(dyn UserRepository + Send + Sync),
    discord_id: u64,
) -> anyhow::Result<uuid::Uuid> {
    if let Some(user_id) = repository.get_user_id_by_discord_id(discord_id).await? {
        return Ok(user_id);
    }

    let user_id = repository.create_user().await?;
    repository.link_discord_id(user_id, discord_id).await?;
    Ok(user_id)
}

pub struct PgUserRepositroy {
    pool: Arc<sqlx::Pool<sqlx::Postgres>>,
}

impl PgUserRepositroy {
    pub fn new(pool: Arc<sqlx::Pool<sqlx::Postgres>>) -> Self {
        PgUserRepositroy { pool }
    }
}

#[async_trait]
impl UserRepository for PgUserRepositroy {
    async fn create_user(&self) -> anyhow::Result<uuid::Uuid> {
        let user_id = uuid::Uuid::new_v4();
        sqlx::query!("INSERT INTO users (id) VALUES ($1)", user_id)
            .execute(&*self.pool)
            .await?;
        Ok(user_id)
    }

    async fn link_discord_id(&self, user_id: uuid::Uuid, discord_id: u64) -> anyhow::Result<()> {
        sqlx::query!(
            "INSERT INTO discord_id (user_id, discord_id) VALUES ($1, $2)",
            user_id,
            discord_id as i64
        )
        .execute(&*self.pool)
        .await?;
        Ok(())
    }

    async fn get_user_id_by_discord_id(
        &self,
        discord_id: u64,
    ) -> anyhow::Result<Option<uuid::Uuid>> {
        let record = sqlx::query!(
            "SELECT user_id FROM discord_id WHERE discord_id = $1",
            discord_id as i64
        )
        .fetch_optional(&*self.pool)
        .await?;

        Ok(record.map(|r| r.user_id).flatten())
    }

    async fn find_user_data_by_discord_id(&self, discord_id: u64) -> anyhow::Result<UserData> {
        let record = sqlx::query!(
            r#"
            SELECT ud.birthdate
            FROM user_data ud
            JOIN discord_id di ON ud.user_id = di.user_id
            WHERE di.discord_id = $1
            "#,
            discord_id as i64
        )
        .fetch_one(&*self.pool)
        .await?;

        Ok(UserData {
            birthdate: record.birthdate,
        })
    }

    async fn set_birthdate(&self, user_id: uuid::Uuid, birthdate: NaiveDate) -> anyhow::Result<()> {
        sqlx::query!(
            "INSERT INTO user_data (user_id, birthdate) VALUES ($1, $2)
             ON CONFLICT (user_id) DO UPDATE SET birthdate = EXCLUDED.birthdate",
            user_id,
            birthdate
        )
        .execute(&*self.pool)
        .await?;
        Ok(())
    }
}
