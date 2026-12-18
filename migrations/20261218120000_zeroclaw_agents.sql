-- Maps a user to their ZeroClaw agent and the session that holds their conversation.
create table user_agent (
    user_id     uuid primary key references users(id),
    agent_alias text not null,
    session_id  text not null,
    updated_at  timestamptz not null default now()
);
