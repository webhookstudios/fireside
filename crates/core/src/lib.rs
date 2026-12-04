//! Everything Fireside knows that isn't drawing: media types, folders, playlists,
//! saved choices, and the player built on libmpv. Shared by every platform.

pub mod art;
pub mod cast;
pub mod check;
pub mod history;
pub mod import;
pub mod instance;
pub mod library;
pub mod media;
pub mod music;
pub mod net;
pub mod paths;
pub mod player;
pub mod playlist;
pub mod settings;
pub mod store;
pub mod tv;

pub use fireside_mpv as mpv;
