pub mod app_identity;
pub mod appearance;
pub mod artwork;
#[cfg(feature = "desktop")]
pub mod background_video;
pub mod backgrounds;
#[cfg(feature = "desktop")]
pub mod branding;
pub mod db;
pub mod daily_mix;
#[cfg(feature = "desktop")]
pub mod desktop_audio;
#[cfg(any(feature = "desktop", test))]
pub mod discord;
mod download_duplicates;
pub mod download_tools;
pub mod error_log;
pub mod favorites;
pub mod i18n;
pub mod ignored;
pub mod models;
mod music_metadata;
pub mod pets;
pub mod preferences;
mod process_tree;
pub mod queue;
pub mod repositories;
pub mod services;
#[cfg(feature = "desktop")]
pub mod soundpad;
pub mod spotify;
pub mod statistics;
pub mod track_exchange;
pub mod storage;
pub mod sync;
pub mod theme;
pub mod updates;
pub mod volume;
pub mod yandex;
pub mod youtube;
