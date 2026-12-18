/// What the bot should reply with.
pub struct Response {
    pub content: String,
}

impl Response {
    pub fn new(content: impl Into<String>) -> Self {
        Response {
            content: content.into(),
        }
    }
}
