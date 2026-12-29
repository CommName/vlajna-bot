-- API keys of the bot owner's accounts at external providers, one per provider.
create table api_credentials (
    provider   text primary key,
    api_key    text not null,
    updated_at timestamptz not null default now()
);
