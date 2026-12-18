/// Incoming message, independent of the chat platform it came from.
pub struct Message {
    pub content: String,
}

impl From<&serenity::model::channel::Message> for Message {
    fn from(msg: &serenity::model::channel::Message) -> Self {
        Message {
            content: msg.content.clone(),
        }
    }
}
