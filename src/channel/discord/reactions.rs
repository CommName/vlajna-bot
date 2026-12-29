use serenity::all::ReactionType;

/// Emojis the bot acknowledges messages with: witches, astrology and crabs.
/// Each must be a standard Unicode emoji, or Discord rejects the reaction.
#[rustfmt::skip]
const ACKNOWLEDGEMENTS: &[&str] = &[
    // Witches
    "🧙", "🧹", "🔮", "🪄", "🐈‍⬛", "🕯️", "🧪", "🦇",
    // Astrology
    "✨", "🌙", "🌕", "🌌", "🪐", "☄️", "♈", "♋", "♏", "♓",
    // Crabs
    "🦀",
];

/// A random emoji to acknowledge a message with.
pub fn random_acknowledgement() -> ReactionType {
    let emoji = ACKNOWLEDGEMENTS[fastrand::usize(..ACKNOWLEDGEMENTS.len())];
    ReactionType::Unicode(emoji.to_string())
}
