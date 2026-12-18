-- Add migration script here
create table users (
    id uuid primary key
);

create table discord_id (
    user_id uuid references users(id),
    discord_id bigserial unique
);

create table user_data (
    user_id uuid references users(id),
    birthdate date
);
