use crate::models::message::Message;

impl From<&serenity::model::channel::Message> for Message {
    fn from(msg: &serenity::model::channel::Message) -> Self {
        Message {
            content: msg.content.clone(),
        }
    }
}
