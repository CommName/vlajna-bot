use uuid::Uuid;

pub struct UserData {
    pub birthdate: Option<chrono::NaiveDate>,
}

pub struct User {
    user_id: Uuid,
}
